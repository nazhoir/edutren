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
