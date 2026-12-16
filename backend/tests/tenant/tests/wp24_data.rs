//! WP-2.4: denda tanpa `f64` (T-100), paginasi keyset (T-103), dan duplikat nota
//! berdasarkan hash server (T-105). Uji memakai database sungguhan; dilewati bila
//! `DATABASE_URL` tidak tersedia.

use std::collections::HashSet;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use postren_core::config::AppConfig;
use postren_core::db::create_pg_pool;
use postren_core::middleware::AuthContext;
use postren_core::state::AppState;
use postren_core::tenant::{self, TenantContext};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

fn tenant_for(scope: Uuid) -> TenantContext {
    TenantContext {
        foundation_id: None,
        institution_id: Some(scope),
        bypass: false,
    }
}

fn admin(scope: Uuid, user: Uuid) -> AuthContext {
    let mut auth = AuthContext::system(user, None, Some(scope));
    auth.role_code = Some("INSTITUTION_ADMIN".into());
    auth
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji WP-2.4 dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("migrasi database uji");
    let state = AppState::new(
        pool.clone(),
        AppConfig::from_env().expect("konfigurasi uji"),
    );
    Some((state, pool))
}

async fn user(pool: &PgPool, person: Option<Uuid>) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_users (id, email, full_name, password_hash, person_id)
         VALUES ($1, $2, 'Penguji', 'x', $3)",
    )
    .bind(id)
    .bind(format!("uji-{}@example.test", id.simple()))
    .bind(person)
    .execute(pool)
    .await
    .expect("pengguna uji");
    id
}

/// T-100: denda Rp1.500,50 tersimpan dan terbaca tepat (150050 sen), dan kolom
/// lama `NUMERIC` tetap terisi selama tahap expand.
#[tokio::test]
async fn denda_perpustakaan_tepat_tanpa_float() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let (librarian, loan) = tenant::scope(bypass(), async {
        let librarian = user(&pool, None).await;
        let student = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Peminjam', '2010-01-01')",
        )
        .bind(student)
        .bind(scope)
        .bind(format!("N{}", &student.simple().to_string()[14..]))
        .execute(&pool)
        .await
        .unwrap();
        let (book, copy, loan) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        sqlx::query(
            "INSERT INTO lib_catalog_books (id, scope_type, scope_id, title) VALUES ($1, 'INSTITUTION', $2, 'Buku')",
        )
        .bind(book)
        .bind(scope)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO lib_book_copies (id, scope_type, scope_id, book_id, barcode, status)
             VALUES ($1, 'INSTITUTION', $2, $3, 'BC-1', 'LOANED')",
        )
        .bind(copy)
        .bind(scope)
        .bind(book)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO lib_circulations (id, scope_type, scope_id, copy_id, student_id, borrowed_on, due_on)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, CURRENT_DATE - 10, CURRENT_DATE - 3)",
        )
        .bind(loan)
        .bind(scope)
        .bind(copy)
        .bind(student)
        .execute(&pool)
        .await
        .unwrap();
        (librarian, loan)
    })
    .await;

    let returned = tenant::scope(
        tenant_for(scope),
        mod_library::return_copy(
            State(state.clone()),
            admin(scope, librarian),
            Path(loan),
            Json(serde_json::from_value(json!({ "fine_amount_minor": 150_050 })).unwrap()),
        ),
    )
    .await
    .expect("pengembalian");
    assert_eq!(returned.0.data.fine_amount_minor, 150_050);

    let (minor, legacy): (i64, String) = tenant::scope(
        tenant_for(scope),
        sqlx::query_as(
            "SELECT fine_amount_minor, fine_amount::text FROM lib_circulations WHERE id = $1",
        )
        .bind(loan)
        .fetch_one(&pool),
    )
    .await
    .unwrap();
    assert_eq!(minor, 150_050);
    assert_eq!(legacy, "1500.50");
}

/// T-103: 230 pegawai ditelusuri lengkap dengan halaman 100 tanpa OFFSET.
#[tokio::test]
async fn paginasi_keyset_menelusuri_lebih_dari_200_baris() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let reader = tenant::scope(bypass(), async {
        for i in 0..230 {
            let id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO mod_employees (id, scope_type, scope_id, nik, full_name, birth_date)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, '1990-01-01')",
            )
            .bind(id)
            .bind(scope)
            .bind(format!("E{}", &id.simple().to_string()[14..]))
            .bind(format!("Pegawai {i}"))
            .execute(&pool)
            .await
            .unwrap();
        }
        user(&pool, None).await
    })
    .await;

    let mut seen = HashSet::new();
    let mut cursor: Option<Uuid> = None;
    let mut pages = 0;
    loop {
        let query = json!({ "limit": 100, "cursor": cursor });
        let page = tenant::scope(
            tenant_for(scope),
            mod_employees::list(
                State(state.clone()),
                admin(scope, reader),
                Query(serde_json::from_value(query).unwrap()),
            ),
        )
        .await
        .expect("halaman pegawai");
        pages += 1;
        for row in &page.0.data {
            assert!(seen.insert(row.id), "baris ganda antar halaman");
        }
        if !page.0.meta.has_more {
            break;
        }
        cursor = page.0.meta.next_cursor;
    }
    assert_eq!(seen.len(), 230);
    assert_eq!(pages, 3);

    // Tanpa parameter: perilaku lama (200 baris) tetap, dengan penanda halaman.
    let default_page = tenant::scope(
        tenant_for(scope),
        mod_employees::list(
            State(state.clone()),
            admin(scope, reader),
            Query(serde_json::from_value(json!({})).unwrap()),
        ),
    )
    .await
    .unwrap();
    assert_eq!(default_page.0.data.len(), 200);
    assert!(default_page.0.meta.has_more);
}

/// T-105: nota sama (hash berkas atau nomor) pada bulan yang sama ditandai
/// duplikat dan tetap tersimpan untuk diperiksa.
#[tokio::test]
async fn nota_sama_ditandai_duplikat_bukan_ditolak() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let (owner, employee) = tenant::scope(bypass(), async {
        let person = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO core_persons (id, nik, full_name, birth_date) VALUES ($1, $2, 'Pegawai', '1990-01-01')",
        )
        .bind(person)
        .bind(format!("P{}", &person.simple().to_string()[16..]))
        .execute(&pool)
        .await
        .unwrap();
        let employee = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_employees (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Pegawai', '1990-01-01', $4)",
        )
        .bind(employee)
        .bind(scope)
        .bind(format!("E{}", &employee.simple().to_string()[14..]))
        .bind(person)
        .execute(&pool)
        .await
        .unwrap();
        (user(&pool, Some(person)).await, employee)
    })
    .await;
    let auth = admin(scope, owner);
    let claim = |key: &str, number: Option<&str>, file: Option<&str>| {
        json!({
            "employee_id": employee,
            "amount_minor": 50_000,
            "receipt_key": key,
            "receipt_number": number,
            "receipt_base64": file,
        })
    };
    let mut results = Vec::new();
    // "nota-A" dan "nota-B" dalam base64.
    for body in [
        claim("k1", Some("INV-001"), Some("bm90YS1B")),
        claim("k2", None, Some("bm90YS1B")),
        claim("k3", Some("INV-001"), Some("bm90YS1C")),
        claim("k4", Some("INV-999"), Some("bm90YS1D")),
    ] {
        let created = tenant::scope(
            tenant_for(scope),
            mod_expenses::create_claim(
                State(state.clone()),
                auth.clone(),
                Json(serde_json::from_value(body).unwrap()),
            ),
        )
        .await
        .expect("klaim");
        results.push(created.0.data);
    }
    let first = results[0].id;
    assert_eq!(
        results[0].receipt_sha256.as_deref(),
        Some(postren_shared::DocumentPdfQrEngine::sha256_hex(b"nota-A").as_str())
    );
    assert_eq!(results[0].duplicate_of_claim_id, None);
    assert_eq!(results[1].duplicate_of_claim_id, Some(first), "hash sama");
    assert_eq!(results[2].duplicate_of_claim_id, Some(first), "nomor sama");
    assert_eq!(results[3].duplicate_of_claim_id, None);
    assert!(results.iter().all(|c| c.status == "PENDING"));
}
