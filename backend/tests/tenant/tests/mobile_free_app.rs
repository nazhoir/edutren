//! F2.10: aplikasi mobile resmi gratis, diverifikasi lewat login HTTP sungguhan.
//!
//! Aplikasi resmi (tanpa header merek) masuk ke ruang kerja mana pun, termasuk yang tanpa merek.
//! Aplikasi white-label hanya membuka ruang kerja pemilik mereknya (`BRAND_TENANT_MISMATCH` bila salah).
//! Lembaga MANAGED mewarisi merek Yayasan induknya.
//! Database sungguhan; dilewati bila `DATABASE_URL` tidak tersedia.
mod common;

use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, Request},
    http::{Method, StatusCode},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const PASSWORD: &str = "Benar-Sekali-2026";

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji aplikasi mobile gratis dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let config = AppConfig::from_env().expect("konfigurasi uji");
    Some((AppState::new(pool.clone(), config), pool))
}

fn app(state: &AppState) -> Router {
    Router::new()
        .nest("/api/v1/auth", edutren_core::auth::router())
        .with_state(state.clone())
}

/// Permintaan login dari aplikasi mobile. `brand` `None` berarti aplikasi resmi.
async fn login_mobile(app: &Router, identifier: &str, brand: Option<&str>) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/login")
        .header("content-type", "application/json")
        .header("x-client-platform", "android");
    if let Some(brand) = brand {
        builder = builder.header("x-tenant-brand-id", brand);
    }
    let mut request = builder
        .body(Body::from(
            json!({ "identifier": identifier, "password": PASSWORD }).to_string(),
        ))
        .expect("request uji");
    request.extensions_mut().insert(ConnectInfo(
        "10.30.0.7:40000".parse::<std::net::SocketAddr>().unwrap(),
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
    /// Akun dengan keanggotaan di lembaga mandiri tanpa merek.
    polos: String,
    /// Akun dengan keanggotaan di lembaga mandiri ber-merek `merek_lembaga`.
    lembaga_bermerek: String,
    /// Akun dengan keanggotaan di lembaga MANAGED di bawah Yayasan ber-merek `merek_yayasan`.
    di_yayasan: String,
    merek_lembaga: String,
    merek_yayasan: String,
    lembaga_polos: Uuid,
    lembaga_bermerek_id: Uuid,
    lembaga_managed: Uuid,
    users: Vec<Uuid>,
    brand_configs: Vec<Uuid>,
}

async fn seed(pool: &PgPool) -> Fixture {
    let suffix = Uuid::now_v7().simple().to_string();
    let tag = suffix[20..].to_string();
    let hash = edutren_core::auth::hash_password(PASSWORD).expect("hash sandi");
    let merek_lembaga = format!("lembaga-{tag}");
    let merek_yayasan = format!("yayasan-{tag}");

    let foundation = Uuid::now_v7();
    let lembaga_polos = Uuid::now_v7();
    let lembaga_bermerek_id = Uuid::now_v7();
    let lembaga_managed = Uuid::now_v7();
    let mut users = Vec::new();
    let mut brand_configs = Vec::new();
    let mut logins = Vec::new();

    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_foundations (id, code, name) VALUES ($1, $2, 'Yayasan Uji Gratis')",
        )
        .bind(foundation)
        .bind(format!("MGF{tag}"))
        .execute(pool)
        .await
        .expect("yayasan uji");
        for (id, code, name, foundation_id, governance) in [
            (lembaga_polos, format!("MGP{tag}"), "Lembaga Polos", None, "STANDALONE"),
            (lembaga_bermerek_id, format!("MGB{tag}"), "Lembaga Bermerek", None, "STANDALONE"),
            (lembaga_managed, format!("MGM{tag}"), "Lembaga Yayasan", Some(foundation), "MANAGED"),
        ] {
            sqlx::query(
                "INSERT INTO core_institutions (id, foundation_id, governance_mode, category, code, name)
                 VALUES ($1, $2, $3, 'FORMAL', $4, $5)",
            )
            .bind(id)
            .bind(foundation_id)
            .bind(governance)
            .bind(code)
            .bind(name)
            .execute(pool)
            .await
            .expect("lembaga uji");
        }

        // Merek hanya untuk lembaga kedua dan Yayasan.
        let brand_rows = [
            ("INSTITUTION", lembaga_bermerek_id, merek_lembaga.clone()),
            ("FOUNDATION", foundation, merek_yayasan.clone()),
        ];
        for (scope, scope_id, slug) in brand_rows {
            let id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO core_mobile_brand_configs
                     (id, scope_type, scope_id, brand_slug, app_display_name, primary_color_hex)
                 VALUES ($1, $2, $3, $4, 'Aplikasi Uji', '#123456')",
            )
            .bind(id)
            .bind(scope)
            .bind(scope_id)
            .bind(&slug)
            .execute(pool)
            .await
            .expect("merek uji");
            brand_configs.push(id);
        }

        for (label, institution) in [
            ("polos", lembaga_polos),
            ("bermerek", lembaga_bermerek_id),
            ("yayasan", lembaga_managed),
        ] {
            let id = Uuid::now_v7();
            let email = format!("mobile-{label}-{}@uji.test", id.simple());
            sqlx::query(
                "INSERT INTO core_users (id, email, full_name, password_hash, is_active, is_superadmin)
                 VALUES ($1, $2, $3, $4, TRUE, FALSE)",
            )
            .bind(id)
            .bind(&email)
            .bind(format!("Pengguna Mobile {label}"))
            .bind(&hash)
            .execute(pool)
            .await
            .expect("akun uji");
            sqlx::query(
                "INSERT INTO core_context_memberships (id, user_id, scope_type, institution_id, role_code)
                 VALUES ($1, $2, 'INSTITUTION', $3, 'TEACHER')",
            )
            .bind(Uuid::now_v7())
            .bind(id)
            .bind(institution)
            .execute(pool)
            .await
            .expect("keanggotaan uji");
            users.push(id);
            logins.push(email);
        }
    })
    .await;

    Fixture {
        polos: logins[0].clone(),
        lembaga_bermerek: logins[1].clone(),
        di_yayasan: logins[2].clone(),
        merek_lembaga,
        merek_yayasan,
        lembaga_polos,
        lembaga_bermerek_id,
        lembaga_managed,
        users,
        brand_configs,
    }
}

async fn cleanup(pool: &PgPool, fx: &Fixture) {
    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM core_context_memberships WHERE user_id = ANY($1)")
            .bind(&fx.users)
            .execute(pool)
            .await
            .ok();
        sqlx::query("DELETE FROM core_users WHERE id = ANY($1)")
            .bind(&fx.users)
            .execute(pool)
            .await
            .ok();
        sqlx::query("DELETE FROM core_mobile_brand_configs WHERE id = ANY($1)")
            .bind(&fx.brand_configs)
            .execute(pool)
            .await
            .ok();
    })
    .await;
}

#[tokio::test]
async fn aplikasi_resmi_tanpa_merek_masuk_ke_ruang_kerja_tanpa_merek() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = seed(&pool).await;
    let app = app(&state);

    let (status, body) = login_mobile(&app, &fx.polos, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"]["active_context"]["institution_id"],
        json!(fx.lembaga_polos)
    );

    // Aplikasi resmi tidak dibatasi merek meskipun ruang kerja lain ber-merek.
    let (status, body) = login_mobile(&app, &fx.lembaga_bermerek, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"]["active_context"]["institution_id"],
        json!(fx.lembaga_bermerek_id)
    );

    cleanup(&pool, &fx).await;
}

#[tokio::test]
async fn aplikasi_bermerek_hanya_membuka_ruang_kerja_pemiliknya() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = seed(&pool).await;
    let app = app(&state);

    let (status, body) = login_mobile(&app, &fx.lembaga_bermerek, Some(&fx.merek_lembaga)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"]["active_context"]["institution_id"],
        json!(fx.lembaga_bermerek_id)
    );

    // Merek lembaga lain atau merek yang tidak ada: ditolak.
    let (status, body) = login_mobile(&app, &fx.lembaga_bermerek, Some(&fx.merek_yayasan)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["error"]["code"], "BRAND_TENANT_MISMATCH");

    let (status, body) = login_mobile(&app, &fx.polos, Some(&fx.merek_lembaga)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["error"]["code"], "BRAND_TENANT_MISMATCH");

    cleanup(&pool, &fx).await;
}

#[tokio::test]
async fn lembaga_managed_mewarisi_merek_yayasan() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = seed(&pool).await;
    let app = app(&state);

    // Lembaga MANAGED tidak punya merek sendiri; mereknya diwarisi dari Yayasan.
    let (status, body) = login_mobile(&app, &fx.di_yayasan, Some(&fx.merek_yayasan)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"]["active_context"]["institution_id"],
        json!(fx.lembaga_managed)
    );
    // Konteks lembaga membawa induk Yayasan untuk pewarisan merek.
    assert_eq!(body["data"]["active_context"]["governance_mode"], "MANAGED");

    let (status, body) = login_mobile(&app, &fx.di_yayasan, Some(&fx.merek_lembaga)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["error"]["code"], "BRAND_TENANT_MISMATCH");

    cleanup(&pool, &fx).await;
}
