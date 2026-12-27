//! One account may hold several roles in the same workspace:
//! adding a role does not replace other roles, changing one assignment does not
//! delete other assignments, and removing a role only ends one assignment.
//! Needs a real database; skipped when `DATABASE_URL` is not set.
mod common;

use axum::Json;
use axum::extract::{Path, State};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform, ContextScopeType};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_identity::auth::{
    UpdateRoleRequest, add_membership_role, remove_membership, update_membership_role,
};
use edutren_shared::AppError;
use sqlx::PgPool;
use uuid::Uuid;

/// NIK must be 16 digits (`chk_core_users_nik_format`).
fn nik16(prefix: u8, id: Uuid) -> String {
    // The last digits come from UUIDv7 random bits; the first digits are only a millisecond timestamp,
    // so two UUIDs created close together could produce the same NIK.
    let digits = id.as_u128().to_string();
    format!("{prefix}{}", &digits[digits.len() - 15..])
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

struct Fixture {
    foundation: Uuid,
    scope: Uuid,
    admin: Uuid,
    member: Uuid,
    admin_membership: Uuid,
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji peran ganda dilewati: DATABASE_URL tidak di-set");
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

fn admin(foundation: Uuid, scope: Uuid, user_id: Uuid) -> AuthContext {
    AuthContext {
        user_id,
        ctx_type: Some(ContextScopeType::Institution),
        ctx_id: Some(scope),
        foundation_id: Some(foundation),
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

async fn seed(pool: &PgPool) -> Fixture {
    let foundation = Uuid::now_v7();
    let scope = Uuid::now_v7();
    let suffix = &scope.simple().to_string()[24..];
    let admin = Uuid::now_v7();
    let member = Uuid::now_v7();
    let admin_membership = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_foundations (id, code, name) VALUES ($1, $2, 'Yayasan Uji Peran Ganda')",
        )
        .bind(foundation)
        .bind(format!("UJIROLEF{suffix}"))
        .execute(pool)
        .await
        .expect("yayasan uji");
        sqlx::query(
            "INSERT INTO core_institutions (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, $2, 'MANAGED', 'FORMAL', $3, 'Lembaga Uji Peran Ganda')",
        )
        .bind(scope)
        .bind(foundation)
        .bind(format!("UJIROLE{suffix}"))
        .execute(pool)
        .await
        .expect("lembaga uji");
        // Built-in roles can only be used when their module is active in the workspace.
        for module in [
            edutren_shared::ModuleCode::Academic.as_str(),
            edutren_shared::ModuleCode::Employees.as_str(),
        ] {
            sqlx::query(
                "INSERT INTO core_workspace_modules
                     (id, scope_type, scope_id, module_code, is_enabled)
                 VALUES ($1, 'INSTITUTION', $2, $3, TRUE)",
            )
            .bind(Uuid::now_v7())
            .bind(scope)
            .bind(module)
            .execute(pool)
            .await
            .expect("modul aktif uji");
        }
        for (id, email, name, nik, membership) in [
            (
                admin,
                format!("admin.{suffix}@uji.test"),
                "Admin Uji",
                nik16(7, admin),
                admin_membership,
            ),
            (
                member,
                format!("anggota.{suffix}@uji.test"),
                "Anggota Uji",
                nik16(8, member),
                Uuid::now_v7(),
            ),
        ] {
            sqlx::query(
                "INSERT INTO core_users (id, email, full_name, password_hash, nik, is_active)
                 VALUES ($1, $2, $3, 'x', $4, TRUE)",
            )
            .bind(id)
            .bind(email)
            .bind(name)
            .bind(nik)
            .execute(pool)
            .await
            .expect("pengguna uji");
            sqlx::query(
                "INSERT INTO core_context_memberships
                     (id, user_id, scope_type, foundation_id, institution_id, role_code)
                 VALUES ($1, $2, 'INSTITUTION', $3, $4, 'INSTITUTION_ADMIN')",
            )
            .bind(membership)
            .bind(id)
            .bind(foundation)
            .bind(scope)
            .execute(pool)
            .await
            .expect("penugasan uji");
        }
    })
    .await;
    Fixture {
        foundation,
        scope,
        admin,
        member,
        admin_membership,
    }
}

async fn active_roles(pool: &PgPool, user_id: Uuid) -> Vec<String> {
    tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT role_code FROM core_context_memberships
             WHERE user_id = $1 AND is_active = TRUE ORDER BY role_code",
        )
        .bind(user_id)
        .fetch_all(pool)
        .await
        .expect("peran aktif")
    })
    .await
}

async fn membership_of(pool: &PgPool, user_id: Uuid, role: &str) -> Uuid {
    tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT id FROM core_context_memberships
             WHERE user_id = $1 AND role_code = $2 AND is_active = TRUE",
        )
        .bind(user_id)
        .bind(role)
        .fetch_one(pool)
        .await
        .expect("penugasan peran")
    })
    .await
}

async fn cleanup(pool: &PgPool, fixture: &Fixture) {
    tenant::scope(bypass(), async {
        // `core_audit_logs` is append-only (NFR-INT-04): audit rows are intentionally left,
        // without an FK to the institution so the cleanup below still runs.
        let _ = sqlx::query("DELETE FROM core_audit_logs WHERE institution_id = $1")
            .bind(fixture.scope)
            .execute(pool)
            .await;
        sqlx::query("DELETE FROM core_context_memberships WHERE institution_id = $1")
            .bind(fixture.scope)
            .execute(pool)
            .await
            .expect("bersihkan penugasan");
        sqlx::query(
            "DELETE FROM core_workspace_modules WHERE scope_type = 'INSTITUTION' AND scope_id = $1",
        )
        .bind(fixture.scope)
        .execute(pool)
        .await
        .expect("bersihkan modul");
        sqlx::query("DELETE FROM core_users WHERE id = ANY($1)")
            .bind(vec![fixture.admin, fixture.member])
            .execute(pool)
            .await
            .expect("bersihkan pengguna");
        sqlx::query("DELETE FROM core_institutions WHERE id = $1")
            .bind(fixture.scope)
            .execute(pool)
            .await
            .expect("bersihkan lembaga");
        sqlx::query("DELETE FROM core_foundations WHERE id = $1")
            .bind(fixture.foundation)
            .execute(pool)
            .await
            .expect("bersihkan yayasan");
    })
    .await;
}

#[tokio::test]
async fn menambah_peran_tidak_mengganti_peran_lain() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fixture = seed(&pool).await;
    let auth = admin(fixture.foundation, fixture.scope, fixture.admin);
    let ctx = TenantContext {
        institution_id: Some(fixture.scope),
        ..TenantContext::default()
    };

    tenant::scope(ctx, async {
        let (status, Json(body)) = add_membership_role(
            State(state.clone()),
            auth.clone(),
            Path(fixture.member),
            Json(UpdateRoleRequest {
                role_code: "STAFF".to_string(),
            }),
        )
        .await
        .expect("tambah peran staf");
        assert_eq!(status, axum::http::StatusCode::CREATED);
        assert_eq!(body.data.role_code, "STAFF");
        assert_eq!(
            active_roles(&pool, fixture.member).await,
            vec!["INSTITUTION_ADMIN".to_string(), "STAFF".to_string()]
        );

        // A role already held is rejected, not duplicated.
        let duplicate = add_membership_role(
            State(state.clone()),
            auth.clone(),
            Path(fixture.member),
            Json(UpdateRoleRequest {
                role_code: "STAFF".to_string(),
            }),
        )
        .await;
        assert!(matches!(
            duplicate,
            Err(AppError::Conflict {
                code: "ROLE_ALREADY_ASSIGNED",
                ..
            })
        ));

        // Changing one assignment (STAFF → TEACHER) does not touch other roles.
        let staff_membership = membership_of(&pool, fixture.member, "STAFF").await;
        let Json(updated) = update_membership_role(
            State(state.clone()),
            auth.clone(),
            Path(staff_membership),
            Json(UpdateRoleRequest {
                role_code: "TEACHER".to_string(),
            }),
        )
        .await
        .expect("ubah peran staf");
        assert_eq!(updated.data.role_code, "TEACHER");
        // Every role change is recorded in the append-only audit.
        let audited: bool = tenant::scope(bypass(), async {
            sqlx::query_scalar(
                "SELECT EXISTS(
                     SELECT 1 FROM core_audit_logs
                     WHERE entity_id = $1 AND action = 'MEMBERSHIP_ROLE_CHANGED'
                 )",
            )
            .bind(staff_membership)
            .fetch_one(&pool)
            .await
            .expect("audit perubahan peran")
        })
        .await;
        assert!(audited, "perubahan peran wajib teraudit");
        assert_eq!(
            active_roles(&pool, fixture.member).await,
            vec!["INSTITUTION_ADMIN".to_string(), "TEACHER".to_string()]
        );

        // Changing to a role already held is also rejected.
        let teacher_membership = membership_of(&pool, fixture.member, "TEACHER").await;
        let duplicate = update_membership_role(
            State(state.clone()),
            auth.clone(),
            Path(teacher_membership),
            Json(UpdateRoleRequest {
                role_code: "INSTITUTION_ADMIN".to_string(),
            }),
        )
        .await;
        assert!(matches!(
            duplicate,
            Err(AppError::Conflict {
                code: "ROLE_ALREADY_ASSIGNED",
                ..
            })
        ));

        // Removing one role only ends that assignment.
        sqlx::query("UPDATE core_context_memberships SET role_code = 'STAFF' WHERE id = $1")
            .bind(teacher_membership)
            .execute(&pool)
            .await
            .expect("siapkan peran staf");
        let Json(removed) =
            remove_membership(State(state.clone()), auth.clone(), Path(teacher_membership))
                .await
                .expect("lepas peran staf");
        assert_eq!(removed.data["deleted"], serde_json::json!(true));
        assert_eq!(
            active_roles(&pool, fixture.member).await,
            vec!["INSTITUTION_ADMIN".to_string()]
        );

        // An admin cannot remove their own role.
        let self_remove = remove_membership(
            State(state.clone()),
            auth.clone(),
            Path(fixture.admin_membership),
        )
        .await;
        assert!(matches!(
            self_remove,
            Err(AppError::BadRequest {
                code: "CANNOT_REMOVE_SELF",
                ..
            })
        ));
    })
    .await;

    cleanup(&pool, &fixture).await;
}

#[tokio::test]
async fn peran_hanya_untuk_anggota_ruang_kerja() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fixture = seed(&pool).await;
    let stranger = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash, nik, is_active)
             VALUES ($1, $2, 'Orang Luar', 'x', $3, TRUE)",
        )
        .bind(stranger)
        .bind(format!("luar.{stranger}@uji.test"))
        .bind(nik16(9, stranger))
        .execute(&pool)
        .await
        .expect("pengguna luar");
    })
    .await;

    let auth = admin(fixture.foundation, fixture.scope, fixture.admin);
    let ctx = TenantContext {
        institution_id: Some(fixture.scope),
        ..TenantContext::default()
    };
    let result = tenant::scope(ctx, async {
        add_membership_role(
            State(state.clone()),
            auth,
            Path(stranger),
            Json(UpdateRoleRequest {
                role_code: "STAFF".to_string(),
            }),
        )
        .await
    })
    .await;
    assert!(matches!(
        result,
        Err(AppError::NotFound {
            code: "USER_NOT_IN_WORKSPACE",
            ..
        })
    ));

    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM core_users WHERE id = $1")
            .bind(stranger)
            .execute(&pool)
            .await
            .expect("bersihkan pengguna luar");
    })
    .await;
    cleanup(&pool, &fixture).await;
}

async fn token_version(pool: &PgPool, user_id: Uuid) -> i64 {
    tenant::scope(bypass(), async {
        sqlx::query_scalar("SELECT token_version FROM core_users WHERE id = $1")
            .bind(user_id)
            .fetch_one(pool)
            .await
            .expect("versi token")
    })
    .await
}

/// Member access token (the role is in the token) used on `AuthContext` routes.
async fn probe_status(state: &AppState, fixture: &Fixture, version: i64) -> (u16, String) {
    use axum::{Router, body::Body, http::Request, routing::get};
    use edutren_core::middleware::JwtClaims;
    use jsonwebtoken::{EncodingKey, Header, encode};
    use tower::ServiceExt;

    let claims = JwtClaims {
        sub: fixture.member,
        ctx_type: None,
        ctx_id: None,
        foundation_id: Some(fixture.foundation),
        institution_id: Some(fixture.scope),
        role_code: Some("STAFF".into()),
        is_superadmin: false,
        token_version: version,
        permissions: None,
        exp: 4_000_000_000,
        iat: 0,
    };
    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
    )
    .expect("token uji");
    let app = Router::new()
        .route(
            "/probe",
            get(|_auth: AuthContext| async { axum::http::StatusCode::NO_CONTENT }),
        )
        .with_state(state.clone());
    let response = app
        .oneshot(
            Request::builder()
                .uri("/probe")
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("router uji");
    let status = response.status().as_u16();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

/// F1.08: the role is in the 15-minute access token. Changing or revoking a member's role
/// bumps `token_version` so old tokens are rejected immediately, without waiting for expiry.
#[tokio::test]
async fn ubah_dan_cabut_peran_mencabut_token_akses_lama() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    assert!(
        state.config.revalidate_sessions,
        "uji butuh revalidasi sesi"
    );
    let fixture = seed(&pool).await;
    let auth = admin(fixture.foundation, fixture.scope, fixture.admin);
    let ctx = TenantContext {
        institution_id: Some(fixture.scope),
        ..TenantContext::default()
    };

    tenant::scope(ctx, async {
        let _ = add_membership_role(
            State(state.clone()),
            auth.clone(),
            Path(fixture.member),
            Json(UpdateRoleRequest {
                role_code: "STAFF".to_string(),
            }),
        )
        .await
        .expect("tambah peran staf");
        let before = token_version(&pool, fixture.member).await;
        let (status, body) = probe_status(&state, &fixture, before).await;
        assert_eq!(status, 204, "token berlaku sebelum perubahan: {body}");

        // Change the role → the old-version token is rejected.
        let staff_membership = membership_of(&pool, fixture.member, "STAFF").await;
        let _ = update_membership_role(
            State(state.clone()),
            auth.clone(),
            Path(staff_membership),
            Json(UpdateRoleRequest {
                role_code: "TEACHER".to_string(),
            }),
        )
        .await
        .expect("ubah peran staf");
        let after_change = token_version(&pool, fixture.member).await;
        assert_eq!(after_change, before + 1);
        let (status, body) = probe_status(&state, &fixture, before).await;
        assert_eq!(status, 401, "{body}");
        assert!(body.contains("TOKEN_REVOKED"), "{body}");
        let (status, body) = probe_status(&state, &fixture, after_change).await;
        assert_eq!(status, 204, "token baru berlaku: {body}");

        // Revoke the role → the previous-version token is rejected too.
        let teacher_membership = membership_of(&pool, fixture.member, "TEACHER").await;
        let _ = remove_membership(State(state.clone()), auth.clone(), Path(teacher_membership))
            .await
            .expect("lepas peran guru");
        assert_eq!(token_version(&pool, fixture.member).await, after_change + 1);
        let (status, body) = probe_status(&state, &fixture, after_change).await;
        assert_eq!(status, 401, "{body}");
        assert!(body.contains("TOKEN_REVOKED"), "{body}");
    })
    .await;

    cleanup(&pool, &fixture).await;
}
