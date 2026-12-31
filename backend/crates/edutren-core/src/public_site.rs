//! Public pages per Host (navigation audit Phase 4, F-16…F-19).
//!
//! Public web pages (`/news`, `/admission`, `/repository`, `/journals`) carry
//! no token, so their workspace is read from the Host's domain binding that is
//! already `VERIFIED`. Data is only served when the owning module is active in that
//! workspace; otherwise the same 404 is returned for unknown Hosts and disabled
//! modules, so a tenant's module status does not leak.

use edutren_shared::{AppError, ModuleCode};
use uuid::Uuid;

use crate::registry::ScopeType;
use crate::state::AppState;

/// Modules that have a public web page, in site menu display order.
pub const PUBLIC_MODULES: [ModuleCode; 5] = [
    ModuleCode::Website,
    ModuleCode::Students,
    ModuleCode::Repository,
    ModuleCode::Journal,
    ModuleCode::Sign,
];

/// Workspace that owns the Host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublicTenant {
    pub scope_type: ScopeType,
    pub scope_id: Uuid,
}

pub fn scope_type_of(value: &str) -> Option<ScopeType> {
    match value {
        "FOUNDATION" => Some(ScopeType::Foundation),
        "INSTITUTION" => Some(ScopeType::Institution),
        _ => None,
    }
}

fn site_not_found() -> AppError {
    AppError::not_found(
        "PUBLIC_PAGE_NOT_FOUND",
        "Halaman publik ini tidak tersedia pada domain ini.",
    )
}

/// The Host's workspace without a module requirement; `None` when the Host is not bound to a domain.
pub async fn tenant_of_host(
    state: &AppState,
    host: &str,
) -> Result<Option<PublicTenant>, AppError> {
    let Some(binding) = crate::domains::resolve(state, host, "/").await? else {
        return Ok(None);
    };
    Ok(
        scope_type_of(&binding.scope_type).map(|scope_type| PublicTenant {
            scope_type,
            scope_id: binding.scope_id,
        }),
    )
}

/// The Host's workspace that has `module` enabled; a uniform 404 otherwise.
pub async fn tenant_for_host(
    state: &AppState,
    host: &str,
    module: ModuleCode,
) -> Result<PublicTenant, AppError> {
    let tenant = tenant_of_host(state, host)
        .await?
        .ok_or_else(site_not_found)?;
    if !state
        .modules
        .is_enabled(tenant.scope_type, tenant.scope_id, module)
        .await?
    {
        return Err(site_not_found());
    }
    Ok(tenant)
}

/// Public module codes active in the workspace, in [`PUBLIC_MODULES`] order.
pub async fn public_modules(
    state: &AppState,
    tenant: PublicTenant,
) -> Result<Vec<String>, AppError> {
    let enabled = state
        .modules
        .enabled_ids(tenant.scope_type, tenant.scope_id)
        .await?;
    Ok(PUBLIC_MODULES
        .iter()
        .filter(|module| enabled.contains(module.as_str()))
        .map(|module| module.as_str().to_string())
        .collect())
}

/// The workspace a guest sees at `host`: the one its domain belongs to, or the only workspace of
/// the installation when the address is not bound to any domain (K-67).
pub async fn guest_workspace(
    state: &AppState,
    host: &str,
) -> Result<Option<PublicTenant>, AppError> {
    let host = crate::domains::normalize_host(host);
    if !host.is_empty()
        && host.len() <= 253
        && let Some(tenant) = tenant_of_host(state, &host).await?
    {
        return Ok(Some(tenant));
    }
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let sole = crate::branding::sole_workspace(&mut tx).await?;
    tx.commit().await?;
    Ok(sole.map(|(scope_type, scope_id)| PublicTenant {
        scope_type,
        scope_id,
    }))
}

/// Institutions that take applications at `host` (id, code, name): those with the student module.
pub async fn admission_institutions(
    state: &AppState,
    host: &str,
) -> Result<Vec<(Uuid, String, String)>, AppError> {
    let Some(tenant) = guest_workspace(state, host).await? else {
        return Ok(Vec::new());
    };
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let rows = sqlx::query_as(
        "SELECT i.id, i.code, i.name FROM core_institutions i
         JOIN core_workspace_modules m
           ON m.scope_type = 'INSTITUTION' AND m.scope_id = i.id
          AND m.module_code = 'students' AND m.is_enabled
         WHERE i.deleted_at IS NULL
           AND (($1 = 'INSTITUTION' AND i.id = $2) OR ($1 = 'FOUNDATION' AND i.foundation_id = $2))
         ORDER BY i.name, i.id LIMIT 200",
    )
    .bind(tenant.scope_type.as_str())
    .bind(tenant.scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_type_hanya_dua_nilai() {
        assert_eq!(scope_type_of("FOUNDATION"), Some(ScopeType::Foundation));
        assert_eq!(scope_type_of("INSTITUTION"), Some(ScopeType::Institution));
        assert_eq!(scope_type_of("institution"), None);
        assert_eq!(scope_type_of("STUDENT"), None);
    }
}
