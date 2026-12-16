//! Penempatan modul di server lain, diatur admin global dari dashboard.
//!
//! Baris `core_module_placements` hanya berisi layanan yang tidak berjalan di
//! mesin inti. Perubahan berlaku setelah restart layanan (sama seperti modul
//! yang baru dipasang); inti membaca tabel ini sekali saat start.

use std::collections::HashMap;

use axum::{Json, Router, extract::State, routing::get};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use utoipa::ToSchema;

use crate::{
    config::{AppConfig, ModulesMode},
    middleware::AuthContext,
    module_artifacts::require_sidecar,
    module_host::ModuleRuntime,
    runner::{RunnerKind, RunnerStatus},
    state::AppState,
};

/// Satu baris `core_module_placements`: driver runtime satu layanan modul.
#[derive(Debug, Clone)]
pub struct Placement {
    pub runner: RunnerKind,
    /// Hanya untuk `REMOTE`; `None` berarti proses/container di mesin ini.
    pub base_url: Option<String>,
    pub unit: Option<String>,
    pub status: RunnerStatus,
}

/// Tanpa baris: `PROCESS` di mode sidecar, `EMBEDDED` di mode embedded.
pub fn default_runner(config: &AppConfig) -> RunnerKind {
    match config.modules_mode {
        ModulesMode::Sidecar => RunnerKind::Process,
        ModulesMode::Embedded => RunnerKind::Embedded,
    }
}

pub fn router() -> Router<AppState> {
    Router::new().route("/placements", get(list_placements).put(update_placements))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PlacementDto {
    pub service: String,
    /// Nama modul yang dilayani, bukan nama binary.
    pub name: String,
    /// `null` berarti layanan berjalan di mesin ini (proses/container).
    pub base_url: Option<String>,
    /// Driver runtime: `EMBEDDED`, `PROCESS`, `CONTAINER`, atau `REMOTE`.
    pub runner: String,
    /// Unit systemd/container yang menjalankan layanan, bila sudah diketahui.
    pub unit: Option<String>,
    /// Status terakhir driver (`RUNNING`, `FAILED`, …).
    pub status: String,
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
    /// Kosong: `REMOTE` bila `base_url` diisi, `PROCESS` bila tidak.
    #[serde(default)]
    pub runner: Option<String>,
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
    let placements = load_placements(&state.pool).await;
    let runtime = state.runtime().await?;
    let catalog = state.modules.catalog().await.unwrap_or_default();
    // Hanya layanan modul yang aktif di ruang kerja. Tanpa ruang kerja aktif
    // (admin global baru), semua layanan ditampilkan agar bisa diatur.
    let active = match auth.active_module_scope() {
        Ok((scope_type, scope_id)) => Some(state.modules.enabled_ids(scope_type, scope_id).await?),
        Err(_) => None,
    };
    let items = runtime
        .services
        .iter()
        .filter(|service| {
            active.as_ref().is_none_or(|active| {
                runtime
                    .modules_for_service(service)
                    .iter()
                    .any(|module| active.contains(module.as_str()))
            })
        })
        .map(|service| {
            let placement = placements.get(service);
            let name = runtime
                .modules_for_service(service)
                .into_iter()
                .find_map(|id| {
                    catalog
                        .iter()
                        .find(|manifest| manifest.id == id)
                        .map(|manifest| manifest.name.id.clone())
                })
                .unwrap_or_else(|| service.clone());
            PlacementDto {
                service: service.clone(),
                name,
                base_url: placement
                    .and_then(|placement| placement.base_url.clone())
                    .or_else(|| state.config.module_nodes.get(service).cloned()),
                runner: placement
                    .map(|placement| placement.runner)
                    .unwrap_or_else(|| default_runner(&state.config))
                    .as_str()
                    .to_string(),
                unit: placement.and_then(|placement| placement.unit.clone()),
                status: placement
                    .map(|placement| placement.status)
                    .unwrap_or(RunnerStatus::Unknown)
                    .as_str()
                    .to_string(),
            }
        })
        .collect();
    Ok(Json(ApiResponse::new(PlacementSettingsDto {
        placements: items,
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

    let runtime = state.runtime().await?;
    let catalog = state.modules.catalog().await?;
    let mut tx = state.pool.begin().await?;
    for entry in &payload.placements {
        let service = validate_service(&runtime, &entry.service)?;
        let base = normalize_base(entry.base_url.as_deref())?;
        let runner = resolve_runner(entry.runner.as_deref(), base.is_some())?;
        // T-297: runner harus cocok dengan tingkat kepercayaan modul layanan;
        // modul tingkat 2 tidak boleh dijalankan sebagai proses lokal.
        for module_id in runtime.modules_for_service(service) {
            if let Some(manifest) = catalog.iter().find(|manifest| manifest.id == module_id) {
                crate::module_trust::runner_allowed(manifest, runner.as_str()).map_err(
                    |message| {
                        AppError::bad_request(
                            "MODULE_TRUST_TIER_RUNNER",
                            format!("Modul '{module_id}': {message}."),
                        )
                    },
                )?;
            }
        }
        let unit = (runner == RunnerKind::Process).then(|| format!("edutren-module@{service}"));
        let status = match runner {
            RunnerKind::Remote => RunnerStatus::Unknown,
            _ => RunnerStatus::Stopped,
        };
        sqlx::query(
            "INSERT INTO core_module_placements \
                 (service, base_url, runner, unit, status, updated_by) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             ON CONFLICT (service) DO UPDATE SET base_url = EXCLUDED.base_url, \
                 runner = EXCLUDED.runner, unit = EXCLUDED.unit, \
                 status = EXCLUDED.status, status_reason = NULL, \
                 updated_by = EXCLUDED.updated_by, updated_at = now()",
        )
        .bind(service)
        .bind(&base)
        .bind(runner.as_str())
        .bind(&unit)
        .bind(status.as_str())
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    state.invalidate_runtime().await;

    list_placements(State(state.clone()), auth)
        .await
        .map(|mut json| {
            json.0.data.restart_required = false;
            json
        })
}

fn validate_service<'a>(runtime: &'a ModuleRuntime, service: &str) -> Result<&'a str, AppError> {
    let service = service.trim();
    runtime
        .services
        .iter()
        .map(String::as_str)
        .find(|candidate| *candidate == service)
        .ok_or_else(|| {
            AppError::not_found(
                "MODULE_SERVICE_NOT_FOUND",
                format!("Layanan modul '{service}' tidak dikenali."),
            )
        })
}

/// Runner yang diminta, divalidasi silang dengan `base_url`.
fn resolve_runner(requested: Option<&str>, has_base: bool) -> Result<RunnerKind, AppError> {
    let runner = match requested.map(str::trim).filter(|value| !value.is_empty()) {
        Some(raw) => RunnerKind::parse(raw).ok_or_else(|| {
            AppError::bad_request(
                "MODULE_RUNNER_UNKNOWN",
                format!("Runner '{raw}' tidak dikenal; pilih PROCESS, CONTAINER, atau REMOTE."),
            )
        })?,
        None if has_base => RunnerKind::Remote,
        None => RunnerKind::Process,
    };
    match runner {
        RunnerKind::Embedded => Err(AppError::bad_request(
            "MODULE_RUNNER_UNSUPPORTED",
            "Runner EMBEDDED diatur lewat EDUTREN_MODULES, bukan penempatan layanan.",
        )),
        RunnerKind::Remote if !has_base => Err(AppError::bad_request(
            "MODULE_PLACEMENT_URL_REQUIRED",
            "Runner REMOTE wajib punya alamat node.",
        )),
        RunnerKind::Process | RunnerKind::Container if has_base => Err(AppError::bad_request(
            "MODULE_PLACEMENT_URL_UNEXPECTED",
            "Runner lokal tidak memakai alamat node; kosongkan base_url.",
        )),
        _ => Ok(runner),
    }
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
/// apakah binary perlu diunduh. Urutan: baris penempatan (hanya `REMOTE` yang
/// punya URL), lalu env `EDUTREN_MODULE_NODES`, lalu proses lokal.
pub fn effective_base(
    config: &AppConfig,
    placements: &HashMap<String, Placement>,
    service: &str,
) -> Option<String> {
    match placements.get(service) {
        Some(placement) => placement.base_url.clone(),
        None => config.module_nodes.get(service).cloned(),
    }
}

pub async fn load_placements(pool: &sqlx::PgPool) -> HashMap<String, Placement> {
    match sqlx::query("SELECT service, runner, base_url, unit, status FROM core_module_placements")
        .fetch_all(pool)
        .await
    {
        Ok(rows) => rows
            .into_iter()
            .map(|row| {
                let runner: String = row.get("runner");
                (
                    row.get::<String, _>("service"),
                    Placement {
                        runner: RunnerKind::parse(&runner).unwrap_or(RunnerKind::Remote),
                        base_url: row.get("base_url"),
                        unit: row.get("unit"),
                        status: RunnerStatus::parse(&row.get::<String, _>("status")),
                    },
                )
            })
            .collect(),
        Err(err) => {
            tracing::error!(error = %err, "Gagal membaca penempatan modul; memakai lokal");
            HashMap::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{normalize_base, resolve_runner};
    use crate::runner::RunnerKind;

    #[test]
    fn runner_dipilih_dari_penempatan() {
        assert_eq!(resolve_runner(None, true).unwrap(), RunnerKind::Remote);
        assert_eq!(resolve_runner(None, false).unwrap(), RunnerKind::Process);
        assert_eq!(
            resolve_runner(Some("container"), false).unwrap(),
            RunnerKind::Container
        );
        assert!(resolve_runner(Some("EMBEDDED"), false).is_err());
        assert!(resolve_runner(Some("REMOTE"), false).is_err());
        assert!(resolve_runner(Some("PROCESS"), true).is_err());
        assert!(resolve_runner(Some("lain"), false).is_err());
    }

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
