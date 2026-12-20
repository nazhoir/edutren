//! Halaman publik per Host (Fase 4 audit navigasi, F-16…F-19).
//!
//! Halaman publik web (`/news`, `/admission`, `/repository`, `/journals`) tidak
//! membawa token, jadi ruang kerjanya dibaca dari binding domain Host yang
//! sudah `VERIFIED`. Data hanya disajikan bila modul pemiliknya aktif pada ruang
//! kerja itu; selain itu 404 yang sama untuk Host tak dikenal maupun modul
//! nonaktif, supaya status modul tenant tidak bocor.

use edutren_shared::{AppError, ModuleCode};
use uuid::Uuid;

use crate::registry::ScopeType;
use crate::state::AppState;

/// Modul yang punya halaman publik di web, urut tampil di menu situs.
pub const PUBLIC_MODULES: [ModuleCode; 5] = [
    ModuleCode::Website,
    ModuleCode::Students,
    ModuleCode::Repository,
    ModuleCode::Journal,
    ModuleCode::Sign,
];

/// Ruang kerja pemilik Host.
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

/// Ruang kerja Host tanpa syarat modul; `None` bila Host tidak terikat domain.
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

/// Ruang kerja Host yang mengaktifkan `module`; 404 seragam bila tidak.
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

/// Kode modul publik yang aktif pada ruang kerja, urut [`PUBLIC_MODULES`].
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
