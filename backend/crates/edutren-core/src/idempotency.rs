use axum::{
    body::{Body, to_bytes},
    extract::{Request, State},
    http::{HeaderValue, Method, StatusCode, header::CONTENT_TYPE},
    middleware::Next,
    response::Response,
};
use edutren_shared::AppError;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{middleware::AuthContext, state::AppState};

const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
const MAX_KEY_LEN: usize = 120;

/// Paths where a repeated request would move money or duplicate a record twice, so the
/// `Idempotency-Key` header is mandatory (NFR-INT-03).
fn key_required(method: &Method, path: &str) -> bool {
    if method != Method::POST {
        return false;
    }
    let last = path
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    matches!(
        last,
        "pay" | "topup" | "debit" | "auto-debit" | "save" | "withdraw" | "internal-transfer"
    ) || path.trim_end_matches('/').ends_with("/expenses")
        || path.trim_end_matches('/').ends_with("/attendance")
        || path.trim_end_matches('/').ends_with("/pos")
        || path.trim_end_matches('/').ends_with("/consignment/entries")
}

fn body_hash(method: &Method, path: &str, body: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(method.as_str().as_bytes());
    hasher.update(path.as_bytes());
    hasher.update(body);
    format!("{:x}", hasher.finalize())
}

/// Replays the stored answer for a repeated `Idempotency-Key`, so a retried payment
/// returns the first result instead of charging again. The same key with a different
/// body is rejected.
pub async fn idempotency_guard(
    State(state): State<AppState>,
    auth: AuthContext,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    idempotency_with(&state, &auth, req, |req| next.run(req)).await
}

/// The same idempotency logic for the dynamic route dispatcher.
pub async fn idempotency_with<F, Fut>(
    state: &AppState,
    auth: &AuthContext,
    req: Request,
    next: F,
) -> Result<Response, AppError>
where
    F: FnOnce(Request) -> Fut,
    Fut: std::future::Future<Output = Response>,
{
    let method = req.method().clone();
    // Nested routers strip the mount prefix from `Uri`; use the original path so
    // path-based rules (attendance/expenses/pos) still match.
    let path = req
        .extensions()
        .get::<axum::extract::OriginalUri>()
        .map(|original| original.0.path().to_string())
        .unwrap_or_else(|| req.uri().path().to_string());
    let key = req
        .headers()
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());

    let is_write = matches!(
        method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    let Some(key) = key else {
        if key_required(&method, &path) {
            return Err(AppError::bad_request(
                "IDEMPOTENCY_KEY_REQUIRED",
                "Header Idempotency-Key wajib untuk transaksi ini.",
            ));
        }
        return Ok(next(req).await);
    };
    if !is_write {
        return Ok(next(req).await);
    }
    if key.len() > MAX_KEY_LEN {
        return Err(AppError::bad_request(
            "IDEMPOTENCY_KEY_INVALID",
            "Idempotency-Key maksimal 120 karakter.",
        ));
    }

    let (parts, body) = req.into_parts();
    let bytes = to_bytes(body, MAX_BODY_BYTES)
        .await
        .map_err(|_| AppError::bad_request("BODY_TOO_LARGE", "Isi permintaan terlalu besar."))?;
    let hash = body_hash(&method, &path, &bytes);

    let inserted = sqlx::query(
        r#"
        INSERT INTO core_idempotency_keys (id, user_id, idem_key, method, path, request_hash)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (user_id, idem_key, method, path) DO NOTHING
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(auth.user_id)
    .bind(&key)
    .bind(method.as_str())
    .bind(&path)
    .bind(&hash)
    .execute(&state.pool)
    .await?;

    if inserted.rows_affected() == 0 {
        let stored: Option<(String, Option<i16>, Option<Vec<u8>>)> = sqlx::query_as(
            r#"
            SELECT request_hash, response_status, response_body FROM core_idempotency_keys
            WHERE user_id = $1 AND idem_key = $2 AND method = $3 AND path = $4
            "#,
        )
        .bind(auth.user_id)
        .bind(&key)
        .bind(method.as_str())
        .bind(&path)
        .fetch_optional(&state.pool)
        .await?;
        return match stored {
            Some((stored_hash, _, _)) if stored_hash != hash => Err(AppError::validation(
                "IDEMPOTENCY_KEY_REUSED",
                None,
                "Idempotency-Key ini sudah dipakai untuk permintaan lain.",
                Vec::new(),
            )),
            Some((_, Some(status), Some(body))) => {
                let mut response = Response::new(Body::from(body));
                *response.status_mut() =
                    StatusCode::from_u16(status as u16).unwrap_or(StatusCode::OK);
                response
                    .headers_mut()
                    .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
                response
                    .headers_mut()
                    .insert("idempotent-replayed", HeaderValue::from_static("true"));
                Ok(response)
            }
            _ => Err(AppError::conflict(
                "IDEMPOTENCY_IN_PROGRESS",
                None,
                "Permintaan dengan Idempotency-Key ini masih diproses.",
            )),
        };
    }

    let response = next(Request::from_parts(parts, Body::from(bytes))).await;
    let (resp_parts, resp_body) = response.into_parts();
    let resp_bytes = to_bytes(resp_body, MAX_BODY_BYTES * 2)
        .await
        .map_err(|_| AppError::Internal("Gagal membaca respons untuk idempotency.".into()))?;

    if resp_parts.status.is_success() {
        sqlx::query(
            r#"
            UPDATE core_idempotency_keys SET response_status = $1, response_body = $2
            WHERE user_id = $3 AND idem_key = $4 AND method = $5 AND path = $6
            "#,
        )
        .bind(resp_parts.status.as_u16() as i16)
        .bind(resp_bytes.as_ref())
        .bind(auth.user_id)
        .bind(&key)
        .bind(method.as_str())
        .bind(&path)
        .execute(&state.pool)
        .await?;
    } else {
        // A failed attempt may be retried with the same key.
        sqlx::query(
            r#"
            DELETE FROM core_idempotency_keys
            WHERE user_id = $1 AND idem_key = $2 AND method = $3 AND path = $4
            "#,
        )
        .bind(auth.user_id)
        .bind(&key)
        .bind(method.as_str())
        .bind(&path)
        .execute(&state.pool)
        .await?;
    }
    Ok(Response::from_parts(resp_parts, Body::from(resp_bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_endpoints_require_a_key() {
        assert!(key_required(&Method::POST, "/api/v1/wallet/abc/topup"));
        assert!(key_required(&Method::POST, "/api/v1/invoicing/abc/pay"));
        assert!(key_required(&Method::POST, "/api/v1/expenses"));
        assert!(key_required(&Method::POST, "/api/v1/pos"));
        assert!(key_required(
            &Method::POST,
            "/api/v1/pos/consignment/entries"
        ));
        assert!(!key_required(&Method::GET, "/api/v1/wallet/abc/topup"));
        assert!(!key_required(&Method::POST, "/api/v1/letters"));
    }

    #[test]
    fn hash_depends_on_body_and_path() {
        let a = body_hash(&Method::POST, "/x", b"1");
        assert_ne!(a, body_hash(&Method::POST, "/x", b"2"));
        assert_ne!(a, body_hash(&Method::POST, "/y", b"1"));
    }
}
