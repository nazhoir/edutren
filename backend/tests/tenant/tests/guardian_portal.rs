//! What reaches a guardian: published report cards they can print, and a message when their child
//! gets a code of conduct record. Real database; skipped when `DATABASE_URL` is unset.

mod common;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    middleware::from_fn_with_state,
};
use edutren_core::{
    config::AppConfig,
    db::create_pg_pool,
    middleware::{JwtClaims, tenant_scope},
    notifications::{GUARDIAN_NOTICE_TARGET, GuardianNotice, tell_guardians},
    state::AppState,
    tenant::{self, TenantContext},
};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

struct World {
    app: Router,
    state: AppState,
    pool: PgPool,
    scope: Uuid,
    foundation: Uuid,
    /// Admin, guardian, guardian without a role here, Citra, Budi.
    users: [Uuid; 5],
    /// Citra (child of both guardians) and Budi.
    pupils: [Uuid; 2],
    class: Uuid,
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

impl World {
    async fn new() -> Option<Self> {
        let _ = dotenvy::from_filename("../../.env");
        let Ok(url) = std::env::var("DATABASE_URL") else {
            eprintln!("guardian portal tests skipped: DATABASE_URL is not set");
            return None;
        };
        let pool = create_pg_pool(&url, 5).await.expect("test database");
        common::migrate(&url).await;
        let mut config = AppConfig::from_env().expect("test config");
        config.module_identity_public_key = None;
        let state = AppState::new(pool.clone(), config);
        let app = Router::new()
            .nest("/academic", mod_academic::router())
            .nest("/discipline", mod_discipline::router())
            .nest("/portal/academic", mod_academic::portal_router())
            .layer(from_fn_with_state(state.clone(), tenant_scope))
            .with_state(state.clone());
        let [scope, foundation, period, grade, class, component] = [(); 6].map(|()| Uuid::now_v7());
        let tail = scope.simple().to_string()[20..].to_string();
        let persons = [(); 5].map(|()| Uuid::now_v7());
        let world = World {
            app,
            state,
            pool,
            scope,
            foundation,
            users: [(); 5].map(|()| Uuid::now_v7()),
            pupils: [(); 2].map(|()| Uuid::now_v7()),
            class,
        };
        let mut sql = vec![
            format!(
                "INSERT INTO core_foundations (id, code, name) VALUES ('{foundation}', 'F{tail}', 'Yayasan Uji')"
            ),
            format!(
                "INSERT INTO core_institutions (id, foundation_id, governance_mode, category, code, name)
                 VALUES ('{scope}', '{foundation}', 'MANAGED', 'FORMAL', 'G{tail}', 'Sekolah Uji Wali')"
            ),
        ];
        for (i, name) in ["Admin", "Bu Wali", "Pak Jauh", "Citra", "Budi"]
            .iter()
            .enumerate()
        {
            let (person, user) = (persons[i], world.users[i]);
            sql.push(format!(
                "INSERT INTO core_persons (id, nik, full_name, birth_date)
                 VALUES ('{person}', '{i}G{tail}', '{name}', '2000-01-01')"
            ));
            sql.push(format!(
                "INSERT INTO core_users (id, email, full_name, password_hash, person_id)
                 VALUES ('{user}', 'g{i}-{tail}@uji.test', '{name}', 'x', '{person}')"
            ));
            if i >= 3 {
                sql.push(format!(
                    "INSERT INTO m_students.mod_students
                         (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
                     VALUES ('{}', 'INSTITUTION', '{scope}', '{i}G{tail}', '{name}', '2000-01-01',
                             '{person}')",
                    world.pupils[i - 3]
                ));
            }
        }
        sql.push(format!(
            "INSERT INTO core_guardianships (guardian_person_id, student_person_id)
             VALUES ('{}', '{}'), ('{}', '{}')",
            persons[1], persons[3], persons[2], persons[3]
        ));
        sql.push(format!(
            "INSERT INTO core_context_memberships
                 (id, user_id, scope_type, foundation_id, institution_id, role_code)
             VALUES ('{}', '{}', 'INSTITUTION', '{foundation}', '{scope}', 'GUARDIAN')",
            Uuid::now_v7(),
            world.users[1]
        ));
        // The semester belongs to the foundation, as it does for managed institutions.
        sql.push(format!(
            "INSERT INTO m_academic.edu_academic_periods
                 (id, scope_type, scope_id, name, starts_on, ends_on, is_active)
             VALUES ('{period}', 'FOUNDATION', '{foundation}', 'Ganjil 2098', '2098-07-01', '2098-12-20', TRUE)"
        ));
        sql.push(format!(
            "INSERT INTO m_academic.edu_grade_levels (id, scope_type, scope_id, name)
             VALUES ('{grade}', 'INSTITUTION', '{scope}', 'X')"
        ));
        sql.push(format!(
            "INSERT INTO m_academic.edu_study_groups
                 (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
             VALUES ('{class}', 'INSTITUTION', '{scope}', '{period}', '{grade}', 'X A', 'PRIMARY_HOMEROOM')"
        ));
        for pupil in world.pupils {
            sql.push(format!(
                "INSERT INTO m_academic.edu_study_group_memberships
                     (id, scope_type, scope_id, study_group_id, student_id, primary_period_id)
                 VALUES ('{}', 'INSTITUTION', '{scope}', '{class}', '{pupil}', '{period}')",
                Uuid::now_v7()
            ));
        }
        sql.push(format!(
            "INSERT INTO m_academic.grd_components
                 (id, scope_type, scope_id, study_group_id, subject, name, weight_pct, kktp)
             VALUES ('{component}', 'INSTITUTION', '{scope}', '{class}', 'Matematika', 'Ujian', 100, 75)"
        ));
        sql.push(format!(
            "INSERT INTO m_academic.grd_scores (id, scope_type, scope_id, component_id, student_id, score)
             VALUES ('{}', 'INSTITUTION', '{scope}', '{component}', '{}', 88)",
            Uuid::now_v7(),
            world.pupils[0]
        ));
        for module in ["students", "academic", "discipline"] {
            sql.push(format!(
                "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
                 VALUES ('{}', 'INSTITUTION', '{scope}', '{module}')",
                Uuid::now_v7()
            ));
        }
        tenant::scope(bypass(), async {
            for statement in &sql {
                sqlx::query(statement)
                    .execute(&world.pool)
                    .await
                    .unwrap_or_else(|e| panic!("{statement}: {e}"));
            }
        })
        .await;
        Some(world)
    }

    async fn call(&self, who: usize, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
        let role = [
            "INSTITUTION_ADMIN",
            "GUARDIAN",
            "GUARDIAN",
            "STUDENT",
            "STUDENT",
        ][who];
        let claims = JwtClaims {
            sub: self.users[who],
            ctx_type: None,
            ctx_id: None,
            foundation_id: Some(self.foundation),
            institution_id: Some(self.scope),
            role_code: Some(role.into()),
            is_superadmin: false,
            token_version: 0,
            permissions: None,
            exp: 4_000_000_000,
            iat: 0,
        };
        let secret = std::env::var("JWT_ACCESS_SECRET").unwrap();
        let token = encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(secret.as_bytes()),
        )
        .unwrap();
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(if body.is_null() {
                Body::empty()
            } else {
                Body::from(body.to_string())
            })
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn ok(&self, who: usize, method: &str, uri: &str, body: Value) -> Value {
        let (status, body) = self.call(who, method, uri, body).await;
        assert_eq!(status, StatusCode::OK, "{method} {uri}: {body}");
        body["data"].clone()
    }
}

#[tokio::test]
async fn a_class_is_published_and_the_guardian_prints_their_childs_card() {
    let Some(w) = World::new().await else { return };
    let [citra, budi] = w.pupils;
    let class = format!("/academic/report-cards/class?study_group_id={}", w.class);
    let list = w.ok(0, "GET", &class, Value::Null).await;
    assert_eq!(list["class_name"], "X A");
    // By name: Budi without scores, Citra with one subject.
    assert_eq!(list["students"][0]["full_name"], "Budi");
    assert_eq!(list["students"][0]["subjects"], 0);
    assert_eq!(list["students"][1]["subjects"], 1);
    assert_eq!(list["students"][1]["status"], Value::Null);

    let publish = |ids: &[Uuid]| json!({ "study_group_id": w.class, "student_ids": ids, "principal_name": "Dra. Kepala" });
    let path = "/academic/report-cards/publish";
    let (status, _) = w.call(1, "POST", path, publish(&[citra])).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "guardians do not publish");
    let (status, _) = w.call(0, "POST", path, publish(&[])).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, body) = w
        .call(0, "POST", path, publish(&[citra, Uuid::now_v7()]))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");

    // No template exists yet; the first publication makes one.
    let done = w.ok(0, "POST", path, publish(&[citra])).await;
    assert_eq!(done["published"], 1);
    let done = w.ok(0, "POST", path, publish(&[citra, budi])).await;
    assert_eq!(done["published"], 1, "Citra was already published");
    let list = w.ok(0, "GET", &class, Value::Null).await;
    assert_eq!(list["principal_name"], "Dra. Kepala");
    assert_eq!(list["students"][1]["status"], "PUBLISHED");

    let cards = w
        .ok(1, "GET", "/portal/academic/report-cards", Value::Null)
        .await;
    assert_eq!(cards.as_array().map(Vec::len), Some(1), "own child only");
    let id = cards[0]["id"].as_str().unwrap().to_string();
    let print = format!("/portal/academic/report-cards/{id}/print");
    for who in [1, 2, 3] {
        let data = w.ok(who, "GET", &print, Value::Null).await;
        assert_eq!(data["student"]["full_name"], "Citra");
        assert_eq!(data["period_name"], "Ganjil 2098");
        assert_eq!(data["subjects"][0]["score"], 88.0);
        assert_eq!(data["payload"]["principal_name"], "Dra. Kepala");
    }
    let (status, _) = w.call(4, "GET", &print, Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "another student");
    let (status, _) = w
        .call(
            1,
            "GET",
            &format!("/academic/report-cards/{id}/print"),
            Value::Null,
        )
        .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "the staff route stays closed"
    );

    // Taken back: gone from the portal until it is published again.
    let change = format!("/academic/report-cards/{id}/status");
    let row = w.ok(0, "POST", &change, json!({ "status": "DRAFT" })).await;
    assert_eq!(row["published_at"], Value::Null);
    let (status, _) = w.call(1, "GET", &print, Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let row = w
        .ok(0, "POST", &change, json!({ "status": "PUBLISHED" }))
        .await;
    assert!(row["published_at"].is_string());
    w.ok(1, "GET", &print, Value::Null).await;
}

#[tokio::test]
async fn guardians_hear_once_about_a_conduct_record() {
    let Some(w) = World::new().await else { return };
    let point = w
        .ok(
            0,
            "POST",
            "/discipline/points",
            json!({ "student_id": w.pupils[0], "points": 10, "category": "Terlambat",
                    "note": "Alasan pribadi keluarga", "recorded_on": "2026-12-14" }),
        )
        .await;
    let key = format!(
        "{GUARDIAN_NOTICE_TARGET}:discipline-point:{}",
        point["id"].as_str().unwrap()
    );
    let payload: Value = tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT payload FROM core_integration_outbox WHERE target = $1 AND idempotency_key = $2",
        )
        .bind(GUARDIAN_NOTICE_TARGET)
        .bind(&key)
        .fetch_one(&w.pool)
        .await
        .expect("queued notice")
    })
    .await;
    let notice: GuardianNotice = serde_json::from_value(payload).expect("notice");
    // The guardian without an active role in this school cannot open its portal.
    assert_eq!(tell_guardians(&w.state, &notice).await.expect("told"), 1);
    assert_eq!(tell_guardians(&w.state, &notice).await.expect("again"), 0);

    let rows: Vec<(Uuid, String, String, String)> = tenant::scope(bypass(), async {
        sqlx::query_as(
            "SELECT user_id, title, body, link FROM core_notifications WHERE scope_id = $1",
        )
        .bind(w.scope)
        .fetch_all(&w.pool)
        .await
        .expect("notifications")
    })
    .await;
    assert_eq!(rows.len(), 1);
    let (user, title, body, link) = &rows[0];
    assert_eq!(*user, w.users[1]);
    assert_eq!(title, "Catatan tata tertib: Citra");
    assert!(
        body.starts_with("Terlambat, 10 poin, tanggal 14-12-2026."),
        "{body}"
    );
    assert!(!body.contains("keluarga"), "the note stays in the portal");
    assert_eq!(link, "/guardian/student-affairs");

    // Budi has no guardian: recording works, nobody is told.
    let nobody = GuardianNotice {
        student_id: w.pupils[1],
        dedupe_key: "discipline-point:none".into(),
        ..notice
    };
    assert_eq!(tell_guardians(&w.state, &nobody).await.expect("none"), 0);
}
