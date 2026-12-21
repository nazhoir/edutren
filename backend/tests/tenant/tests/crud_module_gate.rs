//! The generic `/api/v1/rows` path must reject modules not yet active in the
//! workspace. Before this gate, module routes were already guarded with `MODULE_NOT_ENABLED`
//! but `/rows/{module}/{table}` could still read and write the tables of disabled
//! modules as long as the role had the `Manage` permission.
//! Real database; skipped when `DATABASE_URL` is unavailable.
mod common;

use std::net::SocketAddr;

use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, Request},
    http::StatusCode,
    middleware::from_fn_with_state,
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{JwtClaims, tenant_scope};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use jsonwebtoken::{EncodingKey, Header, encode};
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
        eprintln!("uji gerbang modul dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    Some((AppState::new(pool.clone(), config), pool))
}

/// Mounted like the real gateway: `lib.rs` puts `/rows` without `module_guard`,
/// so the module activation check must be inside the handler.
fn app(state: &AppState) -> Router {
    Router::new()
        .nest("/api/v1/rows", edutren_core::generic_crud::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone())
}

fn token(state: &AppState, user: Uuid, scope: Uuid) -> String {
    let claims = JwtClaims {
        sub: user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(scope),
        role_code: Some("INSTITUTION_ADMIN".into()),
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

async fn get(app: &Router, token: &str, uri: &str) -> (StatusCode, String) {
    let request = Request::builder()
        .method("GET")
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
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
    (status, String::from_utf8_lossy(&bytes).to_string())
}

async fn institution(pool: &PgPool) -> (Uuid, Uuid, String) {
    let scope = Uuid::now_v7();
    let user = Uuid::now_v7();
    let code = format!("GAT{}", &scope.simple().to_string()[24..]);
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Uji Gerbang')",
        )
        .bind(scope)
        .bind(&code)
        .execute(pool)
        .await
        .expect("lembaga uji");
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Admin Uji', 'x')",
        )
        .bind(user)
        .bind(format!("admin-{code}@uji.test"))
        .execute(pool)
        .await
        .expect("pengguna uji");
    })
    .await;
    (scope, user, code)
}

#[tokio::test]
async fn jalur_generik_menolak_modul_belum_aktif() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope, user, _) = institution(&pool).await;
    let router = app(&state);
    let token = token(&state, user, scope);

    let (status, body) = get(&router, &token, "/api/v1/rows/academic/edu_rooms").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert!(body.contains("MODULE_NOT_ENABLED"), "{body}");
}

#[tokio::test]
async fn jalur_generik_melayani_modul_aktif() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope, user, _) = institution(&pool).await;
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
             VALUES ($1, 'INSTITUTION', $2, 'academic')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .execute(&pool)
        .await
        .expect("modul aktif");
    })
    .await;

    let router = app(&state);
    let token = token(&state, user, scope);
    let (status, body) = get(&router, &token, "/api/v1/rows/academic/edu_rooms").await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn jalur_generik_menolak_modul_asing() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope, user, _) = institution(&pool).await;
    let router = app(&state);
    let token = token(&state, user, scope);

    let (status, body) = get(&router, &token, "/api/v1/rows/bukanmodul/edu_rooms").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert!(body.contains("MODULE_NOT_ENABLED"), "{body}");
}

/// Keyset pagination on the generic path: `limit` limits the page, `meta.next_cursor`
/// points at the last row, and paging ends without duplicates or skipped rows.
#[tokio::test]
async fn jalur_generik_memberi_halaman_keyset() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope, user, _) = institution(&pool).await;
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
             VALUES ($1, 'INSTITUTION', $2, 'academic')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .execute(&pool)
        .await
        .expect("modul aktif");
        for n in 1..=5 {
            sqlx::query(
                "INSERT INTO m_academic.edu_rooms (id, scope_type, scope_id, code, name, kind)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, 'KELAS')",
            )
            .bind(Uuid::now_v7())
            .bind(scope)
            .bind(format!("R{n}"))
            .bind(format!("Ruang {n}"))
            .execute(&pool)
            .await
            .expect("ruang uji");
        }
    })
    .await;

    let router = app(&state);
    let token = token(&state, user, scope);
    let mut names: Vec<String> = Vec::new();
    let mut cursor: Option<String> = None;
    let mut pages = 0;
    loop {
        let mut uri = "/api/v1/rows/academic/edu_rooms?sort=name&limit=2".to_string();
        if let Some(c) = &cursor {
            uri.push_str(&format!("&cursor={c}"));
        }
        let (status, body) = get(&router, &token, &uri).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let json: serde_json::Value = serde_json::from_str(&body).expect("json respons");
        let data = json["data"].as_array().expect("data larik");
        assert!(data.len() <= 2, "{body}");
        names.extend(
            data.iter()
                .map(|row| row["name"].as_str().unwrap_or_default().to_string()),
        );
        pages += 1;
        assert!(pages <= 5, "paginasi tidak berhenti: {body}");
        match json["meta"]["next_cursor"].as_str() {
            Some(next) => {
                assert_eq!(json["meta"]["has_more"], true, "{body}");
                cursor = Some(next.to_string());
            }
            None => {
                assert_eq!(json["meta"]["has_more"], false, "{body}");
                break;
            }
        }
    }
    assert_eq!(pages, 3);
    assert_eq!(
        names,
        vec!["Ruang 1", "Ruang 2", "Ruang 3", "Ruang 4", "Ruang 5"]
    );
}
