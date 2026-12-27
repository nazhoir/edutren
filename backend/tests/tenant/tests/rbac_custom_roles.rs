//! Custom roles: permissions go into the token (`resolve_role_permissions`) and their code may
//! be assigned in `/users` (`ensure_role_available`). Needs a real database; skipped
//! when `DATABASE_URL` is not set.
mod common;

use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform, ContextScopeType};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_identity::auth::{
    ContextMembershipDto, ensure_role_available, resolve_role_permissions,
};
use sqlx::PgPool;
use uuid::Uuid;

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

fn admin(scope: Uuid) -> AuthContext {
    AuthContext {
        user_id: Uuid::now_v7(),
        ctx_type: Some(ContextScopeType::Institution),
        ctx_id: Some(scope),
        foundation_id: None,
        institution_id: Some(scope),
        role_code: Some("INSTITUTION_ADMIN".to_string()),
        permissions: None,
        is_superadmin: false,
        token_version: 0,
        client_platform: ClientPlatform::Web,
        brand_app_id: None,
        client_ip: None,
        user_agent: None,
    }
}

fn context(scope: Uuid, role: &str) -> ContextMembershipDto {
    ContextMembershipDto {
        id: Uuid::now_v7(),
        scope_type: "INSTITUTION".to_string(),
        foundation_id: None,
        institution_id: Some(scope),
        workspace_name: "Lembaga Uji RBAC".to_string(),
        institution_category: Some("FORMAL".to_string()),
        governance_mode: Some("STANDALONE".to_string()),
        role_code: role.to_string(),
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji peran kustom dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let state = AppState::new(
        pool.clone(),
        AppConfig::from_env().expect("konfigurasi uji"),
    );
    Some((state, pool))
}

/// An institution + the custom role `AUDITOR_INTERNAL` with academic read permission.
async fn seed(pool: &PgPool) -> (Uuid, String) {
    let scope = Uuid::now_v7();
    let code = format!("AUDITOR{}", &scope.simple().to_string()[24..]);
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Uji RBAC')",
        )
        .bind(scope)
        .bind(format!("UJI{}", &scope.simple().to_string()[24..]))
        .execute(pool)
        .await
        .expect("lembaga uji");
        let role_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO core_custom_roles (id, scope_type, scope_id, code, label, is_active)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Auditor Internal', TRUE)",
        )
        .bind(role_id)
        .bind(scope)
        .bind(&code)
        .execute(pool)
        .await
        .expect("peran kustom uji");
        sqlx::query(
            "INSERT INTO core_custom_role_permissions
                 (id, scope_type, scope_id, role_id, permission)
             VALUES ($1, 'INSTITUTION', $2, $3, 'ACADEMIC_READ')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .bind(role_id)
        .execute(pool)
        .await
        .expect("izin peran kustom uji");
    })
    .await;
    (scope, code)
}

#[tokio::test]
async fn izin_peran_kustom_dibaca_dari_database() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope, role) = seed(&pool).await;

    let permissions = resolve_role_permissions(&state, &context(scope, &role))
        .await
        .expect("resolusi izin");
    assert_eq!(permissions, vec!["ACADEMIC_READ".to_string()]);

    // Built-in roles still use the static catalog.
    let teacher = resolve_role_permissions(&state, &context(scope, "TEACHER"))
        .await
        .expect("resolusi izin bawaan");
    assert!(teacher.contains(&"ACADEMIC_READ".to_string()));
    assert!(!teacher.contains(&"MANAGE".to_string()));
}

#[tokio::test]
async fn peran_kustom_boleh_ditugaskan_di_ruang_kerja() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope, role) = seed(&pool).await;
    let auth = admin(scope);

    ensure_role_available(&state, &auth, &role)
        .await
        .expect("peran kustom aktif harus diterima");

    assert!(matches!(
        ensure_role_available(&state, &auth, "TIDAK_ADA_PERAN").await,
        Err(edutren_shared::AppError::BadRequest {
            code: "ROLE_UNAVAILABLE",
            ..
        })
    ));

    // Built-in roles are still subject to active modules (`academic` is not installed yet).
    assert!(matches!(
        ensure_role_available(&state, &auth, "TEACHER").await,
        Err(edutren_shared::AppError::BadRequest {
            code: "ROLE_UNAVAILABLE",
            ..
        })
    ));
}
