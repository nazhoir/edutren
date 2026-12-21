//! Installation-level authentication policy (F1.07): minimum password length,
//! common password list, and login lockout thresholds. Stored in `core_security_settings`
//! (one row, migration 096) and changed by the global admin through
//! `GET/PUT /api/v1/system/security-settings` (audited). Since F1.06 it also holds
//! data retention settings (migration 097).
use axum::{Json, Router, extract::State, routing::get};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{middleware::AuthContext, state::AppState};

/// Upper bound on password length so Argon2 hashing cannot be used for DoS.
pub const PASSWORD_MAX_LENGTH: usize = 128;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, PartialEq, Eq)]
pub struct SecuritySettings {
    pub password_min_length: i32,
    pub login_max_failures_account: i32,
    pub login_max_failures_ip: i32,
    pub lockout_minutes: i32,
    /// F1.06: audit log retention (365–3650 days).
    pub audit_retention_days: i32,
    /// F1.06: waiting period before data of deleted people is anonymized (7–3650 days).
    pub deleted_person_retention_days: i32,
}

impl Default for SecuritySettings {
    fn default() -> Self {
        Self {
            password_min_length: 8,
            login_max_failures_account: 5,
            login_max_failures_ip: 20,
            lockout_minutes: 15,
            audit_retention_days: 1825,
            deleted_person_retention_days: 30,
        }
    }
}

pub fn router() -> Router<AppState> {
    Router::new().route("/security-settings", get(get_settings).put(update_settings))
}

/// Active settings. A global table without RLS; read in a system transaction because it is also
/// used by tokenless paths (login, activation, registration).
pub async fn load(pool: &PgPool) -> Result<SecuritySettings, AppError> {
    let mut tx = crate::db::begin_system_tx(pool).await?;
    let row = sqlx::query_as::<_, SecuritySettings>(
        "SELECT password_min_length, login_max_failures_account, login_max_failures_ip,
                lockout_minutes, audit_retention_days, deleted_person_retention_days
           FROM core_security_settings WHERE id = 1",
    )
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(row.unwrap_or_default())
}

/// The most commonly used/breached passwords (global and Indonesian). Comparison
/// uses lowercase; this list is intentionally short and embedded in the binary.
const COMMON_PASSWORDS: &[&str] = &[
    "password",
    "password1",
    "password12",
    "password123",
    "passw0rd",
    "p@ssw0rd",
    "p@ssword",
    "12345678",
    "123456789",
    "1234567890",
    "12345678910",
    "87654321",
    "11111111",
    "00000000",
    "88888888",
    "12341234",
    "11223344",
    "123123123",
    "1q2w3e4r",
    "1qaz2wsx",
    "qwertyui",
    "qwerty123",
    "qwerty12",
    "qwertyuiop",
    "asdfghjkl",
    "zxcvbnm1",
    "abcd1234",
    "abc12345",
    "abcdefgh",
    "iloveyou",
    "sunshine",
    "princess",
    "football",
    "baseball",
    "superman",
    "starwars",
    "whatever",
    "trustno1",
    "letmein1",
    "welcome1",
    "welcome123",
    "monkey123",
    "dragon123",
    "master123",
    "admin123",
    "admin1234",
    "administrator",
    "changeme",
    "default1",
    "secret123",
    "computer",
    "internet",
    "michael1",
    "jennifer",
    "shadow123",
    "bismillah",
    "bismillah123",
    "alhamdulillah",
    "assalamualaikum",
    "indonesia",
    "indonesia1",
    "indonesia123",
    "merdeka45",
    "garuda123",
    "jakarta1",
    "jakarta123",
    "sayangku",
    "sayang123",
    "cintaku1",
    "rahasia1",
    "rahasia123",
    "katasandi",
    "katasandi1",
    "sandi123",
    "pesantren",
    "pesantren1",
    "santri123",
    "sekolah1",
    "sekolah123",
    "madrasah",
    "yayasan1",
    "edutren",
    "edutren1",
    "edutren123",
    "postren",
    "guru1234",
    "siswa123",
    "admin@123",
    "qwerty@123",
    "password@123",
];

fn field_error(field: &str, issue: &str) -> Vec<FieldError> {
    vec![FieldError {
        field: field.to_string(),
        issue: issue.to_string(),
    }]
}

/// Validate a new password against the policy. `identities` holds values that may not
/// be reused as a password (email, email local part, NIK).
pub fn validate_password(
    settings: &SecuritySettings,
    password: &str,
    identities: &[&str],
) -> Result<(), AppError> {
    let length = password.chars().count();
    let min = settings.password_min_length.max(8) as usize;
    if length < min {
        return Err(AppError::bad_request(
            "PASSWORD_TOO_SHORT",
            format!("Kata sandi minimal {min} karakter."),
        ));
    }
    if length > PASSWORD_MAX_LENGTH {
        return Err(AppError::bad_request(
            "PASSWORD_TOO_LONG",
            format!("Kata sandi maksimal {PASSWORD_MAX_LENGTH} karakter."),
        ));
    }
    let lowered = password.to_lowercase();
    let single_char = lowered
        .chars()
        .next()
        .is_some_and(|first| lowered.chars().all(|c| c == first));
    if single_char || COMMON_PASSWORDS.contains(&lowered.as_str()) {
        return Err(AppError::bad_request(
            "PASSWORD_TOO_COMMON",
            "Kata sandi terlalu umum dan mudah ditebak. Gunakan kombinasi lain.",
        ));
    }
    for identity in identities {
        let identity = identity.trim().to_lowercase();
        if identity.chars().count() >= 4 && lowered == identity {
            return Err(AppError::bad_request(
                "PASSWORD_MATCHES_IDENTITY",
                "Kata sandi tidak boleh sama dengan email atau NIK.",
            ));
        }
    }
    Ok(())
}

/// Identity values forbidden as a password: the full email, the email local
/// part, and NIK.
pub fn identities<'a>(email: Option<&'a str>, nik: Option<&'a str>) -> Vec<&'a str> {
    let mut out = Vec::new();
    if let Some(email) = email {
        out.push(email);
        if let Some((local, _)) = email.split_once('@') {
            out.push(local);
        }
    }
    if let Some(nik) = nik {
        out.push(nik);
    }
    out
}

#[derive(Debug, Deserialize)]
pub struct UpdateSecuritySettings {
    pub password_min_length: i32,
    pub login_max_failures_account: i32,
    pub login_max_failures_ip: i32,
    pub lockout_minutes: i32,
    /// Optional so old clients (F1.07) stay valid; empty = current value.
    #[serde(default)]
    pub audit_retention_days: Option<i32>,
    #[serde(default)]
    pub deleted_person_retention_days: Option<i32>,
}

fn check_range(field: &str, value: i32, min: i32, max: i32) -> Result<(), AppError> {
    if (min..=max).contains(&value) {
        return Ok(());
    }
    Err(AppError::validation(
        "SECURITY_SETTING_OUT_OF_RANGE",
        Some("F1.07"),
        format!("{field} harus di antara {min} dan {max}."),
        field_error(field, "out_of_range"),
    ))
}

pub async fn get_settings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<SecuritySettings>>, AppError> {
    auth.require_superadmin()?;
    Ok(Json(ApiResponse::new(load(&state.pool).await?)))
}

pub async fn update_settings(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpdateSecuritySettings>,
) -> Result<Json<ApiResponse<SecuritySettings>>, AppError> {
    auth.require_superadmin()?;
    check_range("password_min_length", req.password_min_length, 8, 128)?;
    check_range(
        "login_max_failures_account",
        req.login_max_failures_account,
        3,
        50,
    )?;
    check_range("login_max_failures_ip", req.login_max_failures_ip, 5, 500)?;
    check_range("lockout_minutes", req.lockout_minutes, 1, 1440)?;

    let before = load(&state.pool).await?;
    let audit_retention_days = req
        .audit_retention_days
        .unwrap_or(before.audit_retention_days);
    let deleted_person_retention_days = req
        .deleted_person_retention_days
        .unwrap_or(before.deleted_person_retention_days);
    check_range("audit_retention_days", audit_retention_days, 365, 3650)?;
    check_range(
        "deleted_person_retention_days",
        deleted_person_retention_days,
        7,
        3650,
    )?;
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let after = sqlx::query_as::<_, SecuritySettings>(
        "INSERT INTO core_security_settings
             (id, password_min_length, login_max_failures_account, login_max_failures_ip,
              lockout_minutes, audit_retention_days, deleted_person_retention_days,
              updated_by, updated_at)
         VALUES (1, $1, $2, $3, $4, $6, $7, $5, NOW())
         ON CONFLICT (id) DO UPDATE SET
             password_min_length = EXCLUDED.password_min_length,
             login_max_failures_account = EXCLUDED.login_max_failures_account,
             login_max_failures_ip = EXCLUDED.login_max_failures_ip,
             lockout_minutes = EXCLUDED.lockout_minutes,
             audit_retention_days = EXCLUDED.audit_retention_days,
             deleted_person_retention_days = EXCLUDED.deleted_person_retention_days,
             updated_by = EXCLUDED.updated_by,
             updated_at = NOW()
         RETURNING password_min_length, login_max_failures_account, login_max_failures_ip,
                   lockout_minutes, audit_retention_days, deleted_person_retention_days",
    )
    .bind(req.password_min_length)
    .bind(req.login_max_failures_account)
    .bind(req.login_max_failures_ip)
    .bind(req.lockout_minutes)
    .bind(auth.user_id)
    .bind(audit_retention_days)
    .bind(deleted_person_retention_days)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_security_settings",
            entity_id: Uuid::nil(),
            action: "SECURITY_SETTINGS_UPDATED",
            before_state: Some(serde_json::to_value(&before).unwrap_or_default()),
            after_state: Some(serde_json::to_value(&after).unwrap_or_default()),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(after)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(result: Result<(), AppError>) -> Option<&'static str> {
        match result {
            Ok(()) => None,
            Err(AppError::BadRequest { code, .. }) => Some(code),
            Err(other) => panic!("galat tak terduga: {other:?}"),
        }
    }

    #[test]
    fn panjang_dihitung_per_karakter_dan_mengikuti_setelan() {
        let mut settings = SecuritySettings::default();
        assert_eq!(
            code(validate_password(&settings, "Kuda7", &[])),
            Some("PASSWORD_TOO_SHORT")
        );
        assert_eq!(code(validate_password(&settings, "Kuda-Laut-7", &[])), None);
        settings.password_min_length = 12;
        assert_eq!(
            code(validate_password(&settings, "Kuda-Laut-7", &[])),
            Some("PASSWORD_TOO_SHORT")
        );
        // 8 multibyte characters are still 8 characters.
        settings.password_min_length = 8;
        assert_eq!(code(validate_password(&settings, "ééééééé1", &[])), None);
        let long = "a1".repeat(65);
        assert_eq!(
            code(validate_password(&settings, &long, &[])),
            Some("PASSWORD_TOO_LONG")
        );
    }

    #[test]
    fn sandi_umum_dan_karakter_tunggal_ditolak() {
        let settings = SecuritySettings::default();
        for weak in [
            "password",
            "Password123",
            "12345678",
            "BISMILLAH",
            "zzzzzzzzzz",
        ] {
            assert_eq!(
                code(validate_password(&settings, weak, &[])),
                Some("PASSWORD_TOO_COMMON"),
                "{weak}"
            );
        }
    }

    #[test]
    fn sandi_tidak_boleh_sama_dengan_identitas() {
        let settings = SecuritySettings::default();
        let ids = identities(Some("guru.budi@sekolah.test"), Some("3201010101010001"));
        assert_eq!(
            code(validate_password(&settings, "Guru.Budi", &ids)),
            Some("PASSWORD_MATCHES_IDENTITY")
        );
        assert_eq!(
            code(validate_password(&settings, "3201010101010001", &ids)),
            Some("PASSWORD_MATCHES_IDENTITY")
        );
        assert_eq!(
            code(validate_password(&settings, "Guru.Budi-2026", &ids)),
            None
        );
    }
}
