//! Jalur HTTP kebijakan approval CRUD generik: `202` saat ditahan, lalu perubahan
//! diterapkan setelah permintaan disetujui. Database sungguhan; dilewati tanpa
//! `DATABASE_URL`.
mod common;

use std::net::SocketAddr;

use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, Request, State},
    http::StatusCode,
    middleware::{Next, from_fn_with_state},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, JwtClaims, RouteAudience, module_guard, tenant_scope};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::ModuleCode;
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji approval HTTP dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    let state = AppState::new(pool.clone(), config);
    Some((state, pool))
}

/// Router inti `/rows` + guard modul akademik, seperti gateway nyata.
fn app(state: &AppState) -> Router {
    Router::new()
        .nest(
            "/api/v1/rows",
            edutren_core::generic_crud::router().layer(from_fn_with_state(
                state.clone(),
                |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                    module_guard(
                        State(s),
                        auth,
                        RouteAudience::Staff,
                        ModuleCode::Academic,
                        req,
                        next,
                    )
                },
            )),
        )
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone())
}

fn token(state: &AppState, user: Uuid, scope: Uuid, role: &str) -> String {
    let claims = JwtClaims {
        sub: user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(scope),
        role_code: Some(role.into()),
        is_superadmin: false,
        token_version: 0,
        permissions: None,
        exp: 4_000_000_000,
        iat: 0,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
    )
    .expect("token uji")
}

async fn call(
    app: &Router,
    token: &str,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json");
    if body.is_some() {
        builder = builder.header("idempotency-key", Uuid::now_v7().to_string());
    }
    let request = builder
        .body(body.map_or_else(Body::empty, |value| Body::from(value.to_string())))
        .expect("request uji");
    let mut request = request;
    request.extensions_mut().insert(ConnectInfo(
        "203.0.113.7:40000".parse::<SocketAddr>().unwrap(),
    ));
    let response = app.clone().oneshot(request).await.expect("router uji");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

struct Fixture {
    scope: Uuid,
    room: Uuid,
    requester: Uuid,
    approver: Uuid,
}

async fn seed(pool: &PgPool) -> Fixture {
    let scope = Uuid::now_v7();
    let room = Uuid::now_v7();
    let requester = Uuid::now_v7();
    let approver = Uuid::now_v7();
    let code = format!("UJI{}", &scope.simple().to_string()[24..]);
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Uji Approval')",
        )
        .bind(scope)
        .bind(&code)
        .execute(pool)
        .await
        .expect("lembaga uji");
        for (id, email) in [
            (requester, format!("req-{code}@uji.test")),
            (approver, format!("app-{code}@uji.test")),
        ] {
            sqlx::query(
                "INSERT INTO core_users (id, email, full_name, password_hash)
                 VALUES ($1, $2, 'Pengguna Uji', 'x')",
            )
            .bind(id)
            .bind(email)
            .execute(pool)
            .await
            .expect("pengguna uji");
        }
        sqlx::query(
            "INSERT INTO edu_rooms (id, scope_type, scope_id, code, name, kind, capacity, status)
             VALUES ($1, 'INSTITUTION', $2, 'R-01', 'Ruang 01', 'KELAS', 30, 'ACTIVE')",
        )
        .bind(room)
        .bind(scope)
        .execute(pool)
        .await
        .expect("ruang uji");
        sqlx::query(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
             VALUES ($1, 'INSTITUTION', $2, 'academic')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .execute(pool)
        .await
        .expect("modul academic aktif");
        sqlx::query(
            "INSERT INTO mod_approval_policies
                 (id, scope_type, scope_id, feature_key, actions, approver_roles, is_active)
             VALUES ($1, 'INSTITUTION', $2, 'academic/edu_rooms', ARRAY['edit'], ARRAY['KEPALA'], TRUE)",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .execute(pool)
        .await
        .expect("kebijakan uji");
    })
    .await;
    Fixture {
        scope,
        room,
        requester,
        approver,
    }
}

async fn room_name(pool: &PgPool, scope: Uuid, id: Uuid) -> Option<String> {
    tenant::scope(
        TenantContext {
            foundation_id: None,
            institution_id: Some(scope),
            bypass: false,
        },
        async {
            sqlx::query_scalar("SELECT name FROM edu_rooms WHERE id = $1")
                .bind(id)
                .fetch_optional(pool)
                .await
                .expect("baca ruang")
        },
    )
    .await
}

#[tokio::test]
async fn patch_ditahan_202_lalu_diterapkan_setelah_disetujui() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = seed(&pool).await;
    let router = app(&state);
    let requester = token(&state, fx.requester, fx.scope, "INSTITUTION_ADMIN");

    let (status, body) = call(
        &router,
        &requester,
        "PATCH",
        &format!("/api/v1/rows/academic/edu_rooms/{}", fx.room),
        Some(json!({ "name": "Ruang 02" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::ACCEPTED,
        "perubahan harus ditahan: {body}"
    );
    assert_eq!(body["data"]["pending"], json!(true));
    let request_id = body["data"]["request"]["id"]
        .as_str()
        .expect("id permintaan")
        .to_string();
    // Penyetuju tahap pertama menerima notifikasi dengan label Indonesia, bukan
    // kode tahap mentah (`edit`) atau kode modul (`academic`).
    let notification: Option<(String, String)> = tenant::scope(
        TenantContext {
            foundation_id: None,
            institution_id: Some(fx.scope),
            bypass: false,
        },
        async {
            sqlx::query_as(
                "SELECT title, body FROM core_notifications
                 WHERE scope_id = $1 AND event_code = 'approval.request.created'
                 ORDER BY created_at DESC LIMIT 1",
            )
            .bind(fx.scope)
            .fetch_optional(&pool)
            .await
            .expect("baca notifikasi approval")
        },
    )
    .await;
    let (_, notification_body) = notification.expect("notifikasi approval terkirim");
    assert!(
        notification_body.contains("perubahan data"),
        "label tahap harus Indonesia: {notification_body}"
    );
    assert!(
        notification_body.contains("Akademik"),
        "label modul harus Indonesia: {notification_body}"
    );
    assert!(
        !notification_body.contains("edit"),
        "kode tahap mentah tidak boleh tampil: {notification_body}"
    );
    // Baris belum berubah sebelum disetujui.
    assert_eq!(
        room_name(&pool, fx.scope, fx.room).await.as_deref(),
        Some("Ruang 01")
    );

    // Keputusan memakai fungsi inti yang sama dengan endpoint approve (router uji ini
    // hanya memasang `/rows`). Approver wajib membawa peran langkah (`KEPALA`).
    let approver_auth = AuthContext {
        ctx_type: Some(edutren_core::middleware::ContextScopeType::Institution),
        ctx_id: Some(fx.scope),
        institution_id: Some(fx.scope),
        role_code: Some("KEPALA".into()),
        ..AuthContext::system(fx.approver, None, Some(fx.scope))
    };
    // Di produksi endpoint approve berjalan di bawah `tenant_scope` milik approver.
    tenant::scope(
        TenantContext {
            foundation_id: None,
            institution_id: Some(fx.scope),
            bypass: false,
        },
        mod_approvals::decide_request(
            &state,
            &approver_auth,
            request_id.parse().expect("uuid permintaan"),
            "APPROVED",
            None,
        ),
    )
    .await
    .expect("keputusan approval");

    assert_eq!(
        room_name(&pool, fx.scope, fx.room).await.as_deref(),
        Some("Ruang 02"),
        "perubahan diterapkan setelah disetujui"
    );
    let remaining: i64 = tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM mod_approval_requests WHERE scope_id = $1 AND status = 'PENDING'",
        )
        .bind(fx.scope)
        .fetch_one(&pool)
        .await
        .expect("hitung permintaan")
    })
    .await;
    assert_eq!(remaining, 0);
}

#[tokio::test]
async fn akses_fitur_menolak_aksi_yang_dicabut() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = seed(&pool).await;
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_role_feature_grants
                 (id, scope_type, scope_id, role_code, feature_key, can_view, can_create, can_edit, can_delete)
             VALUES ($1, 'INSTITUTION', $2, 'INSTITUTION_ADMIN', 'academic/edu_rooms', TRUE, TRUE, FALSE, TRUE)",
        )
        .bind(Uuid::now_v7())
        .bind(fx.scope)
        .execute(&pool)
        .await
        .expect("override akses fitur");
    })
    .await;
    let router = app(&state);
    let admin = token(&state, fx.requester, fx.scope, "INSTITUTION_ADMIN");

    // `can_edit = false` menang atas izin MANAGE yang dimiliki admin.
    let (status, body) = call(
        &router,
        &admin,
        "PATCH",
        &format!("/api/v1/rows/academic/edu_rooms/{}", fx.room),
        Some(json!({ "name": "Ruang 09" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["error"]["code"], json!("FEATURE_FORBIDDEN"));
    assert_eq!(
        room_name(&pool, fx.scope, fx.room).await.as_deref(),
        Some("Ruang 01")
    );

    // Aksi yang masih `true` tetap berjalan.
    let (status, body) = call(
        &router,
        &admin,
        "GET",
        "/api/v1/rows/academic/edu_rooms",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn patch_tanpa_kebijakan_langsung_200() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = seed(&pool).await;
    // Matikan kebijakan: tanpa kebijakan, perubahan langsung berlaku.
    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM mod_approval_policies WHERE scope_id = $1")
            .bind(fx.scope)
            .execute(&pool)
            .await
            .expect("hapus kebijakan uji");
    })
    .await;
    let router = app(&state);
    let requester = token(&state, fx.requester, fx.scope, "INSTITUTION_ADMIN");
    let (status, body) = call(
        &router,
        &requester,
        "PATCH",
        &format!("/api/v1/rows/academic/edu_rooms/{}", fx.room),
        Some(json!({ "name": "Ruang 03" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        room_name(&pool, fx.scope, fx.room).await.as_deref(),
        Some("Ruang 03")
    );
}
