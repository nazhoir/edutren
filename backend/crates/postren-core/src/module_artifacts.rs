//! Pasang/lepas binary modul dari artefak rilis.
//!
//! Binary ditulis ke `POSTREN_MODULES_DIR` dan baru dipakai setelah layanan
//! di-restart; proses berjalan tidak diubah di tengah jalan.

use std::path::Path;
use std::time::Duration;

use axum::{
    Json, Router,
    extract::{Path as AxumPath, State},
    routing::{get, post},
};
use postren_shared::{ApiResponse, MODULE_SERVICES, ModuleCode, service_binary_name};
use serde::Serialize;
use sha2::{Digest, Sha256};
use utoipa::ToSchema;

use crate::{
    config::{AppConfig, ModulesMode},
    middleware::AuthContext,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/modules", get(list_module_binaries))
        .route("/modules/{service}/install", post(install_module_binary))
        .route("/modules/{service}/uninstall", post(remove_module_binary))
        .route("/restart", post(restart_server))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ModuleBinaryDto {
    pub service: String,
    pub installed: bool,
    pub running: bool,
    pub port: u16,
    /// Basis URL bila modul ditempatkan di node lain; `null` berarti lokal.
    pub remote: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ModuleBinaryActionDto {
    pub service: String,
    pub installed: bool,
    pub restart_required: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RestartResponse {
    pub restarting: bool,
}

fn validate_service(service: &str) -> Result<&'static str, postren_shared::AppError> {
    MODULE_SERVICES
        .iter()
        .copied()
        .find(|candidate| *candidate == service)
        .ok_or_else(|| {
            postren_shared::AppError::not_found(
                "MODULE_SERVICE_NOT_FOUND",
                format!("Layanan modul '{service}' tidak dikenali."),
            )
        })
}

pub(crate) fn require_sidecar(config: &AppConfig) -> Result<(), postren_shared::AppError> {
    if config.modules_mode == ModulesMode::Sidecar {
        return Ok(());
    }
    Err(postren_shared::AppError::conflict(
        "MODULES_EMBEDDED",
        None,
        "Server ini menjalankan modul di dalam proses inti; pasang binary hanya berlaku pada POSTREN_MODULES=sidecar.",
    ))
}

fn binary_path(config: &AppConfig, service: &str) -> std::path::PathBuf {
    config.modules_dir.join(service_binary_name(service))
}

fn service_port(config: &AppConfig, service: &str) -> u16 {
    config.module_port_base + postren_shared::service_port_offset(service).unwrap_or(0)
}

#[utoipa::path(
    get,
    path = "/api/v1/system/modules",
    tag = "System",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<ModuleBinaryDto>>))
)]
pub async fn list_module_binaries(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ModuleBinaryDto>>>, postren_shared::AppError> {
    auth.require_superadmin()?;
    let placements = crate::module_placement::load_placements(&state.pool).await;
    let mut items = Vec::with_capacity(MODULE_SERVICES.len());
    for service in MODULE_SERVICES {
        let port = service_port(&state.config, service);
        let remote = crate::module_placement::effective_base(&state.config, &placements, service);
        let running = remote.is_none()
            && tokio::time::timeout(
                Duration::from_millis(300),
                tokio::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port)),
            )
            .await
            .is_ok_and(|result| result.is_ok());
        items.push(ModuleBinaryDto {
            service: (*service).to_string(),
            installed: remote.is_none() && binary_path(&state.config, service).is_file(),
            running,
            port,
            remote,
        });
    }
    Ok(Json(ApiResponse::new(items)))
}

#[utoipa::path(
    post,
    path = "/api/v1/system/modules/{service}/install",
    tag = "System",
    security(("bearer_auth" = [])),
    params(("service" = String, Path, description = "Nama layanan modul, mis. mod-academic")),
    responses((status = 200, body = ApiResponse<ModuleBinaryActionDto>))
)]
pub async fn install_module_binary(
    State(state): State<AppState>,
    auth: AuthContext,
    AxumPath(service): AxumPath<String>,
) -> Result<Json<ApiResponse<ModuleBinaryActionDto>>, postren_shared::AppError> {
    auth.require_superadmin()?;
    let service = validate_service(&service)?;
    require_sidecar(&state.config)?;
    ensure_binary(&state, service).await?;
    Ok(Json(ApiResponse::new(ModuleBinaryActionDto {
        service: service.to_string(),
        installed: true,
        restart_required: true,
    })))
}

#[utoipa::path(
    post,
    path = "/api/v1/system/modules/{service}/uninstall",
    tag = "System",
    security(("bearer_auth" = [])),
    params(("service" = String, Path, description = "Nama layanan modul")),
    responses((status = 200, body = ApiResponse<ModuleBinaryActionDto>))
)]
pub async fn remove_module_binary(
    State(state): State<AppState>,
    auth: AuthContext,
    AxumPath(service): AxumPath<String>,
) -> Result<Json<ApiResponse<ModuleBinaryActionDto>>, postren_shared::AppError> {
    auth.require_superadmin()?;
    let service = validate_service(&service)?;
    require_sidecar(&state.config)?;
    let path = binary_path(&state.config, service);
    if path.is_file() {
        tokio::fs::remove_file(&path).await.map_err(|err| {
            postren_shared::AppError::Internal(format!("gagal menghapus binary modul: {err}"))
        })?;
    }
    Ok(Json(ApiResponse::new(ModuleBinaryActionDto {
        service: service.to_string(),
        installed: false,
        restart_required: true,
    })))
}

/// Unduh binary bila belum ada. Dipakai panel modul dan saat modul dipasang.
///
/// Layanan yang ditempatkan di node lain dilewati: binary-nya milik node itu,
/// disiapkan oleh modul bridge (SSH), bukan diunduh ke mesin ini.
pub async fn ensure_binary(
    state: &AppState,
    service: &str,
) -> Result<(), postren_shared::AppError> {
    let config = &state.config;
    let remote: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM core_module_placements WHERE service = $1)",
    )
    .bind(service)
    .fetch_one(&state.pool)
    .await?;
    if remote || config.module_nodes.contains_key(service) {
        return Ok(());
    }
    let path = binary_path(config, service);
    if path.is_file() {
        return Ok(());
    }
    let base = config.module_artifact_base.as_deref().ok_or_else(|| {
        postren_shared::AppError::conflict(
            "MODULE_ARTIFACT_BASE_MISSING",
            None,
            "POSTREN_MODULE_ARTIFACT_BASE belum diatur; tidak ada sumber binary modul.",
        )
    })?;
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x86_64",
        "aarch64" => "aarch64",
        other => {
            return Err(postren_shared::AppError::bad_request(
                "MODULE_ARCH_UNSUPPORTED",
                format!("Arsitektur '{other}' belum punya artefak modul."),
            ));
        }
    };
    let url = format!("{base}/{}-{arch}-linux", service_binary_name(service));
    if !url.starts_with("https://")
        && !url.starts_with("http://127.0.0.1")
        && !url.starts_with("http://localhost")
    {
        return Err(postren_shared::AppError::bad_request(
            "MODULE_ARTIFACT_INSECURE",
            "Sumber artefak modul wajib HTTPS.",
        ));
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|err| postren_shared::AppError::Internal(format!("HTTP client: {err}")))?;
    let checksum = fetch_checksum(&client, &url).await?;
    let response = client.get(&url).send().await.map_err(|err| {
        postren_shared::AppError::bad_request(
            "MODULE_ARTIFACT_FETCH_FAILED",
            format!("Gagal mengunduh {url}: {err}"),
        )
    })?;
    if !response.status().is_success() {
        return Err(postren_shared::AppError::bad_request(
            "MODULE_ARTIFACT_FETCH_FAILED",
            format!("Sumber artefak menjawab HTTP {}.", response.status()),
        ));
    }
    let bytes = response.bytes().await.map_err(|err| {
        postren_shared::AppError::Internal(format!("gagal membaca artefak: {err}"))
    })?;
    if bytes.len() > 200 * 1024 * 1024 {
        return Err(postren_shared::AppError::bad_request(
            "MODULE_ARTIFACT_TOO_LARGE",
            "Artefak modul melebihi 200 MB.",
        ));
    }
    let digest = format!("{:x}", Sha256::digest(&bytes));
    if digest != checksum {
        return Err(postren_shared::AppError::bad_request(
            "MODULE_ARTIFACT_CHECKSUM_MISMATCH",
            "Checksum binary modul tidak cocok; unduhan dibatalkan.",
        ));
    }

    tokio::fs::create_dir_all(&config.modules_dir)
        .await
        .map_err(|err| {
            postren_shared::AppError::Internal(format!("gagal membuat folder modul: {err}"))
        })?;
    let staging = config
        .modules_dir
        .join(format!(".{}.part", service_binary_name(service)));
    tokio::fs::write(&staging, &bytes).await.map_err(|err| {
        postren_shared::AppError::Internal(format!("gagal menulis binary modul: {err}"))
    })?;
    set_executable(&staging)?;
    tokio::fs::rename(&staging, &path).await.map_err(|err| {
        postren_shared::AppError::Internal(format!("gagal memasang binary modul: {err}"))
    })?;
    tracing::info!(%service, path = %path.display(), "Binary modul terpasang");
    Ok(())
}

async fn fetch_checksum(
    client: &reqwest::Client,
    url: &str,
) -> Result<String, postren_shared::AppError> {
    let response = client
        .get(format!("{url}.sha256"))
        .send()
        .await
        .map_err(|err| {
            postren_shared::AppError::bad_request(
                "MODULE_CHECKSUM_FETCH_FAILED",
                format!("Gagal mengunduh checksum modul: {err}"),
            )
        })?;
    if !response.status().is_success() {
        return Err(postren_shared::AppError::bad_request(
            "MODULE_CHECKSUM_FETCH_FAILED",
            "Sumber artefak tidak menyediakan file .sha256.",
        ));
    }
    let text = response.text().await.unwrap_or_default();
    let checksum = text
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if checksum.len() != 64 || !checksum.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(postren_shared::AppError::bad_request(
            "MODULE_CHECKSUM_INVALID",
            "Isi file .sha256 tidak valid.",
        ));
    }
    Ok(checksum)
}

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<(), postren_shared::AppError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).map_err(|err| {
        postren_shared::AppError::Internal(format!("gagal mengatur izin binary: {err}"))
    })
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> Result<(), postren_shared::AppError> {
    Ok(())
}

#[utoipa::path(
    post,
    path = "/api/v1/system/restart",
    tag = "System",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<RestartResponse>))
)]
pub async fn restart_server(
    auth: AuthContext,
) -> Result<Json<ApiResponse<RestartResponse>>, postren_shared::AppError> {
    auth.require_superadmin()?;
    if !Path::new("/run/systemd/system").exists() {
        return Err(postren_shared::AppError::bad_request(
            "RESTART_UNSUPPORTED",
            "Restart layanan hanya tersedia pada pemasangan systemd.",
        ));
    }
    // Dijalankan di latar belakang supaya respons sempat terkirim sebelum
    // proses inti (dan semua sidecar) berhenti.
    tokio::process::Command::new("sh")
        .arg("-c")
        .arg("sleep 1; sudo -n systemctl restart postren")
        .spawn()
        .map_err(|err| {
            postren_shared::AppError::Internal(format!("gagal menjadwalkan restart: {err}"))
        })?;
    Ok(Json(ApiResponse::new(RestartResponse { restarting: true })))
}

/// Layanan yang harus tersedia untuk sebuah modul (satu modul bisa berbagi
/// binary dengan modul lain, mis. website/blog).
pub fn services_for_module(module: ModuleCode) -> Vec<&'static str> {
    let mut services: Vec<&'static str> = postren_shared::MODULE_ROUTES
        .iter()
        .filter(|route| route.guard == Some(module))
        .map(|route| route.service)
        .collect();
    services.sort_unstable();
    services.dedup();
    services
}
