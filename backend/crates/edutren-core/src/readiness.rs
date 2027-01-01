//! Server readiness checklist (navigation audit Phase 5, F-23): license key,
//! module package key, `PUBLIC_APP_URL`, SMTP, and verified domains. Only
//! names/whether a value is set are reported; secret values are never sent.

use axum::{Json, Router, extract::State, routing::get};
use edutren_shared::{ApiResponse, AppError};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{middleware::AuthContext, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new().route("/readiness", get(readiness))
}

#[derive(Debug, Clone, Serialize, ToSchema, PartialEq, Eq)]
pub struct ReadinessCheck {
    pub key: &'static str,
    pub label: &'static str,
    pub ok: bool,
    /// Required for production; otherwise recommended.
    pub required: bool,
    /// Fix steps when not ready (env key names, not their values).
    pub hint: &'static str,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReadinessDto {
    pub production: bool,
    pub ready: bool,
    pub checks: Vec<ReadinessCheck>,
    /// `POST /system/restart` works here.
    pub restartable: bool,
}

/// Whether this process is started again after it ends (`POST /system/restart`).
pub fn can_restart() -> bool {
    run_by_systemd(
        std::env::var("SYSTEMD_EXEC_PID").ok().as_deref(),
        std::process::id(),
    )
}

/// systemd puts the PID it started in `SYSTEMD_EXEC_PID`. Anything started from a terminal may
/// inherit the variable, but not the PID; such a process would stop and stay down.
fn run_by_systemd(exec_pid: Option<&str>, own_pid: u32) -> bool {
    exec_pid.and_then(|pid| pid.parse().ok()) == Some(own_pid)
}

/// Configuration facts being assessed; kept separate so the assessment can be tested without env.
#[derive(Debug, Default, Clone)]
pub struct ReadinessInput {
    pub license_public_key: bool,
    pub license_activate_url: bool,
    pub module_artifact_public_key: bool,
    pub public_app_url: Option<String>,
    pub smtp_host: bool,
    pub email_bridge_active: bool,
    pub verified_domain: bool,
}

/// A public URL that can be opened from outside the server (not localhost/loopback).
fn public_url_ok(url: Option<&str>) -> bool {
    let Some(url) = url.map(str::trim).filter(|url| !url.is_empty()) else {
        return false;
    };
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    let host = rest.split(['/', ':']).next().unwrap_or_default();
    !(host.is_empty() || host == "localhost" || host.starts_with("127.") || host == "[::1]")
}

pub fn evaluate(input: &ReadinessInput) -> Vec<ReadinessCheck> {
    vec![
        ReadinessCheck {
            key: "license_public_key",
            label: "Kunci verifikasi lisensi",
            ok: input.license_public_key,
            required: true,
            hint: "Isi EDUTREN_LICENSE_PUBLIC_KEY (edutren-server install --license-public-key).",
        },
        ReadinessCheck {
            key: "license_activate_url",
            label: "URL layanan lisensi",
            ok: input.license_activate_url,
            required: true,
            hint: "Isi activate_url di bagian [license] berkas /etc/edutren/edutren.toml.",
        },
        ReadinessCheck {
            key: "public_app_url",
            label: "Alamat publik aplikasi",
            ok: public_url_ok(input.public_app_url.as_deref()),
            required: true,
            hint: "Isi PUBLIC_APP_URL dengan domain yang dibuka pengguna (edutren-server install --domain).",
        },
        ReadinessCheck {
            key: "module_artifact_public_key",
            label: "Kunci tanda tangan paket modul",
            ok: input.module_artifact_public_key,
            required: false,
            hint: "Isi EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY agar paket modul bisa dipasang.",
        },
        ReadinessCheck {
            key: "smtp",
            label: "Pengiriman email",
            ok: input.smtp_host || input.email_bridge_active,
            required: false,
            hint: "Isi SMTP_HOST, SMTP_USERNAME, SMTP_PASSWORD, dan SMTP_FROM, atau aktifkan mode bridge email Edutren (AWS SES) dengan token lisensi aktif.",
        },
        ReadinessCheck {
            key: "verified_domain",
            label: "Domain terverifikasi",
            ok: input.verified_domain,
            required: false,
            hint: "Tambahkan dan verifikasi domain di halaman Domain.",
        },
    ]
}

#[utoipa::path(
    get,
    path = "/api/v1/system/readiness",
    tag = "System",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<ReadinessDto>))
)]
pub async fn readiness(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<ReadinessDto>>, AppError> {
    auth.require_superadmin()?;
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let verified_domain: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM core_domain_bindings
                        WHERE verification_status = 'VERIFIED')",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let email_cfg = crate::email_bridge::load_email_config(&state).await;
    let email_bridge_active = email_cfg.mode == "edutren_bridge"
        && crate::storage_bridge::bridge_credentials(&state)
            .await
            .is_ok();
    let config = &state.config;
    let input = ReadinessInput {
        license_public_key: config.license_public_key.is_some(),
        license_activate_url: config.license_activate_url.is_some(),
        module_artifact_public_key: config.module_artifact_public_key.is_some(),
        public_app_url: config.public_app_url.clone(),
        smtp_host: config.smtp_host.is_some(),
        email_bridge_active,
        verified_domain,
    };
    let checks = evaluate(&input);
    let ready = checks.iter().all(|check| check.ok || !check.required);
    Ok(Json(ApiResponse::new(ReadinessDto {
        production: config.is_production(),
        ready,
        checks,
        restartable: can_restart(),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_process_systemd_started_may_stop_itself() {
        assert!(run_by_systemd(Some("42"), 42));
        assert!(!run_by_systemd(Some("41"), 42));
        assert!(!run_by_systemd(Some(""), 42));
        assert!(!run_by_systemd(None, 42));
    }

    #[test]
    fn url_lokal_belum_siap() {
        assert!(!public_url_ok(None));
        assert!(!public_url_ok(Some("")));
        assert!(!public_url_ok(Some("http://localhost:5173")));
        assert!(!public_url_ok(Some("http://127.0.0.1:3000")));
        assert!(!public_url_ok(Some("sekolah.contoh.id")));
        assert!(public_url_ok(Some("https://sekolah.contoh.id")));
        assert!(public_url_ok(Some("http://203.0.113.10:3000/")));
    }

    #[test]
    fn siap_bila_semua_wajib_terpenuhi() {
        let mut input = ReadinessInput {
            license_public_key: true,
            license_activate_url: true,
            public_app_url: Some("https://sekolah.contoh.id".into()),
            ..ReadinessInput::default()
        };
        let checks = evaluate(&input);
        assert!(checks.iter().all(|check| check.ok || !check.required));
        input.license_public_key = false;
        let checks = evaluate(&input);
        let license = checks
            .iter()
            .find(|check| check.key == "license_public_key")
            .expect("cek lisensi");
        assert!(!license.ok && license.required);
    }

    #[test]
    fn email_bridge_satisfies_smtp_check() {
        let input = ReadinessInput {
            license_public_key: true,
            license_activate_url: true,
            public_app_url: Some("https://sekolah.contoh.id".into()),
            smtp_host: false,
            email_bridge_active: true,
            ..ReadinessInput::default()
        };
        let checks = evaluate(&input);
        let mail = checks
            .iter()
            .find(|check| check.key == "smtp")
            .expect("cek email");
        assert!(mail.ok);
    }
}
