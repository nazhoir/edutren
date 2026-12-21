//! Report card phase: report period CRUD (10 types), validation, tenant limits, RBAC, and PDF.
//!
//! The tests use a real database; skipped when `DATABASE_URL` is unavailable.

mod common;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform, ContextScopeType};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::AppError;
use mod_academic::{CreateReportPeriodRequest, ReportPeriodFilter, UpdateReportPeriodRequest};
use sqlx::PgPool;
use uuid::Uuid;

fn auth(scope_id: Uuid, role: &str, ctx: Option<ContextScopeType>) -> AuthContext {
    AuthContext {
        user_id: Uuid::now_v7(),
        ctx_type: ctx,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(scope_id),
        role_code: Some(role.to_string()),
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

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

fn err_code<T>(result: &Result<T, AppError>) -> String {
    match result {
        Ok(_) => "OK".to_string(),
        Err(err) => format!("{err:?}"),
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji rapor dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let state = AppState::new(
        pool.clone(),
        AppConfig::from_env().expect("konfigurasi uji"),
    );
    Some((state, pool))
}

async fn exec(pool: &PgPool, sql: &str, binds: &[Uuid]) {
    let mut q = sqlx::query(sql);
    for b in binds {
        q = q.bind(*b);
    }
    q.execute(pool)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"));
}

struct Academic {
    period: Uuid,
    group: Uuid,
    other_period: Uuid,
}

async fn academic(pool: &PgPool, scope: Uuid, other_scope: Uuid) -> Academic {
    tenant::scope(bypass(), async {
        let period = Uuid::now_v7();
        let other_period = Uuid::now_v7();
        let grade = Uuid::now_v7();
        let group = Uuid::now_v7();
        exec(
            pool,
            "INSERT INTO edu_academic_periods (id, scope_type, scope_id, name, starts_on, ends_on)
             VALUES ($1, 'INSTITUTION', $2, '2026/2027 Ganjil', '2026-07-01', '2026-12-31')",
            &[period, scope],
        )
        .await;
        exec(
            pool,
            "INSERT INTO edu_academic_periods (id, scope_type, scope_id, name, starts_on, ends_on)
             VALUES ($1, 'INSTITUTION', $2, '2026/2027 Ganjil', '2026-07-01', '2026-12-31')",
            &[other_period, other_scope],
        )
        .await;
        exec(
            pool,
            "INSERT INTO edu_grade_levels (id, scope_type, scope_id, name) VALUES ($1, 'INSTITUTION', $2, 'X')",
            &[grade, scope],
        )
        .await;
        exec(
            pool,
            "INSERT INTO edu_study_groups (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, 'X-1', 'PRIMARY_HOMEROOM')",
            &[group, scope, period, grade],
        )
        .await;
        Academic {
            period,
            group,
            other_period,
        }
    })
    .await
}

fn create_request(period: Uuid, group: Option<Uuid>, name: &str) -> CreateReportPeriodRequest {
    CreateReportPeriodRequest {
        name: name.to_string(),
        report_type: "pts".to_string(),
        period_id: period,
        semester: "ganjil".to_string(),
        study_group_id: group,
        fill_starts_on: "2026-09-01".to_string(),
        fill_ends_on: "2026-09-20".to_string(),
        note: Some("Uji rapor".to_string()),
    }
}

fn empty_filter() -> ReportPeriodFilter {
    ReportPeriodFilter {
        period_id: None,
        study_group_id: None,
        semester: None,
        report_type: None,
        status: None,
        q: None,
    }
}

/// CRUD lengkap, normalisasi kode, filter, transisi status, dan PDF.
#[tokio::test]
async fn report_period_crud_filter_status_pdf() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let other_scope = Uuid::now_v7();
    let a = academic(&pool, scope, other_scope).await;
    let t = tenant_for(scope);
    let teacher = auth(scope, "TEACHER", None);

    let created = tenant::scope(
        t,
        mod_academic::create_report_period(
            State(state.clone()),
            teacher.clone(),
            Json(create_request(a.period, Some(a.group), "Rapor PTS Ganjil")),
        ),
    )
    .await
    .expect("buat rapor");
    let id = created.0.data.id;
    assert_eq!(created.0.data.report_type, "PTS");
    assert_eq!(created.0.data.semester, "GANJIL");
    assert_eq!(created.0.data.status, "DRAFT");
    assert_eq!(created.0.data.period_name, "2026/2027 Ganjil");
    assert_eq!(created.0.data.study_group_name.as_deref(), Some("X-1"));
    assert_eq!(created.0.data.note.as_deref(), Some("Uji rapor"));

    // All 10 types are accepted; lowercase codes are normalized.
    for report_type in [
        "HARIAN",
        "MINGGUAN",
        "BULANAN",
        "PTS",
        "PAS",
        "PAT",
        "SEMESTER_GANJIL",
        "SEMESTER_GENAP",
        "KENAIKAN_KELAS",
        "PROJEK",
    ] {
        let mut req = create_request(a.period, None, &format!("Rapor {report_type}"));
        req.report_type = report_type.to_ascii_lowercase();
        let _ = tenant::scope(
            t,
            mod_academic::create_report_period(State(state.clone()), teacher.clone(), Json(req)),
        )
        .await
        .unwrap_or_else(|e| panic!("jenis {report_type}: {e:?}"));
    }

    // Server filter: type PTS + semester Ganjil gives only one initial row.
    let mut filter = empty_filter();
    filter.report_type = Some("pts".to_string());
    filter.semester = Some("GANJIL".to_string());
    let filtered = tenant::scope(
        t,
        mod_academic::list_report_periods(
            State(state.clone()),
            teacher.clone(),
            Query(filter),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await
    .expect("daftar terfilter");
    assert!(
        filtered
            .0
            .data
            .iter()
            .all(|row| row.report_type == "PTS" && row.semester == "GANJIL")
    );
    assert!(filtered.0.data.iter().any(|row| row.id == id));

    // Pencarian nama.
    let mut filter = empty_filter();
    filter.q = Some("Kenaikan".to_string());
    let searched = tenant::scope(
        t,
        mod_academic::list_report_periods(
            State(state.clone()),
            teacher.clone(),
            Query(filter),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await
    .expect("cari");
    assert_eq!(searched.0.data.len(), 1);
    assert_eq!(searched.0.data[0].report_type, "KENAIKAN_KELAS");

    // Transisi status DRAFT -> ACTIVE -> COMPLETED.
    for status in ["active", "completed"] {
        let updated = tenant::scope(
            t,
            mod_academic::update_report_period(
                State(state.clone()),
                teacher.clone(),
                Path(id),
                Json(UpdateReportPeriodRequest {
                    name: None,
                    report_type: None,
                    period_id: None,
                    semester: None,
                    study_group_id: None,
                    fill_starts_on: None,
                    fill_ends_on: None,
                    status: Some(status.to_string()),
                    note: None,
                }),
            ),
        )
        .await
        .expect("ubah status");
        assert_eq!(updated.0.data.status, status.to_ascii_uppercase());
    }

    // PDF sungguhan.
    let pdf = tenant::scope(
        t,
        mod_academic::report_period_pdf(State(state.clone()), teacher.clone(), Path(id)),
    )
    .await
    .expect("pdf");
    let bytes = axum::body::to_bytes(pdf.into_body(), usize::MAX)
        .await
        .expect("body pdf");
    assert!(bytes.starts_with(b"%PDF-1.4"));
    assert!(bytes.ends_with(b"%%EOF\n"));

    // Delete, then the list is empty.
    let _ = tenant::scope(
        t,
        mod_academic::delete_report_period(State(state.clone()), teacher.clone(), Path(id)),
    )
    .await
    .expect("hapus");
    let remaining = tenant::scope(
        t,
        mod_academic::list_report_periods(
            State(state.clone()),
            teacher.clone(),
            Query(empty_filter()),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await
    .expect("daftar akhir");
    assert_eq!(remaining.0.data.len(), 10);
}

/// Validasi: rentang tanggal, jenis tak dikenal, dan referensi lintas tenant.
#[tokio::test]
async fn report_period_validation_and_tenant_scope() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let other_scope = Uuid::now_v7();
    let a = academic(&pool, scope, other_scope).await;
    let t = tenant_for(scope);
    let teacher = auth(scope, "TEACHER", None);

    let mut reversed = create_request(a.period, None, "Rentang Terbalik");
    reversed.fill_starts_on = "2026-09-20".to_string();
    reversed.fill_ends_on = "2026-09-01".to_string();
    let bad_range = tenant::scope(
        t,
        mod_academic::create_report_period(State(state.clone()), teacher.clone(), Json(reversed)),
    )
    .await;
    assert!(err_code(&bad_range).contains("ACADEMIC_REPORT_RANGE_INVALID"));

    let mut unknown = create_request(a.period, None, "Jenis Asing");
    unknown.report_type = "RAPOR_ASING".to_string();
    let bad_type = tenant::scope(
        t,
        mod_academic::create_report_period(State(state.clone()), teacher.clone(), Json(unknown)),
    )
    .await;
    assert!(err_code(&bad_type).contains("ACADEMIC_REPORT_TYPE_INVALID"));

    // A period owned by another institution may not be used, even with a valid UUID.
    let cross = tenant::scope(
        t,
        mod_academic::create_report_period(
            State(state.clone()),
            teacher.clone(),
            Json(create_request(a.other_period, None, "Lintas Tenant")),
        ),
    )
    .await;
    assert!(err_code(&cross).contains("ACADEMIC_REFERENCE_NOT_FOUND"));

    // Roles without academic permission are rejected.
    let humas = auth(scope, "HUMAS", None);
    let denied = tenant::scope(
        t,
        mod_academic::list_report_periods(
            State(state.clone()),
            humas,
            Query(empty_filter()),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await;
    assert!(err_code(&denied).contains("PERMISSION_DENIED"));

    // No rows from the cross-tenant attempt.
    let rows = tenant::scope(
        t,
        mod_academic::list_report_periods(
            State(state.clone()),
            teacher,
            Query(empty_filter()),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await
    .expect("daftar");
    assert!(rows.0.data.is_empty());
}
