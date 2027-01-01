//! An administrator working in the account of someone else (K-122).
//!
//! The access token keeps the account owner as `sub`, so every screen and every rule behaves as
//! it does for them, and names the administrator next to it. Two things differ from the owner's
//! own session: the audit log stores the administrator with every entry
//! (`core_audit_logs.impersonator_user_id`), and what only the owner may do is refused here,
//! before any handler runs.
use axum::http::Method;
use edutren_shared::AppError;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

/// How long one visit lasts at most.
pub const MAX_MINUTES: i64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Impersonation {
    /// Row in `core_impersonations`.
    pub id: Uuid,
    pub admin_id: Uuid,
}

tokio::task_local! {
    static CURRENT: Impersonation;
}

/// Runs `future` for a request made in someone else's account.
pub async fn scope<F: std::future::Future>(visit: Option<Impersonation>, future: F) -> F::Output {
    match visit {
        Some(visit) => CURRENT.scope(visit, future).await,
        None => future.await,
    }
}

/// The visit this request belongs to; `None` when the account owner made it.
pub fn current() -> Option<Impersonation> {
    CURRENT.try_with(|visit| *visit).ok()
}

/// Closed for reading too: counselling notes are for the counsellor and the student alone (K-19),
/// single sign-on would carry the visit into other apps, and MFA belongs to the owner's phone.
const CLOSED: &[&str] = &[
    "counseling/**",
    "portal/counseling/**",
    "sso/**",
    "auth/mfa/**",
];

/// Writes that prove the owner was there, decide in their name, or spend their money.
const OWNER_ONLY: &[&str] = &[
    "auth/**",
    "notifications/preferences",
    "notifications/push-tokens",
    "approvals/**",
    "sign/**",
    "letters/*/sign",
    "wallet/**",
    "portal/attendance/**",
    "portal/cbt/**",
    "portal/elearning/assignments/**",
    "elearning/assignments/*/submit",
    "portal/evote/**",
    "portal/google_workspace/**",
    "portal/invoicing/**",
    "portal/parent_shop/**",
];

/// Exceptions to `OWNER_ONLY`: how the visit itself is steered and ended.
const ALWAYS_OPEN: &[&str] = &[
    "auth/impersonations/stop",
    "auth/switch-context",
    "auth/logout",
];

/// `*` is one segment, `**` at the end is everything below.
fn matches(pattern: &str, path: &str) -> bool {
    let mut wanted = pattern.split('/');
    let mut given = path.split('/').filter(|segment| !segment.is_empty());
    loop {
        match (wanted.next(), given.next()) {
            (Some("**"), _) | (None, None) => return true,
            (Some("*"), Some(_)) => {}
            (Some(want), Some(have)) if want.eq_ignore_ascii_case(have) => {}
            _ => return false,
        }
    }
}

/// Refuse what only the account owner may do.
pub fn check_request(method: &Method, path: &str) -> Result<(), AppError> {
    let path = path.trim_start_matches("/api/v1/");
    // The generic table routes reach the same rows as the module's own.
    let (path, encoded) = match path.strip_prefix("rows/") {
        // Here the module is a parameter, which the router decodes; nobody needs to encode it.
        Some(rows) => (rows, rows.contains('%')),
        None => (path, false),
    };
    let any = |patterns: &[&str]| patterns.iter().any(|pattern| matches(pattern, path));
    if any(ALWAYS_OPEN) {
        return Ok(());
    }
    if encoded || any(CLOSED) || (crate::write_audit::is_write(method) && any(OWNER_ONLY)) {
        return Err(AppError::forbidden(
            "OWNER_ONLY",
            None,
            "Bagian ini hanya boleh dibuka atau dilakukan pemilik akun sendiri. Kembali ke akun Anda untuk melanjutkan sebagai admin.",
        ));
    }
    Ok(())
}

/// The visit must still be open, and the administrator still allowed in.
pub async fn check_open(pool: &PgPool, visit: Impersonation) -> Result<(), AppError> {
    let open: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM core_impersonations i
             JOIN core_users a ON a.id = i.admin_user_id
             WHERE i.id = $1 AND i.admin_user_id = $2
               AND i.ended_at IS NULL AND i.expires_at > NOW()
               AND a.is_active AND a.token_version = i.admin_token_version)",
    )
    .bind(visit.id)
    .bind(visit.admin_id)
    .fetch_one(pool)
    .await?;
    if open {
        return Ok(());
    }
    Err(AppError::unauthorized(
        "IMPERSONATION_ENDED",
        "Waktu masuk sebagai pengguna lain sudah berakhir. Anda kembali ke akun sendiri.",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(method: Method, path: &str) -> bool {
        check_request(&method, path).is_err()
    }

    #[test]
    fn what_proves_identity_or_spends_money_stays_with_the_owner() {
        for path in [
            "/api/v1/auth/password",
            "/api/v1/auth/impersonations",
            "/api/v1/approvals/0198/decide",
            "/api/v1/sign/0198/sign",
            "/api/v1/letters/0198/sign",
            "/api/v1/wallet/0198/pin",
            "/api/v1/rows/wallet/mod_wallets",
            "/api/v1/portal/attendance/check-in",
            "/api/v1/portal/evote/elections/0198/ballots",
            "/api/v1/notifications/push-tokens",
        ] {
            assert!(refused(Method::POST, path), "{path}");
        }
        assert!(!refused(Method::GET, "/api/v1/wallet/0198"));
        assert!(!refused(Method::GET, "/api/v1/auth/me"));
    }

    #[test]
    fn counselling_is_closed_for_reading_too() {
        assert!(refused(Method::GET, "/api/v1/counseling/cases"));
        assert!(refused(Method::GET, "/api/v1/rows/counseling/mod_bk_cases"));
        assert!(refused(
            Method::GET,
            "/api/v1/rows/%63ounseling/mod_bk_cases"
        ));
        assert!(refused(Method::GET, "/api/v1/portal/counseling/requests"));
        assert!(refused(Method::GET, "/api/v1/sso/authorize"));
    }

    #[test]
    fn ordinary_work_and_the_way_back_stay_open() {
        for path in [
            "/api/v1/auth/impersonations/stop",
            "/api/v1/auth/switch-context",
            "/api/v1/auth/logout",
            "/api/v1/portal/letters/requests",
            "/api/v1/attendance/",
            "/api/v1/letters/0198/status",
        ] {
            assert!(!refused(Method::POST, path), "{path}");
        }
    }

    /// Every write of the portal is either refused or listed here on purpose, so a new one is
    /// looked at before an administrator can do it in someone's name.
    #[test]
    fn every_portal_write_was_considered() {
        const ALLOWED: &[&str] = &[
            "POST /portal/elearning/files/{id}/link",
            "POST /portal/higher_ed/krs",
            "POST /portal/higher_ed/krs/{id}/status",
            "PUT /portal/higher_ed/krs/{id}/classes",
            "POST /portal/letters/requests",
        ];
        let guards: std::collections::BTreeMap<String, serde_json::Value> =
            serde_json::from_str(include_str!("../../../../tools/check/endpoint_guards.json"))
                .expect("endpoint_guards.json");
        for key in guards.keys() {
            let (_, path) = key.split_once(' ').expect("METHOD path");
            if path.starts_with("/portal/") && !ALLOWED.contains(&key.as_str()) {
                assert!(
                    refused(Method::POST, &format!("/api/v1{path}")),
                    "{key}: tolak di OWNER_ONLY atau izinkan di ALLOWED"
                );
            }
        }
        for pattern in OWNER_ONLY.iter().chain(CLOSED) {
            if pattern.starts_with("auth/")
                || pattern.starts_with("sso/")
                || pattern.starts_with("notifications/")
            {
                continue; // Core routes are not in this list.
            }
            assert!(
                guards
                    .keys()
                    .any(|key| matches(pattern, key.split_once(' ').expect("path").1)),
                "{pattern} tidak cocok dengan rute mana pun"
            );
        }
    }
}
