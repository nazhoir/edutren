//! T-070: audit gateway untuk setiap endpoint tulis modul.
//!
//! `module_guard` memanggil [`audit_write`] untuk setiap rute modul (embedded maupun
//! proxy sidecar), sehingga endpoint tulis baru tidak bisa lupa dicatat. Handler
//! yang sudah mencatat audit domain (mis. `INVOICE_CREATED`) tetap melakukannya;
//! baris gateway (`API_POST` dst.) melengkapi dengan pelaku, IP, rute, payload
//! (disensor), status, dan data respons sebagai `after_state`. `before_state`
//! diisi handler domain yang memang membaca baris lama.

use axum::{
    body::{Body, to_bytes},
    extract::Request,
    http::{Method, header},
    middleware::Next,
    response::Response,
};
use postren_shared::audit::{AuditEntry, AuditRecorder};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{middleware::AuthContext, state::AppState};

/// Payload lebih besar dari ini tidak disalin ke audit (hanya ukurannya).
const MAX_CAPTURE: usize = 64 * 1024;
/// Batas buffer respons JSON yang dibaca ulang untuk `after_state`.
const MAX_RESPONSE: usize = 4 * 1024 * 1024;

/// Kunci yang nilainya tidak boleh masuk log audit (rahasia, kunci jawaban CBT).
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

/// Modul yang payload-nya tidak disalin sama sekali (ringkasan kasus BK, K-19);
/// hanya pelaku, rute, status, dan id entitas yang dicatat.
const BODYLESS_MODULES: &[&str] = &["counseling"];

pub fn is_write(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

/// Dicocokkan per kata (`new_pin`, `pin_hash`, `access_token`), bukan substring,
/// agar kunci seperti `mapping` atau `shipping` tidak ikut tersensor.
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

/// Ganti nilai kunci sensitif (di kedalaman berapa pun) dengan `"[REDACTED]"`.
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

/// Entitas audit: `data.id` respons bila ada, lalu UUID pertama di path.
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

/// Seperti [`audit_write`], tetapi penerusnya fungsi biasa agar bisa dipakai
/// dispatcher rute dinamis (tanpa middleware `Next`).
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
    // Di dalam router `nest`, `uri()` sudah tanpa prefiks modul; pakai URI asli.
    let path = req
        .extensions()
        .get::<axum::extract::OriginalUri>()
        .map(|uri| uri.0.path().to_string())
        .unwrap_or_else(|| req.uri().path().to_string());
    // Batas atas ukuran body (header `content-length` atau hint body); body
    // streaming tanpa batas diketahui tidak disalin agar tidak membaca tanpa ujung.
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
    let bodyless = BODYLESS_MODULES.contains(&module);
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
    /// Keyset: `next_cursor` halaman sebelumnya (id UUIDv7, urut waktu).
    pub cursor: Option<Uuid>,
    pub limit: Option<i64>,
}

#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct AuditRow {
    pub id: Uuid,
    pub actor_user_id: Option<Uuid>,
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

/// T-070: jejak audit ruang kerja aktif untuk ADMIN (`Manage`), terbaru dulu,
/// paginasi keyset `cursor=<id>`. Tabel audit tidak ber-RLS, jadi tenant
/// difilter eksplisit dari token.
pub async fn list_audit_logs(
    axum::extract::State(state): axum::extract::State<AppState>,
    auth: AuthContext,
    axum::extract::Query(filter): axum::extract::Query<AuditFilter>,
) -> Result<axum::Json<postren_shared::PaginatedResponse<AuditRow>>, postren_shared::AppError> {
    crate::permissions::require_permission(&auth, crate::permissions::Permission::Manage)?;
    if auth.foundation_id.is_none() && auth.institution_id.is_none() {
        return Err(postren_shared::AppError::bad_request(
            "NO_ACTIVE_WORKSPACE",
            "Pilih ruang kerja terlebih dahulu.",
        ));
    }
    let limit = filter.limit.unwrap_or(50).clamp(1, 200);
    let rows = sqlx::query_as::<_, AuditRow>(
        r#"
        SELECT id, actor_user_id, entity_table, entity_id, action,
               before_state, after_state, ip_address, created_at
        FROM core_audit_logs
        WHERE ($1::uuid IS NULL OR institution_id = $1)
          AND ($2::uuid IS NULL OR foundation_id = $2 OR institution_id IN (
                SELECT id FROM core_institutions WHERE foundation_id = $2))
          AND ($3::text IS NULL OR entity_table = $3)
          AND ($4::uuid IS NULL OR entity_id = $4)
          AND ($5::uuid IS NULL OR actor_user_id = $5)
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
    Ok(axum::Json(postren_shared::PaginatedResponse::from_keyset(
        rows,
        limit,
        |row| row.id,
    )))
}

/// DB-07: pastikan partisi bulanan `core_audit_logs` (bulan ini + 3 ke depan)
/// tersedia; dijalankan saat start lalu tiap 24 jam.
pub fn spawn_partition_maintenance(pool: sqlx::PgPool) {
    tokio::spawn(async move {
        loop {
            let result = crate::tenant::scope(
                crate::tenant::TenantContext {
                    bypass: true,
                    ..crate::tenant::TenantContext::default()
                },
                sqlx::query_scalar::<_, i32>("SELECT postren_ensure_audit_partitions(3)")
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
