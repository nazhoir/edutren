//! K-51 (P0-3): deklarasi skala per modul di manifest `applies_to.scopes`.
//! Modul operasional lembaga (`academic`, `pos`, `cbt`, ...) tidak dapat diaktifkan
//! di ruang kerja yayasan (`MODULE_NOT_APPLICABLE`), tidak dikembalikan sebagai
//! aktif di yayasan walau ada baris lama, dan tetap dapat diaktifkan di lembaga.
//! Database sungguhan; dilewati bila `DATABASE_URL` tidak tersedia.
mod common;

use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, Request},
    http::{Method, StatusCode},
    middleware::from_fn_with_state,
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{JwtClaims, tenant_scope};
use edutren_core::registry::ScopeType;
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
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
        eprintln!("uji skala modul dilewati: DATABASE_URL tidak di-set");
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

fn app(state: &AppState) -> Router {
    Router::new()
        .nest("/api/v1/apps", edutren_core::apps::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone())
}

fn token(
    state: &AppState,
    user: Uuid,
    foundation: Option<Uuid>,
    institution: Option<Uuid>,
) -> String {
    let claims = JwtClaims {
        sub: user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: foundation,
        institution_id: institution,
        role_code: Some(
            if institution.is_some() {
                "INSTITUTION_ADMIN"
            } else {
                "FOUNDATION_ADMIN"
            }
            .into(),
        ),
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

async fn call(app: &Router, method: Method, uri: &str, token: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(Vec::new()))
        .expect("request uji");
    let mut request = request;
    request.extensions_mut().insert(ConnectInfo(
        "203.0.113.13:40000"
            .parse::<std::net::SocketAddr>()
            .unwrap(),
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

struct Fx {
    foundation: Uuid,
    institution: Uuid,
    user: Uuid,
}

async fn fixture(pool: &PgPool) -> Fx {
    let foundation = Uuid::now_v7();
    let institution = Uuid::now_v7();
    let user = Uuid::now_v7();
    let tag = Uuid::new_v4().simple().to_string()[..10].to_string();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_foundations (id, name, code)
             VALUES ($1, 'Yayasan Uji Skala', $2)",
        )
        .bind(foundation)
        .bind(format!("YSK{tag}"))
        .execute(pool)
        .await
        .expect("yayasan uji");
        sqlx::query(
            "INSERT INTO core_institutions (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, $2, 'MANAGED', 'FORMAL', $3, 'Lembaga Uji Skala')",
        )
        .bind(institution)
        .bind(foundation)
        .bind(format!("LSK{tag}"))
        .execute(pool)
        .await
        .expect("lembaga uji");
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Admin Uji Skala', 'x')",
        )
        .bind(user)
        .bind(format!("skala-{tag}@uji.test"))
        .execute(pool)
        .await
        .expect("pengguna uji");
    })
    .await;
    Fx {
        foundation,
        institution,
        user,
    }
}

/// Katalog modul adalah keadaan bersama; uji yang mengubahnya berjalan satu per satu
/// dalam berkas ini agar tidak saling mengganggu saat paralel.
static CATALOG_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn yayasan_menolak_aktivasi_modul_khusus_lembaga() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = fixture(&pool).await;
    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM core_module_versions")
            .execute(&pool)
            .await
            .expect("kosongkan versi modul uji");
    })
    .await;
    let router = app(&state);
    let tok = token(&state, fx.user, Some(fx.foundation), None);

    for module in ["pos", "cbt", "library", "attendance", "evote"] {
        let (status, body) = call(
            &router,
            Method::POST,
            &format!("/api/v1/apps/{module}/install"),
            &tok,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{module}: {body}");
        assert_eq!(
            body["error"]["code"], "MODULE_NOT_APPLICABLE",
            "{module}: {body}"
        );
    }

    // Modul data dasar & keuangan ringkas tetap boleh dipasang di yayasan.
    for module in ["invoicing", "approvals", "employees", "academic"] {
        let (status, body) = call(
            &router,
            Method::POST,
            &format!("/api/v1/apps/{module}/install"),
            &tok,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{module}: {body}");
    }
    // Katalog yayasan tidak menampilkan modul khusus lembaga.
    // Katalog memakai manifest tertanam (yang sama dengan sinkronisasi start server).
    let (status, body) = call(&router, Method::GET, "/api/v1/apps", &tok).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let codes: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["code"].as_str())
        .collect();
    // K-60: akademik kini modul data dasar yang juga berlaku di yayasan.
    assert!(codes.contains(&"academic"), "{codes:?}");
    assert!(codes.contains(&"invoicing"), "{codes:?}");
    // Pemasangan modul khusus lembaga tetap ditolak.
    let (status, body) = call(&router, Method::POST, "/api/v1/apps/pos/install", &tok).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "MODULE_NOT_APPLICABLE", "{body}");
    // Pulihkan katalog DB dev untuk uji lain.
    state.modules.sync_catalog().await.expect("sinkron katalog");
}

#[tokio::test]
async fn yayasan_tidak_mengembalikan_modul_lembaga_sebagai_aktif_walau_ada_baris_lama() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = fixture(&pool).await;
    // Baris lama (sebelum batas scope) yang masih menandai modul khusus lembaga aktif.
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code, is_enabled)
             VALUES ($1, 'FOUNDATION', $2, 'pos', TRUE),
                    ($3, 'FOUNDATION', $2, 'invoicing', TRUE)",
        )
        .bind(Uuid::now_v7())
        .bind(fx.foundation)
        .bind(Uuid::now_v7())
        .execute(&pool)
        .await
        .expect("baris modul uji");
    })
    .await;

    let active = state
        .modules
        .enabled_ids(ScopeType::Foundation, fx.foundation)
        .await
        .expect("daftar modul aktif");
    assert!(!active.contains("pos"), "{active:?}");
    assert!(active.contains("invoicing"), "{active:?}");

    // Lembaga tetap dapat mengaktifkan modul akademik.
    let router = app(&state);
    let tok = token(&state, fx.user, Some(fx.foundation), Some(fx.institution));
    let (status, body) = call(&router, Method::POST, "/api/v1/apps/academic/install", &tok).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let active = state
        .modules
        .enabled_ids(ScopeType::Institution, fx.institution)
        .await
        .expect("daftar modul aktif lembaga");
    assert!(active.contains("academic"), "{active:?}");
}

#[tokio::test]
async fn manifest_setiap_modul_mendeklarasikan_skala_sah() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some((state, _pool)) = setup().await else {
        return;
    };
    state.modules.sync_catalog().await.expect("sinkron katalog");
    let catalog = state.modules.catalog().await.expect("katalog modul");
    assert!(catalog.len() >= 37);
    let mut institution_only = Vec::new();
    for manifest in &catalog {
        let scopes = &manifest.applies_to.scopes;
        assert!(!scopes.is_empty(), "{}: scopes kosong", manifest.id);
        for s in scopes {
            assert!(
                s == "foundation" || s == "institution",
                "{}: {s}",
                manifest.id
            );
        }
        assert!(
            scopes.contains(&"institution".to_string()),
            "{}: wajib boleh di lembaga",
            manifest.id
        );
        if !scopes.contains(&"foundation".to_string()) {
            institution_only.push(manifest.id.clone());
        }
    }
    for id in ["cbt", "counseling", "pos", "library", "attendance"] {
        assert!(
            institution_only.contains(&id.to_string()),
            "{id} not institution-only: {institution_only:?}"
        );
    }
    for id in [
        "academic",
        "invoicing",
        "accounting",
        "approvals",
        "website",
        "students",
    ] {
        assert!(
            !institution_only.contains(&id.to_string()),
            "{id} must allow foundation"
        );
    }
    let _ = json!(null);
}

/// Rute uji yang dijaga pemeriksaan modul sungguhan (`authorize_module`), memakai cache
/// modul aktif di `AppState` yang sama dengan endpoint pemasang/penonaktif.
async fn academic_probe(
    axum::extract::State(state): axum::extract::State<AppState>,
    auth: edutren_core::middleware::AuthContext,
) -> Result<StatusCode, edutren_shared::error::AppError> {
    edutren_core::middleware::authorize_module(
        &state,
        &auth,
        edutren_core::middleware::RouteAudience::Staff,
        "academic",
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// F1.08: pasang dan nonaktifkan modul langsung terlihat oleh guard modul tanpa
/// menunggu TTL cache, walau cache sudah terisi sebelum perubahan.
#[tokio::test]
async fn pasang_dan_nonaktifkan_modul_berlaku_seketika() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = fixture(&pool).await;
    let router = Router::new()
        .nest("/api/v1/apps", edutren_core::apps::router())
        .route("/api/v1/probe", axum::routing::get(academic_probe))
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone());
    let tok = token(&state, fx.user, Some(fx.foundation), Some(fx.institution));

    // Cache terisi dengan keadaan "belum aktif".
    let (status, body) = call(&router, Method::GET, "/api/v1/probe", &tok).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["error"]["code"], "MODULE_NOT_ENABLED", "{body}");

    let (status, body) = call(&router, Method::POST, "/api/v1/apps/academic/install", &tok).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = call(&router, Method::GET, "/api/v1/probe", &tok).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "setelah pasang: {body}");

    let (status, body) = call(&router, Method::POST, "/api/v1/apps/academic/disable", &tok).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = call(&router, Method::GET, "/api/v1/probe", &tok).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "setelah nonaktif: {body}");
    assert_eq!(body["error"]["code"], "MODULE_NOT_ENABLED", "{body}");
}
