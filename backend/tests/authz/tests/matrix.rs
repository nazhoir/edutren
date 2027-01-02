//! Matrix-based authorization tests.
//!
//! Real tokens are signed with a test secret, decoded by the real
//! `AuthContext` extractor, then passed through `require_permission`. Expectations per role
//! are in one `CASES` table; every role must have at least one allowed permission
//! and one rejected permission.

use axum::{
    Router,
    body::Body,
    extract::State,
    http::{Request, StatusCode},
    middleware::{Next, from_fn_with_state},
    response::Response,
    routing::get,
};
use edutren_core::{
    config::{AppConfig, AppMode, ModulesMode},
    middleware::{AuthContext, ContextScopeType, JwtClaims},
    permissions::{Permission, require_permission},
    state::AppState,
};
use edutren_shared::AppError;
use jsonwebtoken::{EncodingKey, Header, encode};
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;
use uuid::Uuid;

const SECRET: &str = "test_secret_at_least_32_bytes_long_000";

fn test_state() -> AppState {
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect_lazy("postgres://edutren:edutren@127.0.0.1:1/edutren")
        .expect("URL database uji valid");
    AppState::new(
        pool,
        AppConfig {
            host: "127.0.0.1".to_string(),
            port: 0,
            env: "test".to_string(),
            mode: AppMode::Api,
            database_url: String::new(),
            migration_database_url: None,
            database_max_connections: 1,
            revalidate_sessions: false,
            jwt_access_secret: SECRET.to_string(),
            jwt_refresh_secret: SECRET.to_string(),
            module_identity_private_key: None,
            module_identity_public_key: None,
            jwt_access_ttl_secs: 900,
            jwt_refresh_ttl_days: 30,
            cors_allowed_origins: Vec::new(),
            trusted_proxies: Vec::new(),
            modules_mode: ModulesMode::Embedded,
            modules_dir: std::env::temp_dir(),
            private_storage_dir: std::env::temp_dir(),
            archive_signing_key: None,
            archive_public_key: None,
            module_port_base: 8100,
            module_socket_dir: None,
            module_artifact_base: None,
            module_artifact_public_key: None,
            module_artifact_keys: None,
            module_artifact_revoked_keys: None,
            module_db_secret: None,
            module_nodes: Default::default(),
            agent_socket: None,
            module_package_version: None,
            smtp_host: None,
            smtp_port: 587,
            smtp_username: None,
            smtp_password: None,
            smtp_from: "Edutren <no-reply@uji.local>".to_string(),
            push_url: String::new(),
            expo_access_token: None,
            scheduler_interval_secs: 30,
            scheduler_lease_secs: 300,
            proxy_secret: None,
            sso_issuer: "http://localhost:5173".to_string(),
            sso_signing_key: None,
            sso_key_id: None,
            sso_google_client_id: None,
            sso_google_client_secret: None,
            sso_microsoft_client_id: None,
            sso_microsoft_client_secret: None,
            sso_microsoft_tenant: "common".to_string(),
            sso_edutren_client_id: None,
            sso_edutren_client_secret: None,
            sso_upstream_base_url: None,
            google_api_base_url: None,
            payment_api_base_url: None,
            module_secret_key: None,
            license_public_key: None,
            license_issuer: None,
            license_activate_url: None,
            license_installation_id: None,
            public_app_url: None,
            license_dashboard_url: None,
            update: Default::default(),
        },
    )
}

async fn permission_guard(
    State(_): State<AppState>,
    auth: AuthContext,
    req: axum::extract::Request,
    next: Next,
) -> Result<Response, AppError> {
    let name = req.uri().path().trim_start_matches("/perm/");
    let permission: Permission = name.parse().expect("nama permission dikenal");
    require_permission(&auth, permission)?;
    Ok(next.run(req).await)
}

fn app() -> Router {
    let state = test_state();
    Router::new()
        .route("/perm/{permission}", get(|| async { "ok" }))
        .layer(from_fn_with_state(state.clone(), permission_guard))
        .with_state(state)
}

fn token(role: Option<&str>, ctx: Option<ContextScopeType>, superadmin: bool) -> String {
    let claims = JwtClaims {
        sub: Uuid::nil(),
        ctx_type: ctx,
        ctx_id: None,
        foundation_id: None,
        institution_id: None,
        role_code: role.map(str::to_string),
        is_superadmin: superadmin,
        token_version: 0,
        permissions: None,
        exp: 4_000_000_000,
        iat: 0,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(SECRET.as_bytes()),
    )
    .expect("token uji dapat ditandatangani")
}

async fn status(app: &Router, token: &str, permission: Permission) -> StatusCode {
    let request = Request::builder()
        .uri(format!("/perm/{}", permission.as_str()))
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .expect("request uji valid");
    app.clone()
        .oneshot(request)
        .await
        .expect("router uji berjalan")
        .status()
}

struct Case {
    label: &'static str,
    role: Option<&'static str>,
    ctx: Option<ContextScopeType>,
    superadmin: bool,
    allow: &'static [Permission],
    deny: &'static [Permission],
}

const CASES: &[Case] = &[
    Case {
        label: "ADMIN lembaga",
        role: Some("INSTITUTION_ADMIN"),
        ctx: Some(ContextScopeType::Institution),
        superadmin: false,
        allow: &[
            Permission::Manage,
            Permission::Approve,
            Permission::FinanceWrite,
            Permission::HrWrite,
            Permission::AcademicWrite,
            Permission::ContentPublish,
            Permission::CounselingWrite,
            Permission::SelfService,
        ],
        deny: &[Permission::PortalSelf],
    },
    Case {
        label: "bendahara",
        role: Some("TREASURER"),
        ctx: Some(ContextScopeType::Institution),
        superadmin: false,
        allow: &[
            Permission::FinanceRead,
            Permission::FinanceWrite,
            Permission::SelfService,
        ],
        deny: &[
            Permission::HrWrite,
            Permission::AcademicWrite,
            Permission::Manage,
            Permission::CounselingRead,
            Permission::ContentPublish,
        ],
    },
    Case {
        label: "SDM",
        role: Some("HR"),
        ctx: Some(ContextScopeType::Institution),
        superadmin: false,
        allow: &[
            Permission::HrRead,
            Permission::HrWrite,
            Permission::SelfService,
        ],
        deny: &[
            Permission::FinanceWrite,
            Permission::AcademicWrite,
            Permission::Manage,
            Permission::CounselingRead,
        ],
    },
    Case {
        label: "guru",
        role: Some("TEACHER"),
        ctx: Some(ContextScopeType::Institution),
        superadmin: false,
        allow: &[
            Permission::AcademicRead,
            Permission::AcademicWrite,
            Permission::SelfService,
        ],
        deny: &[
            Permission::FinanceWrite,
            Permission::HrWrite,
            Permission::Manage,
            Permission::Approve,
        ],
    },
    Case {
        label: "kasir",
        role: Some("KASIR"),
        ctx: Some(ContextScopeType::Institution),
        superadmin: false,
        allow: &[Permission::StoreSell, Permission::SelfService],
        deny: &[
            Permission::FinanceRead,
            Permission::FinanceWrite,
            Permission::HrWrite,
            Permission::AcademicWrite,
            Permission::Manage,
        ],
    },
    Case {
        label: "kepala sekolah",
        role: Some("HEAD"),
        ctx: Some(ContextScopeType::Institution),
        superadmin: false,
        allow: &[
            Permission::Approve,
            Permission::FinanceRead,
            Permission::HrRead,
            Permission::AcademicRead,
            Permission::SelfService,
        ],
        deny: &[
            Permission::FinanceWrite,
            Permission::HrWrite,
            Permission::Manage,
            Permission::ContentPublish,
        ],
    },
    Case {
        label: "guru BK",
        role: Some("COUNSELOR"),
        ctx: Some(ContextScopeType::Institution),
        superadmin: false,
        allow: &[
            Permission::CounselingRead,
            Permission::CounselingWrite,
            Permission::AcademicRead,
            Permission::SelfService,
        ],
        deny: &[
            Permission::FinanceWrite,
            Permission::HrWrite,
            Permission::Manage,
            Permission::ContentPublish,
            Permission::Approve,
        ],
    },
    Case {
        label: "wali",
        role: Some("GUARDIAN"),
        ctx: Some(ContextScopeType::Guardian),
        superadmin: false,
        allow: &[Permission::PortalSelf, Permission::SelfService],
        deny: &[
            Permission::FinanceRead,
            Permission::AcademicRead,
            Permission::HrRead,
            Permission::Manage,
            Permission::CounselingRead,
        ],
    },
    Case {
        label: "siswa",
        role: Some("STUDENT"),
        ctx: Some(ContextScopeType::Student),
        superadmin: false,
        allow: &[Permission::PortalSelf, Permission::SelfService],
        deny: &[
            Permission::AcademicWrite,
            Permission::FinanceWrite,
            Permission::Manage,
            Permission::CounselingRead,
        ],
    },
    Case {
        label: "konteks wali tanpa role",
        role: None,
        ctx: Some(ContextScopeType::Guardian),
        superadmin: false,
        allow: &[],
        deny: &[
            Permission::PortalSelf,
            Permission::AcademicRead,
            Permission::SelfService,
        ],
    },
    Case {
        label: "pendaftar PPDB",
        role: Some("PPDB_APPLICANT"),
        ctx: None,
        superadmin: false,
        allow: &[],
        deny: &[
            Permission::PortalSelf,
            Permission::SelfService,
            Permission::AcademicRead,
            Permission::FinanceRead,
        ],
    },
    Case {
        label: "admin global",
        role: None,
        ctx: Some(ContextScopeType::Foundation),
        superadmin: true,
        allow: &[
            Permission::Manage,
            Permission::FinanceWrite,
            Permission::HrWrite,
            Permission::AcademicWrite,
            Permission::ContentPublish,
            Permission::SelfService,
        ],
        deny: &[],
    },
];

#[tokio::test]
async fn role_matrix_is_enforced() {
    let app = app();
    for case in CASES {
        let token = token(case.role, case.ctx, case.superadmin);
        for permission in case.allow {
            assert_eq!(
                status(&app, &token, *permission).await,
                StatusCode::OK,
                "{} harus boleh {}",
                case.label,
                permission.as_str()
            );
        }
        for permission in case.deny {
            assert_eq!(
                status(&app, &token, *permission).await,
                StatusCode::FORBIDDEN,
                "{} harus ditolak {}",
                case.label,
                permission.as_str()
            );
        }
    }
}

#[test]
fn every_case_expects_both_outcomes() {
    for case in CASES {
        if case.superadmin {
            assert!(!case.allow.is_empty(), "{} tanpa harapan izin", case.label);
            continue;
        }
        assert!(!case.deny.is_empty(), "{} tanpa harapan tolak", case.label);
    }
}

#[tokio::test]
async fn missing_token_is_unauthorized() {
    let request = Request::builder()
        .uri("/perm/PORTAL_SELF")
        .body(Body::empty())
        .expect("request uji valid");
    let status = app()
        .oneshot(request)
        .await
        .expect("router uji berjalan")
        .status();
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
