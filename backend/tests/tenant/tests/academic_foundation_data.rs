//! K-60/K-61: basic academic data in a foundation workspace is passed down to institutions.
//!
//! An institution sees its foundation's academic years/grade levels/subjects (read-only) and
//! its own; institutions under a foundation may not write that basic data
//! (K-61), while standalone institutions still write their own basic data.
//! Real database; skipped when `DATABASE_URL` is unavailable.

mod common;

use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, Request},
    http::{Method, StatusCode},
    middleware::from_fn_with_state,
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{JwtClaims, tenant_scope};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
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
        eprintln!("uji warisan akademik dilewati: DATABASE_URL tidak di-set");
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

fn app(state: &AppState) -> Router {
    Router::new()
        .nest("/api/v1/academic", mod_academic::router())
        .nest("/api/v1/rows", edutren_core::generic_crud::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone())
}

fn token(
    state: &AppState,
    user: Uuid,
    foundation: Option<Uuid>,
    institution: Option<Uuid>,
) -> String {
    let claims = JwtClaims {
        sub: user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: foundation,
        institution_id: institution,
        role_code: Some(
            if institution.is_some() {
                "INSTITUTION_ADMIN"
            } else {
                "FOUNDATION_ADMIN"
            }
            .into(),
        ),
        permissions: Some(vec![
            "ACADEMIC_READ".to_string(),
            "ACADEMIC_WRITE".to_string(),
            "MANAGE".to_string(),
        ]),
        is_superadmin: false,
        token_version: 0,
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

async fn call(
    app: &Router,
    method: Method,
    uri: &str,
    token: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let payload = body.map(|value| value.to_string()).unwrap_or_default();
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Body::from(payload))
        .expect("request uji");
    request.extensions_mut().insert(ConnectInfo(
        "203.0.113.21:40000"
            .parse::<std::net::SocketAddr>()
            .unwrap(),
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

struct Fx {
    foundation: Uuid,
    institution: Uuid,
    standalone: Uuid,
    user: Uuid,
    foundation_year: Uuid,
    institution_year: Uuid,
    foundation_period: Uuid,
    institution_period: Uuid,
}

async fn fixture(pool: &PgPool) -> Fx {
    let foundation = Uuid::now_v7();
    let institution = Uuid::now_v7();
    let standalone = Uuid::now_v7();
    let user = Uuid::now_v7();
    let foundation_year = Uuid::now_v7();
    let institution_year = Uuid::now_v7();
    let foundation_period = Uuid::now_v7();
    let institution_period = Uuid::now_v7();
    let tag = Uuid::new_v4().simple().to_string()[..10].to_string();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Admin Uji Warisan Akademik', 'x')",
        )
        .bind(user)
        .bind(format!("warisan-{tag}@uji.test"))
        .execute(pool)
        .await
        .expect("pengguna uji");
        for (id, scope_type, scope_id, name, start, end) in [
            (
                foundation_year,
                "FOUNDATION",
                foundation,
                format!("2027/2028 {tag}"),
                "2027-07-01",
                "2028-06-30",
            ),
            (
                institution_year,
                "INSTITUTION",
                institution,
                format!("2026/2027 {tag}"),
                "2026-07-01",
                "2027-06-30",
            ),
        ] {
            sqlx::query(
                "INSERT INTO m_academic.edu_academic_years
                    (id, scope_type, scope_id, name, starts_on, ends_on)
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(id)
            .bind(scope_type)
            .bind(scope_id)
            .bind(name)
            .bind(start.parse::<chrono::NaiveDate>().unwrap())
            .bind(end.parse::<chrono::NaiveDate>().unwrap())
            .execute(pool)
            .await
            .expect("tahun ajaran uji");
        }
        sqlx::query(
            "INSERT INTO m_academic.edu_academic_periods
                (id, scope_type, scope_id, name, starts_on, ends_on, academic_year_id)
             VALUES ($1, 'FOUNDATION', $2, $3, '2027-07-01', '2027-12-31', $4)",
        )
        .bind(foundation_period)
        .bind(foundation)
        .bind(format!("2027/2028 Ganjil {tag}"))
        .bind(foundation_year)
        .execute(pool)
        .await
        .expect("semester yayasan uji");
        sqlx::query(
            "INSERT INTO m_academic.edu_academic_periods
                (id, scope_type, scope_id, name, starts_on, ends_on, academic_year_id)
             VALUES ($1, 'INSTITUTION', $2, $3, '2026-07-01', '2026-12-31', $4)",
        )
        .bind(institution_period)
        .bind(institution)
        .bind(format!("2026/2027 Ganjil {tag}"))
        .bind(institution_year)
        .execute(pool)
        .await
        .expect("semester lembaga uji");
        sqlx::query(
            "INSERT INTO m_academic.edu_grade_levels (id, scope_type, scope_id, name, sequence)
             VALUES ($1, 'FOUNDATION', $2, $3, 1)",
        )
        .bind(Uuid::now_v7())
        .bind(foundation)
        .bind(format!("Tingkat Yayasan {tag}"))
        .execute(pool)
        .await
        .expect("tingkat yayasan uji");
    })
    .await;
    Fx {
        foundation,
        institution,
        standalone,
        user,
        foundation_year,
        institution_year,
        foundation_period,
        institution_period,
    }
}

#[tokio::test]
async fn lembaga_melihat_data_dasar_yayasan_dan_tidak_dapat_mengubahnya() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = fixture(&pool).await;
    let router = app(&state);
    let inst = token(&state, fx.user, Some(fx.foundation), Some(fx.institution));
    let found = token(&state, fx.user, Some(fx.foundation), None);

    // Institution: the foundation's academic years + its own, marked by scope_type.
    let (status, body) = call(&router, Method::GET, "/api/v1/academic/years", &inst, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = body["data"].as_array().expect("larik tahun ajaran");
    let foundation_row = rows
        .iter()
        .find(|row| row["id"] == fx.foundation_year.to_string())
        .unwrap_or_else(|| panic!("tahun ajaran yayasan tidak tampil: {body}"));
    assert_eq!(foundation_row["scope_type"], "FOUNDATION", "{body}");
    assert!(
        rows.iter()
            .any(|row| row["id"] == fx.institution_year.to_string()
                && row["scope_type"] == "INSTITUTION"),
        "{body}"
    );

    // Grade levels (other basic data) are inherited too.
    let (status, body) = call(
        &router,
        Method::GET,
        "/api/v1/academic/grade-levels",
        &inst,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["scope_type"] == "FOUNDATION"),
        "{body}"
    );

    // The foundation only sees its own rows.
    let (status, body) = call(&router, Method::GET, "/api/v1/academic/years", &found, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = body["data"].as_array().unwrap();
    assert!(
        rows.iter().all(|row| row["scope_type"] == "FOUNDATION"),
        "{body}"
    );

    // Foundation semesters cannot be changed from an institution under the foundation (K-61).
    let (status, body) = call(
        &router,
        Method::PATCH,
        &format!("/api/v1/academic/periods/{}", fx.foundation_period),
        &inst,
        Some(json!({ "ends_on": "2028-01-15" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(
        body["error"]["code"], "ACADEMIC_BASIC_DATA_MANAGED_BY_FOUNDATION",
        "{body}"
    );
}

/// Regression: the shared semester made a class name unique for the whole foundation.
#[tokio::test]
async fn an_inherited_row_from_the_list_can_be_opened() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = fixture(&pool).await;
    let stranger = fixture(&pool).await;
    let [shown, hidden] = [Uuid::now_v7(), Uuid::now_v7()];
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
             VALUES ($1, 'INSTITUTION', $2, 'academic')",
        )
        .bind(Uuid::now_v7())
        .bind(fx.institution)
        .execute(&pool)
        .await
        .expect("modul aktif uji");
        for (id, code, shown_in) in [(shown, "MTK", "ALL"), (hidden, "FIS", "SELECTED")] {
            sqlx::query(
                "INSERT INTO m_academic.edu_subjects
                     (id, scope_type, scope_id, code, name, category, shown_in)
                 VALUES ($1, 'FOUNDATION', $2, $3, $3, 'UMUM', $4)",
            )
            .bind(id)
            .bind(fx.foundation)
            .bind(code)
            .bind(shown_in)
            .execute(&pool)
            .await
            .expect("mapel yayasan uji");
        }
    })
    .await;
    let router = app(&state);
    let inst = token(&state, fx.user, Some(fx.foundation), Some(fx.institution));
    for (table, id, expected) in [
        ("edu_academic_years", fx.foundation_year, StatusCode::OK),
        ("edu_academic_years", fx.institution_year, StatusCode::OK),
        ("edu_academic_periods", fx.foundation_period, StatusCode::OK),
        ("edu_subjects", shown, StatusCode::OK),
        // Not in the institution's list either: a subject the foundation has not shown to it,
        // and rows of another foundation or institution.
        ("edu_subjects", hidden, StatusCode::NOT_FOUND),
        (
            "edu_academic_years",
            stranger.foundation_year,
            StatusCode::NOT_FOUND,
        ),
        (
            "edu_academic_years",
            stranger.institution_year,
            StatusCode::NOT_FOUND,
        ),
    ] {
        let path = format!("/api/v1/rows/academic/{table}/{id}");
        let (status, body) = call(&router, Method::GET, &path, &inst, None).await;
        assert_eq!(status, expected, "{path}: {body}");
        if expected == StatusCode::OK {
            assert_eq!(body["data"]["id"], id.to_string(), "{body}");
        }
    }
}

#[tokio::test]
async fn dua_lembaga_boleh_memakai_nama_rombel_yang_sama() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = fixture(&pool).await;
    let router = app(&state);
    let [smp, mts] = [fx.institution, fx.standalone]
        .map(|id| token(&state, fx.user, Some(fx.foundation), Some(id)));
    let (_, levels) = call(
        &router,
        Method::GET,
        "/api/v1/academic/grade-levels",
        &smp,
        None,
    )
    .await;
    let class = json!({
        "name": "VII A", "period_id": fx.foundation_period,
        "grade_level_id": levels["data"][0]["id"], "group_type": "PRIMARY_HOMEROOM",
    });
    let add = async |who: &str| {
        call(
            &router,
            Method::POST,
            "/api/v1/academic/study-groups",
            who,
            Some(class.clone()),
        )
        .await
    };
    for who in [&smp, &mts] {
        let (status, body) = add(who).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    let (status, body) = add(&smp).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["error"]["code"], "ACADEMIC_GROUP_DUPLICATE", "{body}");
}

#[tokio::test]
async fn lembaga_turunan_yayasan_tidak_dapat_menulis_data_dasar() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = fixture(&pool).await;
    let router = app(&state);
    let inst = token(&state, fx.user, Some(fx.foundation), Some(fx.institution));
    let found = token(&state, fx.user, Some(fx.foundation), None);

    // Academic years, semesters, and grade levels are rejected with a code the
    // UI can show ("managed by the Foundation").
    for (uri, body) in [
        (
            "/api/v1/academic/years",
            json!({ "name": "2031/2032 Uji", "starts_on": "2031-07-01", "ends_on": "2032-06-30" }),
        ),
        (
            "/api/v1/academic/periods",
            json!({ "name": "Uji Ganjil", "starts_on": "2031-07-01", "ends_on": "2031-12-31" }),
        ),
        (
            "/api/v1/academic/grade-levels",
            json!({ "name": "Tingkat Uji", "sequence": 1 }),
        ),
        (
            "/api/v1/academic/specializations",
            json!({ "code": "UJI-K61", "name": "Peminatan Uji" }),
        ),
        (
            "/api/v1/academic/curricula",
            json!({ "name": "Kurikulum Uji", "framework_type": "K13" }),
        ),
        (
            "/api/v1/academic/calendar-events",
            json!({ "title": "Agenda Uji", "kind": "LIBUR", "starts_on": "2031-07-01", "ends_on": "2031-07-01" }),
        ),
    ] {
        let (status, body) = call(&router, Method::POST, uri, &inst, Some(body)).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{uri}: {body}");
        assert_eq!(
            body["error"]["code"], "ACADEMIC_BASIC_DATA_MANAGED_BY_FOUNDATION",
            "{uri}: {body}"
        );
    }

    // Subjects are the exception (K-75): the row belongs to the institution itself.
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/academic/subjects",
        &inst,
        Some(json!({ "code": "UJI-K75", "name": "Mapel Uji", "category": "MULOK" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["scope_type"], "INSTITUTION", "{body}");

    // Even the institution's own rows are not changed/activated from an institution under a foundation.
    let (status, body) = call(
        &router,
        Method::PATCH,
        &format!("/api/v1/academic/periods/{}", fx.institution_period),
        &inst,
        Some(json!({ "ends_on": "2026-12-15" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(
        body["error"]["code"], "ACADEMIC_BASIC_DATA_MANAGED_BY_FOUNDATION",
        "{body}"
    );
    let (status, body) = call(
        &router,
        Method::POST,
        &format!("/api/v1/academic/years/{}/activate", fx.institution_year),
        &inst,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(
        body["error"]["code"], "ACADEMIC_BASIC_DATA_MANAGED_BY_FOUNDATION",
        "{body}"
    );

    // The foundation can still write freely.
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/academic/years",
        &found,
        Some(json!({ "name": "2031/2032 Yayasan", "starts_on": "2031-07-01", "ends_on": "2032-06-30" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["scope_type"], "FOUNDATION", "{body}");
}

#[tokio::test]
async fn lembaga_mandiri_tetap_dapat_menulis_data_dasar() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = fixture(&pool).await;
    let router = app(&state);
    // Standalone institution: no parent foundation in the token.
    let standalone = token(&state, fx.user, None, Some(fx.standalone));

    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/academic/years",
        &standalone,
        Some(json!({ "name": "2031/2032 Mandiri", "starts_on": "2031-07-01", "ends_on": "2032-06-30" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["scope_type"], "INSTITUTION", "{body}");
    let year_id = body["data"]["id"]
        .as_str()
        .expect("id tahun ajaran")
        .to_string();

    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/academic/periods",
        &standalone,
        Some(json!({
            "academic_year_id": year_id,
            "semester": "GANJIL",
            "starts_on": "2031-07-01",
            "ends_on": "2031-12-31"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["scope_type"], "INSTITUTION", "{body}");
}
