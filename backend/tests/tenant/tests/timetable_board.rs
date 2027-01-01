//! Timetable board over HTTP: bell times, teaching hours, entries, automatic filling, and
//! copying a semester. Real database; skipped without `DATABASE_URL`.
mod common;

use std::collections::HashSet;

use axum::{
    Router, body::Body, extract::Request, http::StatusCode, middleware::from_fn_with_state,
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

const BASE: &str = "/api/v1/academic/timetable";

struct World {
    app: Router,
    pool: PgPool,
    token: String,
    /// A second institution, to prove nothing leaks between them.
    other_token: String,
    teacher_token: String,
    scope: Uuid,
    odd: Uuid,
    even: Uuid,
    class_a: Uuid,
    class_b: Uuid,
    /// Class A in the even semester.
    class_a_even: Uuid,
    math: Uuid,
    art: Uuid,
    budi: Uuid,
    siti: Uuid,
}

async fn exec<'q>(pool: &PgPool, query: impl sqlx::Execute<'q, sqlx::Postgres> + 'q) {
    let bypass = TenantContext {
        bypass: true,
        ..TenantContext::default()
    };
    tenant::scope(bypass, async {
        pool.execute(query).await.expect("data uji")
    })
    .await;
}

async fn world() -> Option<World> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji papan jadwal dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    let state = AppState::new(pool.clone(), config);
    let app = Router::new()
        .nest("/api/v1/academic", mod_academic::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone());

    let [user, scope, other, odd, even, grade] = std::array::from_fn(|_| Uuid::now_v7());
    let [class_a, class_b, class_a_even, math, art, budi, siti] =
        std::array::from_fn(|_| Uuid::now_v7());
    let tail = scope.simple().to_string()[20..].to_string();
    exec(
        &pool,
        sqlx::query("INSERT INTO core_users (id, email, full_name, password_hash) VALUES ($1, $2, 'Penguji', 'x')")
            .bind(user)
            .bind(format!("jadwal-{tail}@uji.test")),
    )
    .await;
    for (id, code) in [(scope, "J"), (other, "K")] {
        exec(
            &pool,
            sqlx::query(
                "INSERT INTO core_institutions (id, governance_mode, category, code, name)
                 VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Sekolah Uji Jadwal')",
            )
            .bind(id)
            .bind(format!("{code}{tail}")),
        )
        .await;
    }
    for (id, name, starts, ends, active) in [
        (odd, "Ganjil", "2098-07-01", "2098-12-20", true),
        (even, "Genap", "2099-01-05", "2099-06-20", false),
    ] {
        exec(
            &pool,
            sqlx::query(
                "INSERT INTO m_academic.edu_academic_periods
                    (id, scope_type, scope_id, name, starts_on, ends_on, is_active)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4::text::date, $5::text::date, $6)",
            )
            .bind(id)
            .bind(scope)
            .bind(name)
            .bind(starts)
            .bind(ends)
            .bind(active),
        )
        .await;
    }
    exec(
        &pool,
        sqlx::query("INSERT INTO m_academic.edu_grade_levels (id, scope_type, scope_id, name) VALUES ($1, 'INSTITUTION', $2, 'VII')")
            .bind(grade)
            .bind(scope),
    )
    .await;
    for (id, period, name) in [
        (class_a, odd, "VII-A"),
        (class_b, odd, "VII-B"),
        (class_a_even, even, "vii-a "),
    ] {
        exec(
            &pool,
            sqlx::query(
                "INSERT INTO m_academic.edu_study_groups
                    (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, 'PRIMARY_HOMEROOM')",
            )
            .bind(id)
            .bind(scope)
            .bind(period)
            .bind(grade)
            .bind(name),
        )
        .await;
    }
    for (id, code, name) in [(math, "MTK", "Matematika"), (art, "SBD", "Seni Budaya")] {
        exec(
            &pool,
            sqlx::query(
                "INSERT INTO m_academic.edu_subjects
                    (id, scope_type, scope_id, code, name, category, weekly_hours)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, 'UMUM', 2)",
            )
            .bind(id)
            .bind(scope)
            .bind(code)
            .bind(name),
        )
        .await;
    }
    for (id, name) in [(budi, "Budi"), (siti, "Siti")] {
        exec(
            &pool,
            sqlx::query(
                "INSERT INTO m_employees.mod_employees (id, scope_type, scope_id, nik, full_name, birth_date)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, '1990-01-01')",
            )
            .bind(id)
            .bind(scope)
            .bind(format!("N{}", &id.simple().to_string()[14..]))
            .bind(name),
        )
        .await;
    }
    let token = |institution: Uuid, role: &str| {
        let claims = JwtClaims {
            sub: user,
            ctx_type: None,
            ctx_id: None,
            foundation_id: None,
            institution_id: Some(institution),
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
            &EncodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
        )
        .expect("token uji")
    };
    Some(World {
        token: token(scope, "INSTITUTION_ADMIN"),
        other_token: token(other, "INSTITUTION_ADMIN"),
        teacher_token: token(scope, "TEACHER"),
        app,
        pool,
        scope,
        odd,
        even,
        class_a,
        class_b,
        class_a_even,
        math,
        art,
        budi,
        siti,
    })
}

impl World {
    async fn call(
        &self,
        token: &str,
        method: &str,
        path: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(match path.strip_prefix("/..") {
                Some(rest) => format!("/api/v1/academic{rest}"),
                None => format!("{BASE}{path}"),
            })
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(if body.is_null() {
                Body::empty()
            } else {
                Body::from(body.to_string())
            })
            .expect("request uji");
        let response = self.app.clone().oneshot(request).await.expect("router uji");
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn ok(&self, method: &str, path: &str, body: Value) -> Value {
        let (status, body) = self.call(&self.token, method, path, body).await;
        assert_eq!(status, StatusCode::OK, "{method} {path}: {body}");
        body["data"].clone()
    }

    async fn refused(&self, method: &str, path: &str, body: Value, text: &str) {
        let (status, body) = self.call(&self.token, method, path, body).await;
        assert!(status.is_client_error(), "{method} {path}: {status} {body}");
        assert!(body.to_string().contains(text), "{method} {path}: {body}");
    }

    async fn board(&self) -> Value {
        self.ok("GET", "", Value::Null).await
    }

    /// Four lessons from 07:00 on Monday to Friday, two lessons on Friday, a break after two.
    async fn hours(&self, starts: i32, length: i32) -> Value {
        let mut slots = Vec::new();
        for (group, lessons) in [("REGULER", 4), ("JUMAT", 2)] {
            let mut at = starts;
            for n in 1..=lessons {
                slots.push(
                    json!({"day_group": group, "label": format!("Jam {n}"), "kind": "PELAJARAN",
                    "starts_minute": at, "ends_minute": at + length}),
                );
                at += length;
                if n == 2 && lessons > 2 {
                    slots.push(
                        json!({"day_group": group, "label": "Istirahat", "kind": "ISTIRAHAT",
                        "starts_minute": at, "ends_minute": at + 15}),
                    );
                    at += 15;
                }
            }
        }
        json!({"school_days": [1, 2, 3, 4, 5], "slots": slots})
    }

    async fn teach(&self, class: Uuid, items: Value) -> Value {
        self.ok(
            "PUT",
            &format!("/groups/{class}/assignments"),
            json!({"items": items}),
        )
        .await
    }

    async fn assignment(&self, class: Uuid, subject: Uuid) -> Value {
        self.board().await["assignments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["group_id"] == json!(class) && a["subject_id"] == json!(subject))
            .cloned()
            .expect("penugasan")
    }

    async fn place(&self, assignment: &Value, day: i32, starts: i32) -> Value {
        let body = json!({"assignment_id": assignment["id"], "day_of_week": day,
            "starts_minute": starts, "ends_minute": starts + 40});
        self.ok("POST", "/entries", body).await[0].clone()
    }
}

impl World {
    /// Audit entries of this workspace with this action, oldest first: (entity, before, after).
    async fn audit(&self, action: &str) -> Vec<(Uuid, Value, Value)> {
        let bypass = TenantContext {
            bypass: true,
            ..TenantContext::default()
        };
        tenant::scope(bypass, async {
            sqlx::query_as(
                "SELECT entity_id, COALESCE(before_state, 'null'), COALESCE(after_state, 'null')
                 FROM core_audit_logs WHERE institution_id = $1 AND action = $2 ORDER BY id",
            )
            .bind(self.scope)
            .bind(action)
            .fetch_all(&self.pool)
            .await
            .expect("jejak audit")
        })
        .await
    }
}

/// No teacher and no class has two entries at the same time.
fn assert_no_clash(board: &Value) {
    let mut taken = HashSet::new();
    for e in board["entries"].as_array().unwrap() {
        for who in ["group_id", "employee_id"] {
            let key = format!("{who}{}{}{}", e[who], e["day_of_week"], e["starts_minute"]);
            assert!(taken.insert(key), "bentrok: {e}");
        }
    }
}

#[tokio::test]
async fn bell_times_move_entries_along() {
    let Some(w) = world().await else { return };
    let board = w.board().await;
    assert_eq!(board["period_id"], json!(w.odd), "semester aktif dipilih");
    assert_eq!(board["school_days"], json!([1, 2, 3, 4, 5, 6]));
    assert_eq!(board["groups"].as_array().unwrap().len(), 2);

    let first = w.hours(420, 40).await;
    assert_eq!(w.ok("PUT", "/hours", first).await["moved"], 0);
    w.teach(
        w.class_a,
        json!([{"subject_id": w.math, "employee_id": w.budi, "weekly_hours": 4}]),
    )
    .await;
    let math = w.assignment(w.class_a, w.math).await;
    // Lessons 1 to 4 on Monday: 07:00, 07:40, 08:35, 09:15.
    for starts in [420, 460, 515, 555] {
        w.place(&math, 1, starts).await;
    }

    // Starting 40 minutes earlier puts each lesson on the old time of the one before it.
    let earlier = w.hours(380, 40).await;
    assert_eq!(w.ok("PUT", "/hours", earlier).await["moved"], 4);
    let times: Vec<i64> = w.board().await["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["starts_minute"].as_i64().unwrap())
        .collect();
    assert_eq!(times, [380, 420, 475, 515]);

    let mut shorter = w.hours(380, 40).await;
    let slots = shorter["slots"].as_array_mut().unwrap();
    slots.retain(|s| s["label"] != "Jam 4");
    w.refused(
        "PUT",
        "/hours",
        shorter,
        "Jam ke-4 hari Senin masih dipakai",
    )
    .await;
    let mut no_monday = w.hours(380, 40).await;
    no_monday["school_days"] = json!([2, 3]);
    w.refused("PUT", "/hours", no_monday, "Hari Senin masih punya jadwal")
        .await;
    let mut overlapping = w.hours(380, 40).await;
    overlapping["slots"][1]["starts_minute"] = json!(400);
    w.refused("PUT", "/hours", overlapping, "tumpang tindih")
        .await;
    assert_eq!(w.board().await["slots"].as_array().unwrap().len(), 7);

    // The other institution sees none of this and cannot touch it.
    let (_, other) = w.call(&w.other_token, "GET", "", Value::Null).await;
    assert_eq!(other["data"]["slots"], json!([]));
    assert_eq!(other["data"]["entries"], json!([]));
    let path = format!("/groups/{}/assignments", w.class_a);
    let (status, _) = w
        .call(&w.other_token, "PUT", &path, json!({"items": []}))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn entries_are_placed_moved_swapped_and_explained() {
    let Some(w) = world().await else { return };
    let hours = w.hours(420, 40).await;
    w.ok("PUT", "/hours", hours).await;
    w.teach(
        w.class_a,
        json!([{"subject_id": w.math, "employee_id": w.budi, "weekly_hours": 2},
               {"subject_id": w.art, "employee_id": w.siti, "weekly_hours": 2}]),
    )
    .await;
    w.teach(
        w.class_b,
        json!([{"subject_id": w.math, "employee_id": w.budi, "weekly_hours": 2}]),
    )
    .await;
    let math_a = w.assignment(w.class_a, w.math).await;
    let art_a = w.assignment(w.class_a, w.art).await;
    let math_b = w.assignment(w.class_b, w.math).await;
    let first = w.place(&math_a, 1, 420).await;
    let second = w.place(&art_a, 2, 460).await;
    assert_eq!(first["teacher"], "Budi");

    let same_time = |a: &Value| json!({"assignment_id": a["id"], "day_of_week": 1, "starts_minute": 420, "ends_minute": 460});
    w.refused(
        "POST",
        "/entries",
        same_time(&math_b),
        "Budi sudah mengajar Matematika di VII-A",
    )
    .await;
    w.refused(
        "POST",
        "/entries",
        same_time(&art_a),
        "VII-A sudah belajar Matematika",
    )
    .await;

    let path = |e: &Value| format!("/entries/{}", e["id"].as_str().unwrap());
    let swapped = w
        .ok("PATCH", &path(&first), json!({"swap_with": second["id"]}))
        .await;
    let at = |id: &Value| {
        let e = swapped.as_array().unwrap().iter().find(|e| e["id"] == *id);
        let e = e.expect("jadwal tertukar");
        (e["day_of_week"].clone(), e["starts_minute"].clone())
    };
    assert_eq!(at(&first["id"]), (json!(2), json!(460)));
    assert_eq!(at(&second["id"]), (json!(1), json!(420)));

    let moved = w
        .ok(
            "PATCH",
            &path(&first),
            json!({"day_of_week": 3, "room": "Lab"}),
        )
        .await;
    assert_eq!(moved[0]["room"], "Lab");
    let moved = w
        .ok(
            "PATCH",
            &path(&first),
            json!({"starts_minute": 515, "ends_minute": 555}),
        )
        .await;
    assert_eq!(moved[0]["room"], "Lab", "ruang tetap saat jadwal dipindah");
    assert_eq!(
        w.ok("PATCH", &path(&first), json!({"room": null})).await[0]["room"],
        Value::Null
    );

    // Two subjects may share a lesson in alternating weeks.
    w.ok("PATCH", &path(&second), json!({"weeks": "ODD"})).await;
    let mut even = same_time(&math_a);
    w.refused(
        "POST",
        "/entries",
        even.clone(),
        "ACADEMIC_SCHEDULE_CONFLICT",
    )
    .await;
    even["weeks"] = json!("EVEN");
    assert_eq!(
        w.ok("POST", "/entries", even).await[0]["week_label"],
        "Pekan genap"
    );

    w.ok("DELETE", &path(&first), Value::Null).await;
    w.refused(
        "DELETE",
        &path(&first),
        Value::Null,
        "ACADEMIC_SCHEDULE_NOT_FOUND",
    )
    .await;
}

/// Every change to the timetable leaves who, what was there, and what came of it (AGENTS.md).
#[tokio::test]
async fn every_change_leaves_what_was_there_before() {
    let Some(w) = world().await else { return };
    for starts in [420, 430] {
        let hours = w.hours(starts, 40).await;
        w.ok("PUT", "/hours", hours).await;
    }
    let hours = w.audit("TIMETABLE_HOURS_SET").await;
    assert_eq!(hours.len(), 2);
    assert_eq!(hours[1].1["slots"], hours[0].2["slots"]);
    assert_eq!(hours[1].2["slots"][0]["starts_minute"], 430);

    let days = format!("/teachers/{}/days", w.budi);
    for list in [json!([1, 2]), json!([])] {
        w.ok("PUT", &days, json!({ "days": list })).await;
    }
    let presence = w.audit("TEACHER_DAYS_SET").await;
    assert_eq!(presence[1].0, w.budi);
    assert_eq!(presence[1].1["days"], json!([1, 2]));
    assert_eq!(presence[1].2["days"], json!([]));

    let math = json!([{"subject_id": w.math, "employee_id": w.budi, "weekly_hours": 2}]);
    w.teach(w.class_a, math).await;
    let math = w.assignment(w.class_a, w.math).await;
    let entry = w.place(&math, 1, 430).await;
    let id: Uuid = entry["id"].as_str().unwrap().parse().unwrap();
    let path = format!("/entries/{id}");
    w.ok("PATCH", &path, json!({ "day_of_week": 2 })).await;
    let moved = w.audit("SCHEDULE_UPDATED").await;
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].0, id);
    assert_eq!(moved[0].1[0]["day_of_week"], 1);
    assert_eq!(moved[0].2[0]["day_of_week"], 2);
    w.ok("DELETE", &path, Value::Null).await;
    assert_eq!(w.audit("SCHEDULE_CREATED").await[0].0, id);
    assert_eq!(w.audit("SCHEDULE_DELETED").await[0].1[0]["id"], json!(id));

    // A refused change leaves nothing behind.
    let (status, _) = w.call(&w.token, "DELETE", &path, Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(w.audit("SCHEDULE_DELETED").await.len(), 1);

    let period = json!({ "period_id": w.odd });
    let copy = json!({ "from_period_id": w.odd, "to_period_id": w.even });
    w.ok("POST", "/generate", period.clone()).await;
    w.ok("POST", "/copy", copy).await;
    w.ok("POST", "/clear", period.clone()).await;
    w.ok("POST", "/clear", period).await;
    let filled = w.audit("TIMETABLE_FILLED").await;
    assert_eq!(filled[0].2["entries"].as_array().unwrap().len(), 2);
    assert_eq!(
        w.audit("TIMETABLE_COPIED").await[0].2["result"]["entries"],
        2
    );
    let cleared = w.audit("TIMETABLE_CLEARED").await;
    assert_eq!(cleared.len(), 1, "tidak ada yang dihapus, tidak ada jejak");
    assert_eq!(cleared[0].1["entries"].as_array().unwrap().len(), 2);

    w.ok("POST", "/generate", json!({ "period_id": w.odd }))
        .await;
    w.teach(w.class_a, json!([])).await;
    let ended = w.audit("TEACHING_HOURS_SET").await;
    let (class, before, after) = ended.last().unwrap();
    assert_eq!(*class, w.class_a);
    assert_eq!(before["assignments"][0]["subject"], "Matematika");
    assert_eq!(before["removed_entries"].as_array().unwrap().len(), 2);
    assert_eq!(after["assignments"], json!([]));
}

#[tokio::test]
async fn teaching_hours_are_saved_per_class() {
    let Some(w) = world().await else { return };
    let hours = w.hours(420, 40).await;
    w.ok("PUT", "/hours", hours).await;
    let row = |subject: Uuid, teacher: Uuid| json!({"subject_id": subject, "employee_id": teacher, "weekly_hours": 2});
    let path = format!("/groups/{}/assignments", w.class_a);
    let twice = json!({"items": [row(w.math, w.budi), row(w.math, w.siti)]});
    w.refused("PUT", &path, twice, "TIMETABLE_SUBJECT_REPEATED")
        .await;

    w.teach(w.class_a, json!([row(w.math, w.budi), row(w.art, w.siti)]))
        .await;
    w.teach(w.class_b, json!([row(w.art, w.siti)])).await;
    let math = w.assignment(w.class_a, w.math).await;
    let art = w.assignment(w.class_a, w.art).await;
    let art_b = w.assignment(w.class_b, w.art).await;
    w.place(&math, 1, 420).await;
    w.place(&art_b, 1, 420).await;

    let with = |teacher: Uuid| {
        json!([{"id": math["id"], "subject_id": w.math, "employee_id": teacher, "weekly_hours": 3},
               {"id": art["id"], "subject_id": w.art, "employee_id": w.siti, "weekly_hours": 2}])
    };
    // Siti teaches VII-B at that time, so she cannot take over the Monday lesson.
    w.refused(
        "PUT",
        &path,
        json!({"items": with(w.siti)}),
        "Siti sudah mengajar Seni Budaya di VII-B",
    )
    .await;
    assert_eq!(
        w.assignment(w.class_a, w.math).await["weekly_hours"],
        2,
        "tidak tersimpan separuh"
    );

    let entry = w.board().await["entries"][0].clone();
    assert_eq!(entry["day_of_week"], 1);
    w.ok(
        "PATCH",
        &format!(
            "/entries/{}",
            w.board().await["entries"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["assignment_id"] == math["id"])
                .unwrap()["id"]
                .as_str()
                .unwrap()
        ),
        json!({"day_of_week": 2}),
    )
    .await;
    w.teach(w.class_a, with(w.siti)).await;
    let board = w.board().await;
    let taken_over = board["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["assignment_id"] == math["id"])
        .unwrap();
    assert_eq!(taken_over["teacher"], "Siti");

    // Leaving a subject out removes it together with its entries.
    let only_art =
        json!([{"id": art["id"], "subject_id": w.art, "employee_id": w.siti, "weekly_hours": 2}]);
    assert_eq!(w.teach(w.class_a, only_art).await["removed_entries"], 1);
    assert_eq!(w.board().await["entries"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn fills_automatically_and_can_be_undone() {
    let Some(w) = world().await else { return };
    let period = json!({"period_id": w.odd});
    w.refused(
        "POST",
        "/generate",
        period.clone(),
        "Atur jam pelajaran dulu",
    )
    .await;
    let hours = w.hours(420, 40).await;
    w.ok("PUT", "/hours", hours).await;
    for class in [w.class_a, w.class_b] {
        w.teach(
            class,
            json!([{"subject_id": w.math, "employee_id": w.budi, "weekly_hours": 4},
                   {"subject_id": w.art, "employee_id": w.siti, "weekly_hours": 3}]),
        )
        .await;
    }
    // Budi only comes on Monday, Tuesday, and Thursday.
    let days = format!("/teachers/{}/days", w.budi);
    w.ok("PUT", &days, json!({"days": [4, 1, 2, 2]})).await;
    assert_eq!(
        w.board().await["teacher_days"][w.budi.to_string()],
        json!([1, 2, 4])
    );
    let math = w.assignment(w.class_a, w.math).await;
    let fixed = w.place(&math, 2, 555).await;

    let result = w.ok("POST", "/generate", period.clone()).await;
    assert_eq!(result["unplaced"], json!([]));
    assert_eq!(result["entry_ids"].as_array().unwrap().len(), 13);
    let board = w.board().await;
    assert_no_clash(&board);
    let entries = board["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 14);
    assert!(
        entries.iter().any(|e| e["id"] == fixed["id"]),
        "jadwal lama tetap"
    );
    assert!(
        entries
            .iter()
            .filter(|e| e["employee_id"] == json!(w.budi))
            .all(|e| [1, 2, 4].contains(&e["day_of_week"].as_i64().unwrap()))
    );
    let again = w.ok("POST", "/generate", period.clone()).await;
    assert_eq!(
        again["entry_ids"],
        json!([]),
        "tidak ada yang ditambah dua kali"
    );

    let undo = json!({"period_id": w.odd, "entry_ids": result["entry_ids"]});
    assert_eq!(w.ok("POST", "/clear", undo).await["removed"], 13);
    assert_eq!(w.board().await["entries"].as_array().unwrap().len(), 1);

    // Two days of four lessons cannot hold Budi's 8 hours minus Friday's shorter day.
    w.ok("PUT", &days, json!({"days": [5]})).await;
    let result = w.ok("POST", "/generate", period).await;
    let unplaced = result["unplaced"].as_array().unwrap();
    assert!(
        unplaced.iter().all(|u| u["reason"] == "TEACHER_FULL"),
        "{unplaced:?}"
    );
    assert!(!unplaced.is_empty());
    w.ok("PUT", &days, json!({"days": []})).await;
    assert_eq!(w.board().await["teacher_days"], json!({}));
}

#[tokio::test]
async fn copies_to_the_next_semester() {
    let Some(w) = world().await else { return };
    let hours = w.hours(420, 40).await;
    w.ok("PUT", "/hours", hours).await;
    for class in [w.class_a, w.class_b] {
        w.teach(
            class,
            json!([{"subject_id": w.math, "employee_id": w.budi, "weekly_hours": 2}]),
        )
        .await;
    }
    w.ok("POST", "/generate", json!({"period_id": w.odd})).await;
    let copy = json!({"from_period_id": w.odd, "to_period_id": w.even});
    let result = w.ok("POST", "/copy", copy.clone()).await;
    // The same teacher at the same time in another semester is not a clash.
    assert_eq!(result["entries"], 2, "{result}");
    assert_eq!(result["missing_groups"], json!(["VII-B"]));
    let board = w
        .ok("GET", &format!("?period_id={}", w.even), Value::Null)
        .await;
    assert_eq!(board["entries"].as_array().unwrap().len(), 2);
    assert_eq!(board["assignments"][0]["group_id"], json!(w.class_a_even));
    assert_eq!(
        w.ok("POST", "/copy", copy).await["groups"],
        0,
        "kelas terisi tidak ditimpa"
    );

    let scoped: i64 = tenant::scope(
        TenantContext {
            bypass: true,
            ..TenantContext::default()
        },
        async {
            sqlx::query_scalar("SELECT COUNT(*) FROM m_academic.edu_schedules WHERE scope_id = $1")
                .bind(w.scope)
                .fetch_one(&w.pool)
                .await
                .unwrap()
        },
    )
    .await;
    assert_eq!(scoped, 6);
}

#[tokio::test]
async fn a_room_takes_one_class_at_a_time() {
    let Some(w) = world().await else { return };
    let hours = w.hours(420, 40).await;
    w.ok("PUT", "/hours", hours).await;
    for (kind, name) in [("LAB", "Lab IPA"), ("LAPANGAN", "Lapangan Timur")] {
        exec(
            &w.pool,
            sqlx::query(
                "INSERT INTO m_academic.edu_rooms (id, scope_type, scope_id, code, name, kind)
                 VALUES ($1, 'INSTITUTION', $2, upper($3), $3, $4)",
            )
            .bind(Uuid::now_v7())
            .bind(w.scope)
            .bind(name)
            .bind(kind),
        )
        .await;
    }
    for (class, subject, teacher) in [(w.class_a, w.math, w.budi), (w.class_b, w.art, w.siti)] {
        w.teach(
            class,
            json!([{"subject_id": subject, "employee_id": teacher, "weekly_hours": 2}]),
        )
        .await;
    }
    let math = w.assignment(w.class_a, w.math).await;
    let art = w.assignment(w.class_b, w.art).await;
    let first = w.place(&math, 1, 420).await;
    let second = w.place(&art, 1, 420).await;
    let path = |e: &Value| format!("/entries/{}", e["id"].as_str().unwrap());
    let rooms = w.board().await["rooms"].clone();
    assert_eq!(
        rooms,
        json!([{"name": "Lab IPA", "shared": false}, {"name": "Lapangan Timur", "shared": true}])
    );

    // A field holds both classes; a lab does not, however the name is typed.
    for entry in [&first, &second] {
        w.ok("PATCH", &path(entry), json!({"room": "Lapangan Timur"}))
            .await;
    }
    w.ok("PATCH", &path(&first), json!({"room": "Lab IPA"}))
        .await;
    let clash = json!({"room": "lab  ipa"});
    w.refused("PATCH", &path(&second), clash.clone(), "ACADEMIC_ROOM_BUSY")
        .await;
    w.refused(
        "PATCH",
        &path(&second),
        clash,
        "lab  ipa sudah dipakai VII-A (Matematika) pada jam yang sama",
    )
    .await;

    // Agreed sharing lasts for that hour only, and survives an edit that moves nothing.
    let shared = w
        .ok(
            "PATCH",
            &path(&second),
            json!({"room": "Lab IPA", "share_room": true}),
        )
        .await;
    assert_eq!(shared[0]["room_shared"], json!(true));
    let same = w
        .ok("PATCH", &path(&second), json!({"room": "Lab IPA"}))
        .await;
    assert_eq!(same[0]["room_shared"], json!(true));
    let moved = json!({"day_of_week": 2, "starts_minute": 420, "ends_minute": 460});
    let moved = w.ok("PATCH", &path(&second), moved).await;
    assert_eq!(moved[0]["room_shared"], json!(false));
    let back = json!({"day_of_week": 1, "starts_minute": 420, "ends_minute": 460});
    w.refused("PATCH", &path(&second), back.clone(), "ACADEMIC_ROOM_BUSY")
        .await;

    // Alternating weeks never meet, so the room is free.
    w.ok("PATCH", &path(&first), json!({"weeks": "ODD"})).await;
    let mut even = back;
    even["weeks"] = json!("EVEN");
    w.ok("PATCH", &path(&second), even).await;

    // The plain schedule form and its edit follow the same rule.
    let form = json!({"period_id": w.odd, "study_group_id": w.class_b, "subject": "Remedial",
        "day_of_week": 1, "starts_minute": 420, "ends_minute": 460, "room": "Lab IPA",
        "schedule_mode": "CYCLE", "cycle_length": 2, "active_weeks": [1]});
    w.refused(
        "POST",
        "/../schedules",
        form.clone(),
        "Lab IPA sudah dipakai VII-A",
    )
    .await;
    let mut agreed = form;
    agreed["room_shared"] = json!(true);
    let (status, body) = w.call(&w.token, "POST", "/../schedules", agreed).await;
    assert!(status.is_success(), "{body}");
}

#[tokio::test]
async fn copying_leaves_out_a_room_that_is_taken() {
    let Some(w) = world().await else { return };
    let hours = w.hours(420, 40).await;
    w.ok("PUT", "/hours", hours).await;
    w.teach(
        w.class_a,
        json!([{"subject_id": w.math, "employee_id": w.budi, "weekly_hours": 1}]),
    )
    .await;
    let math = w.assignment(w.class_a, w.math).await;
    let entry = w.place(&math, 1, 420).await;
    let path = format!("/entries/{}", entry["id"].as_str().unwrap());
    w.ok("PATCH", &path, json!({"room": "Lab IPA"})).await;

    // In the even semester another class already has the lab at that hour.
    let other = Uuid::now_v7();
    for statement in [
        "INSERT INTO m_academic.edu_study_groups
            (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
         SELECT $1, scope_type, scope_id, $2, grade_level_id, 'VIII-A', group_type
         FROM m_academic.edu_study_groups WHERE id = $3",
        "INSERT INTO m_academic.edu_schedules
            (id, scope_type, scope_id, period_id, study_group_id, subject, day_of_week,
             starts_minute, ends_minute, room)
         SELECT $1, scope_type, scope_id, $2, $1, 'Kimia', 1, 420, 460, 'LAB IPA'
         FROM m_academic.edu_study_groups WHERE id = $3",
    ] {
        exec(
            &w.pool,
            sqlx::query(statement)
                .bind(other)
                .bind(w.even)
                .bind(w.class_a),
        )
        .await;
    }
    let copy = json!({"from_period_id": w.odd, "to_period_id": w.even});
    let result = w.ok("POST", "/copy", copy).await;
    assert_eq!(result["entries"], 1, "{result}");
    assert_eq!(result["rooms_cleared"], 1, "{result}");
    let board = w
        .ok("GET", &format!("?period_id={}", w.even), Value::Null)
        .await;
    let copied = board["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["group_id"] == json!(w.class_a_even))
        .expect("jadwal tersalin");
    assert_eq!(copied["room"], Value::Null);
}

#[tokio::test]
async fn teachers_only_read_the_timetable() {
    let Some(w) = world().await else { return };
    let hours = w.hours(420, 40).await;
    w.ok("PUT", "/hours", hours.clone()).await;
    assert_eq!(w.board().await["can_manage"], json!(true));

    let (status, body) = w.call(&w.teacher_token, "GET", "", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["can_manage"], json!(false));

    let id = Uuid::now_v7();
    let entry = format!("/entries/{id}");
    let substitute = format!("/../schedules/{id}/substitutions");
    let days = format!("/teachers/{}/days", w.budi);
    let teach = format!("/groups/{}/assignments", w.class_a);
    for (method, path, body) in [
        ("PUT", "/hours", hours),
        ("PUT", days.as_str(), json!({"days": [1]})),
        ("PUT", teach.as_str(), json!({"items": []})),
        (
            "POST",
            "/entries",
            json!({"assignment_id": id, "day_of_week": 1, "starts_minute": 420, "ends_minute": 460}),
        ),
        ("PATCH", entry.as_str(), json!({"room": "R1"})),
        ("DELETE", entry.as_str(), Value::Null),
        ("POST", "/generate", json!({"period_id": w.odd})),
        ("POST", "/clear", json!({"period_id": w.odd})),
        (
            "POST",
            "/copy",
            json!({"from_period_id": w.odd, "to_period_id": w.even}),
        ),
        // The plain list writes the same rows, so it follows the same rule.
        (
            "POST",
            "/../schedules",
            json!({"period_id": w.odd, "study_group_id": w.class_a, "subject": "Matematika",
                   "day_of_week": 1, "starts_minute": 420, "ends_minute": 460}),
        ),
        (
            "POST",
            substitute.as_str(),
            json!({"substitute_employee_id": w.siti, "substitute_date": "2026-08-03"}),
        ),
    ] {
        let (status, answer) = w.call(&w.teacher_token, method, path, body).await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "{method} {path}: {status} {answer}"
        );
        assert!(
            answer.to_string().contains("TIMETABLE_VIEW_ONLY"),
            "{answer}"
        );
    }

    // They may not list employees, so the plain list names the teacher itself.
    w.teach(
        w.class_a,
        json!([{"subject_id": w.math, "employee_id": w.budi, "weekly_hours": 1}]),
    )
    .await;
    let math = w.assignment(w.class_a, w.math).await;
    w.place(&math, 1, 420).await;
    let (status, list) = w
        .call(&w.teacher_token, "GET", "/../schedules", Value::Null)
        .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["data"][0]["employee_name"], json!("Budi"), "{list}");
}

#[tokio::test]
async fn a_substitute_only_takes_a_lesson_that_is_held_and_an_hour_that_is_free() {
    let Some(w) = world().await else { return };
    let hours = w.hours(420, 40).await;
    w.ok("PUT", "/hours", hours).await;
    w.teach(
        w.class_a,
        json!([{"subject_id": w.math, "employee_id": w.budi, "weekly_hours": 1}]),
    )
    .await;
    w.teach(
        w.class_b,
        json!([{"subject_id": w.art, "employee_id": w.siti, "weekly_hours": 2}]),
    )
    .await;
    let math = w.assignment(w.class_a, w.math).await;
    let art = w.assignment(w.class_b, w.art).await;
    let lesson = w.place(&math, 1, 420).await;
    let busy = w.place(&art, 1, 420).await;
    let path = format!(
        "/../schedules/{}/substitutions",
        lesson["id"].as_str().unwrap()
    );
    let on = |teacher: Uuid, date: &str| json!({"substitute_employee_id": teacher, "substitute_date": date});
    // Tuesday, and a Monday outside the semester.
    for date in ["2098-07-08", "2099-01-05"] {
        w.refused(
            "POST",
            &path,
            on(w.siti, date),
            "ACADEMIC_SUBSTITUTION_DATE_INVALID",
        )
        .await;
    }
    w.refused(
        "POST",
        &path,
        on(w.budi, "2098-07-07"),
        "ACADEMIC_SUBSTITUTION_SAME_TEACHER",
    )
    .await;
    w.refused(
        "POST",
        &path,
        on(w.siti, "2098-07-07"),
        "ACADEMIC_SUBSTITUTION_BUSY",
    )
    .await;
    w.ok(
        "DELETE",
        &format!("/entries/{}", busy["id"].as_str().unwrap()),
        Value::Null,
    )
    .await;
    w.ok("POST", &path, on(w.siti, "2098-07-07")).await;
}

#[tokio::test]
async fn a_class_is_divided_over_its_teachers_at_once() {
    let Some(w) = world().await else { return };
    let hours = w.hours(420, 40).await;
    w.ok("PUT", "/hours", hours).await;
    let mut pupils = Vec::new();
    for (name, home) in [
        ("Ahmad", true),
        ("Bilal", false),
        ("Citra", false),
        ("Dewi", true),
    ] {
        let id = Uuid::now_v7();
        exec(
            &w.pool,
            sqlx::query(
                "INSERT INTO m_students.mod_students
                     (id, scope_type, scope_id, nik, full_name, birth_date, study_group_id)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, '2012-01-01', $5)",
            )
            .bind(id)
            .bind(w.scope)
            .bind(format!("P{}", &id.simple().to_string()[14..]))
            .bind(name)
            .bind(home.then_some(w.class_a)),
        )
        .await;
        // The others are only on the class member list.
        if !home {
            exec(
                &w.pool,
                sqlx::query(
                    "INSERT INTO m_academic.edu_study_group_memberships
                         (id, scope_type, scope_id, study_group_id, student_id)
                     VALUES ($1, 'INSTITUTION', $2, $3, $4)",
                )
                .bind(Uuid::now_v7())
                .bind(w.scope)
                .bind(w.class_a)
                .bind(id),
            )
            .await;
        }
        pupils.push(id);
    }
    w.teach(
        w.class_a,
        json!([
            {"subject_id": w.math, "employee_id": w.budi, "weekly_hours": 1, "group_label": "Putra"},
            {"subject_id": w.math, "employee_id": w.siti, "weekly_hours": 1, "group_label": "Putri"},
            {"subject_id": w.art, "employee_id": w.siti, "weekly_hours": 1},
        ]),
    )
    .await;
    let board = w.board().await;
    let find = |label: Value| {
        board["assignments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["group_label"] == label)
            .cloned()
            .expect("penugasan")
    };
    let [boys, girls, art] = [
        find(json!("Putra")),
        find(json!("Putri")),
        find(Value::Null),
    ];
    let path = format!(
        "/../teaching-assignments/{}/roster",
        boys["id"].as_str().unwrap()
    );
    let roster = w.ok("GET", &path, Value::Null).await;
    assert_eq!(roster["class_name"], "VII-A");
    assert_eq!(roster["groups"].as_array().unwrap().len(), 2, "{roster}");
    assert_eq!(roster["groups"][0]["teacher"], "Budi");
    let names: Vec<&str> = roster["students"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["full_name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Ahmad", "Bilal", "Citra", "Dewi"]);

    let place = |list: &[(usize, &Value)]| {
        json!({"placements": list.iter().map(|(n, group)|
            json!({"student_id": pupils[*n], "assignment_id": group["id"]})).collect::<Vec<_>>()})
    };
    w.refused("PUT", &path, place(&[(0, &art)]), "bukan bagian")
        .await;
    w.refused(
        "PUT",
        &path,
        place(&[(0, &boys), (0, &girls)]),
        "satu kelompok",
    )
    .await;
    let split = place(&[(0, &boys), (1, &boys), (2, &girls), (3, &girls)]);
    let saved = w.ok("PUT", &path, split.clone()).await;
    assert_eq!(saved["students"][3]["assignment_id"], girls["id"]);
    // Both groups now learn at the same hour, which only works while neither is empty.
    w.place(&boys, 1, 420).await;
    w.place(&girls, 1, 420).await;
    w.refused(
        "PUT",
        &path,
        place(&[(0, &boys), (1, &boys)]),
        "ACADEMIC_ROSTER_CLASH",
    )
    .await;
    // Students swap groups in one save.
    let swapped = place(&[(2, &boys), (1, &boys), (0, &girls), (3, &girls)]);
    let saved = w.ok("PUT", &path, swapped).await;
    assert_eq!(saved["students"][0]["assignment_id"], girls["id"]);
    let divided = w.audit("TEACHING_GROUPS_SET").await;
    assert_eq!(divided.len(), 2, "pembagian yang ditolak tidak tercatat");
    let girls_id = girls["id"].as_str().unwrap();
    let had = |state: &Value, n: usize| {
        let group = state["groups"][girls_id].as_array().unwrap();
        group.contains(&json!(pupils[n]))
    };
    assert!(had(&divided[1].1, 2) && !had(&divided[1].1, 0));
    assert!(had(&divided[1].2, 0) && !had(&divided[1].2, 2));
    let boys = w.assignment(w.class_a, w.math).await;
    assert_eq!(boys["member_count"], 2);

    let (status, _) = w.call(&w.other_token, "GET", &path, Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = w.call(&w.teacher_token, "PUT", &path, split).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The second page of the plain list used to come back empty.
    let first = w
        .call(
            &w.token,
            "GET",
            "/../teaching-assignments?limit=2",
            Value::Null,
        )
        .await
        .1;
    let cursor = first["meta"]["next_cursor"]
        .as_str()
        .expect("halaman kedua");
    let rest = w
        .ok(
            "GET",
            &format!("/../teaching-assignments?limit=2&cursor={cursor}"),
            Value::Null,
        )
        .await;
    assert_eq!(rest.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn every_teacher_on_the_timetable_has_a_code() {
    let Some(w) = world().await else { return };
    assert_eq!(w.board().await["teacher_codes"], json!({}));
    let row = |subject: Uuid, teacher: Uuid| json!({"subject_id": subject, "employee_id": teacher, "weekly_hours": 2});
    w.teach(w.class_a, json!([row(w.math, w.siti), row(w.art, w.budi)]))
        .await;
    // Numbered by name; the other numbers stay when somebody changes one of them.
    let (budi, siti) = (w.budi.to_string(), w.siti.to_string());
    let codes = w.board().await["teacher_codes"].clone();
    assert_eq!((&codes[&budi], &codes[&siti]), (&json!("1"), &json!("2")));

    let path = format!("/teachers/{siti}/code");
    let code = |value: &str| json!({ "code": value });
    assert_eq!(w.ok("PUT", &path, code(" sit-1 ")).await, "SIT-1");
    let codes = w.board().await["teacher_codes"].clone();
    assert_eq!(
        (&codes[&budi], &codes[&siti]),
        (&json!("1"), &json!("SIT-1"))
    );
    w.refused("PUT", &path, code("1"), "Kode 1 sudah dipakai Budi")
        .await;
    for bad in ["TERLALU-PANJANG", "A B"] {
        w.refused("PUT", &path, code(bad), "TEACHER_CODE_INVALID")
            .await;
    }
    // An empty code goes back to the next free number.
    assert_eq!(w.ok("PUT", &path, code("")).await, "2");
    assert_eq!(w.audit("TEACHER_CODE_SET").await.len(), 2);

    let (status, _) = w.call(&w.teacher_token, "PUT", &path, code("9")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = w.call(&w.other_token, "PUT", &path, code("9")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
