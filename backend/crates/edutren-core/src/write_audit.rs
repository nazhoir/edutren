//! Gateway audit for every module write endpoint.
//!
//! `module_guard` calls [`audit_write`] for every module route (embedded or
//! sidecar proxy), so new write endpoints cannot forget to be recorded. Handlers
//! that already record a domain audit (e.g. `INVOICE_CREATED`) still do so;
//! the gateway row (`API_POST` etc.) adds the actor, IP, route, payload
//! (redacted), status, and response data as `after_state`. `before_state`
//! is filled by domain handlers that actually read the old row.

use axum::{
    body::{Body, to_bytes},
    extract::Request,
    http::{Method, header},
    middleware::Next,
    response::Response,
};
use edutren_shared::audit::{AuditEntry, AuditRecorder};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{middleware::AuthContext, state::AppState};

/// Payloads larger than this are not copied to the audit log (only their size).
const MAX_CAPTURE: usize = 64 * 1024;
/// Buffer limit for the JSON response read back for `after_state`.
const MAX_RESPONSE: usize = 4 * 1024 * 1024;

/// Keys whose values must not go into the audit log (secrets, CBT answer keys).
const REDACTED_KEYS: &[&str] = &[
    "password",
    "pin",
    "secret",
    "token",
    "answer_key",
    "otp",
    "fingerprint",
    "card_uid",
    "private_key",
];

/// Modules whose payloads are not copied at all (BK case summaries, K-19);
/// only the actor, route, status, and entity id are recorded.
const BODYLESS_MODULES: &[&str] = &["counseling"];

/// Whether the audit log keeps only who, when, and which row for this module (K-19).
pub fn is_bodyless(module: &str) -> bool {
    BODYLESS_MODULES.contains(&module)
}

pub fn is_write(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

/// Matched per word (`new_pin`, `pin_hash`, `access_token`), not by substring,
/// so keys like `mapping` or `shipping` are not redacted.
fn sensitive(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    REDACTED_KEYS.iter().any(|needle| {
        if needle.contains('_') {
            key.contains(needle)
        } else {
            key.split(['_', '-']).any(|word| word == *needle)
        }
    })
}

/// Replace the values of sensitive keys (at any depth) with `"[REDACTED]"`.
pub fn redact(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, v)| {
                    if sensitive(&k) {
                        (k, Value::String("[REDACTED]".into()))
                    } else {
                        (k, redact(v))
                    }
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(redact).collect()),
        other => other,
    }
}

fn first_uuid(path: &str) -> Option<Uuid> {
    path.split('/').find_map(|seg| Uuid::parse_str(seg).ok())
}

fn is_json(headers: &axum::http::HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"))
}

/// Audit entity: the response's `data.id` when present, then the first UUID in the path.
fn entity_id(response: &Value, path: &str) -> Uuid {
    response
        .get("id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .or_else(|| first_uuid(path))
        .unwrap_or(Uuid::nil())
}

pub async fn audit_write(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    req: Request,
    next: Next,
) -> Response {
    audit_write_with(state, auth, module, req, |req| next.run(req)).await
}

/// Like [`audit_write`], but the continuation is a plain function so it can be used by the
/// dynamic route dispatcher (without the `Next` middleware).
pub async fn audit_write_with<F, Fut>(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    req: Request,
    next: F,
) -> Response
where
    F: FnOnce(Request) -> Fut,
    Fut: std::future::Future<Output = Response>,
{
    let method = req.method().clone();
    if !is_write(&method) {
        return next(req).await;
    }
    // Inside a `nest` router, `uri()` no longer has the module prefix; use the original URI.
    let path = req
        .extensions()
        .get::<axum::extract::OriginalUri>()
        .map(|uri| uri.0.path().to_string())
        .unwrap_or_else(|| req.uri().path().to_string());
    // Upper bound on body size (the `content-length` header or body hint); streaming
    // bodies with no known bound are not copied so we never read without end.
    let small = {
        use axum::body::HttpBody;
        let declared = req
            .headers()
            .get(header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());
        declared
            .or_else(|| req.body().size_hint().upper())
            .is_some_and(|len| len <= MAX_CAPTURE as u64)
    };
    let bodyless = is_bodyless(module);
    let (req, request_value) = if bodyless {
        (req, json!({ "captured": false }))
    } else if is_json(req.headers()) && small {
        let (parts, body) = req.into_parts();
        match to_bytes(body, MAX_CAPTURE).await {
            Ok(bytes) => {
                let value = serde_json::from_slice::<Value>(&bytes)
                    .map(redact)
                    .unwrap_or(Value::Null);
                (Request::from_parts(parts, Body::from(bytes)), value)
            }
            Err(_) => (Request::from_parts(parts, Body::empty()), Value::Null),
        }
    } else {
        (req, json!({ "captured": false }))
    };

    let response = next(req).await;
    let status = response.status();
    if !status.is_success() {
        return response;
    }

    let (response, response_value) = if is_json(response.headers()) {
        let (parts, body) = response.into_parts();
        match to_bytes(body, MAX_RESPONSE).await {
            Ok(bytes) => {
                let data = serde_json::from_slice::<Value>(&bytes)
                    .ok()
                    .and_then(|v| v.get("data").cloned())
                    .map(redact)
                    .unwrap_or(Value::Null);
                let data = if bodyless {
                    json!({ "id": data.get("id").cloned().unwrap_or(Value::Null) })
                } else {
                    data
                };
                (Response::from_parts(parts, Body::from(bytes)), data)
            }
            Err(err) => {
                tracing::error!(%path, error = %err, "respons tulis terlalu besar untuk diaudit");
                (
                    Response::from_parts(parts, Body::empty()),
                    json!({ "captured": false }),
                )
            }
        }
    } else {
        (response, Value::Null)
    };

    let entity = entity_id(&response_value, &path);
    let action = format!("API_{method}");
    let entry = AuditEntry {
        actor_user_id: Some(auth.user_id),
        foundation_id: auth.foundation_id,
        institution_id: auth.institution_id,
        entity_table: &format!("api:{module}"),
        entity_id: entity,
        action: &action,
        before_state: None,
        after_state: Some(json!({
            "path": path,
            "status": status.as_u16(),
            "request": request_value,
            "response": response_value,
        })),
        ip_address: auth.client_ip.as_deref(),
    };
    match state.pool.acquire().await {
        Ok(mut conn) => {
            if let Err(err) = AuditRecorder::record(&mut conn, entry).await {
                tracing::error!(%path, error = %err, "gagal mencatat audit tulis");
            }
        }
        Err(err) => tracing::error!(%path, error = %err, "gagal mengambil koneksi audit"),
    }
    response
}

#[derive(Debug, serde::Deserialize)]
pub struct AuditFilter {
    pub entity_table: Option<String>,
    pub entity_id: Option<Uuid>,
    pub actor_user_id: Option<Uuid>,
    pub action: Option<String>,
    pub from: Option<chrono::DateTime<chrono::Utc>>,
    pub to: Option<chrono::DateTime<chrono::Utc>>,
    /// Keyset: `next_cursor` of the previous page (UUIDv7 id, time ordered).
    pub cursor: Option<Uuid>,
    pub limit: Option<i64>,
}

#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct AuditRow {
    pub id: Uuid,
    pub actor_user_id: Option<Uuid>,
    /// Names, also of those who no longer work here and of portal accounts.
    pub actor_name: Option<String>,
    /// The administrator who did it from the actor's account.
    pub impersonator_user_id: Option<Uuid>,
    pub impersonator_name: Option<String>,
    pub entity_table: String,
    pub entity_id: Uuid,
    pub action: String,
    pub before_state: Option<Value>,
    pub after_state: Option<Value>,
    pub ip_address: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub fn router() -> axum::Router<AppState> {
    axum::Router::new().route("/", axum::routing::get(list_audit_logs))
}

/// Audit trail of the active workspace for ADMIN (`Manage`), newest first,
/// keyset pagination `cursor=<id>`. The audit table has no RLS, so the tenant
/// is filtered explicitly from the token.
pub async fn list_audit_logs(
    axum::extract::State(state): axum::extract::State<AppState>,
    auth: AuthContext,
    axum::extract::Query(filter): axum::extract::Query<AuditFilter>,
) -> Result<axum::Json<edutren_shared::PaginatedResponse<AuditRow>>, edutren_shared::AppError> {
    crate::permissions::require_permission(&auth, crate::permissions::Permission::Manage)?;
    if auth.foundation_id.is_none() && auth.institution_id.is_none() {
        return Err(edutren_shared::AppError::bad_request(
            "NO_ACTIVE_WORKSPACE",
            "Pilih ruang kerja terlebih dahulu.",
        ));
    }
    let limit = filter.limit.unwrap_or(50).clamp(1, 200);
    let rows = sqlx::query_as::<_, AuditRow>(
        r#"
        SELECT id, actor_user_id, impersonator_user_id, entity_table, entity_id, action,
               before_state, after_state, ip_address, created_at,
               (SELECT u.full_name FROM core_users u WHERE u.id = actor_user_id) AS actor_name,
               (SELECT u.full_name FROM core_users u WHERE u.id = impersonator_user_id)
                   AS impersonator_name
        FROM core_audit_logs
        WHERE ($1::uuid IS NULL OR institution_id = $1)
          AND ($2::uuid IS NULL OR foundation_id = $2 OR institution_id IN (
                SELECT id FROM core_institutions WHERE foundation_id = $2))
          AND ($3::text IS NULL OR entity_table = $3)
          AND ($4::uuid IS NULL OR entity_id = $4)
          AND ($5::uuid IS NULL OR actor_user_id = $5 OR impersonator_user_id = $5)
          AND ($6::text IS NULL OR action = $6)
          AND ($7::timestamptz IS NULL OR created_at >= $7)
          AND ($8::timestamptz IS NULL OR created_at < $8)
          AND ($9::uuid IS NULL OR id < $9)
        ORDER BY id DESC
        LIMIT $10
        "#,
    )
    .bind(auth.institution_id)
    .bind(if auth.institution_id.is_some() {
        None
    } else {
        auth.foundation_id
    })
    .bind(filter.entity_table.as_deref())
    .bind(filter.entity_id)
    .bind(filter.actor_user_id)
    .bind(filter.action.as_deref())
    .bind(filter.from)
    .bind(filter.to)
    .bind(filter.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(axum::Json(edutren_shared::PaginatedResponse::from_keyset(
        rows,
        limit,
        |row| row.id,
    )))
}

/// DB-07: ensure the monthly `core_audit_logs` partitions (this month + the next 3)
/// exist; run at start and then every 24 hours.
pub fn spawn_partition_maintenance(pool: sqlx::PgPool) {
    tokio::spawn(async move {
        loop {
            let result = crate::tenant::scope(
                crate::tenant::TenantContext {
                    bypass: true,
                    ..crate::tenant::TenantContext::default()
                },
                sqlx::query_scalar::<_, i32>("SELECT edutren_ensure_audit_partitions(3)")
                    .fetch_one(&pool),
            )
            .await;
            match result {
                Ok(created) => tracing::info!(created, "audit: partisi bulanan diperiksa"),
                Err(error) => tracing::error!(%error, "audit: gagal memeriksa partisi bulanan"),
            }
            tokio::time::sleep(std::time::Duration::from_secs(24 * 60 * 60)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_secrets_at_any_depth() {
        let value = redact(json!({
            "name": "Soal",
            "answer_key": { "correct": "B" },
            "nested": [{ "new_pin": "1234", "amount_minor": 5 }],
            "Password": "x"
        }));
        assert_eq!(value["name"], "Soal");
        assert_eq!(value["answer_key"], "[REDACTED]");
        assert_eq!(value["nested"][0]["new_pin"], "[REDACTED]");
        assert_eq!(value["nested"][0]["amount_minor"], 5);
        assert_eq!(value["Password"], "[REDACTED]");
        let kept = redact(json!({ "mapping": 1, "shipping": 2, "pin_hash": "h" }));
        assert_eq!(kept["mapping"], 1);
        assert_eq!(kept["shipping"], 2);
        assert_eq!(kept["pin_hash"], "[REDACTED]");
    }

    #[test]
    fn entity_prefers_response_id_then_path() {
        let id = Uuid::now_v7();
        let other = Uuid::now_v7();
        assert_eq!(
            entity_id(&json!({ "id": id.to_string() }), &format!("/x/{other}")),
            id
        );
        assert_eq!(entity_id(&Value::Null, &format!("/x/{other}/pay")), other);
        assert_eq!(entity_id(&Value::Null, "/x"), Uuid::nil());
    }

    #[test]
    fn only_mutating_methods_are_audited() {
        assert!(is_write(&Method::POST));
        assert!(is_write(&Method::DELETE));
        assert!(!is_write(&Method::GET));
        assert!(!is_write(&Method::HEAD));
    }
}
