use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use postren_shared::{ApiResponse, AppError, ModuleCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{middleware::AuthContext, state::AppState};

#[derive(Debug, Serialize, ToSchema)]
pub struct ModuleDomainDto {
    pub module_code: ModuleCode,
    pub subdomain: String,
    pub hostname: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DomainSettingsDto {
    pub configured: bool,
    /// `SINGLE` (satu domain untuk semua modul) atau `SUBDOMAIN`.
    pub mode: String,
    /// Domain utama (mode `SINGLE`) atau domain dasar (mode `SUBDOMAIN`).
    pub hostname: String,
    pub modules: Vec<ModuleDomainDto>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ModuleDomainEntry {
    pub module_code: String,
    /// Label subdomain tanpa titik, mis. `akademik`.
    pub subdomain: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateDomainRequest {
    /// `SINGLE` atau `SUBDOMAIN`.
    pub mode: String,
    /// Domain aplikasi (SINGLE) atau domain dasar (SUBDOMAIN), tanpa skema.
    pub domain: String,
    #[serde(default)]
    pub modules: Vec<ModuleDomainEntry>,
}

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/domains",
        get(get_domain_settings).put(update_domain_settings),
    )
}

/// Dipanggil halaman login (tanpa sesi) untuk mengetahui cakupan cookie sesi
/// saat modul dibuka dari subdomain masing-masing.
pub fn public_router() -> Router<AppState> {
    Router::new().route("/domain-cookie", get(public_cookie_domain))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CookieDomainQuery {
    pub host: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CookieDomainDto {
    /// Contoh `.sekolah.sch.id`; null berarti cookie host-only.
    pub cookie_domain: Option<String>,
}

#[utoipa::path(
    get,
    path = "/api/v1/public/domain-cookie",
    tag = "Domains",
    params(("host" = String, Query, description = "Hostname halaman yang sedang dibuka")),
    responses((status = 200, body = ApiResponse<CookieDomainDto>))
)]
pub async fn public_cookie_domain(
    State(state): State<AppState>,
    Query(query): Query<CookieDomainQuery>,
) -> Result<Json<ApiResponse<CookieDomainDto>>, AppError> {
    let host = query
        .host
        .trim()
        .trim_end_matches('.')
        .split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let none = ApiResponse::new(CookieDomainDto {
        cookie_domain: None,
    });
    if host.is_empty() || host.len() > 253 {
        return Ok(Json(none));
    }

    let scope: Option<(String, Uuid)> = sqlx::query_as(
        "SELECT scope_type, scope_id FROM core_workspace_domains WHERE hostname = $1 LIMIT 1",
    )
    .bind(&host)
    .fetch_optional(&state.pool)
    .await?;
    let Some((scope_type, scope_id)) = scope else {
        return Ok(Json(none));
    };

    // Mode subdomain = ada baris modul; tanpa modul, cookie cukup host-only.
    let main_and_mode: Option<(String, bool)> = sqlx::query_as(
        "SELECT main.hostname, EXISTS( \
             SELECT 1 FROM core_workspace_domains module \
             WHERE module.scope_type = main.scope_type AND module.scope_id = main.scope_id \
               AND module.module_code IS NOT NULL \
         ) FROM core_workspace_domains main \
         WHERE main.scope_type = $1 AND main.scope_id = $2 AND main.module_code IS NULL \
         LIMIT 1",
    )
    .bind(&scope_type)
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;

    let cookie_domain = main_and_mode.and_then(|(base, has_modules)| {
        let belongs = host == base || host.ends_with(&format!(".{base}"));
        (has_modules && belongs).then(|| format!(".{base}"))
    });

    Ok(Json(ApiResponse::new(CookieDomainDto { cookie_domain })))
}

#[utoipa::path(
    get,
    path = "/api/v1/domains",
    tag = "Domains",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<DomainSettingsDto>))
)]
pub async fn get_domain_settings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<DomainSettingsDto>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;

    let rows: Vec<(Option<String>, Option<String>, String)> = sqlx::query_as(
        "SELECT module_code, subdomain, hostname FROM core_workspace_domains \
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY module_code NULLS FIRST",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;

    let main = rows.iter().find(|(code, _, _)| code.is_none());
    let modules: Vec<ModuleDomainDto> = rows
        .iter()
        .filter_map(|(code, subdomain, hostname)| {
            let code = code.as_deref()?;
            Some(ModuleDomainDto {
                module_code: ModuleCode::parse(code)?,
                subdomain: subdomain.clone().unwrap_or_default(),
                hostname: hostname.clone(),
            })
        })
        .collect();

    let mode = if modules.is_empty() {
        "SINGLE"
    } else {
        "SUBDOMAIN"
    };
    Ok(Json(ApiResponse::new(DomainSettingsDto {
        configured: main.is_some(),
        mode: mode.to_string(),
        hostname: main.map(|(_, _, host)| host.clone()).unwrap_or_default(),
        modules,
    })))
}

#[utoipa::path(
    put,
    path = "/api/v1/domains",
    tag = "Domains",
    security(("bearer_auth" = [])),
    request_body = UpdateDomainRequest,
    responses((status = 200, body = ApiResponse<DomainSettingsDto>))
)]
pub async fn update_domain_settings(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(payload): Json<UpdateDomainRequest>,
) -> Result<Json<ApiResponse<DomainSettingsDto>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;

    let mode = payload.mode.trim().to_ascii_uppercase();
    if mode != "SINGLE" && mode != "SUBDOMAIN" {
        return Err(AppError::bad_request(
            "DOMAIN_MODE_INVALID",
            "Mode domain harus SINGLE atau SUBDOMAIN.",
        ));
    }
    let base = normalize_domain(&payload.domain)?;

    let mut modules: HashMap<ModuleCode, String> = HashMap::new();
    if mode == "SUBDOMAIN" {
        for entry in &payload.modules {
            let code = ModuleCode::parse(entry.module_code.trim()).ok_or_else(|| {
                AppError::bad_request(
                    "MODULE_NOT_FOUND",
                    format!("Modul '{}' tidak dikenali.", entry.module_code),
                )
            })?;
            let label = normalize_label(&entry.subdomain)?;
            if modules.insert(code, label).is_some() {
                return Err(AppError::bad_request(
                    "DOMAIN_DUPLICATE_MODULE",
                    format!("Modul {} didaftarkan lebih dari sekali.", entry.module_code),
                ));
            }
        }
    }

    // Mode SINGLE memakai domain penuh; SUBDOMAIN memakai domain dasar + label modul.
    let main_hostname = base.clone();
    let mut hosts: Vec<(Option<ModuleCode>, Option<String>, String)> =
        vec![(None, None, main_hostname.clone())];
    let mut seen = HashMap::from([(main_hostname.clone(), "domain utama".to_string())]);
    for (code, label) in &modules {
        let hostname = format!("{label}.{base}");
        if let Some(previous) = seen.insert(hostname.clone(), code.as_str().to_string()) {
            return Err(AppError::bad_request(
                "DOMAIN_DUPLICATE_HOST",
                format!("Hostname {hostname} dipakai oleh {previous}."),
            ));
        }
        hosts.push((Some(*code), Some(label.clone()), hostname));
    }

    let hostnames: Vec<String> = hosts.iter().map(|(_, _, host)| host.clone()).collect();
    let conflict: Option<String> = sqlx::query_scalar(
        "SELECT hostname FROM core_workspace_domains \
         WHERE hostname = ANY($1) AND NOT (scope_type = $2 AND scope_id = $3) LIMIT 1",
    )
    .bind(&hostnames)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    if let Some(hostname) = conflict {
        return Err(AppError::conflict(
            "DOMAIN_ALREADY_USED",
            None,
            format!("Domain {hostname} sudah dipakai ruang kerja lain."),
        ));
    }

    let mut tx = state.pool.begin().await?;
    sqlx::query("DELETE FROM core_workspace_domains WHERE scope_type = $1 AND scope_id = $2")
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    for (code, subdomain, hostname) in &hosts {
        sqlx::query(
            "INSERT INTO core_workspace_domains \
             (id, scope_type, scope_id, module_code, subdomain, hostname) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(code.map(|c| c.as_str()))
        .bind(subdomain)
        .bind(hostname)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    let mut modules: Vec<ModuleDomainDto> = hosts
        .into_iter()
        .filter_map(|(code, subdomain, hostname)| {
            Some(ModuleDomainDto {
                module_code: code?,
                subdomain: subdomain?,
                hostname,
            })
        })
        .collect();
    modules.sort_by_key(|m| m.module_code.as_str());

    Ok(Json(ApiResponse::new(DomainSettingsDto {
        configured: true,
        mode,
        hostname: main_hostname,
        modules,
    })))
}

fn ensure_admin(auth: &AuthContext) -> Result<(), AppError> {
    let allowed = auth.is_superadmin
        || auth
            .role_code
            .as_deref()
            .is_some_and(|role| role.contains("ADMIN"));
    if allowed {
        Ok(())
    } else {
        Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            None,
            "Hanya Admin ruang kerja atau Superadmin yang dapat mengatur domain aplikasi.",
        ))
    }
}

/// Domain tanpa skema, garis miring, port, atau spasi. `localhost` diizinkan
/// untuk pemasangan mandiri di jaringan lokal.
fn normalize_domain(input: &str) -> Result<String, AppError> {
    let value = input.trim().trim_end_matches('.').to_ascii_lowercase();
    if value.is_empty() {
        return Err(AppError::bad_request(
            "DOMAIN_INVALID",
            "Domain wajib diisi.",
        ));
    }
    if value.len() > 253
        || value.contains("://")
        || value.contains('/')
        || value.contains(':')
        || value.contains(' ')
    {
        return Err(AppError::bad_request(
            "DOMAIN_INVALID",
            "Tulis domain tanpa http://, garis miring, port, atau spasi.",
        ));
    }
    if value != "localhost" && !value.contains('.') {
        return Err(AppError::bad_request(
            "DOMAIN_INVALID",
            "Domain harus memuat titik, mis. erp.sekolah.sch.id.",
        ));
    }
    for label in value.split('.') {
        validate_label(label)?;
    }
    Ok(value)
}

fn normalize_label(input: &str) -> Result<String, AppError> {
    let value = input.trim().to_ascii_lowercase();
    validate_label(&value)?;
    Ok(value)
}

fn validate_label(label: &str) -> Result<(), AppError> {
    let valid = !label.is_empty()
        && label.len() <= 63
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if valid {
        Ok(())
    } else {
        Err(AppError::bad_request(
            "DOMAIN_INVALID",
            format!("Bagian domain '{label}' hanya boleh huruf, angka, dan tanda hubung."),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_rejects_domains() {
        assert_eq!(
            normalize_domain(" ERP.Sekolah.sch.id. ").unwrap(),
            "erp.sekolah.sch.id"
        );
        assert_eq!(normalize_domain("localhost").unwrap(), "localhost");
        assert!(normalize_domain("https://erp.sekolah.sch.id").is_err());
        assert!(normalize_domain("erp.sekolah.sch.id:8080").is_err());
        assert!(normalize_domain("sekolah").is_err());
        assert!(normalize_domain("-erp.sekolah.sch.id").is_err());
    }

    #[test]
    fn validates_single_subdomain_label() {
        assert_eq!(normalize_label("akademik").unwrap(), "akademik");
        assert!(normalize_label("akademik.sch.id").is_err());
        assert!(normalize_label("akademik_1").is_err());
    }
}
