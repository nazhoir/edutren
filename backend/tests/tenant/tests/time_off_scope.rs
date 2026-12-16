//! Pemulihan gate WP-2.1: `create_request` cuti menautkan `approval_id` dan membaca
//! hasil hanya di ruang kerja aktif. Uji memakai database sungguhan; dilewati bila
//! `DATABASE_URL` tidak tersedia.

use axum::{Json, extract::State};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::AuthContext;
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use serde_json::json;
use sqlx::PgPool;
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
        eprintln!("uji cuti dilewati: DATABASE_URL tidak di-set");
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

#[tokio::test]
async fn pengajuan_cuti_menautkan_approval_di_ruang_kerja_sendiri() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let (user, employee) = tenant::scope(bypass(), async {
        let person = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO core_persons (id, nik, full_name, birth_date) VALUES ($1, $2, 'Guru', '1990-01-01')",
        )
        .bind(person)
        .bind(format!("P{}", &person.simple().to_string()[16..]))
        .execute(&pool)
        .await
        .unwrap();
        let employee = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_employees (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Guru', '1990-01-01', $4)",
        )
        .bind(employee)
        .bind(scope)
        .bind(format!("E{}", &employee.simple().to_string()[14..]))
        .bind(person)
        .execute(&pool)
        .await
        .unwrap();
        let user = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash, person_id)
             VALUES ($1, $2, 'Guru', 'x', $3)",
        )
        .bind(user)
        .bind(format!("cuti-{}@example.test", user.simple()))
        .bind(person)
        .execute(&pool)
        .await
        .unwrap();
        (user, employee)
    })
    .await;
    let mut auth = AuthContext::system(user, None, Some(scope));
    auth.role_code = Some("TEACHER".into());

    let created = tenant::scope(
        TenantContext {
            foundation_id: None,
            institution_id: Some(scope),
            bypass: false,
        },
        mod_time_off::create_request(
            State(state.clone()),
            auth,
            Json(
                serde_json::from_value(json!({
                    "employee_id": employee,
                    "leave_type": "SAKIT",
                    "start_date": "2027-02-01",
                    "end_date": "2027-02-02",
                }))
                .unwrap(),
            ),
        ),
    )
    .await
    .expect("pengajuan cuti");
    assert_eq!(created.0.data.employee_id, employee);
    assert_eq!(created.0.data.status, "PENDING");

    let (approval, row_scope): (Option<Uuid>, Uuid) = tenant::scope(
        bypass(),
        sqlx::query_as("SELECT approval_id, scope_id FROM mod_leave_requests WHERE id = $1")
            .bind(created.0.data.id)
            .fetch_one(&pool),
    )
    .await
    .unwrap();
    assert!(
        approval.is_some(),
        "approval_id tertaut lewat UPDATE ber-scope"
    );
    assert_eq!(row_scope, scope);
}
