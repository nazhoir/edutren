//! Penempatan modul di server lain, diatur admin global dari dashboard.
//!
//! Baris `core_module_placements` hanya berisi layanan yang tidak berjalan di
//! mesin inti. Perubahan berlaku setelah restart layanan (sama seperti modul
//! yang baru dipasang); inti membaca tabel ini sekali saat start.

use std::collections::HashMap;

use axum::{Json, Router, extract::State, routing::get};
use postren_shared::{ApiResponse, AppError, MODULE_SERVICES};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    config::AppConfig, middleware::AuthContext, module_artifacts::require_sidecar, state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new().route("/placements", get(list_placements).put(update_placements))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PlacementDto {
    pub service: String,
    /// `null` berarti layanan berjalan di mesin inti (127.0.0.1:8100+).
    pub base_url: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PlacementSettingsDto {
    pub placements: Vec<PlacementDto>,
    pub restart_required: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PlacementEntry {
    pub service: String,
    #[serde(default)]
    pub base_url: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdatePlacementRequest {
    pub placements: Vec<PlacementEntry>,
}

#[utoipa::path(
    get,
    path = "/api/v1/system/placements",
    tag = "System",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<PlacementSettingsDto>))
)]
pub async fn list_placements(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<PlacementSettingsDto>>, AppError> {
    auth.require_superadmin()?;
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT service, base_url FROM core_module_placements")
            .fetch_all(&state.pool)
            .await?;
    let mut configured: HashMap<String, String> = rows.into_iter().collect();
    let placements = MODULE_SERVICES
        .iter()
        .map(|service| PlacementDto {
            service: (*service).to_string(),
            base_url: configured
                .remove(*service)
                .or_else(|| state.config.module_nodes.get(*service).cloned()),
        })
        .collect();
    Ok(Json(ApiResponse::new(PlacementSettingsDto {
        placements,
        restart_required: false,
    })))
}

#[utoipa::path(
    put,
    path = "/api/v1/system/placements",
    tag = "System",
    security(("bearer_auth" = [])),
    request_body = UpdatePlacementRequest,
    responses((status = 200, body = ApiResponse<PlacementSettingsDto>))
)]
pub async fn update_placements(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(payload): Json<UpdatePlacementRequest>,
) -> Result<Json<ApiResponse<PlacementSettingsDto>>, AppError> {
    auth.require_superadmin()?;
    require_sidecar(&state.config)?;

    let mut tx = state.pool.begin().await?;
    for entry in &payload.placements {
        let service = validate_service(&entry.service)?;
        match normalize_base(entry.base_url.as_deref())? {
            Some(base) => {
                sqlx::query(
                    "INSERT INTO core_module_placements (service, base_url, updated_by) \
                     VALUES ($1, $2, $3) \
                     ON CONFLICT (service) DO UPDATE SET base_url = EXCLUDED.base_url, \
                         updated_by = EXCLUDED.updated_by, updated_at = now()",
                )
                .bind(service)
                .bind(&base)
                .bind(auth.user_id)
                .execute(&mut *tx)
                .await?;
            }
            None => {
                sqlx::query("DELETE FROM core_module_placements WHERE service = $1")
                    .bind(service)
                    .execute(&mut *tx)
                    .await?;
            }
        }
    }
    tx.commit().await?;

    list_placements(State(state), auth).await.map(|mut json| {
        json.0.data.restart_required = true;
        json
    })
}

fn validate_service(service: &str) -> Result<&'static str, AppError> {
    let service = service.trim();
    MODULE_SERVICES
        .iter()
        .copied()
        .find(|candidate| *candidate == service)
        .ok_or_else(|| {
            AppError::not_found(
                "MODULE_SERVICE_NOT_FOUND",
                format!("Layanan modul '{service}' tidak dikenali."),
            )
        })
}

/// Kosong = kembali ke mesin inti. Basis URL wajib `http(s)://host[:port]`,
/// tanpa path, karena proxy menambahkan `/api/v1/...` sendiri.
fn normalize_base(value: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(raw) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let base = raw.trim_end_matches('/');
    if !(base.starts_with("https://") || base.starts_with("http://")) || base.len() > 512 {
        return Err(AppError::bad_request(
            "MODULE_PLACEMENT_URL_INVALID",
            "Alamat node harus diawali https:// (atau http:// hanya untuk loopback), tanpa path.",
        ));
    }
    // shortcut: token JWT modul melintas jaringan, jadi HTTP polos hanya untuk
    // loopback. Perketat/dukung mTLS saat bridge menyiapkan node.
    if base.starts_with("http://") && !is_loopback(base) {
        return Err(AppError::bad_request(
            "MODULE_PLACEMENT_INSECURE",
            "Gunakan https:// untuk node di mesin lain; http:// hanya untuk localhost/127.0.0.1.",
        ));
    }
    let authority = base
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or_default();
    if authority.is_empty() || authority.contains('/') || authority.contains(char::is_whitespace) {
        return Err(AppError::bad_request(
            "MODULE_PLACEMENT_URL_INVALID",
            "Alamat node harus berisi host (dan port bila perlu), tanpa path.",
        ));
    }
    Ok(Some(base.to_string()))
}

fn is_loopback(base: &str) -> bool {
    let authority = base.trim_start_matches("http://");
    let host = authority.split(':').next().unwrap_or_default();
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

/// Basis URL efektif untuk layanan, dipakai saat start dan saat memutuskan
/// apakah binary perlu diunduh. Urutan: tabel penempatan, lalu env
/// `POSTREN_MODULE_NODES`, lalu proses lokal.
pub fn effective_base(
    config: &AppConfig,
    placements: &HashMap<String, String>,
    service: &str,
) -> Option<String> {
    placements
        .get(service)
        .or_else(|| config.module_nodes.get(service))
        .cloned()
}

pub async fn load_placements(pool: &sqlx::PgPool) -> HashMap<String, String> {
    match sqlx::query_as::<_, (String, String)>(
        "SELECT service, base_url FROM core_module_placements",
    )
    .fetch_all(pool)
    .await
    {
        Ok(rows) => rows.into_iter().collect(),
        Err(err) => {
            tracing::error!(error = %err, "Gagal membaca penempatan modul; memakai lokal");
            HashMap::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_base;

    #[test]
    fn accepts_https_and_trims_slash() {
        assert_eq!(
            normalize_base(Some(" https://node-2.contoh.id/ ")).unwrap(),
            Some("https://node-2.contoh.id".to_string())
        );
        assert_eq!(normalize_base(Some("")).unwrap(), None);
        assert_eq!(normalize_base(None).unwrap(), None);
    }

    #[test]
    fn rejects_plain_http_for_remote_or_paths() {
        assert!(normalize_base(Some("http://node-2.contoh.id")).is_err());
        assert!(normalize_base(Some("https://node-2.contoh.id/api")).is_err());
        assert!(normalize_base(Some("ftp://node-2")).is_err());
        assert_eq!(
            normalize_base(Some("http://127.0.0.1:9000")).unwrap(),
            Some("http://127.0.0.1:9000".to_string())
        );
    }
}
