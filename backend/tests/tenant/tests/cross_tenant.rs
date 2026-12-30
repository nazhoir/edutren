//! Workspace A cannot read or change workspace B's data.
//! The application role without a tenant context sees no rows at all.
//!
//! This test uses a real database. When `DATABASE_URL` is unavailable
//! (e.g. `cargo test` without Postgres), the test is skipped with a message, not failed.

mod common;

use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::AppError;
use sqlx::{Connection, PgConnection, PgPool};
use uuid::Uuid;

fn auth_for_scope(institution_id: Uuid) -> AuthContext {
    AuthContext {
        user_id: Uuid::now_v7(),
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(institution_id),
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

fn tenant_for(institution_id: Uuid) -> TenantContext {
    TenantContext {
        foundation_id: None,
        institution_id: Some(institution_id),
        bypass: false,
    }
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 2).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let state = AppState::new(
        pool.clone(),
        AppConfig::from_env().expect("konfigurasi uji"),
    );
    Some((state, pool))
}

async fn insert_student(pool: &PgPool, scope_id: Uuid) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
         VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Uji', '2010-01-01')",
    )
    .bind(id)
    .bind(scope_id)
    .bind(format!("N{}", &id.simple().to_string()[..18]))
    .execute(pool)
    .await
    .expect("siswa uji");
    id
}

async fn insert_invoice(pool: &PgPool, scope_id: Uuid, student_id: Uuid) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO mod_invoices
            (id, scope_type, scope_id, invoice_number, student_id, total_minor)
         VALUES ($1, 'INSTITUTION', $2, $3, $4, 100000)",
    )
    .bind(id)
    .bind(scope_id)
    .bind(format!("INV-{id}"))
    .bind(student_id)
    .execute(pool)
    .await
    .expect("tagihan uji");
    id
}

#[tokio::test]
async fn invoice_dari_tenant_lain_tidak_terbaca() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope_a = Uuid::now_v7();
    let scope_b = Uuid::now_v7();
    let (student_b, invoice_b) = tenant::scope(bypass(), async {
        let student_id = insert_student(&pool, scope_b).await;
        let invoice_id = insert_invoice(&pool, scope_b, student_id).await;
        (student_id, invoice_id)
    })
    .await;

    let foreign = tenant::scope(
        tenant_for(scope_a),
        mod_invoicing::get_invoice(&state, &auth_for_scope(scope_a), invoice_b),
    )
    .await;
    assert!(matches!(foreign, Err(AppError::NotFound { .. })));

    let own = tenant::scope(
        tenant_for(scope_b),
        mod_invoicing::get_invoice(&state, &auth_for_scope(scope_b), invoice_b),
    )
    .await;
    assert!(own.is_ok());

    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM mod_invoices WHERE scope_id = $1")
            .bind(scope_b)
            .execute(&pool)
            .await
            .expect("bersihkan tagihan");
        sqlx::query("DELETE FROM mod_students WHERE id = $1")
            .bind(student_b)
            .execute(&pool)
            .await
            .expect("bersihkan siswa");
    })
    .await;
}

#[tokio::test]
async fn stok_tenant_lain_tidak_terpotong() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope_a = Uuid::now_v7();
    let scope_b = Uuid::now_v7();
    let warehouse_id = Uuid::now_v7();
    let item_id = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO mod_inventory_warehouses (id, scope_type, scope_id, code, name)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Gudang Uji')",
        )
        .bind(warehouse_id)
        .bind(scope_b)
        .bind(format!("WH-{warehouse_id}"))
        .execute(&pool)
        .await
        .expect("gudang uji");
        sqlx::query(
            "INSERT INTO mod_inventory_items (id, scope_type, scope_id, warehouse_id, sku, name)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, 'Barang Uji')",
        )
        .bind(item_id)
        .bind(scope_b)
        .bind(warehouse_id)
        .bind(format!("SKU-{item_id}"))
        .execute(&pool)
        .await
        .expect("barang uji");
        sqlx::query("INSERT INTO mod_inventory_stock (item_id, quantity) VALUES ($1, 10)")
            .bind(item_id)
            .execute(&pool)
            .await
            .expect("stok uji");
    })
    .await;

    let foreign = tenant::scope(
        tenant_for(scope_a),
        mod_inventory::deduct_stock(&state, &auth_for_scope(scope_a), item_id, 1),
    )
    .await;
    assert!(matches!(foreign, Err(AppError::NotFound { .. })));
    let quantity: i64 = tenant::scope(
        bypass(),
        sqlx::query_scalar("SELECT quantity FROM mod_inventory_stock WHERE item_id = $1")
            .bind(item_id)
            .fetch_one(&pool),
    )
    .await
    .expect("baca stok");
    assert_eq!(quantity, 10);

    let own = tenant::scope(
        tenant_for(scope_b),
        mod_inventory::deduct_stock(&state, &auth_for_scope(scope_b), item_id, 1),
    )
    .await;
    assert!(own.is_ok());
    let quantity: i64 = tenant::scope(
        bypass(),
        sqlx::query_scalar("SELECT quantity FROM mod_inventory_stock WHERE item_id = $1")
            .bind(item_id)
            .fetch_one(&pool),
    )
    .await
    .expect("baca stok");
    assert_eq!(quantity, 9);

    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM mod_inventory_items WHERE id = $1")
            .bind(item_id)
            .execute(&pool)
            .await
            .expect("bersihkan barang");
        sqlx::query("DELETE FROM mod_inventory_warehouses WHERE id = $1")
            .bind(warehouse_id)
            .execute(&pool)
            .await
            .expect("bersihkan gudang");
    })
    .await;
}

/// The application role (not the owner, without BYPASSRLS) sees no rows
/// when the tenant context is not set, and sees them after the context is set.
#[tokio::test]
async fn role_aplikasi_tanpa_konteks_melihat_nol_baris() {
    let Some((_state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let (student, invoice) = tenant::scope(bypass(), async {
        let student_id = insert_student(&pool, scope).await;
        let invoice_id = insert_invoice(&pool, scope, student_id).await;
        (student_id, invoice_id)
    })
    .await;

    let _ = dotenvy::from_filename("../../.env");
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let mut conn = PgConnection::connect(&url).await.expect("koneksi role uji");
    sqlx::query("SELECT set_config('search_path', $1, false)")
        .bind(edutren_core::db::MODULE_SCHEMAS)
        .execute(&mut conn)
        .await
        .expect("search_path skema modul");
    sqlx::query("SET ROLE edutren_app")
        .execute(&mut conn)
        .await
        .expect("SET ROLE edutren_app");

    let visible: i64 = sqlx::query_scalar("SELECT count(*) FROM mod_invoices")
        .fetch_one(&mut conn)
        .await
        .expect("hitung tanpa konteks");
    assert_eq!(
        visible, 0,
        "role aplikasi tanpa konteks harus melihat 0 baris"
    );

    sqlx::query("SELECT set_config('app.current_institution_id', $1, false)")
        .bind(scope.to_string())
        .execute(&mut conn)
        .await
        .expect("set konteks tenant");
    let visible: i64 = sqlx::query_scalar("SELECT count(*) FROM mod_invoices WHERE scope_id = $1")
        .bind(scope)
        .fetch_one(&mut conn)
        .await
        .expect("hitung dengan konteks");
    assert_eq!(visible, 1);

    drop(conn);
    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM mod_invoices WHERE id = $1")
            .bind(invoice)
            .execute(&pool)
            .await
            .expect("bersihkan tagihan");
        sqlx::query("DELETE FROM mod_students WHERE id = $1")
            .bind(student)
            .execute(&pool)
            .await
            .expect("bersihkan siswa");
    })
    .await;
}

/// Accounts made by a Google or Microsoft sign-in belong to the school as STUDENT or GUARDIAN.
/// The application role must see them there, and nowhere else.
#[tokio::test]
async fn role_aplikasi_melihat_akun_portal_lembaganya_saja() {
    let Some((_state, pool)) = setup().await else {
        return;
    };
    let [school, other, user] = [(); 3].map(|()| Uuid::now_v7());
    let kinds = ["GUARDIAN", "INSTITUTION", "STUDENT"];
    tenant::scope(bypass(), async {
        for id in [school, other] {
            sqlx::query(
                "INSERT INTO core_institutions (id, governance_mode, category, code, name)
                 VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Sekolah Akun Portal')",
            )
            .bind(id)
            .bind(format!("AP{}", &id.simple().to_string()[20..]))
            .execute(&pool)
            .await
            .expect("lembaga uji");
        }
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Akun Portal', 'x')",
        )
        .bind(user)
        .bind(format!("portal-{user}@uji.test"))
        .execute(&pool)
        .await
        .expect("pengguna uji");
        for kind in kinds {
            sqlx::query(
                "INSERT INTO core_context_memberships
                     (id, user_id, scope_type, institution_id, role_code)
                 VALUES ($1, $2, $3, $4, 'GUARDIAN')",
            )
            .bind(Uuid::now_v7())
            .bind(user)
            .bind(kind)
            .bind(school)
            .execute(&pool)
            .await
            .expect("keanggotaan uji");
        }
    })
    .await;

    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let mut conn = PgConnection::connect(&url).await.expect("koneksi role uji");
    sqlx::query("SET ROLE edutren_app")
        .execute(&mut conn)
        .await
        .expect("SET ROLE edutren_app");
    let mut seen = Vec::new();
    for id in [school, other] {
        sqlx::query("SELECT set_config('app.current_institution_id', $1, false)")
            .bind(id.to_string())
            .execute(&mut conn)
            .await
            .expect("set konteks tenant");
        let rows: Vec<String> = sqlx::query_scalar(
            "SELECT scope_type FROM core_context_memberships WHERE user_id = $1
             ORDER BY scope_type",
        )
        .bind(user)
        .fetch_all(&mut conn)
        .await
        .expect("baca keanggotaan");
        seen.push(rows);
    }
    drop(conn);
    tenant::scope(bypass(), async {
        for sql in [
            "DELETE FROM core_users WHERE id = ANY($1)",
            "DELETE FROM core_institutions WHERE id = ANY($1)",
        ] {
            sqlx::query(sql)
                .bind(vec![user, school, other])
                .execute(&pool)
                .await
                .expect("bersihkan akun portal");
        }
    })
    .await;
    assert_eq!(seen[0], kinds);
    assert!(seen[1].is_empty(), "lembaga lain: {:?}", seen[1]);
}
