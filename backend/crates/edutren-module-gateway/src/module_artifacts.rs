//! Install/remove module binaries from release artifacts.
//!
//! Binaries are written to `EDUTREN_MODULES_DIR` and only used after the service
//! is restarted; running processes are not changed midway.

use std::collections::HashSet;
use std::io::{Cursor, Read};
use std::path::Path;
use std::time::Duration;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path as AxumPath, State},
    http::HeaderMap,
    routing::{get, post},
};
use edutren_shared::{
    ApiResponse, AppError, ModuleCode,
    audit::{AuditEntry, AuditRecorder},
    service_binary_name,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    config::{AppConfig, ModulesMode},
    middleware::AuthContext,
    module_catalog::{CatalogManifest, builtin as builtin_catalog},
    module_host::ModuleRuntime,
    state::AppState,
};

const MAX_PACKAGE_BYTES: usize = 50 * 1024 * 1024;
const MAX_MANIFEST_BYTES: usize = 1024 * 1024;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/modules", get(list_module_binaries))
        .route("/modules/{service}/install", post(install_module_binary))
        .route("/modules/{service}/uninstall", post(remove_module_binary))
        .route(
            "/modules/packages/install",
            post(install_module_package).layer(DefaultBodyLimit::max(MAX_PACKAGE_BYTES)),
        )
        .route(
            "/modules/packages/{id}/uninstall",
            post(uninstall_module_package),
        )
        .route("/restart", post(restart_server))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ModuleBinaryDto {
    pub service: String,
    pub installed: bool,
    pub running: bool,
    pub port: u16,
    /// Base URL when the module is placed on another node; `null` means local.
    pub remote: Option<String>,
    /// Runtime driver resulting from the placement.
    pub runner: String,
    /// Status pengawasan: `RUNNING`, `STARTING`, `FAILED`, `STOPPED`, `UNKNOWN`.
    pub status: String,
    /// Reason for the last status, e.g. after repeated failed restarts.
    pub status_reason: Option<String>,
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

/// Hasil pasang/copot paket `.pmod`.
#[derive(Debug, Serialize, ToSchema)]
pub struct ModulePackageDto {
    pub module_id: String,
    pub version: Option<String>,
    pub services: Vec<String>,
    /// Full route prefix served, e.g. `/api/v1/contoh`.
    pub routes: Vec<String>,
    pub restart_required: bool,
}

fn validate_service(runtime: &ModuleRuntime, service: &str) -> Result<String, AppError> {
    let service = service.trim();
    runtime
        .services
        .iter()
        .find(|candidate| candidate.as_str() == service)
        .cloned()
        .ok_or_else(|| {
            AppError::not_found(
                "MODULE_SERVICE_NOT_FOUND",
                format!("Layanan modul '{service}' tidak dikenali."),
            )
        })
}

pub(crate) fn require_sidecar(config: &AppConfig) -> Result<(), edutren_shared::AppError> {
    if config.modules_mode == ModulesMode::Sidecar {
        return Ok(());
    }
    Err(edutren_shared::AppError::conflict(
        "MODULES_EMBEDDED",
        None,
        "Server ini menjalankan modul di dalam proses inti; pasang binary hanya berlaku pada EDUTREN_MODULES=sidecar.",
    ))
}

fn binary_path(config: &AppConfig, service: &str) -> std::path::PathBuf {
    config.modules_dir.join(service_binary_name(service))
}

fn service_port(runtime: &ModuleRuntime, config: &AppConfig, service: &str) -> u16 {
    runtime.ports.get(service).copied().unwrap_or_else(|| {
        config.module_port_base + edutren_shared::service_port_offset(service).unwrap_or(0)
    })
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
) -> Result<Json<ApiResponse<Vec<ModuleBinaryDto>>>, edutren_shared::AppError> {
    auth.require_superadmin()?;
    let placements = crate::module_placement::load_placements(&state.pool).await;
    let runtime = state.runtime().await?;
    let mut items = Vec::with_capacity(runtime.services.len());
    for service in &runtime.services {
        let port = service_port(&runtime, &state.config, service);
        let placement = placements.get(service);
        let runner = placement
            .map(|placement| placement.runner)
            .unwrap_or_else(|| crate::module_placement::default_runner(&state.config));
        let remote = crate::module_placement::effective_base(&state.config, &placements, service);
        let unit = format!("edutren-module@{service}");
        let watched = state.runners.known_status(&unit);
        let status = watched
            .or_else(|| placement.map(|placement| placement.status))
            .unwrap_or(crate::runner::RunnerStatus::Unknown);
        let running = remote.is_none()
            && tokio::time::timeout(
                Duration::from_millis(300),
                tokio::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port)),
            )
            .await
            .is_ok_and(|result| result.is_ok());
        items.push(ModuleBinaryDto {
            service: service.clone(),
            installed: remote.is_none() && binary_path(&state.config, service).is_file(),
            running,
            port,
            remote,
            runner: runner.as_str().to_string(),
            status: status.as_str().to_string(),
            status_reason: state.runners.reason(&unit),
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
) -> Result<Json<ApiResponse<ModuleBinaryActionDto>>, edutren_shared::AppError> {
    auth.require_superadmin()?;
    let runtime = state.runtime().await?;
    let service = validate_service(&runtime, &service)?;
    require_sidecar(&state.config)?;
    // With the agent, packages are taken from the offline repository and units
    // are run by systemd, so the gateway does not need a restart.
    let restart_required = match crate::agent::AgentClient::from_config(&state.config) {
        Some(agent) => {
            agent
                .call(
                    "INSTALL",
                    crate::agent::module_of(&service),
                    Some(package_version(&state.config)?),
                )
                .await?;
            false
        }
        None => {
            ensure_binary(&state, &service).await?;
            true
        }
    };
    Ok(Json(ApiResponse::new(ModuleBinaryActionDto {
        service,
        installed: true,
        restart_required,
    })))
}

/// Package version for the agent: explicit, or the last segment of the artifact base
/// (`https://host/edutren/0.1.0`).
fn package_version(config: &AppConfig) -> Result<&str, edutren_shared::AppError> {
    config
        .module_package_version
        .as_deref()
        .or_else(|| {
            config
                .module_artifact_base
                .as_deref()
                .and_then(|base| base.rsplit('/').next())
                .filter(|segment| !segment.is_empty() && segment.contains('.'))
        })
        .ok_or_else(|| {
            edutren_shared::AppError::conflict(
                "MODULE_PACKAGE_VERSION_MISSING",
                None,
                "Versi paket modul belum diketahui; atur EDUTREN_MODULE_PACKAGE_VERSION.",
            )
        })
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
) -> Result<Json<ApiResponse<ModuleBinaryActionDto>>, edutren_shared::AppError> {
    auth.require_superadmin()?;
    let runtime = state.runtime().await?;
    let service = validate_service(&runtime, &service)?;
    require_sidecar(&state.config)?;
    if let Some(agent) = crate::agent::AgentClient::from_config(&state.config) {
        agent
            .call("REMOVE", crate::agent::module_of(&service), None)
            .await?;
        return Ok(Json(ApiResponse::new(ModuleBinaryActionDto {
            service,
            installed: false,
            restart_required: false,
        })));
    }
    let path = binary_path(&state.config, &service);
    if path.is_file() {
        tokio::fs::remove_file(&path)
            .await
            .map_err(|err| AppError::Internal(format!("gagal menghapus binary modul: {err}")))?;
    }
    Ok(Json(ApiResponse::new(ModuleBinaryActionDto {
        service,
        installed: false,
        restart_required: true,
    })))
}

/// Validate the package manifest shape without depending on module code.
fn validate_package_manifest(manifest: &CatalogManifest) -> Result<(), AppError> {
    let invalid = |field: &str, message: &str| {
        AppError::bad_request(
            "MODULE_MANIFEST_INVALID",
            format!("Manifest paket tidak valid pada {field}: {message}."),
        )
    };
    if !is_module_id(&manifest.id) {
        return Err(invalid("id", "harus snake_case 2-40 karakter"));
    }
    if !is_version(&manifest.version) {
        return Err(invalid("version", "harus semver, mis. 0.1.0"));
    }
    if !matches!(manifest.kind.as_str(), "domain" | "platform" | "connector") {
        return Err(invalid("kind", "pilih domain, platform, atau connector"));
    }
    const CATEGORIES: [&str; 10] = [
        "finance",
        "operations",
        "human_resources",
        "governance",
        "web_learning",
        "education",
        "higher_education",
        "identity",
        "integration",
        "platform",
    ];
    if !CATEGORIES.contains(&manifest.category.as_str()) {
        return Err(invalid("category", "kategori tidak dikenal"));
    }
    if manifest.publisher.trim().is_empty() || manifest.publisher.len() > 200 {
        return Err(invalid("publisher", "wajib diisi maksimal 200 karakter"));
    }
    if manifest.name.id.trim().is_empty() || manifest.summary.id.trim().is_empty() {
        return Err(invalid("name/summary", "nama dan ringkasan wajib diisi"));
    }
    if !is_schema(&manifest.data.schema) {
        return Err(invalid("data.schema", "harus berpola m_<snake_case>"));
    }
    if let Some(service) = manifest.runtime.service.as_deref()
        && !is_service(service)
    {
        return Err(invalid(
            "runtime.service",
            "harus lowercase dengan huruf/angka/strip, 2-40 karakter",
        ));
    }
    let mut seen: HashSet<(String, bool)> = HashSet::new();
    for route in &manifest.runtime.routes {
        if !is_module_id(&route.prefix) {
            return Err(invalid(
                "runtime.routes.prefix",
                "harus snake_case 2-40 karakter",
            ));
        }
        if let Some(guard) = route.guard.as_deref()
            && !is_module_id(guard)
        {
            return Err(invalid(
                "runtime.routes.guard",
                "harus kode modul snake_case",
            ));
        }
        if let Some(service) = route.service.as_deref()
            && !is_service(service)
        {
            return Err(invalid(
                "runtime.routes.service",
                "harus lowercase dengan huruf/angka/strip, 2-40 karakter",
            ));
        }
        if !seen.insert((route.prefix.clone(), route.public)) {
            return Err(invalid(
                "runtime.routes",
                "prefiks rute ganda di dalam paket",
            ));
        }
    }
    crate::module_trust::validate(manifest)
        .map_err(|message| invalid("trust_tier/runtime", &message))?;
    Ok(())
}

fn is_module_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=40).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_')
}

fn is_service(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=40).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

fn is_version(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value.as_bytes()[0].is_ascii_digit()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
}

fn is_schema(value: &str) -> bool {
    value.strip_prefix("m_").is_some_and(is_module_id)
}

fn package_route_paths(manifest: &CatalogManifest) -> Vec<String> {
    manifest
        .runtime
        .routes
        .iter()
        .map(|route| {
            if route.public {
                format!("/api/v1/public/{}", route.prefix)
            } else {
                format!("/api/v1/{}", route.prefix)
            }
        })
        .collect()
}

/// Take `module.json` from the root of a `.pmod` archive with a decompression size limit.
fn read_package_manifest(bytes: &[u8]) -> Result<CatalogManifest, AppError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|err| {
        AppError::bad_request(
            "MODULE_PACKAGE_INVALID",
            format!("Paket .pmod bukan arsip zip yang sah: {err}"),
        )
    })?;
    let entry = archive.by_name("module.json").map_err(|_| {
        AppError::bad_request(
            "MODULE_PACKAGE_MANIFEST_MISSING",
            "Paket tidak berisi module.json di akar arsip.",
        )
    })?;
    if entry.size() > MAX_MANIFEST_BYTES as u64 {
        return Err(AppError::bad_request(
            "MODULE_MANIFEST_TOO_LARGE",
            "module.json melebihi 1 MB.",
        ));
    }
    let mut raw = Vec::new();
    entry
        .take(MAX_MANIFEST_BYTES as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|err| {
            AppError::bad_request(
                "MODULE_PACKAGE_INVALID",
                format!("module.json tidak dapat dibaca dari paket: {err}"),
            )
        })?;
    if raw.len() > MAX_MANIFEST_BYTES {
        return Err(AppError::bad_request(
            "MODULE_MANIFEST_TOO_LARGE",
            "module.json melebihi 1 MB.",
        ));
    }
    serde_json::from_slice::<CatalogManifest>(&raw).map_err(|err| {
        AppError::bad_request(
            "MODULE_MANIFEST_INVALID",
            format!("module.json tidak dapat dibaca: {err}"),
        )
    })
}

/// `.pmod` signature: Ed25519 over the raw SHA-256 digest (32 bytes) of the package. The key is looked up in the
/// trusted list (F3.08); revoked keys are rejected with their own code.
fn verify_package_trust(
    trust: &crate::artifact_trust::ArtifactTrust,
    digest: &[u8],
    signature_hex: &str,
) -> Result<String, AppError> {
    use crate::artifact_trust::TrustOutcome;
    match trust.check(digest, signature_hex) {
        TrustOutcome::Trusted(key_id) => Ok(key_id),
        TrustOutcome::Revoked(_) => Err(AppError::bad_request(
            "MODULE_SIGNING_KEY_REVOKED",
            "Paket .pmod ditandatangani dengan kunci yang sudah dicabut.",
        )),
        TrustOutcome::Invalid => Err(AppError::bad_request(
            "MODULE_PACKAGE_SIGNATURE_INVALID",
            "Tanda tangan paket .pmod tidak cocok dengan kunci tepercaya.",
        )),
    }
}

/// Test: verify with one hex public key (legacy path).
#[cfg(test)]
fn verify_package_signature(
    public_key_hex: &str,
    digest: &[u8],
    signature_hex: &str,
) -> Result<(), AppError> {
    let trust = crate::artifact_trust::ArtifactTrust::single(public_key_hex)
        .map_err(|_| AppError::bad_request("MODULE_ARTIFACT_KEY_INVALID", "kunci uji tidak sah"))?;
    verify_package_trust(&trust, digest, signature_hex).map(|_| ())
}

#[utoipa::path(
    post,
    path = "/api/v1/system/modules/packages/install",
    tag = "System",
    security(("bearer_auth" = [])),
    params((
        "x-module-signature" = String,
        Header,
        description = "Tanda tangan Ed25519 (hex) atas digest SHA-256 paket"
    )),
    request_body(
        content = Vec<u8>,
        content_type = "application/octet-stream",
        description = "Arsip .pmod (zip berisi module.json di akar)"
    ),
    responses((status = 200, body = ApiResponse<ModulePackageDto>))
)]
pub async fn install_module_package(
    State(state): State<AppState>,
    auth: AuthContext,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<ApiResponse<ModulePackageDto>>, AppError> {
    auth.require_superadmin()?;
    require_sidecar(&state.config)?;
    if body.is_empty() || body.len() > MAX_PACKAGE_BYTES {
        return Err(AppError::bad_request(
            "MODULE_PACKAGE_TOO_LARGE",
            format!("Paket .pmod wajib 1-{MAX_PACKAGE_BYTES} byte."),
        ));
    }
    // The same publisher key as the artifact index; a checksum without
    // a signature is never trusted.
    let trust = artifact_trust_of(&state.config)?;
    let signature = headers
        .get("x-module-signature")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            AppError::bad_request(
                "MODULE_PACKAGE_SIGNATURE_MISSING",
                "Paket .pmod wajib disertai header x-module-signature.",
            )
        })?;
    let digest = Sha256::digest(&body);
    verify_package_trust(&trust, &digest, signature)?;
    let digest_hex = format!("{digest:x}");

    let manifest = read_package_manifest(&body)?;
    validate_package_manifest(&manifest)?;
    if builtin_catalog()
        .iter()
        .any(|module| module.id == manifest.id)
    {
        return Err(AppError::conflict(
            "MODULE_BUILTIN_CONFLICT",
            None,
            format!(
                "Modul '{}' adalah modul bawaan; paket tidak boleh menimpanya.",
                manifest.id
            ),
        ));
    }
    let catalog = state.modules.catalog().await?;
    for route in &manifest.runtime.routes {
        if let Some(guard) = route.guard.as_deref()
            && guard != manifest.id
            && !catalog.iter().any(|module| module.id == guard)
        {
            return Err(AppError::bad_request(
                "MODULE_MANIFEST_INVALID",
                format!(
                    "Guard '{}' pada rute '{}' bukan modul yang dikenal.",
                    guard, route.prefix
                ),
            ));
        }
    }
    for existing in catalog.iter().filter(|module| module.id != manifest.id) {
        for route in &existing.runtime.routes {
            if manifest
                .runtime
                .routes
                .iter()
                .any(|entry| entry.prefix == route.prefix && entry.public == route.public)
            {
                return Err(AppError::conflict(
                    "MODULE_ROUTE_CONFLICT",
                    None,
                    format!(
                        "Rute '{}' sudah dilayani modul '{}'.",
                        route.prefix, existing.id
                    ),
                ));
            }
        }
    }

    let old_runtime = state.runtime().await?;
    let manifest_json = serde_json::to_value(&manifest)
        .map_err(|err| AppError::Internal(format!("manifest ke JSON: {err}")))?;
    let services = manifest.runtime.services(&manifest.id);
    let routes = package_route_paths(&manifest);
    let mut tx = state.pool.begin().await?;
    sqlx::query(
        "INSERT INTO core_module_catalog (module_id, kind, publisher, category) \
         VALUES ($1, $2, $3, $4) \
         ON CONFLICT (module_id) DO UPDATE SET kind = EXCLUDED.kind, \
             publisher = EXCLUDED.publisher, category = EXCLUDED.category",
    )
    .bind(&manifest.id)
    .bind(&manifest.kind)
    .bind(&manifest.publisher)
    .bind(&manifest.category)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO core_module_versions \
             (module_id, version, manifest, package_sha256, signature, status) \
         VALUES ($1, $2, $3, $4, $5, 'AVAILABLE') \
         ON CONFLICT (module_id, version) DO UPDATE SET manifest = EXCLUDED.manifest, \
             package_sha256 = EXCLUDED.package_sha256, signature = EXCLUDED.signature, \
             status = 'AVAILABLE', published_at = NOW()",
    )
    .bind(&manifest.id)
    .bind(&manifest.version)
    .bind(&manifest_json)
    .bind(&digest_hex)
    .bind(signature)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO core_instance_modules \
             (module_id, installed_version, state, runtime_model, schema_name, installed_by) \
         VALUES ($1, $2, 'INSTALLED', $3, $4, $5) \
         ON CONFLICT (module_id) DO UPDATE SET installed_version = EXCLUDED.installed_version, \
             state = 'INSTALLED', runtime_model = EXCLUDED.runtime_model, \
             schema_name = EXCLUDED.schema_name, installed_by = EXCLUDED.installed_by, \
             installed_at = NOW()",
    )
    .bind(&manifest.id)
    .bind(&manifest.version)
    .bind(&manifest.runtime.model)
    .bind(&manifest.data.schema)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_module_versions",
            entity_id: Uuid::now_v7(),
            action: "MODULE_PACKAGE_INSTALL",
            before_state: None,
            after_state: Some(serde_json::json!({
                "module_id": &manifest.id,
                "version": &manifest.version,
                "package_sha256": &digest_hex,
                "services": &services,
                "routes": &routes,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    state.invalidate_runtime().await;
    let runtime = state.runtime().await?;
    for service in &runtime.services {
        if !old_runtime.services.contains(service) {
            crate::module_host::start_runtime_service(&state, &runtime, service).await;
        }
    }
    tracing::info!(
        module = %manifest.id,
        version = %manifest.version,
        "Paket modul terpasang"
    );
    Ok(Json(ApiResponse::new(ModulePackageDto {
        module_id: manifest.id,
        version: Some(manifest.version),
        services,
        routes,
        restart_required: false,
    })))
}

#[utoipa::path(
    post,
    path = "/api/v1/system/modules/packages/{id}/uninstall",
    tag = "System",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Kode modul paket")),
    responses((status = 200, body = ApiResponse<ModulePackageDto>))
)]
pub async fn uninstall_module_package(
    State(state): State<AppState>,
    auth: AuthContext,
    AxumPath(module_id): AxumPath<String>,
) -> Result<Json<ApiResponse<ModulePackageDto>>, AppError> {
    auth.require_superadmin()?;
    require_sidecar(&state.config)?;
    if !is_module_id(&module_id) {
        return Err(AppError::not_found(
            "MODULE_NOT_FOUND",
            format!("Modul '{module_id}' tidak dikenali."),
        ));
    }
    if builtin_catalog()
        .iter()
        .any(|module| module.id == module_id)
    {
        return Err(AppError::conflict(
            "MODULE_BUILTIN_CONFLICT",
            None,
            format!(
                "Modul '{module_id}' adalah modul bawaan dan tidak dapat dicopot sebagai paket."
            ),
        ));
    }
    let catalog = state.modules.catalog().await?;
    let Some(manifest) = catalog.iter().find(|module| module.id == module_id) else {
        return Err(AppError::not_found(
            "MODULE_NOT_FOUND",
            format!("Modul '{module_id}' tidak dikenali."),
        ));
    };
    let remaining_services: HashSet<String> = catalog
        .iter()
        .filter(|module| module.id != module_id)
        .flat_map(|module| module.runtime.services(&module.id))
        .collect();
    let services: Vec<String> = manifest
        .runtime
        .services(&manifest.id)
        .into_iter()
        .filter(|service| !remaining_services.contains(service))
        .collect();
    let routes = package_route_paths(manifest);
    let old_runtime = state.runtime().await?;

    let mut tx = state.pool.begin().await?;
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM core_module_catalog WHERE module_id = $1)")
            .bind(&module_id)
            .fetch_one(&mut *tx)
            .await?;
    if !exists {
        return Err(AppError::not_found(
            "MODULE_NOT_FOUND",
            format!("Modul '{module_id}' tidak terpasang dari paket."),
        ));
    }
    sqlx::query("DELETE FROM core_workspace_modules WHERE module_code = $1")
        .bind(&module_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM core_module_placements WHERE service = ANY($1::text[])")
        .bind(&services)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM core_module_ports WHERE service = ANY($1::text[])")
        .bind(&services)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM core_instance_modules WHERE module_id = $1")
        .bind(&module_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM core_module_versions WHERE module_id = $1")
        .bind(&module_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM core_module_catalog WHERE module_id = $1")
        .bind(&module_id)
        .execute(&mut *tx)
        .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_module_catalog",
            entity_id: Uuid::now_v7(),
            action: "MODULE_PACKAGE_UNINSTALL",
            before_state: Some(serde_json::json!({
                "module_id": &module_id,
                "version": &manifest.version,
                "services": &services,
                "routes": &routes,
            })),
            after_state: None,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    state.invalidate_runtime().await;
    let runtime = state.runtime().await?;
    for service in &old_runtime.services {
        if !runtime.services.contains(service) {
            crate::module_host::stop_runtime_service(&state, &old_runtime, service).await;
        }
    }
    tracing::info!(module = %module_id, "Paket modul dicopot");
    Ok(Json(ApiResponse::new(ModulePackageDto {
        module_id,
        version: Some(manifest.version.clone()),
        services,
        routes,
        restart_required: false,
    })))
}

/// Download the binary when it is not present yet. Used by the module panel and when a module is installed.
///
/// Services placed on other nodes are skipped: their binary belongs to that node,
/// prepared by the bridge module (SSH), not downloaded to this machine.
pub async fn ensure_binary(
    state: &AppState,
    service: &str,
) -> Result<(), edutren_shared::AppError> {
    let config = &state.config;
    let remote: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM core_module_placements WHERE service = $1 AND runner = 'REMOTE')",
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
        edutren_shared::AppError::conflict(
            "MODULE_ARTIFACT_BASE_MISSING",
            None,
            "EDUTREN_MODULE_ARTIFACT_BASE belum diatur; tidak ada sumber binary modul.",
        )
    })?;
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x86_64",
        "aarch64" => "aarch64",
        other => {
            return Err(edutren_shared::AppError::bad_request(
                "MODULE_ARCH_UNSUPPORTED",
                format!("Arsitektur '{other}' belum punya artefak modul."),
            ));
        }
    };
    let artifact = format!("{}-{arch}-linux", service_binary_name(service));
    let url = format!("{base}/{artifact}");
    if !url.starts_with("https://")
        && !url.starts_with("http://127.0.0.1")
        && !url.starts_with("http://localhost")
    {
        return Err(edutren_shared::AppError::bad_request(
            "MODULE_ARTIFACT_INSECURE",
            "Sumber artefak modul wajib HTTPS.",
        ));
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|err| edutren_shared::AppError::Internal(format!("HTTP client: {err}")))?;
    // Only a signed `index.json` is trusted. A checksum from the
    // same origin proves nothing if that origin is compromised.
    let trust = artifact_trust_of(config)?;
    let checksum = fetch_index_checksum(&client, base, &artifact, &trust).await?;
    let response = client.get(&url).send().await.map_err(|err| {
        edutren_shared::AppError::bad_request(
            "MODULE_ARTIFACT_FETCH_FAILED",
            format!("Gagal mengunduh {url}: {err}"),
        )
    })?;
    if !response.status().is_success() {
        return Err(edutren_shared::AppError::bad_request(
            "MODULE_ARTIFACT_FETCH_FAILED",
            format!("Sumber artefak menjawab HTTP {}.", response.status()),
        ));
    }
    let bytes = response.bytes().await.map_err(|err| {
        edutren_shared::AppError::Internal(format!("gagal membaca artefak: {err}"))
    })?;
    if bytes.len() > 200 * 1024 * 1024 {
        return Err(edutren_shared::AppError::bad_request(
            "MODULE_ARTIFACT_TOO_LARGE",
            "Artefak modul melebihi 200 MB.",
        ));
    }
    let digest = format!("{:x}", Sha256::digest(&bytes));
    if digest != checksum {
        return Err(edutren_shared::AppError::bad_request(
            "MODULE_ARTIFACT_CHECKSUM_MISMATCH",
            "Checksum binary modul tidak cocok; unduhan dibatalkan.",
        ));
    }

    tokio::fs::create_dir_all(&config.modules_dir)
        .await
        .map_err(|err| {
            edutren_shared::AppError::Internal(format!("gagal membuat folder modul: {err}"))
        })?;
    let staging = config
        .modules_dir
        .join(format!(".{}.part", service_binary_name(service)));
    tokio::fs::write(&staging, &bytes).await.map_err(|err| {
        edutren_shared::AppError::Internal(format!("gagal menulis binary modul: {err}"))
    })?;
    set_executable(&staging)?;
    tokio::fs::rename(&staging, &path).await.map_err(|err| {
        edutren_shared::AppError::Internal(format!("gagal memasang binary modul: {err}"))
    })?;
    tracing::info!(%service, path = %path.display(), "Binary modul terpasang");
    Ok(())
}

/// Katalog artefak bertanda tangan publisher: `index.json` + `.sig`.
#[derive(Debug, serde::Deserialize)]
struct ModuleIndex {
    format: u32,
    artifacts: Vec<ModuleIndexEntry>,
}

#[derive(Debug, serde::Deserialize)]
struct ModuleIndexEntry {
    name: String,
    sha256: String,
}

/// Verify the publisher signature over the `index.json` content as is, with the trusted key list.
fn verify_index_trust(
    trust: &crate::artifact_trust::ArtifactTrust,
    message: &[u8],
    signature_hex: &str,
) -> Result<(), edutren_shared::AppError> {
    use crate::artifact_trust::TrustOutcome;
    match trust.check(message, signature_hex) {
        TrustOutcome::Trusted(_) => Ok(()),
        TrustOutcome::Revoked(_) => Err(edutren_shared::AppError::bad_request(
            "MODULE_SIGNING_KEY_REVOKED",
            "index.json ditandatangani dengan kunci yang sudah dicabut.",
        )),
        TrustOutcome::Invalid => Err(edutren_shared::AppError::bad_request(
            "MODULE_INDEX_SIGNATURE_INVALID",
            "Tanda tangan index.json tidak cocok dengan kunci tepercaya.",
        )),
    }
}

/// Test: verify the index with one hex public key (legacy path).
#[cfg(test)]
fn verify_index_signature(
    public_key_hex: &str,
    message: &[u8],
    signature_hex: &str,
) -> Result<(), edutren_shared::AppError> {
    let trust = crate::artifact_trust::ArtifactTrust::single(public_key_hex).map_err(|_| {
        edutren_shared::AppError::bad_request("MODULE_ARTIFACT_KEY_INVALID", "kunci uji tidak sah")
    })?;
    verify_index_trust(&trust, message, signature_hex)
}

/// Trusted key list from configuration; without keys, installation is rejected.
pub(crate) fn artifact_trust_of(
    config: &crate::config::AppConfig,
) -> Result<crate::artifact_trust::ArtifactTrust, edutren_shared::AppError> {
    crate::artifact_trust::from_config(
        config.module_artifact_keys.as_deref(),
        config.module_artifact_revoked_keys.as_deref(),
        config.module_artifact_public_key.as_deref(),
    )?
    .ok_or_else(|| {
        edutren_shared::AppError::conflict(
            "MODULE_ARTIFACT_PUBLIC_KEY_MISSING",
            None,
            "Pemasangan butuh EDUTREN_MODULE_ARTIFACT_KEYS (key_id:hex) atau EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY.",
        )
    })
}

fn parse_index(bytes: &[u8]) -> Result<ModuleIndex, edutren_shared::AppError> {
    let index: ModuleIndex = serde_json::from_slice(bytes).map_err(|err| {
        edutren_shared::AppError::bad_request(
            "MODULE_INDEX_INVALID",
            format!("index.json tidak dapat dibaca: {err}"),
        )
    })?;
    if index.format != 1 {
        return Err(edutren_shared::AppError::bad_request(
            "MODULE_INDEX_INVALID",
            format!("format index.json {} belum didukung.", index.format),
        ));
    }
    Ok(index)
}

fn index_checksum(index: &ModuleIndex, artifact: &str) -> Result<String, edutren_shared::AppError> {
    let entry = index
        .artifacts
        .iter()
        .find(|candidate| candidate.name == artifact)
        .ok_or_else(|| {
            edutren_shared::AppError::bad_request(
                "MODULE_ARTIFACT_NOT_LISTED",
                format!("Artefak '{artifact}' tidak tercantum di index.json."),
            )
        })?;
    let checksum = entry.sha256.to_ascii_lowercase();
    if checksum.len() != 64 || !checksum.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(edutren_shared::AppError::bad_request(
            "MODULE_CHECKSUM_INVALID",
            format!("sha256 artefak '{artifact}' di index.json tidak valid."),
        ));
    }
    Ok(checksum)
}

async fn fetch_text(
    client: &reqwest::Client,
    url: &str,
    code: &'static str,
) -> Result<Vec<u8>, edutren_shared::AppError> {
    let response = client.get(url).send().await.map_err(|err| {
        edutren_shared::AppError::bad_request(code, format!("Gagal mengunduh {url}: {err}"))
    })?;
    if !response.status().is_success() {
        return Err(edutren_shared::AppError::bad_request(
            code,
            format!("{url} menjawab HTTP {}.", response.status()),
        ));
    }
    let bytes = response.bytes().await.map_err(|err| {
        edutren_shared::AppError::bad_request(code, format!("Gagal membaca {url}: {err}"))
    })?;
    Ok(bytes.to_vec())
}

async fn fetch_index_checksum(
    client: &reqwest::Client,
    base: &str,
    artifact: &str,
    trust: &crate::artifact_trust::ArtifactTrust,
) -> Result<String, edutren_shared::AppError> {
    let body = fetch_text(
        client,
        &format!("{base}/index.json"),
        "MODULE_INDEX_FETCH_FAILED",
    )
    .await?;
    let signature = fetch_text(
        client,
        &format!("{base}/index.json.sig"),
        "MODULE_INDEX_SIGNATURE_MISSING",
    )
    .await?;
    let signature = String::from_utf8_lossy(&signature);
    verify_index_trust(trust, &body, signature.trim())?;
    let index = parse_index(&body).map_err(|err| {
        edutren_shared::AppError::bad_request(
            "MODULE_INDEX_INVALID",
            format!("index.json ditolak: {err}"),
        )
    })?;
    index_checksum(&index, artifact)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixed Ed25519 vector over `BODY` below (document 09 §5 pattern).
    /// Regenerated 2026-12-16: the old vector did not verify its own body
    /// (signature mismatch, proven independently with `openssl
    /// pkeyutl -verify`), so this test always failed since the brand rename.
    const PUBLIC_KEY: &str = "6327ee78cf223d75450effd70a8c0e5c0566de3650f7043a0eacccda19eea39a";
    const SIGNATURE: &str = "48b95dac16ad7f5203796b1203999755b0680cdfb25e244e546103034387c0f19e4c9a7a9e0c8669c837752bc7bb4582e251bc15078a436d0558785d800c7b09";
    const BODY: &str = r#"{"format":1,"publisher":"edutren","artifacts":[{"name":"edutren-mod-academic-x86_64-linux","module":"academic","version":"0.1.0","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]}"#;

    #[test]
    fn accepts_signed_index_and_reads_checksum() {
        verify_index_signature(PUBLIC_KEY, BODY.as_bytes(), SIGNATURE).expect("tanda tangan sah");
        let index = parse_index(BODY.as_bytes()).expect("index sah");
        assert_eq!(
            index_checksum(&index, "edutren-mod-academic-x86_64-linux").unwrap(),
            "a".repeat(64)
        );
    }

    #[test]
    fn rejects_tampered_index_or_wrong_key() {
        let tampered = BODY.replace("0.1.0", "0.1.1");
        assert!(verify_index_signature(PUBLIC_KEY, tampered.as_bytes(), SIGNATURE).is_err());
        let other_key = "03a107bff3ce10be1d70dd18e74bc09967e4d6309ba50d5f1ddc8664125531b9";
        assert!(verify_index_signature(other_key, BODY.as_bytes(), SIGNATURE).is_err());
        assert!(verify_index_signature("zz", BODY.as_bytes(), SIGNATURE).is_err());
        assert!(verify_index_signature(PUBLIC_KEY, BODY.as_bytes(), "not-hex").is_err());
    }

    #[test]
    fn rejects_unknown_artifact_and_invalid_index() {
        let index = parse_index(BODY.as_bytes()).unwrap();
        assert!(index_checksum(&index, "edutren-mod-unknown-x86_64-linux").is_err());
        assert!(parse_index(b"{\"format\":2}").is_err());
        assert!(parse_index(b"bukan json").is_err());
    }

    /// An artifact with a correct checksum but without `index.json.sig`
    /// is rejected. The test server only serves the catalog, not its signature.
    fn package_manifest(id: &str, prefix: &str) -> String {
        format!(
            r#"{{
                "id": "{id}",
                "version": "0.1.0",
                "kind": "domain",
                "publisher": "uji",
                "trust_tier": 0,
                "category": "operations",
                "name": {{ "id": "Paket Uji" }},
                "summary": {{ "id": "Ringkasan uji" }},
                "runtime": {{
                    "model": "sidecar",
                    "isolation": "os_sandbox",
                    "data_access": "db_role",
                    "resources": {{ "memory_mb": 64 }},
                    "api_prefix": "/api/v1/{prefix}",
                    "service": "paket-uji",
                    "routes": [
                        {{ "prefix": "{prefix}", "guard": "{id}", "idempotent": true }},
                        {{ "prefix": "{prefix}_publik", "public": true }}
                    ]
                }},
                "data": {{ "schema": "m_{id}" }}
            }}"#
        )
    }

    fn package_zip(manifest: &str) -> Vec<u8> {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            writer
                .start_file("module.json", options)
                .expect("entri manifest");
            use std::io::Write as _;
            writer
                .write_all(manifest.as_bytes())
                .expect("tulis manifest");
            writer.finish().expect("selesai zip");
        }
        cursor.into_inner()
    }

    fn test_keypair() -> (ring::signature::Ed25519KeyPair, String) {
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).expect("kunci uji");
        let keypair =
            ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("kunci uji valid");
        use ring::signature::KeyPair as _;
        let public = hex::encode(keypair.public_key().as_ref());
        (keypair, public)
    }

    #[test]
    fn reads_manifest_from_signed_package_and_rejects_tampering() {
        let bytes = package_zip(&package_manifest("contoh_paket", "contoh"));
        let manifest = read_package_manifest(&bytes).expect("manifest terbaca");
        validate_package_manifest(&manifest).expect("manifest valid");
        assert_eq!(manifest.id, "contoh_paket");
        assert_eq!(manifest.runtime.services("contoh_paket"), vec!["paket-uji"]);
        assert_eq!(
            package_route_paths(&manifest),
            vec!["/api/v1/contoh", "/api/v1/public/contoh_publik"]
        );

        let (keypair, public) = test_keypair();
        let digest = Sha256::digest(&bytes);
        let signature = hex::encode(keypair.sign(&digest));
        verify_package_signature(&public, &digest, &signature).expect("tanda tangan sah");
        let mut tampered = bytes.clone();
        tampered.push(0);
        let tampered_digest = Sha256::digest(&tampered);
        assert!(verify_package_signature(&public, &tampered_digest, &signature).is_err());
        assert!(verify_package_signature("zz", &digest, &signature).is_err());
        assert!(verify_package_signature(&public, &digest, "bukan-hex").is_err());
    }

    #[test]
    fn rejects_invalid_package_manifest_and_archive() {
        assert!(read_package_manifest(b"bukan zip").is_err());
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            writer
                .start_file(
                    "lain.txt",
                    zip::write::SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Stored),
                )
                .expect("entri lain");
            writer.finish().expect("selesai zip");
        }
        assert!(read_package_manifest(cursor.get_ref()).is_err());

        let mut bad: CatalogManifest =
            serde_json::from_str(&package_manifest("contoh_paket", "contoh"))
                .expect("manifest uji");
        bad.version = "v1".into();
        assert!(validate_package_manifest(&bad).is_err());

        let mut duplicate: CatalogManifest =
            serde_json::from_str(&package_manifest("contoh_paket", "contoh"))
                .expect("manifest uji");
        duplicate
            .runtime
            .routes
            .push(duplicate.runtime.routes[0].clone());
        assert!(validate_package_manifest(&duplicate).is_err());

        let mut bad_route: CatalogManifest =
            serde_json::from_str(&package_manifest("contoh_paket", "contoh"))
                .expect("manifest uji");
        bad_route.runtime.routes[0].prefix = "Huruf-Besar".into();
        assert!(validate_package_manifest(&bad_route).is_err());

        // Tier 2 packages without container/digest isolation are rejected by preflight.
        let tier2 = package_manifest("contoh_paket", "contoh").replace(
            "\"trust_tier\": 0",
            "\"trust_tier\": 2,\n                \"sharing\": {\"datasets\": []}",
        );
        let tier2_manifest: CatalogManifest = serde_json::from_str(&tier2).expect("manifest uji");
        assert!(validate_package_manifest(&tier2_manifest).is_err());
    }

    #[tokio::test]
    async fn artefak_tanpa_tanda_tangan_ditolak() {
        use axum::routing::get;

        let app = axum::Router::new().route("/index.json", get(|| async { BODY }));
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("port uji");
        let addr = listener.local_addr().expect("alamat uji");
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let client = reqwest::Client::new();
        let base = format!("http://{addr}");
        let trust = crate::artifact_trust::ArtifactTrust::single(PUBLIC_KEY).expect("kunci uji");
        let error =
            fetch_index_checksum(&client, &base, "edutren-mod-academic-x86_64-linux", &trust)
                .await
                .expect_err("tanpa tanda tangan harus ditolak");
        match error {
            edutren_shared::AppError::BadRequest { code, .. } => {
                assert_eq!(code, "MODULE_INDEX_SIGNATURE_MISSING")
            }
            other => panic!("kode galat tak terduga: {other}"),
        }
    }
}

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<(), edutren_shared::AppError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).map_err(|err| {
        edutren_shared::AppError::Internal(format!("gagal mengatur izin binary: {err}"))
    })
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> Result<(), edutren_shared::AppError> {
    Ok(())
}

/// Ending with this code makes systemd start the service again: the unit has `Restart=on-failure`.
/// It needs no rights at all, unlike `systemctl restart`, which the unit's `NoNewPrivileges`
/// blocks even through sudo. `edutren.service` lists the code so it is not logged as a failure.
pub const RESTART_EXIT_CODE: i32 = 75;

#[utoipa::path(
    post,
    path = "/api/v1/system/restart",
    tag = "System",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<RestartResponse>))
)]
pub async fn restart_server(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<RestartResponse>>, edutren_shared::AppError> {
    auth.require_superadmin()?;
    if !edutren_core::readiness::can_restart() {
        return Err(edutren_shared::AppError::bad_request(
            "RESTART_UNSUPPORTED",
            "Server ini tidak dijalankan oleh systemd, jadi tidak bisa dimulai ulang dari sini. Mulai ulang layanan API dari panel atau terminal server.",
        ));
    }
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_platform_config",
            entity_id: Uuid::nil(),
            action: "SYSTEM_RESTARTED",
            before_state: None,
            after_state: None,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    // Later, so the response is sent before this process (and with it every sidecar) stops.
    tokio::spawn(async {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        std::process::exit(RESTART_EXIT_CODE);
    });
    Ok(Json(ApiResponse::new(RestartResponse { restarting: true })))
}

/// Services that must be available for a module (one module can share a
/// binary with other modules, e.g. website/blog).
pub fn services_for_module(module: ModuleCode) -> Vec<&'static str> {
    let mut services: Vec<&'static str> = edutren_shared::MODULE_ROUTES
        .iter()
        .filter(|route| route.guard == Some(module))
        .map(|route| route.service)
        .collect();
    services.sort_unstable();
    services.dedup();
    services
}
