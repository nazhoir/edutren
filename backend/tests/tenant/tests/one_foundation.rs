//! Data that belongs to more than one school of a Foundation: references written through `/rows`,
//! wallets, accounts and the people behind them, and where applicants find the form.
//! Real database; skipped without `DATABASE_URL`.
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
use tower::ServiceExt;
use uuid::Uuid;

/// Two schools of one Foundation, and a school that has nothing to do with them.
struct World {
    app: Router,
    state: AppState,
    foundation: Uuid,
    schools: [Uuid; 3],
    /// Digits that make numbers and codes unique per test.
    tail: String,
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
            eprintln!("uji satu Yayasan dilewati: DATABASE_URL tidak di-set");
            return None;
        };
        let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
        common::migrate(&url).await;
        let mut config = AppConfig::from_env().expect("konfigurasi uji");
        config.module_identity_public_key = None;
        config.revalidate_sessions = false;
        config.private_storage_dir = common::private_dir();
        mod_wallet::register_ports();
        let state = AppState::new(pool, config);
        let app = Router::new()
            .merge(edutren_api::api_v1_router())
            .nest("/students", mod_students::router())
            .nest("/public", mod_students::public_router())
            .nest("/portal/attendance", mod_attendance::portal_router())
            .nest("/wallet", mod_wallet::router())
            .nest("/invoicing", mod_invoicing::router())
            .nest("/portal/invoicing", mod_invoicing::portal_router())
            .layer(from_fn_with_state(state.clone(), tenant_scope))
            .with_state(state.clone());
        let foundation = Uuid::now_v7();
        let schools = [(); 3].map(|()| Uuid::now_v7());
        let tail = format!("{:010}", foundation.as_u128() % 10_000_000_000);
        let world = World {
            app,
            state,
            foundation,
            schools,
            tail: tail.clone(),
        };
        world
            .run(&format!(
                "INSERT INTO core_foundations (id, code, name, edutren_license_token)
                 VALUES ('{foundation}', 'Y{tail}', 'Yayasan Bersama', 'token-{tail}')"
            ))
            .await;
        for (index, school) in schools.iter().enumerate() {
            let (owner, mode) = if index < 2 {
                (format!("'{foundation}'"), "MANAGED")
            } else {
                ("NULL".into(), "STANDALONE")
            };
            world
                .run(&format!(
                    "INSERT INTO core_institutions
                         (id, foundation_id, governance_mode, category, code, name)
                     VALUES ('{school}', {owner}, '{mode}', 'FORMAL', 'S{index}{tail}', '{}')",
                    ["SMP Bersama", "SMA Bersama", "Sekolah Lain"][index]
                ))
                .await;
            for module in [
                "students",
                "employees",
                "academic",
                "student_affairs",
                "wallet",
                "invoicing",
            ] {
                world
                    .run(&format!(
                        "INSERT INTO core_workspace_modules
                             (id, scope_type, scope_id, module_code, is_enabled)
                         VALUES (gen_random_uuid(), 'INSTITUTION', '{school}', '{module}', TRUE)"
                    ))
                    .await;
            }
        }
        Some(world)
    }

    async fn run(&self, sql: &str) {
        tenant::scope(bypass(), async {
            sqlx::query(sql)
                .execute(&self.state.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"));
        })
        .await;
    }

    async fn one(&self, sql: &str) -> Option<String> {
        tenant::scope(bypass(), async {
            sqlx::query_scalar::<_, Option<String>>(sql)
                .fetch_optional(&self.state.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"))
                .flatten()
        })
        .await
    }

    fn nik(&self, kind: u8, number: u8) -> String {
        format!("{kind}{number:05}{}", self.tail)
    }

    /// A person and their row as a pupil or an employee of the school.
    async fn person(&self, table: &str, school: usize, nik: &str, name: &str) -> (Uuid, Uuid) {
        let [person, row] = [(); 2].map(|()| Uuid::now_v7());
        let scope = self.schools[school];
        self.run(&format!(
            "INSERT INTO core_persons (id, owner_institution_id, nik, full_name, birth_date)
             VALUES ('{person}', '{scope}', '{nik}', '{name}', '2012-01-01')"
        ))
        .await;
        if !table.is_empty() {
            self.run(&format!(
                "INSERT INTO {table} (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
                 VALUES ('{row}', 'INSTITUTION', '{scope}', '{nik}', '{name}', '2012-01-01', '{person}')"
            ))
            .await;
        }
        (person, row)
    }

    async fn account(&self, school: usize, role: &str, nik: &str) -> Uuid {
        let user = Uuid::now_v7();
        self.run(&format!(
            "INSERT INTO core_users (id, email, nik, full_name, password_hash)
             VALUES ('{user}', '{user}@uji.test', '{nik}', 'Akun', 'x')"
        ))
        .await;
        self.run(&format!(
            "INSERT INTO core_context_memberships (id, user_id, scope_type, institution_id, role_code)
             VALUES (gen_random_uuid(), '{user}', 'INSTITUTION', '{}', '{role}')",
            self.schools[school]
        ))
        .await;
        user
    }

    /// `school`: `None` for the Foundation itself.
    fn token(&self, user: Uuid, school: Option<usize>, role: &str) -> String {
        let claims = JwtClaims {
            sub: user,
            ctx_type: Some(match school {
                Some(_) => ContextScopeType::Institution,
                None => ContextScopeType::Foundation,
            }),
            ctx_id: Some(school.map_or(self.foundation, |index| self.schools[index])),
            foundation_id: (school != Some(2)).then_some(self.foundation),
            institution_id: school.map(|index| self.schools[index]),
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
        .unwrap()
    }

    async fn call(&self, token: &str, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
        let key = Uuid::now_v7().to_string();
        self.call_with_key(&key, token, method, uri, body).await
    }

    async fn call_with_key(
        &self,
        key: &str,
        token: &str,
        method: &str,
        uri: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .header("idempotency-key", key);
        if !token.is_empty() {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let body = if body.is_null() {
            Body::empty()
        } else {
            Body::from(body.to_string())
        };
        let response = self
            .app
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned())),
        )
    }

    async fn ok(&self, token: &str, method: &str, uri: &str, body: Value) -> Value {
        let (status, reply) = self.call(token, method, uri, body).await;
        assert_eq!(status, StatusCode::OK, "{method} {uri}: {reply}");
        reply["data"].clone()
    }

    async fn refused(&self, token: &str, method: &str, uri: &str, body: Value) -> String {
        let (status, reply) = self.call(token, method, uri, body).await;
        assert!(status.is_client_error(), "{method} {uri}: {status} {reply}");
        reply["error"]["code"].as_str().unwrap_or_default().into()
    }
}

#[tokio::test]
async fn generic_rows_only_point_at_rows_of_the_workspace() {
    let Some(w) = World::new().await else { return };
    let employees = "m_employees.mod_employees";
    let (_, own) = w.person(employees, 0, &w.nik(1, 1), "Pak Ali").await;
    let (_, sister) = w.person(employees, 1, &w.nik(1, 2), "Bu Ani").await;
    let (_, foreign) = w.person(employees, 2, &w.nik(1, 3), "Pak Asing").await;
    let user = w.account(0, "INSTITUTION_ADMIN", &w.nik(2, 1)).await;
    let admin = w.token(user, Some(0), "INSTITUTION_ADMIN");
    let path = "/rows/student_affairs/saf_extracurriculars";

    for (coach, whose) in [
        (sister, "lembaga lain se-Yayasan"),
        (foreign, "sekolah lain"),
    ] {
        assert_eq!(
            w.refused(
                &admin,
                "POST",
                path,
                json!({ "name": "Futsal", "coach_employee_id": coach })
            )
            .await,
            "REFERENCE_NOT_FOUND",
            "{whose}"
        );
    }
    let row = w
        .ok(
            &admin,
            "POST",
            path,
            json!({ "name": "Futsal", "coach_employee_id": own }),
        )
        .await;
    let one = format!("{path}/{}", row["id"].as_str().expect("id"));
    let steal = json!({ "coach_employee_id": foreign });
    assert_eq!(
        w.refused(&admin, "PATCH", &one, steal.clone()).await,
        "REFERENCE_NOT_FOUND"
    );
    // An old row that already points elsewhere can still be edited in its other columns.
    w.run(&format!(
        "UPDATE m_student_affairs.saf_extracurriculars SET coach_employee_id = '{sister}'
         WHERE id = '{}'",
        row["id"].as_str().unwrap()
    ))
    .await;
    w.ok(
        &admin,
        "PATCH",
        &one,
        json!({ "name": "Futsal Putra", "coach_employee_id": sister }),
    )
    .await;

    // A change that waits for approval is checked before it is stored, not when it is approved.
    w.run(&format!(
        "INSERT INTO mod_approval_policies
             (id, scope_type, scope_id, feature_key, actions, approver_roles, is_active)
         VALUES (gen_random_uuid(), 'INSTITUTION', '{}', 'student_affairs/saf_extracurriculars',
                 ARRAY['edit'], ARRAY['PRINCIPAL'], TRUE)",
        w.schools[0]
    ))
    .await;
    assert_eq!(
        w.refused(&admin, "PATCH", &one, steal).await,
        "REFERENCE_NOT_FOUND"
    );
    let (status, body) = w
        .call(&admin, "PATCH", &one, json!({ "coach_employee_id": own }))
        .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
}

#[tokio::test]
async fn one_wallet_serves_every_school_of_the_foundation() {
    let Some(w) = World::new().await else { return };
    let students = "m_students.mod_students";
    let (pupil, _) = w.person(students, 0, &w.nik(1, 1), "Siti").await;
    let (stranger, _) = w.person(students, 2, &w.nik(1, 2), "Orang Lain").await;
    let cashier = w.account(0, "TREASURER", &w.nik(2, 1)).await;
    let here = w.token(cashier, Some(0), "TREASURER");
    let there = w.token(cashier, Some(1), "TREASURER");
    let office = w.token(cashier, None, "FOUNDATION_ADMIN");
    let outside = w.token(cashier, Some(2), "TREASURER");

    let open = |person: Uuid| json!({ "person_id": person, "person_type": "STUDENT" });
    assert_eq!(
        w.refused(&there, "POST", "/wallet", open(stranger)).await,
        "REFERENCE_NOT_FOUND"
    );
    for school in &w.schools[..2] {
        for (key, code) in [("CASH", "1-1"), ("WALLET_LIABILITY", "2-1")] {
            let account = Uuid::now_v7();
            w.run(&format!(
                "INSERT INTO m_accounting.mod_accounts (id, scope_type, scope_id, code, name, category)
                 VALUES ('{account}', 'INSTITUTION', '{school}', '{code}', '{key}', '{}')",
                if key == "CASH" { "ASSET" } else { "LIABILITY" }
            ))
            .await;
            w.run(&format!(
                "INSERT INTO m_accounting.mod_journal_account_mappings
                     (id, scope_type, scope_id, mapping_key, account_id)
                 VALUES (gen_random_uuid(), 'INSTITUTION', '{school}', '{key}', '{account}')"
            ))
            .await;
        }
    }
    // The senior high school opens a wallet for a pupil of the junior high school.
    let people = w
        .ok(&there, "GET", "/wallet/people/students?q=siti", Value::Null)
        .await;
    assert_eq!(people[0]["id"], json!(pupil), "{people}");
    let wallet = w.ok(&there, "POST", "/wallet", open(pupil)).await;
    let id = wallet["id"].as_str().expect("id").to_string();
    assert!(
        w.refused(&here, "POST", "/wallet", open(pupil)).await.len() > 1,
        "satu orang satu dompet di seluruh Yayasan"
    );
    w.ok(
        &here,
        "POST",
        &format!("/wallet/{id}/topup"),
        json!({ "amount_minor": 50_000 }),
    )
    .await;
    w.ok(
        &here,
        "POST",
        &format!("/wallet/{id}/pin"),
        json!({ "pin": "4821" }),
    )
    .await;
    w.ok(
        &there,
        "POST",
        &format!("/wallet/{id}/debit"),
        json!({ "amount_minor": 20_000, "pin": "4821" }),
    )
    .await;
    for token in [&here, &there, &office] {
        let rows = w.ok(token, "GET", "/wallet", Value::Null).await;
        assert_eq!(rows[0]["balance_minor"], 30_000, "{rows}");
        assert_eq!(rows[0]["person_name"], "Siti");
    }
    assert_eq!(
        w.ok(&outside, "GET", "/wallet", Value::Null).await,
        json!([])
    );
    assert_eq!(
        w.refused(
            &outside,
            "POST",
            &format!("/wallet/{id}/debit"),
            json!({ "amount_minor": 1_000 })
        )
        .await,
        "WALLET_NOT_FOUND"
    );

    // Each school keeps its own books; the recap says who owes whom.
    let recap = w.ok(&office, "GET", "/wallet/recap", Value::Null).await;
    assert_eq!(recap["balance_minor"], 30_000);
    let difference = |school: Uuid| {
        recap["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["institution_id"] == json!(school))
            .map(|row| row["difference_minor"].clone())
    };
    assert_eq!(difference(w.schools[0]), Some(json!(50_000)), "{recap}");
    assert_eq!(difference(w.schools[1]), Some(json!(-20_000)), "{recap}");
    let own = w.ok(&there, "GET", "/wallet/recap", Value::Null).await;
    assert_eq!(own["rows"].as_array().map(Vec::len), Some(1), "{own}");
    let books = w
        .one(&format!(
            "SELECT string_agg(DISTINCT scope_id::text, ',') FROM m_accounting.mod_journals
             WHERE scope_id IN ('{}', '{}')",
            w.schools[0], w.schools[1]
        ))
        .await
        .unwrap_or_default();
    assert_eq!(books.split(',').count(), 2, "jurnal di buku tiap lembaga");
}

/// Paying "from the wallet" at the counter used to settle the bill and leave the balance alone.
#[tokio::test]
async fn a_bill_paid_from_a_wallet_takes_the_money() {
    let Some(w) = World::new().await else { return };
    let students = "m_students.mod_students";
    let (pupil, student) = w.person(students, 0, &w.nik(1, 1), "Siti").await;
    let (_, classmate) = w.person(students, 0, &w.nik(1, 2), "Budi").await;
    let user = w.account(0, "TREASURER", &w.nik(2, 1)).await;
    let cashier = w.token(user, Some(0), "TREASURER");
    let bill = |student: Uuid| {
        json!({ "student_id": student, "title": "SPP",
                "items": [{ "label": "SPP", "amount_minor": 40_000 }] })
    };
    let own = w.ok(&cashier, "POST", "/invoicing", bill(student)).await;
    let other = w.ok(&cashier, "POST", "/invoicing", bill(classmate)).await;
    let wallet = w
        .ok(
            &cashier,
            "POST",
            "/wallet",
            json!({ "person_id": pupil, "person_type": "STUDENT" }),
        )
        .await;
    let path = format!("/wallet/{}", wallet["id"].as_str().expect("id"));
    let topup = json!({ "amount_minor": 100_000 });
    w.ok(&cashier, "POST", &format!("{path}/topup"), topup)
        .await;
    w.run(&format!(
        "INSERT INTO m_wallet.mod_wallet_mandates
             (id, wallet_id, guardian_person_id, period_limit_minor)
         VALUES (gen_random_uuid(), '{}', '{pupil}', 90000)",
        wallet["id"].as_str().unwrap()
    ))
    .await;

    let bills = format!("{path}/bills");
    let choices = w.ok(&cashier, "GET", &bills, Value::Null).await;
    assert_eq!(choices.as_array().map(Vec::len), Some(1), "{choices}");
    assert_eq!(choices[0]["id"], own["id"]);
    // Amounts are kept in sen; the choice is read in rupiah.
    let hint = choices[0]["hint"].as_str().unwrap_or_default();
    assert!(hint.ends_with("sisa Rp400"), "{hint}");
    let debit = format!("{path}/auto-debit");
    assert_eq!(
        w.refused(
            &cashier,
            "POST",
            &debit,
            json!({ "invoice_id": other["id"] })
        )
        .await,
        "BILL_OF_ANOTHER_PERSON"
    );
    let paid = json!({ "invoice_id": own["id"] });
    let done = w.ok(&cashier, "POST", &debit, paid).await;
    assert_eq!(done["wallet_balance_minor"], 60_000);
    assert_eq!(done["invoice_status"], "PAID");
    assert_eq!(w.ok(&cashier, "GET", &bills, Value::Null).await, json!([]));
}

/// The cashier sees the balance, takes part of the bill from the wallet and the rest in cash, and
/// cannot take more than the wallet holds or than the guardian allows.
#[tokio::test]
async fn a_bill_is_paid_partly_from_the_wallet_and_partly_in_cash() {
    let Some(w) = World::new().await else { return };
    let students = "m_students.mod_students";
    let (pupil, student) = w.person(students, 0, &w.nik(1, 1), "Siti").await;
    let (_, classmate) = w.person(students, 0, &w.nik(1, 2), "Budi").await;
    let user = w.account(0, "TREASURER", &w.nik(2, 1)).await;
    let cashier = w.token(user, Some(0), "TREASURER");
    let bill = async |student: Uuid| {
        let body = json!({ "student_id": student, "title": "SPP",
                           "items": [{ "label": "SPP", "amount_minor": 40_000 }] });
        let made = w.ok(&cashier, "POST", "/invoicing", body).await;
        format!("/invoicing/{}", made["id"].as_str().expect("tagihan"))
    };
    let mixed = |cash: i64, wallet: i64| json!({ "channel": "CASH", "amount_minor": cash, "wallet_minor": wallet });
    let refused = async |uri: &str, body: Value| w.refused(&cashier, "POST", uri, body).await;

    let first = bill(student).await;
    let pay = format!("{first}/pay");
    let seen = format!("{first}/wallet");
    assert_eq!(w.ok(&cashier, "GET", &seen, Value::Null).await, Value::Null);
    assert_eq!(
        refused(&pay, mixed(10_000, 30_000)).await,
        "WALLET_NOT_FOUND"
    );
    let wallet = w
        .ok(
            &cashier,
            "POST",
            "/wallet",
            json!({ "person_id": pupil, "person_type": "STUDENT" }),
        )
        .await;
    let wallet = format!("/wallet/{}", wallet["id"].as_str().expect("id"));
    let topup = json!({ "amount_minor": 100_000 });
    w.ok(&cashier, "POST", &format!("{wallet}/topup"), topup)
        .await;
    // Nobody agreed yet: no PIN and no mandate.
    assert_eq!(
        refused(&pay, mixed(10_000, 30_000)).await,
        "WALLET_PIN_REQUIRED"
    );
    w.run(&format!(
        "INSERT INTO m_wallet.mod_wallet_mandates
             (id, wallet_id, guardian_person_id, period_limit_minor)
         VALUES (gen_random_uuid(), '{}', '{pupil}', 90000)",
        wallet.trim_start_matches("/wallet/")
    ))
    .await;
    let shown = w.ok(&cashier, "GET", &seen, Value::Null).await;
    assert_eq!(shown["balance_minor"], 100_000);
    assert_eq!(shown["has_pin"], false);
    assert_eq!(shown["mandate_left_minor"], 90_000);
    assert_eq!(refused(&pay, mixed(20_000, 30_000)).await, "OVERPAYMENT");
    assert_eq!(refused(&pay, mixed(10_000, -1)).await, "INVALID_PAYMENT");

    // The same request twice, as a browser does after a lost connection.
    for _ in 0..2 {
        let (status, done) = w
            .call_with_key("sekali-saja", &cashier, "POST", &pay, mixed(10_000, 30_000))
            .await;
        assert_eq!(status, StatusCode::OK, "{done}");
        assert_eq!(done["data"]["status"], "PAID");
        assert_eq!(done["data"]["paid_minor"], 40_000);
        let shown = w.ok(&cashier, "GET", &seen, Value::Null).await;
        assert_eq!(shown["balance_minor"], 70_000);
        assert_eq!(shown["mandate_left_minor"], 60_000);
    }
    let receipts = format!("{first}/receipts");
    let receipts = w.ok(&cashier, "GET", &receipts, Value::Null).await;
    assert_eq!(receipts.as_array().map(Vec::len), Some(2), "{receipts}");

    // The monthly limit counts what the mandate already paid.
    let debit = format!("{wallet}/auto-debit");
    let id_of = |path: &str| json!({ "invoice_id": path.trim_start_matches("/invoicing/") });
    let second = bill(student).await;
    w.ok(&cashier, "POST", &debit, id_of(&second)).await;
    let third = bill(student).await;
    assert_eq!(
        refused(&debit, id_of(&third)).await,
        "MANDATE_LIMIT_EXCEEDED"
    );

    // With the PIN the owner agrees in person, as far as the balance goes.
    let pin = json!({ "pin": "246810" });
    w.ok(&cashier, "POST", &format!("{wallet}/pin"), pin).await;
    let pay = format!("{third}/pay");
    let from_wallet =
        |amount: i64, pin: &str| json!({ "channel": "WALLET", "amount_minor": amount, "pin": pin });
    assert_eq!(
        refused(&pay, from_wallet(40_000, "246810")).await,
        "INSUFFICIENT_BALANCE"
    );
    // Not a 401: the web app would renew the session and send the wrong PIN once more.
    let (status, wrong) = w
        .call(&cashier, "POST", &pay, from_wallet(30_000, "111111"))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{wrong}");
    assert_eq!(wrong["error"]["code"], "INVALID_PIN");
    let part = w
        .ok(&cashier, "POST", &pay, from_wallet(30_000, "246810"))
        .await;
    assert_eq!(part["status"], "PARTIAL");
    // A transfer needs its proof, and a virtual account needs a payment provider.
    let mut rest = json!({ "channel": "TRANSFER", "amount_minor": 10_000, "reference": "TRF-1" });
    assert_eq!(refused(&pay, rest.clone()).await, "TRANSFER_PROOF_REQUIRED");
    rest["proof_file_key"] = json!("foto.png");
    assert_eq!(refused(&pay, rest.clone()).await, "TRANSFER_PROOF_REQUIRED");
    assert_eq!(
        refused(&pay, json!({ "channel": "VA", "amount_minor": 10_000 })).await,
        "CHANNEL_UNAVAILABLE"
    );
    let file = w
        .ok(&cashier, "POST", "/files", common::proof("PAYMENT_PROOF"))
        .await;
    rest["proof_file_key"] = json!(common::file_ref(&file));
    assert_eq!(w.ok(&cashier, "POST", &pay, rest).await["status"], "PAID");
    let kept = w
        .one(&format!(
            "SELECT proof_file_key FROM m_invoicing.mod_invoice_payments
             WHERE invoice_id = '{}' AND channel = 'TRANSFER'",
            third.trim_start_matches("/invoicing/")
        ))
        .await;
    assert_eq!(kept, Some(common::file_ref(&file)));
    let seen = format!("{third}/wallet");
    let shown = w.ok(&cashier, "GET", &seen, Value::Null).await;
    assert_eq!(shown["balance_minor"], 0);

    let theirs = bill(classmate).await;
    assert_eq!(
        refused(&format!("{theirs}/pay"), from_wallet(10_000, "246810")).await,
        "WALLET_NOT_FOUND"
    );
}

#[tokio::test]
async fn a_family_pays_by_transfer_and_the_treasurer_checks_the_proof() {
    let Some(w) = World::new().await else { return };
    let (pupil, student) = w
        .person("m_students.mod_students", 0, &w.nik(1, 1), "Siti")
        .await;
    let (mother, _) = w.person("", 0, &w.nik(1, 2), "Ibu Siti").await;
    let (stranger, _) = w.person("", 0, &w.nik(1, 3), "Wali Lain").await;
    w.run(&format!(
        "INSERT INTO core_guardianships (guardian_person_id, student_person_id)
         VALUES ('{mother}', '{pupil}')"
    ))
    .await;
    let treasurer = w.account(0, "TREASURER", &w.nik(2, 1)).await;
    let cashier = w.token(treasurer, Some(0), "TREASURER");
    let parent = w.account(0, "GUARDIAN", &w.nik(1, 2)).await;
    let other = w.account(0, "GUARDIAN", &w.nik(1, 3)).await;
    for (user, person) in [(parent, mother), (other, stranger)] {
        w.run(&format!(
            "UPDATE core_users SET person_id = '{person}' WHERE id = '{user}'"
        ))
        .await;
    }
    let family = w.token(parent, Some(0), "GUARDIAN");
    let other = w.token(other, Some(0), "GUARDIAN");
    let office = w.account(0, "FOUNDATION_ADMIN", &w.nik(2, 2)).await;
    let office = w.token(office, None, "FOUNDATION_ADMIN");

    // The school shows the account of its Foundation until it has one of its own.
    let accounts = "/invoicing/payment-accounts";
    let shown = "/portal/invoicing/payment-accounts";
    let account = |number: &str| json!({ "bank_name": "BSI", "account_number": number, "account_holder": "Bendahara" });
    assert_eq!(
        w.ok(&family, "GET", shown, Value::Null).await,
        json!([]),
        "belum ada rekening"
    );
    assert_eq!(
        w.refused(&cashier, "POST", accounts, account("12-AB"))
            .await,
        "INVALID_ACCOUNT_NUMBER"
    );
    w.ok(&office, "POST", accounts, account("999-888-777"))
        .await;
    let seen = w.ok(&family, "GET", shown, Value::Null).await;
    assert_eq!(seen[0]["account_number"], "999888777");
    assert_eq!(seen[0]["from_foundation"], true);
    let own = w
        .ok(&cashier, "POST", accounts, account("111 222 333"))
        .await;
    assert_eq!(
        w.refused(&cashier, "POST", accounts, account("111222333"))
            .await,
        "ACCOUNT_EXISTS"
    );
    let seen = w.ok(&family, "GET", shown, Value::Null).await;
    assert_eq!(seen.as_array().map(Vec::len), Some(1), "{seen}");
    assert_eq!(seen[0]["id"], own["id"]);

    // Hiding an account keeps its number, and the Foundation's stands in again.
    let one = format!("{accounts}/{}", own["id"].as_str().unwrap());
    let hidden = w
        .ok(&cashier, "PATCH", &one, json!({ "is_active": false }))
        .await;
    assert_eq!(hidden["account_number"], "111222333");
    let seen = w.ok(&family, "GET", shown, Value::Null).await;
    assert_eq!(seen[0]["from_foundation"], true);
    w.ok(&cashier, "PATCH", &one, json!({ "is_active": true }))
        .await;

    let bill = w
        .ok(
            &cashier,
            "POST",
            "/invoicing",
            json!({ "student_id": student, "title": "SPP Januari",
                    "items": [{ "label": "SPP", "amount_minor": 50_000 }] }),
        )
        .await["id"]
        .as_str()
        .expect("tagihan")
        .to_string();
    let upload = format!("/portal/invoicing/{bill}/transfer-proof");
    let send = format!("/portal/invoicing/{bill}/transfers");
    assert_eq!(
        w.refused(&other, "POST", &upload, common::proof("")).await,
        "INVOICE_NOT_FOUND",
        "bukan anaknya"
    );
    let file = w.ok(&family, "POST", &upload, common::proof("")).await;
    let report = |amount: i64, day: &str| {
        json!({ "account_id": own["id"], "amount_minor": amount, "paid_on": day,
                "sender_name": "Ibu Siti", "proof_file_key": common::file_ref(&file) })
    };
    assert_eq!(
        w.refused(&family, "POST", &send, report(50_001, "2026-01-02"))
            .await,
        "INVALID_PAYMENT"
    );
    assert_eq!(
        w.refused(&family, "POST", &send, report(50_000, "2099-01-02"))
            .await,
        "DATE_IN_FUTURE"
    );
    let mut bare = report(50_000, "2026-01-02");
    bare["proof_file_key"] = json!("");
    assert_eq!(
        w.refused(&family, "POST", &send, bare).await,
        "TRANSFER_PROOF_REQUIRED"
    );
    w.ok(&family, "POST", &send, report(50_000, "2026-01-02"))
        .await;
    assert_eq!(
        w.refused(&family, "POST", &send, report(50_000, "2026-01-02"))
            .await,
        "TRANSFER_PENDING"
    );
    let status = async || {
        w.ok(&family, "GET", "/portal/invoicing", Value::Null).await[0]["transfer_status"].clone()
    };
    assert_eq!(status().await, "PENDING");

    // Nothing is paid until the treasurer says so; a rejection tells why.
    let list = w
        .ok(&cashier, "GET", "/invoicing/transfers", Value::Null)
        .await;
    assert_eq!(list[0]["student_name"], "Siti");
    assert_eq!(list[0]["open_minor"], 50_000);
    assert_eq!(list[0]["account_label"], "BSI 111222333 a.n. Bendahara");
    let row = format!("/invoicing/transfers/{}", list[0]["id"].as_str().unwrap());
    let review = format!("{row}/review");
    let link = w
        .ok(&cashier, "GET", &format!("{row}/proof"), Value::Null)
        .await;
    assert_eq!(link["mime_type"], "image/png");
    assert_eq!(
        w.refused(&family, "POST", &review, json!({ "decision": "APPROVED" }))
            .await,
        "PERMISSION_DENIED"
    );
    assert_eq!(
        w.refused(
            &cashier,
            "POST",
            &format!("/invoicing/{bill}/void"),
            json!({ "reason": "salah" })
        )
        .await,
        "TRANSFER_PENDING"
    );
    assert_eq!(
        w.refused(&cashier, "POST", &review, json!({ "decision": "REJECTED" }))
            .await,
        "REASON_REQUIRED"
    );
    let no = json!({ "decision": "REJECTED", "reason": "Nominal tidak cocok" });
    w.ok(&cashier, "POST", &review, no.clone()).await;
    assert_eq!(
        w.refused(&cashier, "POST", &review, no).await,
        "TRANSFER_REVIEWED"
    );
    assert_eq!(status().await, "REJECTED");
    let told = async || {
        w.one(&format!(
            "SELECT title || ' | ' || body || ' | ' || link FROM core_notifications
             WHERE user_id = '{parent}' ORDER BY created_at DESC, id DESC LIMIT 1"
        ))
        .await
        .unwrap_or_default()
    };
    let message = told().await;
    assert!(
        message.contains("Alasan: Nominal tidak cocok. Buka")
            && message.ends_with("/guardian/invoices"),
        "{message}"
    );

    // Sent again and accepted for what really came in: a receipt, and the rest stays open.
    w.ok(&family, "POST", &send, report(50_000, "2026-01-02"))
        .await;
    let list = w
        .ok(&cashier, "GET", "/invoicing/transfers", Value::Null)
        .await;
    assert_eq!(list[0]["same_proof"], 0, "yang ditolak tidak dihitung");
    let review = format!(
        "/invoicing/transfers/{}/review",
        list[0]["id"].as_str().unwrap()
    );
    let yes = json!({ "decision": "APPROVED", "amount_minor": 30_000 });
    let done = w.ok(&cashier, "POST", &review, yes).await;
    assert_eq!(done["open_minor"], 20_000);
    assert_eq!(done["amount_minor"], 30_000);
    let payment = w
        .one(&format!(
            "SELECT channel || ' ' || amount_minor || ' ' || reference || ' '
                    || (receipt_number IS NOT NULL AND proof_file_key IS NOT NULL
                        AND account_id IS NOT NULL)
             FROM m_invoicing.mod_invoice_payments WHERE invoice_id = '{bill}'"
        ))
        .await;
    assert_eq!(
        payment.as_deref(),
        Some("TRANSFER 30000 a.n. Ibu Siti true")
    );
    for list in [
        "/invoicing/payments",
        &format!("/invoicing/{bill}/receipts"),
    ] {
        let listed = w.ok(&cashier, "GET", list, Value::Null).await;
        assert!(
            listed[0]["proof_file_key"]
                .as_str()
                .is_some_and(|key| key.starts_with("file:")),
            "{list}: {listed}"
        );
    }
    assert!(told().await.contains("Kuitansinya"));

    // An account that received money stays; hiding it brings the Foundation's back.
    let one = format!("{accounts}/{}", own["id"].as_str().unwrap());
    assert_eq!(
        w.refused(&cashier, "DELETE", &one, Value::Null).await,
        "ACCOUNT_IN_USE"
    );
    let mut off = account("111222333");
    off["is_active"] = json!(false);
    w.ok(&cashier, "PATCH", &one, off).await;
    let seen = w.ok(&family, "GET", shown, Value::Null).await;
    assert_eq!(seen[0]["from_foundation"], true);
}

#[tokio::test]
async fn only_the_guardian_of_the_owner_gives_a_mandate() {
    let Some(w) = World::new().await else { return };
    let (pupil, _) = w
        .person("m_students.mod_students", 0, &w.nik(1, 1), "Siti")
        .await;
    let (mother, _) = w.person("", 0, &w.nik(1, 2), "Ibu Siti").await;
    let (other, _) = w.person("", 0, &w.nik(1, 3), "Wali Orang Lain").await;
    let user = w.account(0, "TREASURER", &w.nik(2, 1)).await;
    let cashier = w.token(user, Some(0), "TREASURER");
    let wallet = w
        .ok(
            &cashier,
            "POST",
            "/wallet",
            json!({ "person_id": pupil, "person_type": "STUDENT" }),
        )
        .await;
    let id = wallet["id"].as_str().expect("id").to_string();
    let choices = format!("/wallet/{id}/mandate-guardians");
    let mandates = format!("/wallet/{id}/mandates");
    let give =
        |person: Uuid| json!({ "guardian_person_id": person, "period_limit_minor": 100_000 });

    assert_eq!(
        w.ok(&cashier, "GET", &choices, Value::Null).await,
        json!([])
    );
    assert_eq!(
        w.refused(&cashier, "POST", &mandates, give(mother)).await,
        "WALLET_GUARDIAN_MISSING"
    );
    w.run(&format!(
        "INSERT INTO core_guardianships (guardian_person_id, student_person_id)
         VALUES ('{mother}', '{pupil}')"
    ))
    .await;
    let shown = w.ok(&cashier, "GET", &choices, Value::Null).await;
    assert_eq!(shown.as_array().map(Vec::len), Some(1), "{shown}");
    assert_eq!(shown[0]["label"], "Ibu Siti");
    assert_eq!(
        w.refused(&cashier, "POST", &mandates, give(other)).await,
        "NOT_WALLET_GUARDIAN"
    );
    w.ok(&cashier, "POST", &mandates, give(mother)).await;
    let givers = w
        .ok(&cashier, "GET", "/wallet/people/guardians", Value::Null)
        .await;
    assert_eq!(givers[0]["label"], "Ibu Siti");
}

#[tokio::test]
async fn an_account_finds_its_own_person() {
    let Some(w) = World::new().await else { return };
    let employees = "m_employees.mod_employees";
    let linked = |user: Uuid| format!("SELECT person_id::text FROM core_users WHERE id = '{user}'");

    // The record first and the account after it, and the other way around.
    let (first, _) = w.person(employees, 0, &w.nik(1, 1), "Pak Ali").await;
    let teacher = w.account(0, "TEACHER", &w.nik(1, 1)).await;
    assert_eq!(w.one(&linked(teacher)).await, Some(first.to_string()));
    let early = w.account(0, "TEACHER", &w.nik(1, 2)).await;
    let own = w.token(early, Some(0), "TEACHER");
    let mine = "/portal/attendance";
    assert_eq!(
        w.refused(&own, "GET", mine, Value::Null).await,
        "PERSON_NOT_LINKED"
    );
    let (second, _) = w.person(employees, 0, &w.nik(1, 2), "Bu Ani").await;
    assert_eq!(w.one(&linked(early)).await, Some(second.to_string()));
    assert_eq!(w.ok(&own, "GET", mine, Value::Null).await, json!([]));

    // Applicants type a NIK nobody checked, and another school's person is not theirs.
    w.person(employees, 0, &w.nik(1, 3), "Pak Budi").await;
    let applicant = w.account(0, "PPDB_APPLICANT", &w.nik(1, 3)).await;
    assert_eq!(w.one(&linked(applicant)).await, None);
    w.person(employees, 2, &w.nik(1, 4), "Pak Asing").await;
    let elsewhere = w.account(0, "TEACHER", &w.nik(1, 4)).await;
    assert_eq!(w.one(&linked(elsewhere)).await, None);

    // A NIK that differs is settled by the administrator.
    let (fifth, _) = w.person(employees, 0, &w.nik(1, 5), "Bu Cici").await;
    let typo = w.account(0, "TEACHER", &w.nik(1, 6)).await;
    let user = w.account(0, "INSTITUTION_ADMIN", &w.nik(2, 1)).await;
    let admin = w.token(user, Some(0), "INSTITUTION_ADMIN");
    let path = format!("/auth/users/{typo}/person");
    let link = |person: Uuid| json!({ "person_id": person });
    assert_eq!(
        w.refused(
            &w.token(typo, Some(0), "TEACHER"),
            "PUT",
            &path,
            link(fifth)
        )
        .await,
        "ROLE_NOT_ALLOWED",
        "guru tidak menautkan akunnya sendiri"
    );
    assert_eq!(
        w.refused(&admin, "PUT", &path, link(first)).await,
        "PERSON_ALREADY_LINKED"
    );
    assert_eq!(
        w.refused(&admin, "PUT", &path, link(Uuid::now_v7())).await,
        "PERSON_NOT_FOUND"
    );
    w.ok(&admin, "PUT", &path, link(fifth)).await;
    assert_eq!(w.one(&linked(typo)).await, Some(fifth.to_string()));
    let users = w.ok(&admin, "GET", "/auth/users", Value::Null).await;
    let shown = users
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["user_id"] == json!(typo))
        .expect("akun tampil");
    assert_eq!(shown["person_name"], "Bu Cici");
}

#[tokio::test]
async fn applicants_choose_a_school_at_the_address_of_the_foundation() {
    let Some(w) = World::new().await else { return };
    let host = format!("spmb-{}.example.test", w.tail);
    w.run(&format!(
        "INSERT INTO core_domain_bindings
             (id, scope_type, scope_id, target_type, hostname, path_prefix, kind, is_primary,
              verification_status, tls_status)
         VALUES (gen_random_uuid(), 'FOUNDATION', '{}', 'WORKSPACE', '{host}', '/', 'CUSTOM', FALSE,
                 'VERIFIED', 'ACTIVE')",
        w.foundation
    ))
    .await;
    let year = Uuid::now_v7();
    w.run(&format!(
        "INSERT INTO m_academic.edu_academic_years (id, scope_type, scope_id, name, starts_on, ends_on)
         VALUES ('{year}', 'INSTITUTION', '{}', '2098/2099', '2098-07-01', '2099-06-30')",
        w.schools[0]
    ))
    .await;
    let user = w.account(0, "INSTITUTION_ADMIN", &w.nik(2, 1)).await;
    let admin = w.token(user, Some(0), "INSTITUTION_ADMIN");
    let wave = w
        .ok(
            &admin,
            "POST",
            "/students/ppdb-waves",
            json!({ "name": "Gelombang 1", "track": "REGULER", "opens_on": "2020-01-01",
                    "closes_on": "2099-12-31", "quota": 10, "academic_year_id": year }),
        )
        .await;
    let path = format!(
        "/students/ppdb-waves/{}/status",
        wave["id"].as_str().unwrap()
    );
    w.ok(&admin, "POST", &path, json!({ "status": "OPEN" }))
        .await;

    let schools = w
        .ok(
            "",
            "GET",
            &format!("/public/ppdb/institutions?host={host}"),
            Value::Null,
        )
        .await;
    let names: Vec<&Value> = schools
        .as_array()
        .unwrap()
        .iter()
        .map(|school| &school["name"])
        .collect();
    assert_eq!(names, ["SMA Bersama", "SMP Bersama"], "{schools}");
    assert_eq!(schools[1]["waves"][0]["academic_year"], "2098/2099");
    assert_eq!(schools[0]["waves"], json!([]));

    let page = w
        .ok(
            &admin,
            "GET",
            "/students/ppdb-waves/public-page",
            Value::Null,
        )
        .await;
    assert_eq!(
        page["path"],
        json!(format!("/admission?institution=S0{}", w.tail)),
        "{page}"
    );
    assert_eq!(page["waves"][0]["open_now"], true);
    assert_eq!(page["waves"][0]["academic_year"], "2098/2099");
}

/// A guardian pays their own child's bill from the child's wallet, without the child's PIN, and
/// reaches no other bill.
#[tokio::test]
async fn a_guardian_pays_from_the_wallet_of_their_child() {
    let Some(w) = World::new().await else { return };
    let students = "m_students.mod_students";
    let (pupil, student) = w.person(students, 0, &w.nik(1, 1), "Siti").await;
    let (_, classmate) = w.person(students, 0, &w.nik(1, 2), "Budi").await;
    let user = w.account(0, "TREASURER", &w.nik(2, 1)).await;
    let cashier = w.token(user, Some(0), "TREASURER");
    let mut portal = Vec::new();
    for (number, name, role, child) in [
        (3, "Bu Siti", "GUARDIAN", Some(pupil)),
        (4, "Pak Lain", "GUARDIAN", None),
    ] {
        let nik = w.nik(3, number);
        let (person, _) = w.person("", 0, &nik, name).await;
        let account = w.account(0, role, &nik).await;
        w.run(&format!(
            "UPDATE core_users SET person_id = '{person}' WHERE id = '{account}'"
        ))
        .await;
        if let Some(child) = child {
            w.run(&format!(
                "INSERT INTO core_guardianships (guardian_person_id, student_person_id)
                 VALUES ('{person}', '{child}')"
            ))
            .await;
        }
        portal.push(w.token(account, Some(0), role));
    }
    let own_nik = w.nik(1, 1);
    let own = w.account(0, "STUDENT", &own_nik).await;
    w.run(&format!(
        "UPDATE core_users SET person_id = '{pupil}' WHERE id = '{own}'"
    ))
    .await;
    portal.push(w.token(own, Some(0), "STUDENT"));
    let [guardian, stranger, child] = &portal[..] else {
        unreachable!()
    };
    let bill = async |student: Uuid| {
        let body = json!({ "student_id": student, "title": "SPP",
                           "items": [{ "label": "SPP", "amount_minor": 40_000 }] });
        let made = w.ok(&cashier, "POST", "/invoicing", body).await;
        format!(
            "/portal/invoicing/{}",
            made["id"].as_str().expect("tagihan")
        )
    };
    let first = bill(student).await;
    let other = bill(classmate).await;
    let amount = |minor: i64| json!({ "amount_minor": minor });
    let refused = async |who: &str, uri: &str, body: Value| w.refused(who, "POST", uri, body).await;
    let pay = format!("{first}/pay");
    let seen = format!("{first}/wallet");

    assert_eq!(w.ok(guardian, "GET", &seen, Value::Null).await, Value::Null);
    assert_eq!(
        refused(guardian, &pay, amount(10_000)).await,
        "WALLET_NOT_FOUND"
    );
    let wallet = w
        .ok(
            &cashier,
            "POST",
            "/wallet",
            json!({ "person_id": pupil, "person_type": "STUDENT" }),
        )
        .await;
    let wallet = wallet["id"].as_str().expect("id").to_string();
    let topup = format!("/wallet/{wallet}/topup");
    w.ok(&cashier, "POST", &topup, amount(30_000)).await;
    w.ok(
        &cashier,
        "POST",
        &format!("/wallet/{wallet}/pin"),
        json!({ "pin": "4821" }),
    )
    .await;
    let shown = w.ok(guardian, "GET", &seen, Value::Null).await;
    assert_eq!(
        shown,
        json!({ "balance_minor": 30_000, "status": "ACTIVE" })
    );

    // Another family, the child's own account, and another pupil's bill stay closed.
    let others_bill = format!("{other}/pay");
    for (who, uri) in [(stranger, &pay), (child, &pay), (guardian, &others_bill)] {
        assert_eq!(
            refused(who, uri, amount(1_000)).await,
            "INVOICE_NOT_FOUND",
            "{uri}"
        );
    }
    assert_eq!(
        w.refused(stranger, "GET", &seen, Value::Null).await,
        "INVOICE_NOT_FOUND"
    );
    assert_eq!(
        w.refused(&cashier, "POST", &pay, amount(1_000)).await,
        "PERMISSION_DENIED"
    );

    assert_eq!(
        refused(guardian, &pay, amount(40_000)).await,
        "INSUFFICIENT_BALANCE"
    );
    assert_eq!(refused(guardian, &pay, amount(40_001)).await, "OVERPAYMENT");
    for wrong in [0, -5] {
        assert_eq!(
            refused(guardian, &pay, amount(wrong)).await,
            "INVALID_PAYMENT"
        );
    }
    let balance =
        format!("SELECT balance_minor::text FROM m_wallet.mod_wallets WHERE id = '{wallet}'");
    assert_eq!(w.one(&balance).await.as_deref(), Some("30000"));

    // The same request twice pays once.
    for _ in 0..2 {
        let (status, reply) = w
            .call_with_key("bayar-spp", guardian, "POST", &pay, amount(25_000))
            .await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        assert_eq!(reply["data"]["paid_minor"], 25_000);
        assert_eq!(reply["data"]["status"], "PARTIAL");
    }
    assert_eq!(w.one(&balance).await.as_deref(), Some("5000"));
    let basis = format!(
        "SELECT split_part(reference, ':', 1) FROM m_wallet.mod_wallet_transactions
         WHERE wallet_id = '{wallet}' AND tx_type = 'DEBIT'"
    );
    assert_eq!(w.one(&basis).await.as_deref(), Some("GUARDIAN"));

    // Two payments at once cannot spend the same money.
    w.ok(&cashier, "POST", &topup, amount(5_000)).await;
    let (a, b) = tokio::join!(
        w.call(guardian, "POST", &pay, amount(8_000)),
        w.call(guardian, "POST", &pay, amount(8_000))
    );
    let mut paid = [a.0, b.0];
    paid.sort();
    assert!(
        paid[0] == StatusCode::OK && paid[1].is_client_error(),
        "{a:?} {b:?}"
    );
    assert_eq!(w.one(&balance).await.as_deref(), Some("2000"));
    w.run(&format!(
        "UPDATE m_wallet.mod_wallets SET status = 'FROZEN' WHERE id = '{wallet}'"
    ))
    .await;
    assert_eq!(
        refused(guardian, &pay, amount(1_000)).await,
        "WALLET_FROZEN"
    );
}
