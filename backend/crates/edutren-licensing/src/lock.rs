//! Installation lock from the Edutren console license (`edutren-website/docs/LICENSE-API.md`).
//!
//! The console answers every activation and heartbeat with `lock_after`. When no report
//! succeeds before that time, or the console reports the token as revoked or expired
//! (it then sets `lock_after` to now), the installation locks itself until a report
//! succeeds again. Locked means: data stays readable, but writes are refused with
//! `403 LICENSE_LOCKED`. Sign-in, the license screens, public pages, and operator
//! (`/system`) endpoints keep working so the lock can be lifted.
//!
//! Rows without `lock_after` (no report yet), and installations without
//! `EDUTREN_LICENSE_PUBLIC_KEY`, are never locked here.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::{
    extract::Request,
    http::Method,
    middleware::Next,
    response::{IntoResponse, Response},
};
use edutren_shared::AppError;
use sqlx::PgPool;

use crate::host::LicenseHost;

/// How long one database answer is reused by the write guard.
const CACHE_TTL: Duration = Duration::from_secs(30);

static CACHE: Mutex<Option<(Instant, bool)>> = Mutex::new(None);

/// Forget the cached lock state (after a heartbeat, activation, or token change).
pub fn invalidate() {
    if let Ok(mut cache) = CACHE.lock() {
        *cache = None;
    }
}

/// Whether any active workspace token is locked right now (read from the database).
pub async fn locked_now(pool: &PgPool) -> Result<bool, AppError> {
    let hashes: Vec<String> = crate::store::active_tokens(pool)
        .await?
        .iter()
        .map(|token| crate::policy::token_hash(token))
        .collect();
    if hashes.is_empty() {
        return Ok(false);
    }
    let mut tx = crate::db::begin_system_tx(pool).await?;
    let locked: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM core_license_status
            WHERE token_hash = ANY($1)
              AND lock_after IS NOT NULL
              -- Any non-active console status locks (PENDING = e.g. not_yet_valid);
              -- UNVERIFIED (console unreachable) waits for lock_after.
              AND (lock_after < NOW() OR status IN ('REVOKED', 'EXPIRED', 'PENDING'))
        )
        "#,
    )
    .bind(&hashes)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(locked)
}

async fn locked_cached(pool: &PgPool) -> Result<bool, AppError> {
    if let Ok(cache) = CACHE.lock()
        && let Some((at, locked)) = *cache
        && at.elapsed() < CACHE_TTL
    {
        return Ok(locked);
    }
    let locked = locked_now(pool).await?;
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some((Instant::now(), locked));
    }
    Ok(locked)
}

/// Requests that stay open while locked: reads, sign-in, the license screens,
/// public pages, and operator endpoints.
pub fn exempt(method: &Method, path: &str) -> bool {
    if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
        return true;
    }
    let Some(api) = path.strip_prefix("/api/v1") else {
        return true;
    };
    const OPEN: &[&str] = &[
        "/auth/",
        "/setup",
        "/sso/",
        "/license-status",
        "/public/",
        "/system/",
    ];
    OPEN.iter().any(|prefix| api.starts_with(prefix))
}

/// Gateway layer: refuse writes with `403 LICENSE_LOCKED` while the license is locked.
/// Wrap it in a middleware function that takes the host from axum state.
pub async fn guard(state: &impl LicenseHost, request: Request, next: Next) -> Response {
    if !crate::store::enforced(state.license_config())
        || exempt(request.method(), request.uri().path())
    {
        return next.run(request).await;
    }
    match locked_cached(state.pool()).await {
        Ok(false) => next.run(request).await,
        Ok(true) => AppError::forbidden(
            "LICENSE_LOCKED",
            None,
            "Aplikasi terkunci karena lisensi Edutren tidak aktif atau server belum melapor ke Edutren. Data tetap bisa dibaca; hubungi admin untuk memulihkan lisensi.",
        )
        .into_response(),
        Err(err) => {
            // A failed check must not lock everyone out; the next request tries again.
            tracing::warn!(error = %err, "cek kunci lisensi gagal; permintaan diteruskan");
            next.run(request).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::exempt;
    use axum::http::Method;

    #[test]
    fn baca_dan_jalur_pemulihan_tidak_dikunci() {
        assert!(exempt(&Method::GET, "/api/v1/students"));
        assert!(exempt(&Method::POST, "/api/v1/auth/login"));
        assert!(exempt(&Method::POST, "/api/v1/license-status/token"));
        assert!(exempt(
            &Method::POST,
            "/api/v1/public/sign/verify/x/check-file"
        ));
        assert!(exempt(&Method::POST, "/api/v1/system/restart"));
        assert!(exempt(&Method::POST, "/health/live"));
    }

    #[test]
    fn tulis_data_dikunci() {
        assert!(!exempt(&Method::POST, "/api/v1/students"));
        assert!(!exempt(&Method::PATCH, "/api/v1/academic/periods/1"));
        assert!(!exempt(&Method::DELETE, "/api/v1/rows/library/books/1"));
        assert!(!exempt(&Method::POST, "/api/v1/foundations"));
    }
}
