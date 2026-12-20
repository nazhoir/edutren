//! Outbound HTTP to tenant-supplied URLs (SSRF guard, F1.10).
//!
//! A URL entered by a tenant admin (e.g. the PDDIKTI bridge endpoint) must be
//! HTTPS, carry no credentials, and resolve only to public addresses. The
//! resolved addresses are pinned into the client and redirects are disabled, so
//! DNS rebinding or a `302` to an internal address cannot reach the server's
//! network. Operators can allow specific internal hosts (a campus Neo Feeder in
//! the LAN) with `EDUTREN_OUTBOUND_ALLOW_HOSTS=host1,host2`; tenants cannot.
//!
//! URLs set only by the superadmin or by env (module artifacts, REMOTE
//! placements, license, SSO, notification providers) are operator-trusted and
//! do not go through this guard.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use edutren_shared::AppError;
use reqwest::Url;

pub const ALLOW_HOSTS_ENV: &str = "EDUTREN_OUTBOUND_ALLOW_HOSTS";

fn forbidden() -> AppError {
    AppError::bad_request(
        "OUTBOUND_URL_FORBIDDEN",
        "Alamat tujuan harus HTTPS ke host publik tanpa kredensial. Host internal hanya dapat \
         diizinkan operator server.",
    )
}

/// True for addresses that must never be reached from tenant-supplied URLs.
pub fn is_internal_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_internal_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_internal_v4(v4);
            }
            is_internal_v6(v6)
        }
    }
}

fn is_internal_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || a == 0
        // 100.64.0.0/10 carrier-grade NAT, 198.18.0.0/15 benchmarking, 240/4 reserved.
        || (a == 100 && (64..128).contains(&b))
        || (a == 198 && (b == 18 || b == 19))
        || a >= 240
}

fn is_internal_v6(ip: Ipv6Addr) -> bool {
    let first = ip.segments()[0];
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        // fc00::/7 unique local, fe80::/10 link local, 2001:db8::/32 documentation.
        || (first & 0xfe00) == 0xfc00
        || (first & 0xffc0) == 0xfe80
        || (first == 0x2001 && ip.segments()[1] == 0x0db8)
}

fn allowed_internal_hosts() -> Vec<String> {
    std::env::var(ALLOW_HOSTS_ENV)
        .unwrap_or_default()
        .split(',')
        .map(|host| host.trim().trim_end_matches('.').to_ascii_lowercase())
        .filter(|host| !host.is_empty())
        .collect()
}

fn host_is_operator_allowed(host: &str) -> bool {
    allowed_internal_hosts()
        .iter()
        .any(|allowed| allowed == host)
}

/// Synchronous shape check used when a URL is saved: HTTPS, host present, no
/// userinfo, and no internal IP literal. DNS is checked again on every call.
pub fn check_url_shape(raw: &str) -> Result<Url, AppError> {
    let url = Url::parse(raw.trim()).map_err(|_| forbidden())?;
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return Err(forbidden());
    }
    let host = url
        .host_str()
        .ok_or_else(forbidden)?
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    if host_is_operator_allowed(&host) {
        return Ok(url);
    }
    if host == "localhost" || host.ends_with(".localhost") || host.ends_with(".internal") {
        return Err(forbidden());
    }
    if let Ok(ip) = host.parse::<IpAddr>()
        && is_internal_ip(ip)
    {
        return Err(forbidden());
    }
    Ok(url)
}

/// A checked URL with the addresses the client is allowed to connect to.
#[derive(Debug, Clone)]
pub struct OutboundTarget {
    pub url: Url,
    host: String,
    addrs: Vec<SocketAddr>,
}

impl OutboundTarget {
    /// Client pinned to the checked addresses, without redirects.
    pub fn client(&self, timeout: Duration) -> Result<reqwest::Client, AppError> {
        let mut builder = reqwest::Client::builder()
            .timeout(timeout)
            .redirect(reqwest::redirect::Policy::none());
        if self.host.parse::<IpAddr>().is_err() {
            builder = builder.resolve_to_addrs(&self.host, &self.addrs);
        }
        builder
            .build()
            .map_err(|err| AppError::Internal(format!("HTTP client: {err}")))
    }
}

/// Validate `raw`, resolve it, and reject any internal address unless the host
/// is listed in `EDUTREN_OUTBOUND_ALLOW_HOSTS`.
pub async fn resolve_public_https(raw: &str) -> Result<OutboundTarget, AppError> {
    let url = check_url_shape(raw)?;
    let host = url
        .host_str()
        .ok_or_else(forbidden)?
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    let port = url.port_or_known_default().unwrap_or(443);
    let addrs: Vec<SocketAddr> = match host.parse::<IpAddr>() {
        Ok(ip) => vec![SocketAddr::new(ip, port)],
        Err(_) => tokio::net::lookup_host((host.as_str(), port))
            .await
            .map_err(|_| {
                AppError::bad_request(
                    "OUTBOUND_URL_UNRESOLVABLE",
                    "Nama host tujuan tidak dapat di-resolve.",
                )
            })?
            .collect(),
    };
    if addrs.is_empty() {
        return Err(AppError::bad_request(
            "OUTBOUND_URL_UNRESOLVABLE",
            "Nama host tujuan tidak dapat di-resolve.",
        ));
    }
    if !host_is_operator_allowed(&host) && addrs.iter().any(|addr| is_internal_ip(addr.ip())) {
        return Err(forbidden());
    }
    Ok(OutboundTarget { url, host, addrs })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(err: AppError) -> &'static str {
        err.status_and_code().1
    }

    #[test]
    fn classifies_internal_addresses() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
        ] {
            assert!(is_internal_ip(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["1.1.1.1", "103.10.20.30", "2606:4700::1111"] {
            assert!(!is_internal_ip(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn rejects_unsafe_url_shapes() {
        for url in [
            "http://feeder.example.ac.id/api",
            "https://user:pass@feeder.example.ac.id/",
            "https://127.0.0.1/api",
            "https://[::1]/api",
            "https://169.254.169.254/latest/meta-data",
            "https://localhost/api",
            "https://metadata.google.internal/",
            "file:///etc/passwd",
            "bukan url",
        ] {
            assert_eq!(
                code(check_url_shape(url).unwrap_err()),
                "OUTBOUND_URL_FORBIDDEN",
                "{url}"
            );
        }
        assert!(check_url_shape("https://feeder.example.ac.id/ws").is_ok());
    }

    #[tokio::test]
    async fn literal_public_ip_resolves_and_internal_is_rejected() {
        let target = resolve_public_https("https://1.1.1.1/dns-query")
            .await
            .unwrap();
        assert_eq!(target.addrs, vec!["1.1.1.1:443".parse().unwrap()]);
        assert!(target.client(Duration::from_secs(1)).is_ok());
        assert_eq!(
            code(
                resolve_public_https("https://10.0.0.5/x")
                    .await
                    .unwrap_err()
            ),
            "OUTBOUND_URL_FORBIDDEN"
        );
    }
}
