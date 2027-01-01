//! Subject catalog per institution (K-75) and billing items (K-76) over HTTP.
//! Real database; skipped without `DATABASE_URL`.
mod common;

use std::net::SocketAddr;

use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, Request},
    http::StatusCode,
    middleware::from_fn_with_state,
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{JwtClaims, tenant_scope};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use sqlx::{Executor, PgPool};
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
        eprintln!("uji katalog mapel dan item tagihan dilewati: DATABASE_URL tidak di-set");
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
        .nest("/api/v1/refs", edutren_core::refs::router())
        .nest("/api/v1/academic", mod_academic::router())
        .nest("/api/v1/invoicing", mod_invoicing::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone())
}

async fn call(
    app: &Router,
    token: &str,
    method: &str,
    uri: &str,
    body: Value,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(if body.is_null() {
            Body::empty()
        } else {
            Body::from(body.to_string())
        })
        .expect("request uji");
    request.extensions_mut().insert(ConnectInfo(
        "203.0.113.8:40000".parse::<SocketAddr>().unwrap(),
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

async fn exec<'q>(pool: &PgPool, query: impl sqlx::Execute<'q, sqlx::Postgres> + 'q) {
    tenant::scope(bypass(), async {
        pool.execute(query).await.expect("data uji")
    })
    .await;
}

/// A Foundation with two institutions, and a standalone institution.
struct World {
    state: AppState,
    pool: PgPool,
    app: Router,
    user: Uuid,
    foundation: Uuid,
    smp: Uuid,
    sma: Uuid,
    alone: Uuid,
}

async fn world() -> Option<World> {
    let (state, pool) = setup().await?;
    let [user, foundation, smp, sma, alone] = std::array::from_fn(|_| Uuid::now_v7());
    let tail = foundation.simple().to_string()[20..].to_string();
    exec(
        &pool,
        sqlx::query("INSERT INTO core_foundations (id, code, name) VALUES ($1, $2, 'Yayasan Uji')")
            .bind(foundation)
            .bind(format!("Y{tail}")),
    )
    .await;
    for (id, parent, name) in [
        (smp, Some(foundation), "A SMP Uji"),
        (sma, Some(foundation), "B SMA Uji"),
        (alone, None, "C Mandiri Uji"),
    ] {
        exec(
            &pool,
            sqlx::query(
                "INSERT INTO core_institutions (id, foundation_id, governance_mode, category, code, name)
                 VALUES ($1, $2, CASE WHEN $2::uuid IS NULL THEN 'STANDALONE' ELSE 'MANAGED' END,
                         'FORMAL', $3, $4)",
            )
            .bind(id)
            .bind(parent)
            .bind(format!("{}{tail}", &name[..1]))
            .bind(name),
        )
        .await;
    }
    for (scope_type, id) in [
        ("FOUNDATION", foundation),
        ("INSTITUTION", smp),
        ("INSTITUTION", sma),
        ("INSTITUTION", alone),
    ] {
        exec(
            &pool,
            sqlx::query(
                "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code, is_enabled)
                 VALUES ($1, $2, $3, 'invoicing', TRUE)
                 ON CONFLICT (scope_type, scope_id, module_code) DO UPDATE SET is_enabled = TRUE",
            )
            .bind(Uuid::now_v7())
            .bind(scope_type)
            .bind(id),
        )
        .await;
    }
    exec(
        &pool,
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash) VALUES ($1, $2, 'Penguji', 'x')",
        )
        .bind(user)
        .bind(format!("tagihan-{tail}@uji.test")),
    )
    .await;
    Some(World {
        app: app(&state),
        state,
        pool,
        user,
        foundation,
        smp,
        sma,
        alone,
    })
}

impl World {
    fn token(&self, foundation: Option<Uuid>, institution: Option<Uuid>, role: &str) -> String {
        let claims = JwtClaims {
            sub: self.user,
            ctx_type: None,
            ctx_id: None,
            foundation_id: foundation,
            institution_id: institution,
            role_code: Some(role.into()),
            is_superadmin: false,
            token_version: 0,
            permissions: None,
            exp: 4_000_000_000,
            iat: 0,
        };
        encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(self.state.config.jwt_access_secret.as_bytes()),
        )
        .expect("token uji")
    }

    async fn ok(&self, token: &str, method: &str, uri: &str, body: Value) -> Value {
        let (status, body) = call(&self.app, token, method, uri, body).await;
        assert_eq!(status, StatusCode::OK, "{method} {uri}: {body}");
        body["data"].clone()
    }

    async fn refused(&self, token: &str, method: &str, uri: &str, body: Value, code: &str) {
        let (status, body) = call(&self.app, token, method, uri, body).await;
        assert!(status.is_client_error(), "{method} {uri}: {status}");
        assert!(body.to_string().contains(code), "{uri}: {body}");
    }

    /// An active student; a trigger adds the person. Also gives the active student role.
    async fn student(&self, scope: Uuid, name: &str, gender: &str, year: i32) -> Uuid {
        let id = Uuid::now_v7();
        exec(
            &self.pool,
            sqlx::query(
                "INSERT INTO m_students.mod_students
                    (id, scope_type, scope_id, nik, full_name, birth_date, gender, entry_year)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, '2010-01-01', $5, $6)",
            )
            .bind(id)
            .bind(scope)
            .bind(format!("N{}", &Uuid::new_v4().simple().to_string()[..18]))
            .bind(name)
            .bind(gender)
            .bind(year),
        )
        .await;
        exec(
            &self.pool,
            sqlx::query(
                "INSERT INTO core_person_roles (id, person_id, role, scope_type, scope_id)
                 SELECT $1, s.person_id, 'STUDENT', 'INSTITUTION', $3 FROM m_students.mod_students s
                 WHERE s.id = $2
                   AND NOT EXISTS (SELECT 1 FROM core_person_roles r
                                   WHERE r.person_id = s.person_id AND r.role = 'STUDENT' AND r.scope_id = $3)",
            )
            .bind(Uuid::now_v7())
            .bind(id)
            .bind(scope),
        )
        .await;
        id
    }

    /// A class of the active semester with these students; returns its grade level.
    async fn class(&self, scope: Uuid, name: &str, students: &[Uuid]) -> Uuid {
        let [period, grade, group] = std::array::from_fn(|_| Uuid::now_v7());
        exec(
            &self.pool,
            sqlx::query(
                "INSERT INTO m_academic.edu_academic_periods
                    (id, scope_type, scope_id, name, starts_on, ends_on, is_active)
                 VALUES ($1, 'INSTITUTION', $2, 'Ganjil', '2026-07-01', '2026-12-31', TRUE)",
            )
            .bind(period)
            .bind(scope),
        )
        .await;
        exec(
            &self.pool,
            sqlx::query(
                "INSERT INTO m_academic.edu_grade_levels (id, scope_type, scope_id, name)
                 VALUES ($1, 'INSTITUTION', $2, 'Tingkat uji')",
            )
            .bind(grade)
            .bind(scope),
        )
        .await;
        exec(
            &self.pool,
            sqlx::query(
                "INSERT INTO m_academic.edu_study_groups
                    (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, 'PRIMARY_HOMEROOM')",
            )
            .bind(group)
            .bind(scope)
            .bind(period)
            .bind(grade)
            .bind(name),
        )
        .await;
        for student in students {
            exec(
                &self.pool,
                sqlx::query(
                    "INSERT INTO m_academic.edu_study_group_memberships
                        (id, scope_type, scope_id, study_group_id, student_id)
                     VALUES ($1, 'INSTITUTION', $2, $3, $4)",
                )
                .bind(Uuid::now_v7())
                .bind(scope)
                .bind(group)
                .bind(student),
            )
            .await;
        }
        grade
    }

    async fn bills(&self, item: &str) -> i64 {
        tenant::scope(bypass(), async {
            sqlx::query_scalar(
                "SELECT COUNT(*) FROM m_invoicing.mod_invoices WHERE billing_item_id = $1",
            )
            .bind(item.parse::<Uuid>().unwrap())
            .fetch_one(&self.pool)
            .await
            .expect("jumlah tagihan")
        })
        .await
    }

    /// One run issues a limited number of items and other suites leave theirs in this database, so
    /// it goes on until nothing of these schools is left behind, as the server does every minute.
    async fn run_due(&self, now: chrono::DateTime<chrono::Utc>) {
        for _ in 0..40 {
            edutren_core::billing::run_due(&self.state, now)
                .await
                .unwrap();
            let left: i64 = tenant::scope(bypass(), async {
                sqlx::query_scalar(
                    "SELECT COUNT(*) FROM m_invoicing.mod_billing_items b
                     WHERE b.status = 'ACTIVE' AND b.scope_id IN ($1, $2)
                       AND b.next_run_on <= ($3 AT TIME ZONE 'Asia/Jakarta')::date
                       AND NOT EXISTS (SELECT 1 FROM m_invoicing.mod_billing_runs r
                                       WHERE r.billing_item_id = b.id AND r.last_error IS NOT NULL)",
                )
                .bind(self.smp)
                .bind(self.sma)
                .bind(now)
                .fetch_one(&self.pool)
                .await
                .expect("tagihan yang menunggu")
            })
            .await;
            if left == 0 {
                return;
            }
        }
        panic!("tagihan otomatis tidak kunjung terbit");
    }

    async fn set_next_run(&self, item: &str, date: &str) {
        exec(
            &self.pool,
            sqlx::query("UPDATE m_invoicing.mod_billing_items SET next_run_on = $2::text::date WHERE id = $1")
                .bind(item.parse::<Uuid>().unwrap())
                .bind(date.to_string()),
        )
        .await;
    }
}

const SUBJECTS: &str = "/api/v1/academic/subjects";
const CATALOG: &str = "/api/v1/academic/subject-catalog";
const ADOPT: &str = "/api/v1/academic/subject-catalog/adopt";

fn codes(rows: &Value) -> Vec<&str> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|row| row["code"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn foundation_chooses_which_institution_shows_a_subject() {
    let Some(w) = world().await else { return };
    let foundation = w.token(Some(w.foundation), None, "FOUNDATION_ADMIN");
    let smp = w.token(Some(w.foundation), Some(w.smp), "INSTITUTION_ADMIN");
    let sma = w.token(Some(w.foundation), Some(w.sma), "INSTITUTION_ADMIN");

    let choice =
        json!({ "keys": ["merdeka.smp.mtk", "merdeka.smp.ipa"], "institution_ids": [w.smp] });
    let result = w.ok(&foundation, "POST", ADOPT, choice.clone()).await;
    assert_eq!(result["created"], 2);
    let again = w.ok(&foundation, "POST", ADOPT, choice.clone()).await;
    assert_eq!(
        (again["created"].clone(), again["updated"].clone()),
        (json!(0), json!(2))
    );

    let seen = w.ok(&smp, "GET", SUBJECTS, Value::Null).await;
    assert_eq!(codes(&seen), ["SMP-IPA", "SMP-MTK"]);
    assert_eq!(seen[1]["phases"], "D");
    assert_eq!(
        seen[1]["grade_hours"],
        json!({ "7": 4.0, "8": 4.0, "9": 4.0 })
    );
    assert!(codes(&w.ok(&sma, "GET", SUBJECTS, Value::Null).await).is_empty());
    // The relation picker follows the same choice.
    assert_eq!(
        w.ok(&smp, "GET", "/api/v1/refs/subjects", Value::Null)
            .await
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(
        w.ok(&sma, "GET", "/api/v1/refs/subjects", Value::Null)
            .await
            .as_array()
            .unwrap()
            .is_empty()
    );
    let catalog = w.ok(&smp, "GET", CATALOG, Value::Null).await;
    let chosen = catalog
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| !i["subject_id"].is_null())
        .count();
    assert_eq!(chosen, 2);

    // An institution does not pick from the catalog, but adds subjects of its own.
    w.refused(
        &smp,
        "POST",
        ADOPT,
        choice,
        "SUBJECT_CATALOG_MANAGED_BY_FOUNDATION",
    )
    .await;
    let own = json!({ "code": "tahsin", "name": "Tahsin", "category": "DINIYAH", "framework_type": "CUSTOM",
                      "stage": "SMP", "cluster": "Agama", "subject_group": "Kekhasan", "phases": "d" });
    assert_eq!(
        w.ok(&smp, "POST", SUBJECTS, own.clone()).await["phases"],
        "D"
    );
    w.refused(&smp, "POST", SUBJECTS, own, "SUBJECT_CODE_TAKEN")
        .await;
    let clash = json!({ "code": "SMP-MTK", "name": "Matematika", "category": "UMUM" });
    w.refused(&smp, "POST", SUBJECTS, clash, "SUBJECT_CODE_TAKEN")
        .await;
    assert_eq!(
        codes(&w.ok(&smp, "GET", SUBJECTS, Value::Null).await).len(),
        3
    );

    // Institutions of others are refused, and a scheduled subject cannot be taken away.
    let subject = seen[1]["id"].as_str().unwrap();
    let uri = format!("{SUBJECTS}/{subject}/institutions");
    w.refused(
        &foundation,
        "PUT",
        &uri,
        json!({ "institution_ids": [w.alone] }),
        "INSTITUTION_OUTSIDE_FOUNDATION",
    )
    .await;
    w.refused(
        &smp,
        "PUT",
        &uri,
        json!({ "all_institutions": true }),
        "FOUNDATION_SCOPE_REQUIRED",
    )
    .await;
    w.ok(
        &foundation,
        "PUT",
        &uri,
        json!({ "institution_ids": [w.sma] }),
    )
    .await;
    assert_eq!(
        codes(&w.ok(&sma, "GET", SUBJECTS, Value::Null).await),
        ["SMP-MTK"]
    );
    let employee = Uuid::now_v7();
    w.class(w.sma, "X-1", &[]).await;
    exec(
        &w.pool,
        sqlx::query(
            "INSERT INTO m_employees.mod_employees (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Guru Uji', '1990-01-01')",
        )
        .bind(employee)
        .bind(w.sma)
        .bind(format!("G{}", &employee.simple().to_string()[..15])),
    )
    .await;
    exec(
        &w.pool,
        sqlx::query(
            "INSERT INTO m_academic.edu_teaching_assignments
                (id, scope_type, scope_id, period_id, employee_id, subject_id, study_group_id, weekly_hours)
             SELECT $1, 'INSTITUTION', $2, g.period_id, $3, $4, g.id, 4
             FROM m_academic.edu_study_groups g WHERE g.scope_id = $2",
        )
        .bind(Uuid::now_v7())
        .bind(w.sma)
        .bind(employee)
        .bind(subject.parse::<Uuid>().unwrap()),
    )
    .await;
    w.refused(
        &foundation,
        "PUT",
        &uri,
        json!({ "institution_ids": [w.smp] }),
        "SUBJECT_IN_USE",
    )
    .await;
    w.ok(
        &foundation,
        "PUT",
        &uri,
        json!({ "all_institutions": true }),
    )
    .await;
    assert_eq!(
        codes(&w.ok(&smp, "GET", SUBJECTS, Value::Null).await).len(),
        3
    );
    let spread = w
        .ok(
            &foundation,
            "GET",
            &format!("{SUBJECTS}/distribution"),
            Value::Null,
        )
        .await;
    assert_eq!(spread["institutions"].as_array().unwrap().len(), 2);
    assert_eq!(spread["subjects"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn standalone_institution_chooses_for_itself() {
    let Some(w) = world().await else { return };
    let alone = w.token(None, Some(w.alone), "INSTITUTION_ADMIN");
    w.ok(
        &alone,
        "POST",
        SUBJECTS,
        json!({ "code": "SMA-FIS", "name": "Fisika", "category": "UMUM" }),
    )
    .await;
    let result = w
        .ok(
            &alone,
            "POST",
            ADOPT,
            json!({ "keys": ["merdeka.sma.fis", "k13.sma.fis"] }),
        )
        .await;
    assert_eq!(result["created"], 1);
    assert_eq!(result["skipped"][0]["code"], "SMA-FIS");
    assert_eq!(
        codes(&w.ok(&alone, "GET", SUBJECTS, Value::Null).await).len(),
        2
    );
    w.refused(
        &alone,
        "POST",
        ADOPT,
        json!({ "keys": ["tidak.ada"] }),
        "SUBJECT_CATALOG_KEY_UNKNOWN",
    )
    .await;
}

const ITEMS: &str = "/api/v1/invoicing/billing-items";

fn item(audience: Value, schedule: Value) -> Value {
    json!({ "name": "SPP", "amount_minor": 15_000_000, "audience": audience, "schedule": schedule, "due_days": 10 })
}

#[tokio::test]
async fn criteria_combine_and_stay_in_the_workspace() {
    let Some(w) = world().await else { return };
    let ani = w.student(w.smp, "Ani", "P", 2025).await;
    let budi = w.student(w.smp, "Budi", "L", 2025).await;
    let citra = w.student(w.smp, "Citra", "P", 2026).await;
    let dedi = w.student(w.sma, "Dedi", "L", 2025).await;
    let luar = w.student(w.alone, "Luar", "P", 2025).await;
    let grade = w.class(w.smp, "7A", &[ani, budi]).await;
    let foundation = w.token(Some(w.foundation), None, "TREASURER");
    let smp = w.token(Some(w.foundation), Some(w.smp), "TREASURER");
    let preview = format!("{ITEMS}/preview");
    let class = json!([{ "institution_id": w.smp, "name": "7A" }]);

    for (token, audience, expected) in [
        (
            &foundation,
            json!({ "everyone": true }),
            vec!["Ani", "Budi", "Citra", "Dedi"],
        ),
        (
            &smp,
            json!({ "everyone": true }),
            vec!["Ani", "Budi", "Citra"],
        ),
        (
            &foundation,
            json!({ "entry_years": [2025], "genders": ["L"] }),
            vec!["Budi", "Dedi"],
        ),
        (
            &foundation,
            json!({ "entry_years": [2025, 2026], "institution_ids": [w.smp], "genders": ["P"] }),
            vec!["Ani", "Citra"],
        ),
        (
            &foundation,
            json!({ "classes": class, "genders": ["P"] }),
            vec!["Ani"],
        ),
        (
            &foundation,
            json!({ "grade_level_ids": [grade] }),
            vec!["Ani", "Budi"],
        ),
        (
            &foundation,
            json!({ "classes": class, "student_ids": [dedi], "excluded_student_ids": [budi] }),
            vec!["Ani", "Dedi"],
        ),
        // Students of another workspace never match, not even by id.
        (
            &smp,
            json!({ "student_ids": [citra, dedi, luar] }),
            vec!["Citra"],
        ),
        (&foundation, json!({ "institution_ids": [w.alone] }), vec![]),
    ] {
        let found = w
            .ok(token, "POST", &preview, json!({ "audience": audience }))
            .await;
        let names: Vec<_> = found["recipients"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["full_name"].as_str().unwrap())
            .collect();
        assert_eq!(names, expected, "{audience}");
        assert_eq!(found["count"], expected.len());
    }
    w.refused(
        &smp,
        "POST",
        &preview,
        json!({ "audience": {} }),
        "BILLING_AUDIENCE_EMPTY",
    )
    .await;

    let options = w
        .ok(
            &foundation,
            "GET",
            "/api/v1/invoicing/billing-options",
            Value::Null,
        )
        .await;
    assert_eq!(options["classes"], class);
    assert_eq!(options["entry_years"], json!([2026, 2025]));
    assert_eq!(options["institutions"].as_array().unwrap().len(), 2);
    let search = w
        .ok(
            &smp,
            "GET",
            "/api/v1/invoicing/billing-students?q=d",
            Value::Null,
        )
        .await;
    assert!(search.as_array().unwrap().is_empty());
    let search = w
        .ok(
            &smp,
            "GET",
            "/api/v1/invoicing/billing-students?q=dedi",
            Value::Null,
        )
        .await;
    assert!(search.as_array().unwrap().is_empty());

    // A class typed on the student counts only without a study group.
    exec(
        &w.pool,
        sqlx::query("UPDATE m_students.mod_students SET grade = '8B' WHERE id = ANY ($1)")
            .bind(vec![ani, citra]),
    )
    .await;
    let found = w
        .ok(
            &smp,
            "POST",
            &preview,
            json!({ "audience": { "classes": [{ "institution_id": w.smp, "name": "8B" }] } }),
        )
        .await;
    assert_eq!(found["count"], 1);
    assert_eq!(found["recipients"][0]["full_name"], "Citra");

    // An institution without the invoicing module is left out and named.
    exec(
        &w.pool,
        sqlx::query("UPDATE core_workspace_modules SET is_enabled = FALSE WHERE scope_id = $1")
            .bind(w.sma),
    )
    .await;
    let found = w
        .ok(
            &foundation,
            "POST",
            &preview,
            json!({ "audience": { "everyone": true } }),
        )
        .await;
    assert_eq!(
        (
            found["count"].clone(),
            found["skipped_institutions"].clone()
        ),
        (json!(3), json!(["B SMA Uji"]))
    );
}

#[tokio::test]
async fn an_item_bills_each_student_once() {
    let Some(w) = world().await else { return };
    w.student(w.smp, "Ani", "P", 2025).await;
    w.student(w.sma, "Dedi", "L", 2025).await;
    let foundation = w.token(Some(w.foundation), None, "TREASURER");
    let smp = w.token(Some(w.foundation), Some(w.smp), "TREASURER");
    let teacher = w.token(Some(w.foundation), Some(w.smp), "TEACHER");
    let body = item(json!({ "everyone": true }), json!({ "kind": "MANUAL" }));
    let (status, _) = call(&w.app, &teacher, "POST", ITEMS, body.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let created = w.ok(&foundation, "POST", ITEMS, body).await;
    let id = created["id"].as_str().unwrap().to_string();
    assert!(created["next_run_on"].is_null());
    // Another workspace cannot see or issue it.
    w.refused(
        &smp,
        "GET",
        &format!("{ITEMS}/{id}"),
        Value::Null,
        "BILLING_ITEM_NOT_FOUND",
    )
    .await;
    w.refused(
        &smp,
        "POST",
        &format!("{ITEMS}/{id}/issue"),
        Value::Null,
        "BILLING_ITEM_NOT_FOUND",
    )
    .await;

    // Two clicks at the same time still make one bill per student.
    let issue = format!("{ITEMS}/{id}/issue");
    let (first, second) = tokio::join!(
        w.ok(&foundation, "POST", &issue, Value::Null),
        w.ok(&foundation, "POST", &issue, Value::Null)
    );
    assert_eq!(
        first["created"].as_i64().unwrap() + second["created"].as_i64().unwrap(),
        2
    );
    assert_eq!(w.bills(&id).await, 2);

    // A student who joins later is billed on the next click; a voided bill does not return.
    exec(
        &w.pool,
        sqlx::query("UPDATE m_invoicing.mod_invoices SET status = 'VOID' WHERE scope_id = $1")
            .bind(w.sma),
    )
    .await;
    w.student(w.smp, "Eka", "P", 2026).await;
    let third = w.ok(&foundation, "POST", &issue, Value::Null).await;
    assert_eq!(
        (third["created"].clone(), third["already_billed"].clone()),
        (json!(1), json!(2))
    );

    let own = w.ok(&smp, "GET", "/api/v1/invoicing", Value::Null).await;
    assert_eq!(own.as_array().unwrap().len(), 2);
    assert_eq!(own[0]["title"], "SPP");
    assert!(own[0]["due_on"].is_string());
    let detail = w
        .ok(&foundation, "GET", &format!("{ITEMS}/{id}"), Value::Null)
        .await;
    assert_eq!(detail["invoice_count"], 2);
    assert_eq!(detail["billed_minor"], 30_000_000);
    assert_eq!(detail["runs"][0]["invoice_count"], 3);
    let rows = w
        .ok(
            &foundation,
            "GET",
            &format!("{ITEMS}/{id}/invoices"),
            Value::Null,
        )
        .await;
    assert_eq!(rows.as_array().unwrap().len(), 3);
    assert_eq!(
        w.ok(&foundation, "GET", ITEMS, Value::Null)
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );

    w.ok(
        &foundation,
        "POST",
        &format!("{ITEMS}/{id}/status"),
        json!({ "status": "ENDED" }),
    )
    .await;
    w.refused(
        &foundation,
        "POST",
        &issue,
        Value::Null,
        "BILLING_ITEM_ENDED",
    )
    .await;
}

/// `run_due` works on the whole database, so everything about it is in one test.
#[tokio::test]
async fn scheduled_items_issue_themselves() {
    let Some(w) = world().await else { return };
    w.student(w.smp, "Ani", "P", 2025).await;
    let smp = w.token(Some(w.foundation), Some(w.smp), "TREASURER");
    let monthly = json!({ "kind": "MONTHLY", "starts_on": "2030-01-31" });
    let audience = json!({ "everyone": true });
    let created = w
        .ok(&smp, "POST", ITEMS, item(audience.clone(), monthly.clone()))
        .await;
    let id = created["id"].as_str().unwrap().to_string();
    assert_eq!(created["next_run_on"], "2030-01-31");
    w.refused(
        &smp,
        "POST",
        &format!("{ITEMS}/{id}/issue"),
        Value::Null,
        "BILLING_NOT_ISSUED_YET",
    )
    .await;
    w.refused(
        &smp,
        "POST",
        ITEMS,
        item(
            audience.clone(),
            json!({ "kind": "DATES", "run_dates": ["2020-01-01"] }),
        ),
        "BILLING_SCHEDULE_PAST",
    )
    .await;
    let paused = w
        .ok(&smp, "POST", ITEMS, item(audience.clone(), monthly))
        .await;
    let paused = paused["id"].as_str().unwrap().to_string();
    w.ok(
        &smp,
        "POST",
        &format!("{ITEMS}/{paused}/status"),
        json!({ "status": "PAUSED" }),
    )
    .await;
    let dates = w
        .ok(
            &smp,
            "POST",
            ITEMS,
            item(
                audience,
                json!({ "kind": "DATES", "run_dates": ["2030-02-01"] }),
            ),
        )
        .await;
    let dates = dates["id"].as_str().unwrap().to_string();

    // 17:30 UTC on 30 January is already 31 January in Jakarta.
    let at = |text: &str| text.parse::<chrono::DateTime<chrono::Utc>>().unwrap();
    w.run_due(at("2030-01-30T16:30:00Z")).await;
    assert_eq!(w.bills(&id).await, 0);
    w.run_due(at("2030-01-30T17:30:00Z")).await;
    assert_eq!(w.bills(&id).await, 1);
    w.run_due(at("2030-01-31T03:00:00Z")).await;
    assert_eq!(w.bills(&id).await, 1);

    // The server was off for two months: both months are billed, each under its own title.
    w.run_due(at("2030-04-01T03:00:00Z")).await;
    let rows = w
        .ok(&smp, "GET", &format!("{ITEMS}/{id}/invoices"), Value::Null)
        .await;
    let titles: Vec<_> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        ["SPP Maret 2030", "SPP Februari 2030", "SPP Januari 2030"]
    );
    assert_eq!(rows[0]["due_on"], "2030-04-11");
    let detail = w
        .ok(&smp, "GET", &format!("{ITEMS}/{id}"), Value::Null)
        .await;
    assert_eq!(detail["next_run_on"], "2030-04-30");
    assert_eq!(w.bills(&paused).await, 0);
    let ended = w
        .ok(&smp, "GET", &format!("{ITEMS}/{dates}"), Value::Null)
        .await;
    assert_eq!(
        (ended["status"].clone(), ended["invoice_count"].clone()),
        (json!("ENDED"), json!(1))
    );

    // Latecomers get the latest period only.
    w.student(w.smp, "Eka", "P", 2026).await;
    let late = w
        .ok(&smp, "POST", &format!("{ITEMS}/{id}/issue"), Value::Null)
        .await;
    assert_eq!(
        (late["created"].clone(), late["title"].clone()),
        (json!(1), json!("SPP Maret 2030"))
    );

    // One broken item is recorded on that item and does not stop the next one.
    exec(
        &w.pool,
        sqlx::query("UPDATE m_invoicing.mod_billing_items SET audience = '{\"everyone\": true}', amount_minor = 9223372036854775807 WHERE id = $1")
            .bind(paused.parse::<Uuid>().unwrap()),
    )
    .await;
    w.student(w.smp, "Fajar", "L", 2026).await;
    w.ok(
        &smp,
        "POST",
        &format!("{ITEMS}/{paused}/status"),
        json!({ "status": "ACTIVE" }),
    )
    .await;
    w.set_next_run(&paused, "2030-04-29").await;
    w.run_due(at("2030-04-30T03:00:00Z")).await;
    assert_eq!(w.bills(&paused).await, 0);
    let broken = w
        .ok(&smp, "GET", &format!("{ITEMS}/{paused}"), Value::Null)
        .await;
    assert!(broken["runs"][0]["last_error"].is_string());
    assert_eq!(w.bills(&id).await, 7);
    let notices: i64 = tenant::scope(bypass(), async {
        sqlx::query_scalar("SELECT COUNT(*) FROM core_notifications WHERE scope_id = $1 AND role_code = 'TREASURER'")
            .bind(w.smp)
            .fetch_one(&w.pool)
            .await
            .unwrap()
    })
    .await;
    assert_eq!(notices, 6);
}
