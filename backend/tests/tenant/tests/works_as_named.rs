//! Screens and buttons that once existed without doing what their name says: an online class with
//! work and quizzes, an election, the shop for guardians, the kiosk, moving classes up, and the
//! staff who correct their own records. Real database; skipped when `DATABASE_URL` is unset.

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
    middleware::{ContextScopeType, JwtClaims, tenant_scope},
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
    pool: PgPool,
    scope: Uuid,
    teacher: String,
    office: String,
    /// Someone else at the office, who decides what the first one asks for.
    head: String,
    librarian: String,
    shop: String,
    cashier: String,
    treasurer: String,
    counselor: String,
    /// Citra and Andi are siblings in class X A; Budi is in no class.
    citra: String,
    andi: String,
    budi: String,
    guardian: String,
    pupils: [Uuid; 3],
    persons: [Uuid; 5],
    class: Uuid,
    period: Uuid,
}

fn token(sub: Uuid, institution: Uuid, role: &str) -> String {
    let claims = JwtClaims {
        sub,
        ctx_type: match role {
            "STUDENT" => Some(ContextScopeType::Student),
            "GUARDIAN" => Some(ContextScopeType::Guardian),
            _ => None,
        },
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
        &EncodingKey::from_secret(std::env::var("JWT_ACCESS_SECRET").unwrap().as_bytes()),
    )
    .unwrap()
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn world() -> Option<World> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji fungsi nyata dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    mod_approvals::register_ports();
    let state = AppState::new(pool.clone(), config);
    let app = Router::new()
        .merge(edutren_api::api_v1_router())
        .nest("/academic", mod_academic::router())
        .nest("/assets", mod_assets::router())
        .nest("/cbt", mod_cbt::router())
        .nest("/counseling", mod_counseling::router())
        .nest("/elearning", mod_elearning::router())
        .nest("/evote", mod_evote::router())
        .nest("/kiosk", mod_services::kiosk_router())
        .nest("/approvals", mod_approvals::router())
        .nest("/front_office", mod_services::front_office_router())
        .nest("/letters", mod_letters::router())
        .nest("/library", mod_library::router())
        .nest("/parent_shop", mod_services::parent_shop_router())
        .nest("/public", mod_services::public_router())
        .nest("/wallet", mod_wallet::router())
        .nest("/portal/cbt", mod_cbt::portal_router())
        .nest("/portal/elearning", mod_elearning::portal_router())
        .nest("/portal/evote", mod_evote::portal_router())
        .nest(
            "/portal/parent_shop",
            mod_services::parent_shop_portal_router(),
        )
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state);

    let scope = Uuid::now_v7();
    let tail = scope.simple().to_string()[20..].to_string();
    let [period, grade, class] = [(); 3].map(|()| Uuid::now_v7());
    // Staff, guardian, Citra, Andi, Budi.
    let persons = [(); 5].map(|()| Uuid::now_v7());
    let users = [(); 5].map(|()| Uuid::now_v7());
    let pupils = [(); 3].map(|()| Uuid::now_v7());
    let staff = |role: &str| token(users[0], scope, role);
    let world = World {
        teacher: staff("TEACHER"),
        office: staff("INSTITUTION_ADMIN"),
        head: token(users[1], scope, "INSTITUTION_ADMIN"),
        librarian: staff("LIBRARIAN"),
        shop: staff("STORE_MANAGER"),
        cashier: staff("CASHIER"),
        treasurer: staff("TREASURER"),
        counselor: staff("COUNSELOR"),
        guardian: token(users[1], scope, "GUARDIAN"),
        citra: token(users[2], scope, "STUDENT"),
        andi: token(users[3], scope, "STUDENT"),
        budi: token(users[4], scope, "STUDENT"),
        app,
        pool,
        scope,
        pupils,
        persons,
        class,
        period,
    };
    let mut statements = vec![format!(
        "INSERT INTO core_institutions (id, governance_mode, category, code, name)
         VALUES ('{scope}', 'STANDALONE', 'FORMAL', 'H{tail}', 'Sekolah Uji Harian')"
    )];
    for (i, name) in ["Bu Rina", "Pak Wali", "Citra", "Andi", "Budi"]
        .iter()
        .enumerate()
    {
        let (person, user) = (persons[i], users[i]);
        statements.push(format!(
            "INSERT INTO core_persons (id, nik, full_name, birth_date)
             VALUES ('{person}', '{i}H{tail}', '{name}', '2000-01-01')"
        ));
        statements.push(format!(
            "INSERT INTO core_users (id, email, full_name, password_hash, person_id)
             VALUES ('{user}', 'h{i}-{tail}@uji.test', '{name}', 'x', '{person}')"
        ));
        if i >= 2 {
            statements.push(format!(
                "INSERT INTO m_students.mod_students
                     (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
                 VALUES ('{}', 'INSTITUTION', '{scope}', '{i}H{tail}', '{name}', '2000-01-01',
                         '{person}')",
                pupils[i - 2]
            ));
        }
    }
    statements.push(format!(
        "INSERT INTO core_guardianships (guardian_person_id, student_person_id)
         VALUES ('{0}', '{1}'), ('{0}', '{2}')",
        persons[1], persons[2], persons[3]
    ));
    statements.push(format!(
        "INSERT INTO m_academic.edu_academic_periods
             (id, scope_type, scope_id, name, starts_on, ends_on, is_active)
         VALUES ('{period}', 'INSTITUTION', '{scope}', 'Ganjil', CURRENT_DATE - 60, CURRENT_DATE + 60, TRUE)"
    ));
    statements.push(format!(
        "INSERT INTO m_academic.edu_grade_levels (id, scope_type, scope_id, name)
         VALUES ('{grade}', 'INSTITUTION', '{scope}', 'X')"
    ));
    statements.push(format!(
        "INSERT INTO m_academic.edu_study_groups
             (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
         VALUES ('{class}', 'INSTITUTION', '{scope}', '{period}', '{grade}', 'X A',
                 'PRIMARY_HOMEROOM')"
    ));
    for pupil in &pupils[..2] {
        statements.push(format!(
            "INSERT INTO m_academic.edu_study_group_memberships
                 (id, scope_type, scope_id, study_group_id, student_id, primary_period_id)
             VALUES (gen_random_uuid(), 'INSTITUTION', '{scope}', '{class}', '{pupil}', '{period}')"
        ));
    }
    for module in [
        "academic",
        "attendance",
        "cbt",
        "elearning",
        "evote",
        "id_cards",
        "kiosk",
        "library",
        "parent_shop",
        "wallet",
        "students",
        "counseling",
        "accounting",
        "approvals",
        "front_office",
        "letters",
    ] {
        statements.push(format!(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code, is_enabled)
             VALUES (gen_random_uuid(), 'INSTITUTION', '{scope}', '{module}', TRUE)"
        ));
    }
    for sql in statements {
        world.run(&sql).await;
    }
    Some(world)
}

impl World {
    async fn run(&self, sql: &str) {
        tenant::scope(bypass(), async {
            sqlx::query(sql)
                .execute(&self.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"));
        })
        .await;
    }

    async fn scalar<T>(&self, sql: &str) -> T
    where
        T: Send + Unpin + sqlx::Type<sqlx::Postgres> + for<'r> sqlx::Decode<'r, sqlx::Postgres>,
    {
        tenant::scope(bypass(), async {
            sqlx::query_scalar(sql)
                .fetch_one(&self.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"))
        })
        .await
    }

    async fn seed(&self, table: &str, columns: &str, values: &str) -> Uuid {
        let id = Uuid::now_v7();
        self.run(&format!(
            "INSERT INTO {table} (id, scope_type, scope_id, {columns})
             VALUES ('{id}', 'INSTITUTION', '{}', {values})",
            self.scope
        ))
        .await;
        id
    }

    async fn send(
        &self,
        token: &str,
        method: &str,
        path: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap();
        let body = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
        (status, body)
    }

    async fn ok(&self, token: &str, method: &str, path: &str, body: Value) -> Value {
        let (status, reply) = self.send(token, method, path, body.clone()).await;
        assert_eq!(status, StatusCode::OK, "{method} {path} {body}: {reply}");
        reply["data"].clone()
    }

    async fn refused(&self, token: &str, method: &str, path: &str, body: Value) -> String {
        let (status, reply) = self.send(token, method, path, body.clone()).await;
        assert!(
            status.is_client_error(),
            "{method} {path} {body} harus ditolak: {status} {reply}"
        );
        reply["error"]["code"]
            .as_str()
            .or(reply["code"].as_str())
            .unwrap_or_else(|| panic!("tanpa kode: {reply}"))
            .to_string()
    }
}

fn id(row: &Value) -> String {
    row["id"].as_str().expect("id").to_string()
}

/// Lessons, a task with handing in and a mark, and a quiz that needs no token.
#[tokio::test]
async fn an_online_class_is_worked_through_by_the_student() {
    let Some(w) = world().await else { return };
    let course = id(&w
        .ok(
            &w.teacher,
            "POST",
            "/elearning/courses",
            json!({ "study_group_id": w.class, "subject": "IPA", "title": "IPA kelas X" }),
        )
        .await);
    let base = format!("/elearning/courses/{course}");
    w.ok(
        &w.teacher,
        "POST",
        &format!("{base}/lessons"),
        json!({ "title": "Sel", "content": { "materi": "Sel adalah unit terkecil." } }),
    )
    .await;
    let task = id(&w
        .ok(
            &w.teacher,
            "POST",
            &format!("{base}/assignments"),
            json!({ "title": "Gambar sel", "max_score": 100 }),
        )
        .await);
    w.ok(
        &w.teacher,
        "POST",
        &format!("{base}/announcements"),
        json!({ "title": "Selamat datang", "body": "Kita mulai Senin." }),
    )
    .await;
    let room = format!("/portal/elearning/courses/{course}");

    let mine = w.ok(&w.citra, "GET", &room, Value::Null).await;
    assert_eq!(mine["own"], true);
    assert_eq!(
        mine["lessons"][0]["content"]["materi"],
        "Sel adalah unit terkecil."
    );
    assert_eq!(mine["notices"][0]["title"], "Selamat datang");
    assert_eq!(mine["tasks"][0]["submitted_at"], Value::Null);
    let child = w.ok(&w.guardian, "GET", &room, Value::Null).await;
    assert_eq!(child["own"], false, "wali hanya melihat");
    w.refused(&w.budi, "GET", &room, Value::Null).await;

    let hand_in = format!("/portal/elearning/assignments/{task}/submission");
    w.refused(&w.citra, "POST", &hand_in, json!({ "answer_text": " " }))
        .await;
    w.ok(
        &w.citra,
        "POST",
        &hand_in,
        json!({ "answer_text": "Jawaban pertama" }),
    )
    .await;
    let work = id(&w
        .ok(
            &w.citra,
            "POST",
            &hand_in,
            json!({ "answer_text": "Jawaban akhir" }),
        )
        .await);
    w.ok(
        &w.teacher,
        "PATCH",
        &format!("/elearning/submissions/{work}/grade"),
        json!({ "score": 88, "feedback": "Rapi" }),
    )
    .await;
    let mine = w.ok(&w.citra, "GET", &room, Value::Null).await;
    assert_eq!(mine["tasks"][0]["answer_text"], "Jawaban akhir");
    assert_eq!(mine["tasks"][0]["score"], 88.0);
    assert_eq!(mine["tasks"][0]["feedback"], "Rapi");
    w.refused(
        &w.citra,
        "POST",
        &hand_in,
        json!({ "answer_text": "Setelah dinilai" }),
    )
    .await;

    let bank = id(&w
        .ok(
            &w.teacher,
            "POST",
            "/cbt/banks",
            json!({ "name": "Bank sel", "subject": "IPA" }),
        )
        .await);
    w.ok(
        &w.teacher,
        "POST",
        &format!("/cbt/banks/{bank}/questions"),
        json!({
        "question_type": "MULTIPLE_CHOICE", "prompt": "Unit terkecil kehidupan?",
        "options": [{ "label": "A", "text": "Sel" }, { "label": "B", "text": "Organ" }],
        "answer_key": { "correct": ["A"] } }),
    )
    .await;
    let until = chrono::Utc::now() + chrono::Duration::hours(2);
    let quiz = id(&w
        .ok(
            &w.teacher,
            "POST",
            &format!("{base}/quizzes"),
            json!({ "title": "Kuis sel", "bank_id": bank, "ends_at": until, "kktp": 70 }),
        )
        .await);
    let mine = w.ok(&w.citra, "GET", &room, Value::Null).await;
    let session = mine["quizzes"][0]["session_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(mine["quizzes"][0]["question_count"], 1);
    let exams = w
        .ok(&w.citra, "GET", "/portal/cbt/exams", Value::Null)
        .await;
    assert!(
        exams
            .as_array()
            .unwrap()
            .iter()
            .any(|one| one["session_id"] == session.as_str() && one["needs_token"] == false),
        "{exams}"
    );
    let attempt = w
        .ok(
            &w.citra,
            "POST",
            &format!("/portal/cbt/sessions/{session}/attempts"),
            json!({}),
        )
        .await;
    let attempt = attempt["id"]
        .as_str()
        .or(attempt["attempt_id"].as_str())
        .unwrap()
        .to_string();
    let question: Uuid = w
        .scalar(&format!(
            "SELECT id FROM m_cbt.cbt_questions WHERE bank_id = '{bank}'"
        ))
        .await;
    w.ok(
        &w.citra,
        "POST",
        &format!("/portal/cbt/attempts/{attempt}/submit"),
        json!({ "answers": [{ "question_id": question, "answer": ["A"] }] }),
    )
    .await;
    let results = w
        .ok(
            &w.teacher,
            "GET",
            &format!("/elearning/quizzes/{quiz}/results"),
            Value::Null,
        )
        .await;
    let row = |student: Uuid| {
        results["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["student_id"] == json!(student))
            .cloned()
            .unwrap()
    };
    assert_eq!(row(w.pupils[0])["score"], 100.0);
    assert_eq!(row(w.pupils[0])["passed"], true);
    assert_eq!(row(w.pupils[1])["status"], "NOT_STARTED");
}

/// Candidates, a voter list, one secret ballot each, and results once they are announced.
#[tokio::test]
async fn an_election_runs_from_candidates_to_results() {
    let Some(w) = world().await else { return };
    let from = chrono::Utc::now() - chrono::Duration::hours(1);
    let election = id(&w
        .ok(
            &w.office,
            "POST",
            "/evote/elections",
            json!({ "title": "Ketua OSIS", "starts_at": from,
            "ends_at": from + chrono::Duration::hours(5) }),
        )
        .await);
    let base = format!("/evote/elections/{election}");
    let status = format!("{base}/status");
    w.refused(&w.office, "POST", &status, json!({ "status": "OPEN" }))
        .await;
    let mut candidates = Vec::new();
    for name in ["Dewi", "Eko"] {
        candidates.push(id(&w
            .ok(
                &w.office,
                "POST",
                &format!("{base}/candidates"),
                json!({ "name": name }),
            )
            .await));
    }
    w.ok(
        &w.office,
        "POST",
        &format!("{base}/voters"),
        json!({ "study_group_id": w.class }),
    )
    .await;
    w.ok(&w.office, "POST", &status, json!({ "status": "OPEN" }))
        .await;
    w.refused(
        &w.office,
        "POST",
        &format!("{base}/candidates"),
        json!({ "name": "Susulan" }),
    )
    .await;

    let list = w
        .ok(&w.citra, "GET", "/portal/evote/elections", Value::Null)
        .await;
    assert_eq!(list[0]["can_vote"], true);
    assert_eq!(list[0]["candidates"][1]["name"], "Eko");
    assert_eq!(list[0]["results"], Value::Null);
    let ballot = format!("/portal/evote/elections/{election}/ballots");
    w.refused(
        &w.citra,
        "POST",
        &ballot,
        json!({ "candidate_ref": Uuid::now_v7() }),
    )
    .await;
    w.refused(
        &w.budi,
        "POST",
        &ballot,
        json!({ "candidate_ref": candidates[0] }),
    )
    .await;
    w.ok(
        &w.citra,
        "POST",
        &ballot,
        json!({ "candidate_ref": candidates[1] }),
    )
    .await;
    w.refused(
        &w.citra,
        "POST",
        &ballot,
        json!({ "candidate_ref": candidates[0] }),
    )
    .await;
    w.refused(&w.office, "GET", &format!("{base}/results"), Value::Null)
        .await;
    for step in ["CLOSED", "PUBLISHED"] {
        w.ok(&w.office, "POST", &status, json!({ "status": step }))
            .await;
    }
    let list = w
        .ok(&w.andi, "GET", "/portal/evote/elections", Value::Null)
        .await;
    assert_eq!(list[0]["can_vote"], false);
    let votes: Vec<_> = list[0]["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["name"].as_str().unwrap(),
                one["votes"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(votes, [("Eko", 1), ("Dewi", 0)]);
}

/// Ordering takes the goods off the shelf, cancelling puts them back, and handing over needs to
/// say how it was paid.
#[tokio::test]
async fn a_guardian_orders_from_the_shop() {
    let Some(w) = world().await else { return };
    let product = id(&w
        .ok(
            &w.shop,
            "POST",
            "/parent_shop/products",
            json!({ "name": "Seragam", "price_minor": 85_000, "stock": 3 }),
        )
        .await);
    let goods = w
        .ok(
            &w.guardian,
            "GET",
            "/portal/parent_shop/products",
            Value::Null,
        )
        .await;
    assert_eq!(goods[0]["stock"], 3);
    let order = |qty: i32| {
        json!({ "recipient_name": "Citra X A",
        "items": [{ "product_id": product, "qty": qty }] })
    };
    w.refused(&w.guardian, "POST", "/portal/parent_shop/orders", order(4))
        .await;
    let first = id(&w
        .ok(&w.guardian, "POST", "/portal/parent_shop/orders", order(2))
        .await);
    let stock = || async {
        w.scalar::<i32>(&format!(
            "SELECT stock FROM m_parent_shop.shp_products WHERE id = '{product}'"
        ))
        .await
    };
    assert_eq!(stock().await, 1);
    let mine = w
        .ok(
            &w.guardian,
            "GET",
            "/portal/parent_shop/orders",
            Value::Null,
        )
        .await;
    assert_eq!(mine[0]["items"][0]["qty"], 2);
    w.refused(
        &w.citra,
        "POST",
        &format!("/portal/parent_shop/orders/{first}/cancel"),
        json!({}),
    )
    .await;
    w.ok(
        &w.guardian,
        "POST",
        &format!("/portal/parent_shop/orders/{first}/cancel"),
        json!({}),
    )
    .await;
    assert_eq!(stock().await, 3);

    let second = id(&w
        .ok(&w.guardian, "POST", "/portal/parent_shop/orders", order(1))
        .await);
    let status = format!("/parent_shop/orders/{second}/status");
    w.ok(&w.cashier, "POST", &status, json!({ "status": "READY" }))
        .await;
    assert_eq!(
        w.refused(
            &w.guardian,
            "POST",
            &format!("/portal/parent_shop/orders/{second}/cancel"),
            json!({})
        )
        .await,
        "ORDER_ALREADY_READY"
    );
    w.refused(
        &w.cashier,
        "POST",
        &status,
        json!({ "status": "DELIVERED" }),
    )
    .await;
    w.ok(
        &w.cashier,
        "POST",
        &status,
        json!({ "status": "DELIVERED", "payment_method": "CASH" }),
    )
    .await;
}

/// The screen in the hall pairs with its code, knows a card, and records arrival then departure.
#[tokio::test]
async fn a_kiosk_serves_the_card_on_its_reader() {
    let Some(w) = world().await else { return };
    let device = w
        .ok(
            &w.office,
            "POST",
            "/kiosk/devices",
            json!({ "name": "Lobi", "features": ["BALANCE", "SCHEDULE", "ATTENDANCE"] }),
        )
        .await;
    let code = device["device_code"].as_str().expect("kode").to_string();
    let card = format!("C{}", &w.scope.simple().to_string()[20..]).to_uppercase();
    w.seed(
        "m_id_cards.mod_id_cards",
        "person_id, holder_name, card_uid, qr_payload, qr_token",
        &format!(
            "'{}', 'Citra', '{card}', 'qr-{card}', gen_random_uuid()",
            w.persons[2]
        ),
    )
    .await;
    w.seed(
        "m_wallet.mod_wallets",
        "person_id, person_type, balance_minor",
        &format!("'{}', 'STUDENT', 25000", w.persons[2]),
    )
    .await;
    assert_eq!(
        w.refused(
            "",
            "POST",
            "/public/kiosk/session",
            json!({ "code": "SALAH" })
        )
        .await,
        "KIOSK_NOT_PAIRED"
    );
    let open = w
        .ok("", "POST", "/public/kiosk/session", json!({ "code": code }))
        .await;
    assert_eq!(open["place"], "Sekolah Uji Harian");
    assert_eq!(open["features"].as_array().unwrap().len(), 3);
    let body = json!({ "code": code, "card": card });
    let seen = w.ok("", "POST", "/public/kiosk/scan", body.clone()).await;
    assert_eq!(seen["holder_name"], "Citra");
    assert_eq!(seen["balance"]["balance_minor"], 25_000);
    assert_eq!(seen["can_press"], true);
    let come = w
        .ok("", "POST", "/public/kiosk/attendance", body.clone())
        .await;
    assert_eq!(come["status"], "PRESENT");
    assert_eq!(
        w.refused(
            "",
            "POST",
            "/public/kiosk/scan",
            json!({ "code": code, "card": "TAKADA" })
        )
        .await,
        "CARD_UNKNOWN"
    );
    w.ok(
        &w.office,
        "POST",
        &format!("/kiosk/devices/{}/status", id(&device)),
        json!({ "status": "INACTIVE" }),
    )
    .await;
    w.refused("", "POST", "/public/kiosk/scan", body).await;
}

/// Fill, change one answer, apply: one student moves up, the other stays in the grade.
#[tokio::test]
async fn applying_a_promotion_moves_the_students() {
    let Some(w) = world().await else { return };
    let grade = w
        .seed("m_academic.edu_grade_levels", "name, sequence", "'XI', 2")
        .await;
    w.run(&format!(
        "UPDATE m_academic.edu_grade_levels SET sequence = 1 WHERE scope_id = '{}' AND name = 'X'",
        w.scope
    ))
    .await;
    let year = w
        .seed(
            "m_academic.edu_academic_years",
            "name, starts_on, ends_on",
            "'2099/2100', '2099-07-01', '2100-06-30'",
        )
        .await;
    let next = w
        .seed(
            "m_academic.edu_academic_periods",
            "name, academic_year_id, starts_on, ends_on",
            &format!("'Ganjil baru', '{year}', '2099-07-01', '2099-12-31'"),
        )
        .await;
    let old_grade: Uuid = w
        .scalar(&format!(
            "SELECT id FROM m_academic.edu_grade_levels WHERE scope_id = '{}' AND name = 'X'",
            w.scope
        ))
        .await;
    for (level, name) in [(grade, "XI A"), (old_grade, "X A")] {
        w.seed(
            "m_academic.edu_study_groups",
            "period_id, grade_level_id, name, group_type",
            &format!("'{next}', '{level}', '{name}', 'PRIMARY_HOMEROOM'"),
        )
        .await;
    }
    let batch = id(&w
        .ok(
            &w.office,
            "POST",
            "/academic/promotions",
            json!({ "name": "Rapat kenaikan",
            "kind": "KENAIKAN", "period_from_id": w.period, "academic_year_to": "2099/2100" }),
        )
        .await);
    let base = format!("/academic/promotions/{batch}");
    let filled = w
        .ok(&w.office, "POST", &format!("{base}/fill"), json!({}))
        .await;
    assert_eq!(filled["students"], 2);
    w.ok(
        &w.office,
        "POST",
        &format!("{base}/decide"),
        json!({ "decision": "ALL_PASS" }),
    )
    .await;
    let item: Uuid = w
        .scalar(&format!("SELECT id FROM m_academic.edu_promotion_items WHERE batch_id = '{batch}' AND student_id = '{}'", w.pupils[1]))
        .await;
    let row = format!("/rows/academic/edu_promotion_items/{item}");
    w.refused(&w.teacher, "PATCH", &row, json!({ "decision": "TINGGAL" }))
        .await;
    w.ok(
        &w.office,
        "PATCH",
        &row,
        json!({ "decision": "TINGGAL", "to_group_name": "X A" }),
    )
    .await;
    w.ok(&w.office, "POST", &format!("{base}/apply"), json!({}))
        .await;
    for (pupil, class) in [(0, "XI A"), (1, "X A")] {
        let now: String = w
            .scalar(&format!(
                "SELECT g.name FROM m_academic.edu_study_group_memberships m
                 JOIN m_academic.edu_study_groups g ON g.id = m.study_group_id
                 WHERE g.period_id = '{next}' AND m.student_id = '{}'",
                w.pupils[pupil]
            ))
            .await;
        assert_eq!(now, class);
    }
    w.refused(&w.office, "PATCH", &row, json!({ "decision": "NAIK" }))
        .await;
}

/// The generic path follows the people who do the work, not only the admin.
#[tokio::test]
async fn staff_correct_their_own_records_on_the_generic_path() {
    let Some(w) = world().await else { return };
    let book = id(&w
        .ok(
            &w.librarian,
            "POST",
            "/library/books",
            json!({ "title": "Laskar Pelangi", "author": "Andrea H" }),
        )
        .await);
    let row = format!("/rows/library/lib_catalog_books/{book}");
    w.ok(
        &w.librarian,
        "PATCH",
        &row,
        json!({ "author": "Andrea Hirata" }),
    )
    .await;
    w.refused(&w.treasurer, "PATCH", &row, json!({ "author": "X" }))
        .await;
    let level: Uuid = w
        .scalar(&format!(
            "SELECT id FROM m_academic.edu_grade_levels WHERE scope_id = '{}'",
            w.scope
        ))
        .await;
    let level = format!("/rows/academic/edu_grade_levels/{level}");
    assert_eq!(
        w.refused(&w.teacher, "PATCH", &level, json!({ "name": "Sepuluh" }))
            .await,
        "ACADEMIC_OFFICE_ONLY"
    );
    for outsider in [&w.citra, &w.guardian] {
        w.refused(
            outsider,
            "GET",
            "/rows/academic/edu_grade_levels",
            Value::Null,
        )
        .await;
        w.refused(outsider, "PATCH", &level, json!({ "name": "Sepuluh" }))
            .await;
    }
    let lines = "/rows/accounting/mod_journal_lines";
    let (status, _) = w.send(&w.treasurer, "GET", lines, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    w.refused(&w.teacher, "GET", lines, Value::Null).await;
}

/// A counselor corrects and closes their own case; another counselor cannot.
#[tokio::test]
async fn a_counselor_keeps_their_case_up_to_date() {
    let Some(w) = world().await else { return };
    let case = id(&w
        .ok(
            &w.counselor,
            "POST",
            "/counseling/cases",
            json!({ "student_id": w.pupils[0], "summary": "Sering terlambat" }),
        )
        .await);
    let path = format!("/counseling/cases/{case}");
    let row = w
        .ok(
            &w.counselor,
            "PATCH",
            &path,
            json!({ "summary": "Sering datang terlambat", "severity": "MEDIUM" }),
        )
        .await;
    assert_eq!(row["severity"], "MEDIUM");
    let stranger = token(Uuid::now_v7(), w.scope, "COUNSELOR");
    w.refused(
        &stranger,
        "PATCH",
        &path,
        json!({ "summary": "Diubah orang lain" }),
    )
    .await;
    w.refused(
        &w.counselor,
        "PATCH",
        &path,
        json!({ "counselor_user_id": Uuid::now_v7() }),
    )
    .await;
    w.ok(
        &w.counselor,
        "POST",
        &format!("{path}/status"),
        json!({ "status": "CLOSED" }),
    )
    .await;
    w.refused(
        &w.counselor,
        "POST",
        &format!("{path}/status"),
        json!({ "status": "SELESAI" }),
    )
    .await;
}

/// An asset is lent to one person at a time, a repair takes it out of use, and a wallet can be
/// closed for a lost card.
#[tokio::test]
async fn assets_and_wallets_follow_their_status() {
    let Some(w) = world().await else { return };
    let asset = id(&w
        .ok(
            &w.office,
            "POST",
            "/assets",
            json!({ "asset_code": "PRJ-1", "name": "Proyektor",
            "purchase_minor": 5_000_000, "useful_life_months": 48, "acquired_at": "2026-01-10" }),
        )
        .await);
    let base = format!("/assets/{asset}");
    let due = (chrono::Utc::now() + chrono::Duration::days(3)).date_naive();
    let loan = json!({ "borrower": "Bu Rina", "due_at": due });
    w.ok(&w.office, "POST", &format!("{base}/loans"), loan.clone())
        .await;
    w.refused(&w.office, "POST", &format!("{base}/loans"), loan)
        .await;
    let state = |table: &'static str, row: String| {
        let w = &w;
        async move {
            w.scalar::<String>(&format!("SELECT status FROM {table} WHERE id = '{row}'"))
                .await
        }
    };
    let second = id(&w
        .ok(
            &w.office,
            "POST",
            "/assets",
            json!({ "asset_code": "AC-1", "name": "AC",
            "purchase_minor": 4_000_000, "useful_life_months": 60, "acquired_at": "2026-01-10" }),
        )
        .await);
    let ticket = w
        .ok(
            &w.office,
            "POST",
            &format!("/assets/{second}/tickets"),
            json!({ "note": "Tidak dingin" }),
        )
        .await["ticket_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        state("m_assets.mod_assets", second.clone()).await,
        "DAMAGED"
    );
    for step in ["IN_PROGRESS", "CLOSED"] {
        w.ok(
            &w.office,
            "POST",
            &format!("/assets/tickets/{ticket}/status"),
            json!({ "status": step }),
        )
        .await;
    }
    assert_eq!(state("m_assets.mod_assets", second.clone()).await, "IN_USE");
    w.ok(
        &w.office,
        "POST",
        &format!("/assets/{second}/dispose"),
        json!({ "reason": "Dijual" }),
    )
    .await;
    assert_eq!(state("m_assets.mod_assets", second).await, "DISPOSED");

    let wallet = w
        .seed(
            "m_wallet.mod_wallets",
            "person_id, person_type, balance_minor",
            &format!("'{}', 'STUDENT', 10000", w.persons[2]),
        )
        .await;
    let status = format!("/wallet/{wallet}/status");
    w.refused(&w.treasurer, "POST", &status, json!({ "status": "FROZEN" }))
        .await;
    w.ok(
        &w.treasurer,
        "POST",
        &status,
        json!({ "status": "FROZEN", "reason": "Kartu hilang" }),
    )
    .await;
    assert_eq!(
        state("m_wallet.mod_wallets", wallet.to_string()).await,
        "FROZEN"
    );
    w.ok(
        &w.treasurer,
        "POST",
        &status,
        json!({ "status": "ACTIVE", "reason": "Kartu baru" }),
    )
    .await;
}

/// An announcement reaches the people it is for, and reading it is each person's own.
#[tokio::test]
async fn an_announcement_reaches_its_audience() {
    let Some(w) = world().await else { return };
    for (index, role) in [(2, "STUDENT"), (3, "STUDENT"), (1, "GUARDIAN")] {
        w.run(&format!(
            "INSERT INTO core_context_memberships (id, user_id, scope_type, institution_id, role_code)
             SELECT gen_random_uuid(), u.id, '{role}', '{}', '{role}' FROM core_users u
             WHERE u.person_id = '{}'",
            w.scope, w.persons[index]
        ))
        .await;
    }
    w.refused(
        &w.teacher,
        "POST",
        "/announcements",
        json!({ "title": "x", "body": "y" }),
    )
    .await;
    w.ok(
        &w.office,
        "POST",
        "/announcements",
        json!({ "title": "Libur Senin", "body": "Sekolah libur.", "audience": "SISWA" }),
    )
    .await;
    let titles = |list: &Value| -> Vec<String> {
        list.as_array()
            .unwrap()
            .iter()
            .map(|one| one["title"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        titles(&w.ok(&w.citra, "GET", "/announcements", Value::Null).await),
        ["Libur Senin"]
    );
    assert!(
        titles(
            &w.ok(&w.guardian, "GET", "/announcements", Value::Null)
                .await
        )
        .is_empty()
    );
    let unread = |list: Value| {
        list.as_array()
            .unwrap()
            .iter()
            .filter(|one| one["read_at"].is_null())
            .count()
    };
    assert_eq!(
        unread(w.ok(&w.citra, "GET", "/notifications", Value::Null).await),
        1
    );
    w.ok(&w.citra, "POST", "/notifications/read-all", json!({}))
        .await;
    assert_eq!(
        unread(w.ok(&w.citra, "GET", "/notifications", Value::Null).await),
        0
    );
    assert_eq!(
        unread(w.ok(&w.andi, "GET", "/notifications", Value::Null).await),
        1
    );
}

/// A letter sent for approval follows the decision: sent back for repair, sent in again, approved.
#[tokio::test]
async fn a_letter_follows_the_decision_on_it() {
    let Some(w) = world().await else { return };
    let letter = id(&w
        .ok(
            &w.office,
            "POST",
            "/letters",
            json!({ "title": "Undangan rapat", "body": "Isi surat" }),
        )
        .await);
    let status = format!("/letters/{letter}/status");
    let state = || async {
        w.scalar::<String>(&format!(
            "SELECT status FROM m_letters.mod_letters WHERE id = '{letter}'"
        ))
        .await
    };
    let request = || async {
        w.scalar::<Uuid>(&format!(
            "SELECT approval_request_id FROM m_letters.mod_letters WHERE id = '{letter}'"
        ))
        .await
    };
    w.ok(&w.office, "POST", &status, json!({ "status": "PENDING" }))
        .await;
    let first = request().await;
    // The worker brings the decision to the letter; here it is called in its place.
    w.ok(
        &w.head,
        "POST",
        &format!("/approvals/{first}/decide"),
        json!({ "decision": "REVISE", "note": "Perbaiki tanggalnya" }),
    )
    .await;
    let queued: i64 = w
        .scalar(&format!(
            "SELECT COUNT(*) FROM core_integration_outbox
             WHERE payload::text LIKE '%{letter}%' AND payload::text LIKE '%REVISE%'"
        ))
        .await;
    assert_eq!(queued, 1, "surat harus diberi tahu bahwa ia dikembalikan");
    w.run(&format!(
        "UPDATE m_letters.mod_letters SET status = 'DRAFT' WHERE id = '{letter}'"
    ))
    .await;
    w.ok(
        &w.office,
        "PATCH",
        &format!("/letters/{letter}"),
        json!({ "body": "Isi yang sudah diperbaiki" }),
    )
    .await;
    w.ok(&w.office, "POST", &status, json!({ "status": "PENDING" }))
        .await;
    let second = request().await;
    assert_ne!(first, second);
    let old: String = w
        .scalar(&format!(
            "SELECT status FROM m_approvals.mod_approval_requests WHERE id = '{first}'"
        ))
        .await;
    assert_eq!(old, "CANCELLED", "pengajuan lama tidak boleh ikut menunggu");
    w.ok(&w.head, "POST", &status, json!({ "status": "APPROVED" }))
        .await;
    assert_eq!(state().await, "APPROVED");
    let decided: String = w
        .scalar(&format!(
            "SELECT status FROM m_approvals.mod_approval_requests WHERE id = '{second}'"
        ))
        .await;
    assert_eq!(
        decided, "APPROVED",
        "tombol di surat memutus pengajuan yang sama"
    );
}

/// With the daily digest on, notices wait and leave as one email that lists the unread ones.
#[tokio::test]
async fn the_daily_digest_sends_one_email() {
    let Some(w) = world().await else { return };
    let user: Uuid = w
        .scalar(&format!(
            "SELECT id FROM core_users WHERE person_id = '{}'",
            w.persons[2]
        ))
        .await;
    let email = format!("citra-{}@uji.test", user.simple());
    w.run(&format!(
        "UPDATE core_users SET email = '{email}' WHERE id = '{user}'"
    ))
    .await;
    for (title, read) in [
        ("Kabar satu", "NULL"),
        ("Kabar dua", "NULL"),
        ("Sudah dibaca", "NOW()"),
    ] {
        w.run(&format!(
            "INSERT INTO core_notifications
                 (id, scope_type, scope_id, user_id, audience, kind, title, email_held, read_at)
             VALUES (gen_random_uuid(), 'INSTITUTION', '{}', '{user}', 'siswa', 'INFO',
                     '{title}', TRUE, {read})",
            w.scope
        ))
        .await;
    }
    let state = AppState::new(w.pool.clone(), AppConfig::from_env().unwrap());
    edutren_core::notifications::send_digests(&state)
        .await
        .unwrap();
    let mail = format!("FROM core_integration_outbox WHERE payload::text LIKE '%{email}%'");
    assert_eq!(w.scalar::<i64>(&format!("SELECT COUNT(*) {mail}")).await, 1);
    let text: String = w.scalar(&format!("SELECT payload::text {mail}")).await;
    assert!(text.contains("Kabar satu") && text.contains("Kabar dua"));
    assert!(!text.contains("Sudah dibaca"));
    edutren_core::notifications::send_digests(&state)
        .await
        .unwrap();
    assert_eq!(w.scalar::<i64>(&format!("SELECT COUNT(*) {mail}")).await, 1);
}

/// A returned book can be borrowed again, and a guest who left is no longer in the building.
#[tokio::test]
async fn books_and_guests_come_and_go() {
    let Some(w) = world().await else { return };
    let book = id(&w
        .ok(
            &w.librarian,
            "POST",
            "/library/books",
            json!({ "title": "Bumi" }),
        )
        .await);
    let copy = id(&w
        .ok(
            &w.librarian,
            "POST",
            &format!("/library/books/{book}/copies"),
            json!({ "barcode": format!("B-{}", w.scope.simple()) }),
        )
        .await);
    let loan = json!({ "copy_id": copy, "student_id": w.pupils[0],
        "due_on": edutren_core::input::today().to_string() });
    let first = id(&w
        .ok(&w.librarian, "POST", "/library/circulations", loan.clone())
        .await);
    w.refused(&w.librarian, "POST", "/library/circulations", loan.clone())
        .await;
    w.ok(
        &w.librarian,
        "POST",
        &format!("/library/circulations/{first}/return"),
        json!({}),
    )
    .await;
    let (status, returned): (String, bool) = tenant::scope(bypass(), async {
        sqlx::query_as(
            "SELECT status, returned_on = CURRENT_DATE FROM m_library.lib_circulations
             WHERE id = $1::uuid",
        )
        .bind(&first)
        .fetch_one(&w.pool)
        .await
        .unwrap()
    })
    .await;
    assert_eq!((status.as_str(), returned), ("RETURNED", true));
    w.ok(&w.librarian, "POST", "/library/circulations", loan)
        .await;

    w.run(&format!(
        "INSERT INTO core_person_roles (id, person_id, scope_type, scope_id, role)
         VALUES (gen_random_uuid(), '{}', 'INSTITUTION', '{}', 'EMPLOYEE')",
        w.persons[0], w.scope
    ))
    .await;
    w.run(&format!(
        "UPDATE core_persons SET owner_institution_id = '{}' WHERE id = '{}'",
        w.scope, w.persons[0]
    ))
    .await;
    let guest = id(&w
        .ok(
            &w.office,
            "POST",
            "/front_office/visitors",
            json!({ "visitor_name": "Pak Tamu", "purpose": "Rapat", "host_person_id": w.persons[0] }),
        )
        .await);
    let told: i64 = w
        .scalar(&format!(
            "SELECT COUNT(*) FROM core_notifications
             WHERE scope_id = '{}' AND title LIKE '%Pak Tamu%'",
            w.scope
        ))
        .await;
    assert_eq!(told, 1, "yang dituju tamu harus diberi tahu");
    let leave = format!("/front_office/visitors/{guest}/checkout");
    w.ok(&w.office, "POST", &leave, json!({})).await;
    w.refused(&w.office, "POST", &leave, json!({})).await;
}

/// Plain records only take the steps their screen offers, and only from who may change them.
#[tokio::test]
async fn a_status_takes_only_the_next_step() {
    let Some(w) = world().await else { return };
    let room = w
        .seed(
            "m_academic.edu_rooms",
            "code, name, kind, status",
            "'LAB', 'Laboratorium', 'LAB', 'ACTIVE'",
        )
        .await;
    let path = format!("/rows/academic/edu_rooms/{room}/status");
    w.refused(&w.office, "POST", &path, json!({ "status": "HILANG" }))
        .await;
    w.refused(&w.office, "POST", &path, json!({ "status": "ACTIVE" }))
        .await;
    w.refused(&w.citra, "POST", &path, json!({ "status": "MAINTENANCE" }))
        .await;
    w.ok(&w.office, "POST", &path, json!({ "status": "MAINTENANCE" }))
        .await;
    let status: String = w
        .scalar(&format!(
            "SELECT status FROM m_academic.edu_rooms WHERE id = '{room}'"
        ))
        .await;
    assert_eq!(status, "MAINTENANCE");
}

/// The database and the server agree on what day it is in Indonesia, also before 07.00.
#[tokio::test]
async fn today_is_the_day_in_indonesia() {
    let Some(w) = world().await else { return };
    let zone: String = w.scalar("SELECT current_setting('TimeZone')").await;
    assert_eq!(zone, "Asia/Jakarta");
    let day: chrono::NaiveDate = w.scalar("SELECT CURRENT_DATE").await;
    assert_eq!(day, edutren_core::input::today());
    w.run("SELECT edutren_ensure_audit_partitions(4)").await;
    let overlap_free: i64 = w
        .scalar("SELECT COUNT(*) FROM pg_inherits WHERE inhparent = 'core_audit_logs'::regclass")
        .await;
    assert!(overlap_free >= 5);
}

/// A module whose outside service is not connected is listed, but cannot be installed.
#[tokio::test]
async fn a_module_that_is_not_ready_cannot_be_installed() {
    let Some(w) = world().await else { return };
    let catalog = w.ok(&w.office, "GET", "/apps", Value::Null).await;
    for code in ["whatsapp", "ai_assistant", "dapodik_emis"] {
        let item = catalog
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["code"] == code)
            .unwrap_or_else(|| panic!("{code} tidak ada di katalog"));
        assert!(
            item["unavailable_reason"]
                .as_str()
                .unwrap()
                .starts_with("Belum tersedia"),
            "{item}"
        );
        w.refused(
            &w.office,
            "POST",
            &format!("/apps/{code}/install"),
            json!({}),
        )
        .await;
    }
}

/// A code left empty is the next one of the workspace; one typed by hand in another form stays.
#[tokio::test]
async fn a_code_left_empty_is_given_out() {
    let Some(w) = world().await else { return };
    let asset = |code: Option<&str>| {
        let mut body = json!({ "name": "Proyektor", "purchase_minor": 5_000_000,
            "useful_life_months": 48, "acquired_at": "2026-01-10" });
        // A form sends a field left empty as `null`.
        body["asset_code"] = json!(code);
        body
    };
    let mut codes = Vec::new();
    for code in [None, Some("AST-0041"), Some("PRJ-900"), Some("  "), None] {
        let row = w.ok(&w.office, "POST", "/assets", asset(code)).await;
        codes.push(row["asset_code"].as_str().unwrap().to_string());
    }
    assert_eq!(
        codes,
        ["AST-0001", "AST-0041", "PRJ-900", "AST-0042", "AST-0043"]
    );

    let book = id(&w
        .ok(
            &w.librarian,
            "POST",
            "/library/books",
            json!({ "title": "Bumi" }),
        )
        .await);
    let copies = format!("/library/books/{book}/copies");
    for expected in ["BK-0001", "BK-0002"] {
        let copy = w
            .ok(&w.librarian, "POST", &copies, json!({ "barcode": null }))
            .await;
        assert_eq!(copy["barcode"], expected);
    }

    let mut agenda = Vec::new();
    for received_on in ["2026-12-30", "2026-12-31", "2027-01-02"] {
        let letter = json!({ "received_on": received_on, "letter_number": "045/DISDIK",
            "sender": "Dinas Pendidikan", "subject": "Undangan" });
        let row = w.ok(&w.office, "POST", "/letters/incoming", letter).await;
        agenda.push(row["agenda_number"].as_str().unwrap().to_string());
    }
    assert_eq!(
        agenda,
        ["001/SM/XII/2026", "002/SM/XII/2026", "001/SM/I/2027"]
    );
}
