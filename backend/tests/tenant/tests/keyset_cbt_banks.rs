//! F4.01: keyset pagination for the question bank list. Tests: consecutive pages are complete without duplicates, and banks from
//! other workspaces are not included.

mod common;

use axum::extract::{Query, State};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::KeysetQuery;
use sqlx::PgPool;
use uuid::Uuid;

fn auth_for(scope_id: Uuid, user_id: Uuid) -> AuthContext {
    AuthContext {
        user_id,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(scope_id),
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

fn tenant_for(scope_id: Uuid) -> TenantContext {
    TenantContext {
        foundation_id: None,
        institution_id: Some(scope_id),
        bypass: false,
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji keyset dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let state = AppState::new(
        pool.clone(),
        AppConfig::from_env().expect("konfigurasi uji"),
    );
    Some((state, pool))
}

#[tokio::test]
async fn halaman_keyset_bank_soal_lengkap_dan_terisolasi() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let other = Uuid::now_v7();
    let user = Uuid::now_v7();
    let auth = auth_for(scope, user);

    // Five banks in this workspace, one in another (must not appear).
    let names = ["Matematika", "Bahasa", "Fisika", "Biologi", "Kimia"];
    tenant::scope(
        TenantContext {
            bypass: true,
            ..Default::default()
        },
        async {
            for name in names {
                sqlx::query(
                    "INSERT INTO m_cbt.cbt_question_banks (id, scope_type, scope_id, name, subject)
                 VALUES ($1, 'INSTITUTION', $2, $3, 'UMUM')",
                )
                .bind(Uuid::now_v7())
                .bind(scope)
                .bind(format!("Uji {name}"))
                .execute(&pool)
                .await
                .expect("bank uji");
            }
            sqlx::query(
                "INSERT INTO m_cbt.cbt_question_banks (id, scope_type, scope_id, name, subject)
             VALUES ($1, 'INSTITUTION', $2, 'Uji Lain', 'UMUM')",
            )
            .bind(Uuid::now_v7())
            .bind(other)
            .execute(&pool)
            .await
            .expect("bank ruang lain");
        },
    )
    .await;

    // Fetch with a page size of 2 until exhausted.
    let mut seen: Vec<String> = Vec::new();
    let mut cursor: Option<Uuid> = None;
    let mut pages = 0;
    loop {
        let response = tenant::scope(
            tenant_for(scope),
            mod_cbt::list_banks(
                State(state.clone()),
                auth.clone(),
                Query(KeysetQuery {
                    cursor,
                    limit: Some(2),
                }),
            ),
        )
        .await
        .expect("daftar bank");
        pages += 1;
        assert!(pages <= 10, "paginasi tidak berhenti");
        let body = response.0;
        seen.extend(body.data.iter().map(|row| row.name.clone()));
        if !body.meta.has_more {
            assert!(body.meta.next_cursor.is_none());
            break;
        }
        cursor = body.meta.next_cursor;
        assert!(cursor.is_some());
    }

    let mut expected: Vec<String> = names.iter().map(|n| format!("Uji {n}")).collect();
    expected.sort();
    assert_eq!(
        seen, expected,
        "urut nama, tanpa duplikat, tanpa bank ruang lain"
    );
    assert_eq!(pages, 3, "5 bank dengan ukuran halaman 2");

    tenant::scope(
        TenantContext {
            bypass: true,
            ..Default::default()
        },
        async {
            for id in [scope, other] {
                sqlx::query("DELETE FROM m_cbt.cbt_question_banks WHERE scope_id = $1")
                    .bind(id)
                    .execute(&pool)
                    .await
                    .expect("bersihkan");
            }
        },
    )
    .await;
}
