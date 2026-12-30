//! CSV export of master data over HTTP: download headers, NIK masking, and scoped rows.
//! Real database; skipped when `DATABASE_URL` is unavailable.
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
        eprintln!("uji ekspor dilewati: DATABASE_URL tidak di-set");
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

fn app(state: &AppState, router: Router<AppState>, module: ModuleCode) -> Router {
    Router::new()
        .nest(
            "/api/v1",
            router.layer(from_fn_with_state(
                state.clone(),
                move |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                    module_guard(State(s), auth, RouteAudience::Staff, module, req, next)
                },
            )),
        )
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

async fn get_csv(app: &Router, token: &str, uri: &str) -> (StatusCode, String, String) {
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
    let disposition = response
        .headers()
        .get("content-disposition")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (
        status,
        disposition,
        String::from_utf8_lossy(&bytes).to_string(),
    )
}

#[tokio::test]
async fn ekspor_pegawai_memvaskan_nik() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let user = Uuid::now_v7();
    let code = format!("EXP{}", &scope.simple().to_string()[24..]);
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Uji Ekspor')",
        )
        .bind(scope)
        .bind(&code)
        .execute(&pool)
        .await
        .expect("lembaga uji");
        sqlx::query(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
             VALUES ($1, 'INSTITUTION', $2, 'employees')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .execute(&pool)
        .await
        .expect("modul aktif");
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Admin Uji', 'x')",
        )
        .bind(user)
        .bind(format!("admin-{code}@uji.test"))
        .execute(&pool)
        .await
        .expect("pengguna uji");
        sqlx::query(
            "INSERT INTO mod_employees (id, scope_type, scope_id, nik, full_name, birth_date, position, status)
             VALUES ($1, 'INSTITUTION', $2, '3273011003900004', 'Ahmad Fauzi, S.Pd.', '1990-03-10', 'Guru Matematika', 'ACTIVE')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .execute(&pool)
        .await
        .expect("pegawai uji");
    })
    .await;

    let router = app(&state, mod_employees::router(), ModuleCode::Employees);
    let token = token(&state, user, scope);
    let (status, disposition, body) = get_csv(&router, &token, "/api/v1/export").await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(disposition.contains("pegawai.csv"), "{disposition}");
    assert!(
        body.starts_with(
            "nik_masked,nama,nomor_anggota,jenis_pegawai,kategori_tenaga_kerja,peran_fungsional,\
             status_kepegawaian,pendidikan,jabatan,satminkal,verifikasi_data,status\n"
        ),
        "{body}"
    );
    assert!(body.contains("****0004"), "NIK wajib dimasker: {body}");
    assert!(
        !body.contains("3273011003900004"),
        "NIK penuh tidak boleh bocor: {body}"
    );
    // A comma in the name is escaped per RFC 4180.
    assert!(body.contains("\"Ahmad Fauzi, S.Pd.\""), "{body}");
}

#[tokio::test]
async fn ekspor_dompet_memvaskan_uid_kartu() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let user = Uuid::now_v7();
    let code = format!("EXW{}", &scope.simple().to_string()[24..]);
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Uji Ekspor')",
        )
        .bind(scope)
        .bind(&code)
        .execute(&pool)
        .await
        .expect("lembaga uji");
        sqlx::query(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
             VALUES ($1, 'INSTITUTION', $2, 'wallet')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .execute(&pool)
        .await
        .expect("modul aktif");
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Admin Uji', 'x')",
        )
        .bind(user)
        .bind(format!("admin-{code}@uji.test"))
        .execute(&pool)
        .await
        .expect("pengguna uji");
        let owner = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO core_persons (id, owner_institution_id, nik, full_name, birth_date)
             VALUES ($1, $2, $3, 'Bu Sari', '1985-01-01')",
        )
        .bind(owner)
        .bind(scope)
        .bind(&code)
        .execute(&pool)
        .await
        .expect("orang uji");
        sqlx::query(
            "INSERT INTO mod_wallets (id, scope_type, scope_id, person_id, person_type, balance_minor, card_uid, status)
             VALUES ($1, 'INSTITUTION', $2, $3, 'GTK', 150000, 'UID-ABCDEFGH1234', 'ACTIVE')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .bind(owner)
        .execute(&pool)
        .await
        .expect("dompet uji");
    })
    .await;

    let router = app(&state, mod_wallet::router(), ModuleCode::Wallet);
    let token = token(&state, user, scope);
    let (status, disposition, body) = get_csv(&router, &token, "/api/v1/export").await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(disposition.contains("dompet.csv"), "{disposition}");
    assert!(
        body.starts_with("pemilik,jenis_pemilik,saldo,kartu_masked,status\nBu Sari,GTK,"),
        "{body}"
    );
    assert!(body.contains("****1234"), "{body}");
    assert!(
        !body.contains("UID-ABCDEFGH1234"),
        "UID penuh tidak boleh bocor: {body}"
    );
    // Whole rupiah balance, not fractions.
    assert!(body.contains("1500"), "{body}");
}
