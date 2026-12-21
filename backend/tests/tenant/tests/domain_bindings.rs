//! Targeted domain binding, Host resolution priority,
//! global hostname uniqueness, and TLS verification. The tests use a real database;
//! skipped when `DATABASE_URL` is unavailable.

mod common;

use edutren_core::db::create_pg_pool;
use edutren_core::domains::{host_modules, lookup, tls_allowed};
use edutren_core::tenant::{self, TenantContext};
use sqlx::PgPool;
use uuid::Uuid;

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<PgPool> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji domain dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    Some(pool)
}

fn suffix() -> String {
    // UUIDv4: UUIDv7 starts with a timestamp, so two calls in the same
    // millisecond could collide.
    Uuid::new_v4().simple().to_string()[..12].to_string()
}

async fn new_foundation(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    let code = format!("YYS-{}", suffix());
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_foundations (id, code, name) VALUES ($1, $2, 'Yayasan Domain')",
        )
        .bind(id)
        .bind(&code)
        .execute(pool),
    )
    .await
    .unwrap();
    id
}

async fn new_institution(pool: &PgPool, foundation_id: Option<Uuid>) -> Uuid {
    let id = Uuid::now_v7();
    let code = format!("LMB-{}", suffix());
    let mode = if foundation_id.is_some() {
        "MANAGED"
    } else {
        "STANDALONE"
    };
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_institutions
                 (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, $2, $3, 'FORMAL', $4, 'Lembaga Domain')",
        )
        .bind(id)
        .bind(foundation_id)
        .bind(mode)
        .bind(&code)
        .execute(pool),
    )
    .await
    .unwrap();
    id
}

#[allow(clippy::too_many_arguments)]
async fn bind(
    pool: &PgPool,
    scope_type: &str,
    scope_id: Uuid,
    target_type: &str,
    target_code: Option<&str>,
    hostname: &str,
    path: &str,
    status: &str,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_domain_bindings
             (id, scope_type, scope_id, target_type, target_code, hostname, path_prefix,
              kind, is_primary, verification_status, tls_status)
             VALUES ($1, $2, $3, $4, $5, $6, $7, 'CUSTOM', FALSE, $8,
                     CASE WHEN $8 = 'VERIFIED' THEN 'ACTIVE' ELSE 'FAILED' END)",
        )
        .bind(id)
        .bind(scope_type)
        .bind(scope_id)
        .bind(target_type)
        .bind(target_code)
        .bind(hostname)
        .bind(path)
        .bind(status)
        .execute(pool),
    )
    .await?;
    Ok(id)
}

#[tokio::test]
async fn resolusi_host_memilih_target_paling_spesifik() {
    let Some(pool) = setup().await else {
        return;
    };
    let institution = new_institution(&pool, None).await;
    let host = format!("prioritas-{}.test", suffix());

    bind(
        &pool,
        "INSTITUTION",
        institution,
        "WORKSPACE",
        None,
        &host,
        "/",
        "VERIFIED",
    )
    .await
    .expect("binding ruang kerja");
    bind(
        &pool,
        "INSTITUTION",
        institution,
        "GROUP",
        Some("academic"),
        &host,
        "/g",
        "VERIFIED",
    )
    .await
    .expect("binding grup");
    bind(
        &pool,
        "INSTITUTION",
        institution,
        "MODULE",
        Some("academic"),
        &host,
        "/g/m",
        "VERIFIED",
    )
    .await
    .expect("binding modul");

    let root = lookup(&pool, &host, "/dashboard")
        .await
        .unwrap()
        .expect("domain utama dilayani");
    assert_eq!(root.target_type, "WORKSPACE");
    assert_eq!(root.scope_id, institution);
    assert_eq!(root.path_prefix, "/");

    let group = lookup(&pool, &host, "/g/daftar")
        .await
        .unwrap()
        .expect("path grup dilayani");
    assert_eq!(group.target_type, "GROUP");
    assert_eq!(group.target_code.as_deref(), Some("academic"));

    let module = lookup(&pool, &host, "/g/m/nilai")
        .await
        .unwrap()
        .expect("path modul dilayani");
    assert_eq!(module.target_type, "MODULE");

    // A group path does not capture siblings that only share a text prefix.
    let sibling = lookup(&pool, &host, "/group-lain")
        .await
        .unwrap()
        .expect("kembali ke domain utama");
    assert_eq!(sibling.target_type, "WORKSPACE");

    assert!(
        lookup(&pool, "tidak-dikenal.test", "/")
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn hostname_unik_dan_pending_tidak_dilayani() {
    let Some(pool) = setup().await else {
        return;
    };
    let first = new_institution(&pool, None).await;
    let second = new_institution(&pool, None).await;
    let host = format!("unik-{}.test", suffix());

    bind(
        &pool,
        "INSTITUTION",
        first,
        "WORKSPACE",
        None,
        &host,
        "/",
        "VERIFIED",
    )
    .await
    .expect("binding pertama");
    let duplicate = bind(
        &pool,
        "INSTITUTION",
        second,
        "WORKSPACE",
        None,
        &host,
        "/",
        "VERIFIED",
    )
    .await;
    let error = duplicate.expect_err("hostname harus unik global");
    assert_eq!(
        error.as_database_error().and_then(|e| e.code()).as_deref(),
        Some("23505"),
        "pelanggaran indeks unik: {error}"
    );

    // Hostnames that differ per path are unique too.
    bind(
        &pool,
        "INSTITUTION",
        first,
        "MODULE",
        Some("academic"),
        &host,
        "/m",
        "VERIFIED",
    )
    .await
    .expect("path berbeda boleh");
    assert_eq!(
        bind(
            &pool,
            "INSTITUTION",
            second,
            "MODULE",
            Some("academic"),
            &host,
            "/m",
            "VERIFIED"
        )
        .await
        .expect_err("host+path unik")
        .as_database_error()
        .and_then(|e| e.code())
        .as_deref(),
        Some("23505")
    );

    // PENDING bindings (custom domain not yet verified) are not served.
    let pending = format!("pending-{}.test", suffix());
    bind(
        &pool,
        "INSTITUTION",
        first,
        "WORKSPACE",
        None,
        &pending,
        "/",
        "PENDING",
    )
    .await
    .expect("binding pending");
    assert!(lookup(&pool, &pending, "/").await.unwrap().is_none());
    assert!(!tls_allowed(&pool, &pending).await.unwrap());

    // After verification, the hostname is served and may get a certificate.
    tenant::scope(
        bypass(),
        sqlx::query(
            "UPDATE core_domain_bindings SET verification_status = 'VERIFIED', tls_status = 'PENDING'
             WHERE hostname = $1",
        )
        .bind(&pending)
        .execute(&pool),
    )
    .await
    .unwrap();
    assert!(lookup(&pool, &pending, "/").await.unwrap().is_some());
    assert!(tls_allowed(&pool, &pending).await.unwrap());

    // TLS failed → no certificate may be issued, even when verified.
    tenant::scope(
        bypass(),
        sqlx::query("UPDATE core_domain_bindings SET tls_status = 'FAILED' WHERE hostname = $1")
            .bind(&pending)
            .execute(&pool),
    )
    .await
    .unwrap();
    assert!(!tls_allowed(&pool, &pending).await.unwrap());
}

#[tokio::test]
async fn http_menolak_token_pada_domain_ruang_kerja_lain() {
    use axum::{
        Router,
        body::Body,
        http::{Request, StatusCode},
        routing::get,
    };
    use edutren_core::config::AppConfig;
    use edutren_core::middleware::{AuthContext, JwtClaims};
    use edutren_core::state::AppState;
    use jsonwebtoken::{EncodingKey, Header, encode};
    use tower::ServiceExt;

    async fn probe(_auth: AuthContext) -> StatusCode {
        StatusCode::OK
    }

    let Some(pool) = setup().await else {
        return;
    };
    let own = new_institution(&pool, None).await;
    let other = new_institution(&pool, None).await;
    let host = format!("http-{}.test", suffix());
    bind(
        &pool,
        "INSTITUTION",
        other,
        "WORKSPACE",
        None,
        &host,
        "/",
        "VERIFIED",
    )
    .await
    .expect("binding lembaga lain");

    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    config.revalidate_sessions = false;
    let state = AppState::new(pool.clone(), config);
    let app = Router::new()
        .route("/probe", get(probe))
        .with_state(state.clone());

    let claims = JwtClaims {
        sub: Uuid::now_v7(),
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(own),
        role_code: Some("INSTITUTION_ADMIN".into()),
        is_superadmin: false,
        token_version: 0,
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
    let request = |hostname: &str| {
        Request::builder()
            .uri("/probe")
            .header("authorization", format!("Bearer {token}"))
            .header("host", hostname)
            .body(Body::empty())
            .expect("request uji")
    };

    let rejected = app
        .clone()
        .oneshot(request(&host))
        .await
        .expect("router uji")
        .status();
    assert_eq!(
        rejected,
        StatusCode::FORBIDDEN,
        "token lembaga lain tidak berlaku pada domain tersebut"
    );

    let allowed = app
        .clone()
        .oneshot(request("tidak-dikenal.test"))
        .await
        .expect("router uji")
        .status();
    assert_eq!(allowed, StatusCode::OK, "host tak dikenal tidak mengikat");

    let own_host = format!("milik-{}.test", suffix());
    bind(
        &pool,
        "INSTITUTION",
        own,
        "WORKSPACE",
        None,
        &own_host,
        "/",
        "VERIFIED",
    )
    .await
    .expect("binding lembaga sendiri");
    let accepted = app
        .oneshot(request(&own_host))
        .await
        .expect("router uji")
        .status();
    assert_eq!(accepted, StatusCode::OK);
}

#[tokio::test]
async fn token_terikat_ruang_kerja_binding() {
    let Some(pool) = setup().await else {
        return;
    };
    let foundation = new_foundation(&pool).await;
    let institution = new_institution(&pool, Some(foundation)).await;
    let other_foundation = new_foundation(&pool).await;
    let other_institution = new_institution(&pool, Some(other_foundation)).await;
    let host = format!("terikat-{}.test", suffix());
    let foundation_host = format!("yayasan-{}.test", suffix());

    bind(
        &pool,
        "INSTITUTION",
        institution,
        "WORKSPACE",
        None,
        &host,
        "/",
        "VERIFIED",
    )
    .await
    .expect("binding lembaga");
    bind(
        &pool,
        "FOUNDATION",
        foundation,
        "WORKSPACE",
        None,
        &foundation_host,
        "/",
        "VERIFIED",
    )
    .await
    .expect("binding yayasan");

    let lembaga = lookup(&pool, &host, "/").await.unwrap().expect("binding");
    assert!(lembaga.permits(Some(foundation), Some(institution), false));
    assert!(
        lembaga.permits(Some(foundation), None, false),
        "konteks yayasan induk boleh membuka domain lembaganya"
    );
    assert!(
        !lembaga.permits(Some(other_foundation), Some(other_institution), false),
        "token lembaga/yayasan lain ditolak"
    );
    assert!(
        !lembaga.permits(Some(foundation), Some(other_institution), false),
        "token lembaga lain pada yayasan yang sama ditolak"
    );
    assert!(lembaga.permits(None, None, true), "superadmin dikecualikan");

    let yayasan = lookup(&pool, &foundation_host, "/")
        .await
        .unwrap()
        .expect("binding yayasan");
    assert!(yayasan.permits(Some(foundation), Some(institution), false));
    assert!(!yayasan.permits(Some(other_foundation), Some(other_institution), false));
    assert!(
        yayasan.permits(Some(foundation), None, true),
        "superadmin tetap boleh"
    );
}

#[tokio::test]
async fn callback_tls_proxy_menandai_sertifikat_aktif() {
    use axum::{
        Router,
        body::Body,
        http::{Request, StatusCode},
    };
    use edutren_core::config::AppConfig;
    use edutren_core::domains::internal_router;
    use edutren_core::state::AppState;
    use tower::ServiceExt;

    let Some(pool) = setup().await else {
        return;
    };
    let institution = new_institution(&pool, None).await;
    let host = format!("tls-{}.test", suffix());
    let pending_host = format!("tls-pending-{}.test", suffix());

    bind(
        &pool,
        "INSTITUTION",
        institution,
        "WORKSPACE",
        None,
        &host,
        "/",
        "VERIFIED",
    )
    .await
    .expect("binding terverifikasi");
    bind(
        &pool,
        "INSTITUTION",
        institution,
        "WORKSPACE",
        None,
        &pending_host,
        "/",
        "PENDING",
    )
    .await
    .expect("binding pending");

    // Real flow: a successful verification marks tls_status PENDING.
    tenant::scope(
        bypass(),
        sqlx::query("UPDATE core_domain_bindings SET tls_status = 'PENDING' WHERE hostname = $1")
            .bind(&host)
            .execute(&pool),
    )
    .await
    .expect("status TLS awal");

    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    let app = |config: AppConfig| internal_router().with_state(AppState::new(pool.clone(), config));
    let report = |app: Router, secret: Option<&str>, domain: &str, status: &str| {
        let mut builder = Request::builder()
            .method("POST")
            .uri("/domain-tls")
            .header("content-type", "application/json");
        if let Some(secret) = secret {
            builder = builder.header("x-edutren-proxy-secret", secret);
        }
        app.oneshot(
            builder
                .body(Body::from(
                    serde_json::json!({ "domain": domain, "status": status }).to_string(),
                ))
                .expect("request uji"),
        )
    };
    let tls_status = |pool: PgPool, domain: String| async move {
        tenant::scope(
            bypass(),
            sqlx::query_scalar::<_, String>(
                "SELECT tls_status FROM core_domain_bindings WHERE hostname = $1",
            )
            .bind(domain)
            .fetch_one(&pool),
        )
        .await
        .expect("status TLS")
    };

    // The callback is disabled when the key is not configured yet.
    config.proxy_secret = None;
    assert_eq!(
        report(app(config.clone()), Some("kunci"), &host, "ACTIVE")
            .await
            .expect("router uji")
            .status(),
        StatusCode::FORBIDDEN
    );

    // A wrong key is rejected; the status does not change.
    config.proxy_secret = Some("kunci-proxy-uji".to_string());
    assert_eq!(
        report(app(config.clone()), Some("kunci-salah"), &host, "ACTIVE")
            .await
            .expect("router uji")
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(tls_status(pool.clone(), host.clone()).await, "PENDING");

    // Statuses other than ACTIVE/FAILED are rejected.
    assert_eq!(
        report(
            app(config.clone()),
            Some("kunci-proxy-uji"),
            &host,
            "TERBIT"
        )
        .await
        .expect("router uji")
        .status(),
        StatusCode::BAD_REQUEST
    );

    // A PENDING hostname may not get a TLS status yet.
    assert_eq!(
        report(
            app(config.clone()),
            Some("kunci-proxy-uji"),
            &pending_host,
            "ACTIVE"
        )
        .await
        .expect("router uji")
        .status(),
        StatusCode::NOT_FOUND
    );

    // Sertifikat terbit → tls_status ACTIVE.
    assert_eq!(
        report(
            app(config.clone()),
            Some("kunci-proxy-uji"),
            &host,
            "active"
        )
        .await
        .expect("router uji")
        .status(),
        StatusCode::OK
    );
    assert_eq!(tls_status(pool.clone(), host.clone()).await, "ACTIVE");
    assert!(tls_allowed(&pool, &host).await.expect("domain-ask"));

    // Issuance failed → domain-ask refuses.
    assert_eq!(
        report(app(config), Some("kunci-proxy-uji"), &host, "FAILED")
            .await
            .expect("router uji")
            .status(),
        StatusCode::OK
    );
    assert_eq!(tls_status(pool.clone(), host.clone()).await, "FAILED");
    assert!(!tls_allowed(&pool, &host).await.expect("domain-ask"));
}

#[tokio::test]
async fn menu_domain_grup_hanya_anggotanya() {
    let Some(pool) = setup().await else {
        return;
    };
    let institution = new_institution(&pool, None).await;
    let host = format!("menu-{}.test", suffix());
    bind(
        &pool,
        "INSTITUTION",
        institution,
        "GROUP",
        Some("formal"),
        &host,
        "/",
        "VERIFIED",
    )
    .await
    .expect("binding grup");

    let binding = lookup(&pool, &host, "/guru")
        .await
        .unwrap()
        .expect("domain grup dilayani");
    let modules = host_modules(&pool, &binding).await.expect("anggota grup");
    assert!(modules.iter().any(|code| code == "students"));
    assert!(modules.iter().any(|code| code == "academic"));
    assert!(!modules.iter().any(|code| code == "counseling"));
}
