//! Navigation audit Phase 4 (F-16…F-19): public pages without login are read from
//! the workspace that owns the Host, only when the module is active, and QR document
//! verification `/public/verify/{id}` is mounted in the gateway.
//! Real database; skipped when `DATABASE_URL` is unavailable.
mod common;

use axum::{
    Router,
    body::Body,
    extract::Request,
    http::{Method, StatusCode},
    middleware::from_fn,
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use serde_json::Value;
use sha2::{Digest, Sha256};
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
        eprintln!("uji halaman publik dilewati: DATABASE_URL tidak di-set");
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

/// Mounted like the gateway in embedded mode: public router + `public_scope`.
fn app(state: &AppState) -> Router {
    let public = edutren_core::domains::public_router()
        .merge(mod_website::public_router())
        .merge(mod_repository::public_router())
        .merge(mod_journal::public_router())
        .merge(mod_sign::public_router())
        .layer(from_fn(edutren_core::middleware::public_scope));
    Router::new()
        .nest("/api/v1/public", public)
        .with_state(state.clone())
}

async fn call(app: &Router, method: Method, uri: &str, body: Vec<u8>) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::from(body))
        .expect("request uji");
    let response = app.clone().oneshot(request).await.expect("router uji");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

async fn exec(pool: &PgPool, sql: &str, binds: &[Uuid]) {
    tenant::scope(bypass(), async {
        let mut query = sqlx::query(sql);
        for bind in binds {
            query = query.bind(*bind);
        }
        query.execute(pool).await.expect(sql);
    })
    .await;
}

struct Fixture {
    scope: Uuid,
    user: Uuid,
    host: String,
    document: Uuid,
}

async fn fixture(pool: &PgPool) -> Fixture {
    let scope = Uuid::now_v7();
    let user = Uuid::now_v7();
    let tag = Uuid::new_v4().simple().to_string()[..12].to_string();
    let host = format!("publik-{tag}.test");
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Sekolah Publik Uji')",
        )
        .bind(scope)
        .bind(format!("PUB{tag}"))
        .execute(pool)
        .await
        .expect("lembaga uji");
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Penanda Tangan Uji', 'x')",
        )
        .bind(user)
        .bind(format!("ttd-{tag}@uji.test"))
        .execute(pool)
        .await
        .expect("pengguna uji");
        sqlx::query(
            "INSERT INTO core_domain_bindings
             (id, scope_type, scope_id, target_type, target_code, hostname, path_prefix,
              kind, is_primary, verification_status, tls_status)
             VALUES ($1, 'INSTITUTION', $2, 'WORKSPACE', NULL, $3, '/', 'CUSTOM', FALSE,
                     'VERIFIED', 'ACTIVE')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .bind(&host)
        .execute(pool)
        .await
        .expect("binding domain uji");
        sqlx::query(
            "INSERT INTO m_website.cms_websites (id, scope_type, scope_id, name, slug, status)
             VALUES ($1, 'INSTITUTION', $2, 'Situs Sekolah Uji', $3, 'LIVE')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .bind(format!("situs-{tag}"))
        .execute(pool)
        .await
        .expect("situs uji");
        for (status, title) in [("PUBLISHED", "Skripsi Terbit"), ("DRAFT", "Skripsi Draf")] {
            sqlx::query(
                "INSERT INTO m_repository.repo_items
                 (id, scope_type, scope_id, item_type, title, authors, status)
                 VALUES ($1, 'INSTITUTION', $2, 'SKRIPSI', $3, 'Penulis Uji', $4)",
            )
            .bind(Uuid::now_v7())
            .bind(scope)
            .bind(title)
            .bind(status)
            .execute(pool)
            .await
            .expect("item repositori uji");
        }
    })
    .await;
    let journal = Uuid::now_v7();
    exec(
        pool,
        "INSERT INTO m_journal.jrn_journals (id, scope_type, scope_id, name)
         VALUES ($1, 'INSTITUTION', $2, 'Jurnal Uji')",
        &[journal, scope],
    )
    .await;
    for (status, title) in [
        ("PUBLISHED", "Artikel Terbit"),
        ("UNDER_REVIEW", "Artikel Ditinjau"),
    ] {
        tenant::scope(
            bypass(),
            sqlx::query(
                "INSERT INTO m_journal.jrn_submissions
                 (id, scope_type, scope_id, journal_id, title, abstract, author_name,
                  author_email, status)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, 'Abstrak.', 'Penulis',
                         'rahasia@uji.test', $5)",
            )
            .bind(Uuid::now_v7())
            .bind(scope)
            .bind(journal)
            .bind(title)
            .bind(status)
            .execute(pool),
        )
        .await
        .expect("naskah uji");
    }
    let document = Uuid::now_v7();
    let pdf = b"%PDF-1.4 uji".to_vec();
    let pdf_sha = hex::encode(Sha256::digest(&pdf));
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO m_sign.mod_sign_documents
             (id, scope_type, scope_id, title, sha256_hex, verification_url, pdf_bytes,
              signed_by, pdf_sha256, ip_address)
             VALUES ($1, 'INSTITUTION', $2, 'Ijazah Uji', $3, 'http://uji/verify', $4, $5, $6,
                     '203.0.113.9')",
        )
        .bind(document)
        .bind(scope)
        .bind("a".repeat(64))
        .bind(&pdf)
        .bind(user)
        .bind(&pdf_sha)
        .execute(pool),
    )
    .await
    .expect("dokumen uji");
    Fixture {
        scope,
        user,
        host,
        document,
    }
}

async fn enable(pool: &PgPool, scope: Uuid, modules: &[&str]) {
    for module in modules {
        tenant::scope(
            bypass(),
            sqlx::query(
                "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
                 VALUES ($1, 'INSTITUTION', $2, $3)",
            )
            .bind(Uuid::now_v7())
            .bind(scope)
            .bind(*module)
            .execute(pool),
        )
        .await
        .expect("aktifkan modul uji");
    }
}

async fn cleanup(_app_pool: &PgPool, fx: &Fixture) {
    // Sealed documents are guarded by the BR-GOV-02 trigger; only test fixtures are deleted,
    // with that trigger turned off just for this transaction (transactional DDL; other sessions
    // never see it off). `ALTER TABLE ... DISABLE TRIGGER` only needs the table owner's
    // privilege (not superuser), so the cleanup uses the migration URL.
    let owner_url = std::env::var("EDUTREN_TEST_MIGRATE_URL")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .expect("URL basis data uji");
    let owner = edutren_core::db::create_pg_pool(&owner_url, 1)
        .await
        .expect("koneksi bersih-bersih");
    let pool = &owner;
    tenant::scope(bypass(), async {
        let mut tx = pool.begin().await.expect("tx bersih-bersih");
        sqlx::query(
            "ALTER TABLE m_sign.mod_sign_documents DISABLE TRIGGER trg_sign_documents_immutable",
        )
        .execute(&mut *tx)
        .await
        .expect("matikan trigger sementara");
        sqlx::query("DELETE FROM m_sign.mod_sign_documents WHERE id = $1")
            .bind(fx.document)
            .execute(&mut *tx)
            .await
            .expect("hapus dokumen uji");
        sqlx::query(
            "ALTER TABLE m_sign.mod_sign_documents ENABLE TRIGGER trg_sign_documents_immutable",
        )
        .execute(&mut *tx)
        .await
        .expect("nyalakan trigger kembali");
        tx.commit().await.expect("commit bersih-bersih");
    })
    .await;
    for sql in [
        "DELETE FROM m_journal.jrn_submissions WHERE scope_id = $1",
        "DELETE FROM m_journal.jrn_journals WHERE scope_id = $1",
        "DELETE FROM m_repository.repo_items WHERE scope_id = $1",
        "DELETE FROM m_website.cms_websites WHERE scope_id = $1",
        "DELETE FROM core_workspace_modules WHERE scope_id = $1",
        "DELETE FROM core_domain_bindings WHERE scope_id = $1",
        "DELETE FROM core_institutions WHERE id = $1",
    ] {
        exec(pool, sql, &[fx.scope]).await;
    }
    exec(pool, "DELETE FROM core_users WHERE id = $1", &[fx.user]).await;
}

#[tokio::test]
async fn halaman_publik_mengikuti_host_dan_modul_aktif() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = fixture(&pool).await;
    let app = app(&state);
    let host = fx.host.clone();

    // Module not active yet: all public pages return a uniform 404, host-context empty.
    for uri in [
        format!("/api/v1/public/websites?host={host}"),
        format!("/api/v1/public/repository/items?host={host}"),
        format!("/api/v1/public/journals?host={host}"),
    ] {
        let (status, body) = call(&app, Method::GET, &uri, Vec::new()).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri}: {body}");
        assert_eq!(body["error"]["code"], "PUBLIC_PAGE_NOT_FOUND", "{uri}");
    }
    let (status, body) = call(
        &app,
        Method::GET,
        &format!("/api/v1/public/host-context?host={host}"),
        Vec::new(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["workspace_name"], "Sekolah Publik Uji");
    assert_eq!(body["data"]["public_modules"], serde_json::json!([]));
    assert!(body["data"]["admission_institution_id"].is_null());

    enable(
        &pool,
        fx.scope,
        &["website", "students", "repository", "journal"],
    )
    .await;
    // The module registry cache has a 5 s TTL; a new state ensures a fresh read.
    let app = self::app(&AppState::new(pool.clone(), state.config.clone()));

    let (status, body) = call(
        &app,
        Method::GET,
        &format!("/api/v1/public/host-context?host={host}"),
        Vec::new(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"]["public_modules"],
        serde_json::json!(["website", "students", "repository", "journal"])
    );
    assert_eq!(
        body["data"]["admission_institution_id"],
        fx.scope.to_string()
    );

    let (status, body) = call(
        &app,
        Method::GET,
        &format!("/api/v1/public/websites?host={host}"),
        Vec::new(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["name"], "Situs Sekolah Uji");

    let (status, body) = call(
        &app,
        Method::GET,
        &format!("/api/v1/public/repository/items?host={host}"),
        Vec::new(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let titles: Vec<&str> = body["data"]
        .as_array()
        .expect("item")
        .iter()
        .filter_map(|item| item["title"].as_str())
        .collect();
    assert_eq!(titles, vec!["Skripsi Terbit"], "draf tidak tampil");

    // Harvesters get the current title and author, not the metadata stored on the first day.
    let request = Request::builder()
        .uri(format!(
            "/api/v1/public/repository/oai?verb=ListRecords&host={host}"
        ))
        .body(Body::empty())
        .expect("request uji");
    let response = app.clone().oneshot(request).await.expect("router uji");
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let xml = String::from_utf8_lossy(&bytes);
    assert!(
        xml.contains("<dc:title>Skripsi Terbit</dc:title><dc:creator>Penulis Uji</dc:creator>"),
        "{xml}"
    );

    let (status, body) = call(
        &app,
        Method::GET,
        &format!("/api/v1/public/journals?host={host}"),
        Vec::new(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let journals = body["data"].as_array().expect("jurnal");
    assert_eq!(journals.len(), 1);
    let articles = journals[0]["articles"].as_array().expect("artikel");
    assert_eq!(articles.len(), 1, "hanya naskah terbit: {body}");
    assert_eq!(articles[0]["title"], "Artikel Terbit");
    assert!(
        !body.to_string().contains("rahasia@uji.test"),
        "email penulis tidak boleh tampil"
    );

    // Another Host does not read this workspace.
    let (status, _) = call(
        &app,
        Method::GET,
        "/api/v1/public/journals?host=tidak-terikat.test",
        Vec::new(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // QR verification: the sealed document, the intact file matches, one byte off is rejected.
    let (status, body) = call(
        &app,
        Method::GET,
        &format!("/api/v1/public/verify/{}", fx.document),
        Vec::new(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["verdict"], "SAH_DAN_TERSEGEL");
    assert_ne!(body["data"]["signer_ip"], "203.0.113.9", "IP disamarkan");
    let (status, body) = call(
        &app,
        Method::POST,
        &format!("/api/v1/public/verify/{}/check-file", fx.document),
        b"%PDF-1.4 uji".to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["file_matches_seal"], true);
    let (_, body) = call(
        &app,
        Method::POST,
        &format!("/api/v1/public/verify/{}/check-file", fx.document),
        b"%PDF-1.4 ujI".to_vec(),
    )
    .await;
    assert_eq!(body["data"]["verdict"], "BERKAS_TIDAK_COCOK");
    let (status, _) = call(
        &app,
        Method::GET,
        &format!("/api/v1/public/verify/{}", Uuid::now_v7()),
        Vec::new(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    cleanup(&pool, &fx).await;
}
