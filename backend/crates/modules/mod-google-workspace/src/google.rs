//! Google Admin SDK (Directory API) client.
//!
//! Signs in with the owner's service account and acts as their Workspace admin through
//! domain-wide delegation. The addresses are fixed: the `token_uri` inside an uploaded key is
//! ignored, so a crafted key file cannot make the server call somewhere else.

use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

use edutren_core::{config::AppConfig, storage_bridge::bridge_http_client};
use edutren_shared::AppError;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use reqwest::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const DIRECTORY_URL: &str = "https://admin.googleapis.com/admin/directory/v1";
const CUSTOMER: &str = "my_customer";

/// What the admin allows under Domain-wide Delegation. The connection guide in the UI shows the
/// same list.
pub const SCOPES: &[&str] = &[
    "https://www.googleapis.com/auth/admin.directory.user",
    "https://www.googleapis.com/auth/admin.directory.group",
    "https://www.googleapis.com/auth/admin.directory.orgunit",
    "https://www.googleapis.com/auth/admin.directory.domain.readonly",
];

/// The parts of a service account key file that are used.
#[derive(Clone, Serialize, Deserialize)]
pub struct ServiceAccount {
    pub client_email: String,
    pub private_key: String,
}

impl ServiceAccount {
    /// Reads a key file. Only the two fields above are kept.
    pub fn parse(raw: &str) -> Result<Self, AppError> {
        let invalid = |message: &str| AppError::bad_request("GWS_KEY_INVALID", message);
        let value: Value = serde_json::from_str(raw.trim()).map_err(|_| {
            invalid("Berkas kunci bukan JSON. Unggah berkas .json dari Google Cloud Console.")
        })?;
        if value["type"].as_str() != Some("service_account") {
            return Err(invalid(
                "Ini bukan kunci service account. Buat kunci baru berjenis JSON di menu Service Accounts, bukan OAuth Client.",
            ));
        }
        let account: Self = serde_json::from_value(value)
            .map_err(|_| invalid("Berkas kunci tidak lengkap. Unduh ulang kunci JSON-nya."))?;
        if !account.client_email.contains('@') {
            return Err(invalid("Berkas kunci tidak memuat alamat service account."));
        }
        EncodingKey::from_rsa_pem(account.private_key.as_bytes())
            .map_err(|_| invalid("Isi kunci rusak. Unduh ulang kunci JSON-nya."))?;
        Ok(account)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoogleError {
    NotFound,
    Exists,
    /// Credentials, delegation, or admin rights are wrong; the text says which.
    Denied(String),
    /// Google refused the values that were sent.
    Invalid(String),
    Busy,
    Unreachable,
}

impl GoogleError {
    pub fn message(&self) -> String {
        match self {
            Self::NotFound => "Akun atau grup itu tidak ada lagi di Google.".into(),
            Self::Exists => "Alamat itu sudah dipakai di Google Workspace ini.".into(),
            Self::Denied(reason) => reason.clone(),
            Self::Invalid(reason) => format!("Google menolak permintaan ini: {reason}"),
            Self::Busy => {
                "Google sedang membatasi permintaan. Coba lagi beberapa menit lagi.".into()
            }
            Self::Unreachable => {
                "Google tidak bisa dihubungi. Periksa koneksi server, lalu coba lagi.".into()
            }
        }
    }
}

impl From<GoogleError> for AppError {
    fn from(error: GoogleError) -> Self {
        let message = error.message();
        match error {
            GoogleError::NotFound => Self::not_found("GWS_GOOGLE_NOT_FOUND", message),
            GoogleError::Exists => Self::conflict("GWS_ADDRESS_TAKEN", None, message),
            GoogleError::Denied(_) => Self::conflict("GWS_ACCESS_DENIED", None, message),
            GoogleError::Invalid(_) => Self::bad_request("GWS_GOOGLE_REJECTED", message),
            GoogleError::Busy => Self::too_many_requests("GWS_GOOGLE_BUSY", message),
            GoogleError::Unreachable => {
                Self::service_unavailable("GWS_GOOGLE_UNREACHABLE", message)
            }
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GoogleName {
    pub full_name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GoogleUser {
    pub id: String,
    pub primary_email: String,
    pub name: GoogleName,
    pub org_unit_path: String,
    pub suspended: bool,
    pub is_admin: bool,
    pub is_delegated_admin: bool,
    pub customer_id: String,
}

impl GoogleUser {
    /// Accounts that run the Workspace itself; Edutren never touches their sign-in.
    pub fn administers_google(&self) -> bool {
        self.is_admin || self.is_delegated_admin
    }

    pub fn email(&self) -> String {
        self.primary_email.to_lowercase()
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GoogleDomain {
    pub domain_name: String,
    pub is_primary: bool,
    pub verified: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OrgUnit {
    pub name: String,
    #[serde(alias = "orgUnitPath")]
    pub path: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GoogleGroup {
    pub id: String,
    pub email: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupMember {
    pub id: String,
    pub email: String,
    pub role: String,
}

pub struct NewUser<'a> {
    pub email: &'a str,
    pub full_name: &'a str,
    pub org_unit_path: &'a str,
    pub password: &'a str,
}

/// One page of the users in the Workspace.
pub struct UserPage {
    pub users: Vec<GoogleUser>,
    pub next_page: Option<String>,
}

/// Access tokens last an hour; bulk work would otherwise ask for one per account.
static TOKENS: LazyLock<Mutex<HashMap<String, (String, Instant)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub struct Directory {
    base: String,
    token: String,
}

impl Directory {
    /// Signs in as `admin_email`.
    pub async fn connect(
        config: &AppConfig,
        account: &ServiceAccount,
        admin_email: &str,
    ) -> Result<Self, GoogleError> {
        let (token_url, base) = match config.google_api_base_url.as_deref() {
            Some(test) => {
                let test = test.trim_end_matches('/');
                (
                    format!("{test}/token"),
                    format!("{test}/admin/directory/v1"),
                )
            }
            None => (TOKEN_URL.to_string(), DIRECTORY_URL.to_string()),
        };
        let mut digest = Sha256::new();
        for part in [
            &token_url,
            &account.client_email,
            admin_email,
            &account.private_key,
        ] {
            digest.update(part.as_bytes());
            digest.update([0]);
        }
        let cache_key = hex::encode(digest.finalize());
        if let Some(token) = cached_token(&cache_key) {
            return Ok(Self { base, token });
        }
        let (token, lifetime) = request_token(&token_url, account, admin_email).await?;
        if let Ok(mut tokens) = TOKENS.lock() {
            tokens.retain(|_, (_, until)| *until > Instant::now());
            tokens.insert(cache_key, (token.clone(), Instant::now() + lifetime));
        }
        Ok(Self { base, token })
    }

    /// Sends a request. A rate limit is waited out; a server error is retried only for reads,
    /// because a failed write may still have been carried out.
    async fn call(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<Value>,
    ) -> Result<Value, GoogleError> {
        const WAITS_MS: [u64; 3] = [500, 1_500, 4_000];
        let mut attempt = 0;
        loop {
            let mut request = bridge_http_client()
                .request(method.clone(), format!("{}{path}", self.base))
                .bearer_auth(&self.token)
                .query(query);
            if let Some(body) = &body {
                request = request.json(body);
            }
            let response = request.send().await.map_err(|error| {
                tracing::warn!(error = %error.without_url(), "Google Directory tidak terjangkau");
                GoogleError::Unreachable
            })?;
            let status = response.status();
            let payload: Value = response.json().await.unwrap_or(Value::Null);
            if status.is_success() {
                return Ok(payload);
            }
            let error = read_error(status, &payload);
            let retry = match error {
                GoogleError::Busy => true,
                GoogleError::Unreachable => method == Method::GET,
                _ => false,
            };
            match WAITS_MS.get(attempt) {
                Some(wait) if retry => tokio::time::sleep(Duration::from_millis(*wait)).await,
                _ => return Err(error),
            }
            attempt += 1;
        }
    }

    pub async fn user(&self, key: &str) -> Result<GoogleUser, GoogleError> {
        let value = self
            .call(Method::GET, &format!("/users/{}", segment(key)), &[], None)
            .await?;
        read(value)
    }

    /// `None` when the address or id is free.
    pub async fn find_user(&self, key: &str) -> Result<Option<GoogleUser>, GoogleError> {
        match self.user(key).await {
            Ok(user) => Ok(Some(user)),
            Err(GoogleError::NotFound) => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub async fn users(
        &self,
        query: Option<&str>,
        page: Option<&str>,
    ) -> Result<UserPage, GoogleError> {
        let mut params = vec![
            ("customer", CUSTOMER),
            ("maxResults", "100"),
            ("orderBy", "email"),
        ];
        params.extend(query.map(|text| ("query", text)));
        params.extend(page.map(|token| ("pageToken", token)));
        let value = self.call(Method::GET, "/users", &params, None).await?;
        Ok(UserPage {
            users: list(&value, "users")?,
            next_page: value["nextPageToken"].as_str().map(str::to_string),
        })
    }

    pub async fn create_user(&self, new: NewUser<'_>) -> Result<GoogleUser, GoogleError> {
        let (given, family) = split_name(new.full_name);
        let value = self
            .call(
                Method::POST,
                "/users",
                &[],
                Some(json!({
                    "primaryEmail": new.email,
                    "name": { "givenName": given, "familyName": family },
                    "orgUnitPath": new.org_unit_path,
                    "password": new.password,
                    "changePasswordAtNextLogin": true,
                })),
            )
            .await?;
        read(value)
    }

    async fn patch_user(&self, id: &str, change: Value) -> Result<(), GoogleError> {
        self.call(
            Method::PATCH,
            &format!("/users/{}", segment(id)),
            &[],
            Some(change),
        )
        .await
        .map(|_| ())
    }

    /// Sets a temporary password that has to be changed at the next sign-in.
    pub async fn set_password(&self, id: &str, password: &str) -> Result<(), GoogleError> {
        self.patch_user(
            id,
            json!({ "password": password, "changePasswordAtNextLogin": true }),
        )
        .await
    }

    pub async fn set_suspended(&self, id: &str, suspended: bool) -> Result<(), GoogleError> {
        self.patch_user(id, json!({ "suspended": suspended })).await
    }

    pub async fn move_user(&self, id: &str, org_unit_path: &str) -> Result<(), GoogleError> {
        self.patch_user(id, json!({ "orgUnitPath": org_unit_path }))
            .await
    }

    /// Verified domains of the Workspace.
    pub async fn domains(&self) -> Result<Vec<GoogleDomain>, GoogleError> {
        let value = self
            .call(
                Method::GET,
                &format!("/customer/{CUSTOMER}/domains"),
                &[],
                None,
            )
            .await?;
        let mut domains: Vec<GoogleDomain> = list(&value, "domains")?;
        domains.retain(|domain| domain.verified);
        Ok(domains)
    }

    pub async fn org_units(&self) -> Result<Vec<OrgUnit>, GoogleError> {
        let value = self
            .call(
                Method::GET,
                &format!("/customer/{CUSTOMER}/orgunits"),
                &[("type", "all")],
                None,
            )
            .await?;
        let mut units: Vec<OrgUnit> = list(&value, "organizationUnits")?;
        units.sort_by_key(|unit| unit.path.to_lowercase());
        Ok(units)
    }

    pub async fn create_org_unit(&self, name: &str, parent: &str) -> Result<OrgUnit, GoogleError> {
        let value = self
            .call(
                Method::POST,
                &format!("/customer/{CUSTOMER}/orgunits"),
                &[],
                Some(json!({ "name": name, "parentOrgUnitPath": parent })),
            )
            .await?;
        read(value)
    }

    pub async fn create_group(
        &self,
        email: &str,
        name: &str,
        description: Option<&str>,
    ) -> Result<GoogleGroup, GoogleError> {
        let value = self
            .call(
                Method::POST,
                "/groups",
                &[],
                Some(json!({
                    "email": email,
                    "name": name,
                    "description": description.unwrap_or_default(),
                })),
            )
            .await?;
        read(value)
    }

    pub async fn group(&self, key: &str) -> Result<GoogleGroup, GoogleError> {
        let value = self
            .call(Method::GET, &format!("/groups/{}", segment(key)), &[], None)
            .await?;
        read(value)
    }

    pub async fn delete_group(&self, id: &str) -> Result<(), GoogleError> {
        match self
            .call(
                Method::DELETE,
                &format!("/groups/{}", segment(id)),
                &[],
                None,
            )
            .await
        {
            // Already gone is what was asked for.
            Ok(_) | Err(GoogleError::NotFound) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Every member. A school group stays well under the ten pages read here.
    pub async fn members(&self, group: &str) -> Result<Vec<GroupMember>, GoogleError> {
        let path = format!("/groups/{}/members", segment(group));
        let mut members = Vec::new();
        let mut page: Option<String> = None;
        for _ in 0..10 {
            let mut params = vec![("maxResults", "200")];
            params.extend(page.as_deref().map(|token| ("pageToken", token)));
            let value = self.call(Method::GET, &path, &params, None).await?;
            members.extend(list::<GroupMember>(&value, "members")?);
            page = value["nextPageToken"].as_str().map(str::to_string);
            if page.is_none() {
                break;
            }
        }
        Ok(members)
    }

    pub async fn add_member(&self, group: &str, email: &str) -> Result<(), GoogleError> {
        match self
            .call(
                Method::POST,
                &format!("/groups/{}/members", segment(group)),
                &[],
                Some(json!({ "email": email, "role": "MEMBER" })),
            )
            .await
        {
            Ok(_) | Err(GoogleError::Exists) => Ok(()),
            Err(error) => Err(error),
        }
    }

    pub async fn remove_member(&self, group: &str, member: &str) -> Result<(), GoogleError> {
        match self
            .call(
                Method::DELETE,
                &format!("/groups/{}/members/{}", segment(group), segment(member)),
                &[],
                None,
            )
            .await
        {
            Ok(_) | Err(GoogleError::NotFound) => Ok(()),
            Err(error) => Err(error),
        }
    }
}

fn cached_token(key: &str) -> Option<String> {
    let tokens = TOKENS.lock().ok()?;
    tokens
        .get(key)
        .filter(|(_, until)| *until > Instant::now())
        .map(|(token, _)| token.clone())
}

async fn request_token(
    url: &str,
    account: &ServiceAccount,
    admin_email: &str,
) -> Result<(String, Duration), GoogleError> {
    let now = chrono::Utc::now().timestamp();
    let key = EncodingKey::from_rsa_pem(account.private_key.as_bytes()).map_err(|_| {
        GoogleError::Denied("Kunci service account rusak. Unggah ulang kuncinya.".into())
    })?;
    let assertion = encode(
        &Header::new(Algorithm::RS256),
        &json!({
            "iss": account.client_email,
            "sub": admin_email,
            "scope": SCOPES.join(" "),
            "aud": TOKEN_URL,
            "iat": now,
            "exp": now + 3600,
        }),
        &key,
    )
    .map_err(|_| {
        GoogleError::Denied("Kunci service account rusak. Unggah ulang kuncinya.".into())
    })?;
    let form = format!(
        "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion={assertion}"
    );
    let response = bridge_http_client()
        .post(url)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(form)
        .send()
        .await
        .map_err(|error| {
            tracing::warn!(error = %error.without_url(), "Google OAuth tidak terjangkau");
            GoogleError::Unreachable
        })?;
    let status = response.status();
    let payload: Value = response.json().await.unwrap_or(Value::Null);
    if let (true, Some(token)) = (status.is_success(), payload["access_token"].as_str()) {
        let seconds = payload["expires_in"].as_u64().unwrap_or(3600);
        // Renewed a little early so a token never runs out halfway through a request.
        return Ok((
            token.to_string(),
            Duration::from_secs(seconds.saturating_sub(120)),
        ));
    }
    if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS {
        return Err(GoogleError::Busy);
    }
    Err(GoogleError::Denied(
        match payload["error"].as_str().unwrap_or_default() {
            "unauthorized_client" => {
                "Service account belum diizinkan mengelola Workspace ini. Buka Admin Google, menu Keamanan, Kontrol akses dan data, Kontrol API, Delegasi tingkat domain, lalu tambahkan Client ID beserta keempat cakupannya. Perubahan bisa perlu beberapa menit."
            }
            "invalid_grant" => {
                "Google menolak kunci atau email admin ini. Pastikan email admin aktif di Workspace, kuncinya belum dihapus, dan jam server benar."
            }
            _ => "Google menolak kunci service account ini. Unggah kunci JSON yang baru.",
        }
        .into(),
    ))
}

fn read_error(status: StatusCode, payload: &Value) -> GoogleError {
    let reason = payload["error"]["errors"][0]["reason"]
        .as_str()
        .unwrap_or_default();
    let message = payload["error"]["message"].as_str().unwrap_or_default();
    match status {
        StatusCode::NOT_FOUND => GoogleError::NotFound,
        StatusCode::CONFLICT => GoogleError::Exists,
        StatusCode::TOO_MANY_REQUESTS => GoogleError::Busy,
        StatusCode::FORBIDDEN
            if matches!(
                reason,
                "rateLimitExceeded" | "userRateLimitExceeded" | "quotaExceeded"
            ) =>
        {
            GoogleError::Busy
        }
        StatusCode::FORBIDDEN if reason == "accessNotConfigured" => GoogleError::Denied(
            "Admin SDK API belum aktif di project Google Cloud ini. Aktifkan di menu APIs & Services, lalu coba lagi.".into(),
        ),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => GoogleError::Denied(
            "Google menolak akses. Pastikan email admin adalah super admin dan keempat cakupan sudah ditambahkan di Delegasi tingkat domain.".into(),
        ),
        status if status.is_server_error() => GoogleError::Unreachable,
        // Google reports a taken user name in some cases as 412 or 400 with this reason.
        _ if reason == "duplicate" => GoogleError::Exists,
        _ => GoogleError::Invalid(if message.is_empty() {
            format!("kode {}", status.as_u16())
        } else {
            message.chars().take(200).collect()
        }),
    }
}

fn read<T: for<'de> Deserialize<'de>>(value: Value) -> Result<T, GoogleError> {
    serde_json::from_value(value).map_err(|error| {
        tracing::warn!(%error, "jawaban Google Directory tidak dikenal");
        GoogleError::Unreachable
    })
}

fn list<T: for<'de> Deserialize<'de>>(value: &Value, field: &str) -> Result<Vec<T>, GoogleError> {
    match value.get(field) {
        Some(items) => read(items.clone()),
        None => Ok(Vec::new()),
    }
}

/// Percent-encodes one path segment.
fn segment(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Google wants a given and a family name, each up to 60 characters. Somebody with one name gets
/// a period as family name, the shortest value Google accepts.
fn split_name(full_name: &str) -> (String, String) {
    let words: Vec<&str> = full_name.split_whitespace().collect();
    let short = |text: String| text.chars().take(60).collect::<String>();
    match words.split_last() {
        Some((last, first)) if !first.is_empty() => {
            (short(first.join(" ")), short((*last).to_string()))
        }
        Some((only, _)) => (short((*only).to_string()), ".".into()),
        None => ("Pengguna".into(), ".".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_split_for_google() {
        assert_eq!(
            split_name("Siti  Nur Aisyah"),
            ("Siti Nur".into(), "Aisyah".into())
        );
        assert_eq!(split_name("Budi"), ("Budi".into(), ".".into()));
    }

    #[test]
    fn path_segments_cannot_leave_their_place() {
        assert_eq!(segment("a@b.id"), "a%40b.id");
        assert_eq!(segment("../groups?x"), "..%2Fgroups%3Fx");
    }

    #[test]
    fn only_service_account_keys_are_accepted() {
        assert!(ServiceAccount::parse("bukan json").is_err());
        assert!(ServiceAccount::parse(r#"{"type":"authorized_user"}"#).is_err());
        let wrong_key = json!({
            "type": "service_account",
            "client_email": "a@b.iam.gserviceaccount.com",
            "private_key": "bukan pem",
        });
        assert!(ServiceAccount::parse(&wrong_key.to_string()).is_err());
    }

    #[test]
    fn google_errors_are_told_apart() {
        let body =
            |reason: &str| json!({ "error": { "message": "x", "errors": [{ "reason": reason }] } });
        let read = |status, reason| read_error(status, &body(reason));
        assert_eq!(
            read(StatusCode::FORBIDDEN, "userRateLimitExceeded"),
            GoogleError::Busy
        );
        assert!(matches!(
            read(StatusCode::FORBIDDEN, "forbidden"),
            GoogleError::Denied(_)
        ));
        assert_eq!(read(StatusCode::CONFLICT, "duplicate"), GoogleError::Exists);
        assert!(matches!(
            read(StatusCode::BAD_REQUEST, "invalid"),
            GoogleError::Invalid(_)
        ));
    }
}
