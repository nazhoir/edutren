//! T-023: ruang kerja A tidak dapat membaca atau mengubah data ruang kerja B.
//!
//! Uji ini memakai database sungguhan. Bila `DATABASE_URL` tidak tersedia
//! (mis. `cargo test` tanpa Postgres), uji dilewati dengan pesan, bukan gagal.

use postren_core::config::AppConfig;
use postren_core::middleware::{AuthContext, ClientPlatform};
use postren_core::state::AppState;
use postren_shared::AppError;
use sqlx::PgPool;
use uuid::Uuid;

fn auth_for_scope(institution_id: Uuid) -> AuthContext {
    AuthContext {
        user_id: Uuid::now_v7(),
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(institution_id),
        role_code: Some("INSTITUTION_ADMIN".to_string()),
        is_superadmin: false,
        client_platform: ClientPlatform::Web,
        brand_app_id: None,
        client_ip: None,
        user_agent: None,
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("T-023 dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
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
    let student_b = insert_student(&pool, scope_b).await;
    let invoice_b = insert_invoice(&pool, scope_b, student_b).await;

    let foreign = mod_invoicing::get_invoice(&state, &auth_for_scope(scope_a), invoice_b).await;
    assert!(matches!(foreign, Err(AppError::NotFound { .. })));

    let own = mod_invoicing::get_invoice(&state, &auth_for_scope(scope_b), invoice_b).await;
    assert!(own.is_ok());

    sqlx::query("DELETE FROM mod_invoices WHERE scope_id = $1")
        .bind(scope_b)
        .execute(&pool)
        .await
        .expect("bersihkan tagihan");
    sqlx::query("DELETE FROM mod_students WHERE scope_id = $1")
        .bind(scope_b)
        .execute(&pool)
        .await
        .expect("bersihkan siswa");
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

    let foreign = mod_inventory::deduct_stock(&state, &auth_for_scope(scope_a), item_id, 1).await;
    assert!(matches!(foreign, Err(AppError::NotFound { .. })));
    let quantity: i64 =
        sqlx::query_scalar("SELECT quantity FROM mod_inventory_stock WHERE item_id = $1")
            .bind(item_id)
            .fetch_one(&pool)
            .await
            .expect("baca stok");
    assert_eq!(quantity, 10);

    let own = mod_inventory::deduct_stock(&state, &auth_for_scope(scope_b), item_id, 1).await;
    assert!(own.is_ok());
    let quantity: i64 =
        sqlx::query_scalar("SELECT quantity FROM mod_inventory_stock WHERE item_id = $1")
            .bind(item_id)
            .fetch_one(&pool)
            .await
            .expect("baca stok");
    assert_eq!(quantity, 9);

    sqlx::query("DELETE FROM mod_inventory_items WHERE scope_id = $1")
        .bind(scope_b)
        .execute(&pool)
        .await
        .expect("bersihkan barang");
    sqlx::query("DELETE FROM mod_inventory_warehouses WHERE id = $1")
        .bind(warehouse_id)
        .execute(&pool)
        .await
        .expect("bersihkan gudang");
}
