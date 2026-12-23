//! Receipts of bill payments: numbered per payment, readable by staff of the workspace and by the
//! family, and checkable by anyone without exposing the payer. Real database; skipped when
//! `DATABASE_URL` is unset.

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
    state::AppState,
    tenant::{self, TenantContext},
};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

struct World {
    app: Router,
    pool: sqlx::PgPool,
    foundation: Uuid,
    school: Uuid,
    users: [Uuid; 3],
    student: Uuid,
}

impl World {
    async fn new() -> Option<Self> {
        let _ = dotenvy::from_filename("../../.env");
        let Ok(url) = std::env::var("DATABASE_URL") else {
            eprintln!("uji kuitansi dilewati: DATABASE_URL tidak di-set");
            return None;
        };
        let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
        common::migrate(&url).await;
        let mut config = AppConfig::from_env().expect("konfigurasi uji");
        config.module_identity_public_key = None;
        config.public_app_url = Some("https://sekolah.test/".into());
        let state = AppState::new(pool.clone(), config);
        let app = Router::new()
            .nest("/invoicing", mod_invoicing::router())
            .nest("/portal/invoicing", mod_invoicing::portal_router())
            .nest("/public", mod_invoicing::public_router())
            .layer(from_fn_with_state(state.clone(), tenant_scope))
            .with_state(state);

        let [foundation, school, student] = [(); 3].map(|()| Uuid::now_v7());
        // Staff, the student's parent, and a parent of nobody here.
        let users = [(); 3].map(|()| Uuid::now_v7());
        let persons = [(); 3].map(|()| Uuid::now_v7());
        let world = World {
            app,
            pool,
            foundation,
            school,
            users,
            student,
        };
        let tail = school.simple().to_string()[20..].to_string();
        let pupil = Uuid::now_v7();
        let mut statements = vec![
            format!(
                "INSERT INTO core_foundations (id, code, name)
                 VALUES ('{foundation}', 'Y{tail}', 'Yayasan Kuitansi')"
            ),
            format!(
                "INSERT INTO core_institutions
                     (id, foundation_id, governance_mode, category, code, name)
                 VALUES ('{school}', '{foundation}', 'MANAGED', 'FORMAL', 'K{tail}', 'SMA Kuitansi')"
            ),
            format!(
                "INSERT INTO core_persons (id, nik, full_name, birth_date)
                 VALUES ('{pupil}', 'P{tail}', 'Citra Lestari', '2010-01-01')"
            ),
            format!(
                "INSERT INTO m_students.mod_students
                     (id, scope_type, scope_id, nik, nis, full_name, birth_date, person_id)
                 VALUES ('{student}', 'INSTITUTION', '{school}', 'P{tail}', '7001',
                         'Citra Lestari', '2010-01-01', '{pupil}')"
            ),
        ];
        for (i, name) in ["Bendahara Uji", "Wali Citra", "Wali Lain"]
            .iter()
            .enumerate()
        {
            statements.push(format!(
                "INSERT INTO core_persons (id, nik, full_name, birth_date)
                 VALUES ('{}', '{i}K{tail}', '{name}', '1980-01-01')",
                persons[i]
            ));
            statements.push(format!(
                "INSERT INTO core_users (id, email, full_name, password_hash, person_id)
                 VALUES ('{}', 'k{i}-{tail}@uji.test', '{name}', 'x', '{}')",
                users[i], persons[i]
            ));
        }
        statements.push(format!(
            "INSERT INTO core_guardianships (guardian_person_id, student_person_id)
             VALUES ('{}', '{pupil}')",
            persons[1]
        ));
        for sql in statements {
            world.run(&sql).await;
        }
        Some(world)
    }

    async fn run(&self, sql: &str) {
        let bypass = TenantContext {
            bypass: true,
            ..TenantContext::default()
        };
        tenant::scope(bypass, async {
            sqlx::query(sql)
                .execute(&self.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"));
        })
        .await;
    }

    fn token(&self, user: usize, role: &str) -> String {
        let foundation_role = role == "FOUNDATION_ADMIN";
        let claims = JwtClaims {
            sub: self.users[user],
            ctx_type: None,
            ctx_id: None,
            foundation_id: Some(self.foundation),
            institution_id: (!foundation_role).then_some(self.school),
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

    async fn send(
        &self,
        token: Option<&str>,
        method: &str,
        path: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json")
            .header("idempotency-key", Uuid::now_v7().to_string());
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let response = self
            .app
            .clone()
            .oneshot(request.body(Body::from(body.to_string())).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn ok(&self, token: &str, method: &str, path: &str, body: Value) -> Value {
        let (status, reply) = self.send(Some(token), method, path, body).await;
        assert_eq!(status, StatusCode::OK, "{method} {path}: {reply}");
        reply["data"].clone()
    }
}

#[tokio::test]
async fn setiap_cicilan_punya_kuitansi_sendiri() {
    let Some(world) = World::new().await else {
        return;
    };
    let staff = world.token(0, "TREASURER");
    let bill = world
        .ok(
            &staff,
            "POST",
            "/invoicing",
            json!({
                "student_id": world.student,
                "title": "SPP Januari 2027",
                "items": [
                    { "label": "SPP", "amount_minor": 20_000_000 },
                    { "label": "Komite", "amount_minor": 5_000_000 },
                ],
            }),
        )
        .await;
    let id = bill["id"].as_str().unwrap().to_string();
    for amount in [10_000_000, 15_000_000] {
        world
            .ok(
                &staff,
                "POST",
                &format!("/invoicing/{id}/pay"),
                json!({ "channel": "CASH", "amount_minor": amount, "reference": null }),
            )
            .await;
    }

    let payments = world
        .ok(
            &staff,
            "GET",
            &format!("/invoicing/{id}/receipts"),
            Value::Null,
        )
        .await;
    let numbers: Vec<&str> = payments
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["receipt_number"].as_str().unwrap())
        .collect();
    assert_eq!(numbers.len(), 2);
    assert!(numbers[0].starts_with("KW/") && numbers[0].ends_with("/00002"));
    assert!(numbers[1].ends_with("/00001"));

    // The treasurer's payment screen lists every payment of the workspace, not one bill at a time.
    let every = world
        .ok(&staff, "GET", "/invoicing/payments", Value::Null)
        .await;
    let every = every.as_array().unwrap();
    assert_eq!(every.len(), 2);
    assert_eq!(every[0]["receipt_number"], numbers[0]);
    assert_eq!(every[0]["invoice_id"], id);

    let first = payments[1]["id"].as_str().unwrap().to_string();
    let last = payments[0]["id"].as_str().unwrap().to_string();
    let receipt = world
        .ok(
            &staff,
            "GET",
            &format!("/invoicing/receipts/{first}"),
            Value::Null,
        )
        .await;
    assert_eq!(receipt["installment"], 1);
    assert_eq!(receipt["paid_before_minor"], 0);
    assert_eq!(receipt["remaining_minor"], 15_000_000);
    assert_eq!(receipt["payer_name"], "Citra Lestari");
    assert_eq!(receipt["payer_number"], "7001");
    assert_eq!(receipt["issuer_name"], "SMA Kuitansi");
    assert_eq!(receipt["received_by"], "Bendahara Uji");
    assert_eq!(receipt["items"].as_array().unwrap().len(), 2);
    assert_eq!(
        receipt["verify_url"],
        format!("https://sekolah.test/verify/{first}")
    );

    // The parent reads the same receipt; another parent learns nothing, not even that it exists.
    let parent = world.token(1, "GUARDIAN");
    let mine = world
        .ok(
            &parent,
            "GET",
            &format!("/portal/invoicing/{id}/receipts"),
            Value::Null,
        )
        .await;
    assert_eq!(mine.as_array().unwrap().len(), 2);
    let mine = world
        .ok(
            &parent,
            "GET",
            &format!("/portal/invoicing/receipts/{last}"),
            Value::Null,
        )
        .await;
    assert_eq!(mine["installment"], 2);
    assert_eq!(mine["remaining_minor"], 0);
    let stranger = world.token(2, "GUARDIAN");
    for path in [
        format!("/portal/invoicing/{id}/receipts"),
        format!("/portal/invoicing/receipts/{last}"),
    ] {
        let (status, _) = world.send(Some(&stranger), "GET", &path, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
    // Families do not reach the staff routes, and teachers have no say over money.
    for token in [&parent, &world.token(0, "TEACHER")] {
        for path in [
            format!("/invoicing/receipts/{last}"),
            "/invoicing/payments".to_string(),
        ] {
            let (status, _) = world.send(Some(token), "GET", &path, Value::Null).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{path}");
        }
    }

    let (status, public) = world
        .send(
            None,
            "GET",
            &format!("/public/payments/receipts/{last}"),
            Value::Null,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{public}");
    assert_eq!(public["data"]["payer_masked"], "C*** L***");
    assert_eq!(public["data"]["amount_minor"], 15_000_000);
    assert!(!public.to_string().contains("Citra"));
    let (status, _) = world
        .send(
            None,
            "GET",
            &format!("/public/payments/receipts/{}", Uuid::now_v7()),
            Value::Null,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn kuitansi_bagian_menyebut_kuitansi_yayasan() {
    let Some(world) = World::new().await else {
        return;
    };
    for (key, category) in [("CASH", "ASSET"), ("REVENUE", "REVENUE")] {
        let account = Uuid::now_v7();
        world
            .run(&format!(
                "INSERT INTO mod_accounts (id, scope_type, scope_id, code, name, category)
                 VALUES ('{account}', 'INSTITUTION', '{}', '{key}', '{key}', '{category}')",
                world.school
            ))
            .await;
        world
            .run(&format!(
                "INSERT INTO mod_journal_account_mappings
                     (id, scope_type, scope_id, mapping_key, account_id)
                 VALUES (gen_random_uuid(), 'INSTITUTION', '{}', '{key}', '{account}')",
                world.school
            ))
            .await;
    }
    let owner = world.token(0, "FOUNDATION_ADMIN");
    let bill = world
        .ok(
            &owner,
            "POST",
            "/invoicing/parent-invoices",
            json!({
                "student_id": world.student,
                "items": [{ "label": "Biaya pendidikan", "amount_minor": 1_000_000 }],
                "allocations": [{ "institution_id": world.school, "amount_minor": 1_000_000 }],
            }),
        )
        .await;
    let parent_id = bill["id"].as_str().unwrap();
    let child_id = bill["allocations"][0]["child_invoice_id"].as_str().unwrap();
    world
        .ok(
            &owner,
            "POST",
            &format!("/invoicing/parent-invoices/{parent_id}/pay"),
            json!({ "channel": "CASH", "amount_minor": 1_000_000, "reference": null }),
        )
        .await;

    let whole = world
        .ok(
            &owner,
            "GET",
            &format!("/invoicing/{parent_id}/receipts"),
            Value::Null,
        )
        .await;
    let whole = world
        .ok(
            &owner,
            "GET",
            &format!("/invoicing/receipts/{}", whole[0]["id"].as_str().unwrap()),
            Value::Null,
        )
        .await;
    assert_eq!(whole["issuer_name"], "Yayasan Kuitansi");
    assert_eq!(whole["payer_name"], "Citra Lestari");

    let staff = world.token(0, "TREASURER");
    let share = world
        .ok(
            &staff,
            "GET",
            &format!("/invoicing/{child_id}/receipts"),
            Value::Null,
        )
        .await;
    assert_eq!(share[0]["reference"], Value::Null);
    let share = world
        .ok(
            &staff,
            "GET",
            &format!("/invoicing/receipts/{}", share[0]["id"].as_str().unwrap()),
            Value::Null,
        )
        .await;
    assert_eq!(share["issuer_name"], "SMA Kuitansi");
    assert_eq!(share["parent_receipt_number"], whole["receipt_number"]);
}

#[tokio::test]
async fn nomor_kuitansi_tidak_berulang_saat_pola_tanpa_bulan() {
    let Some(world) = World::new().await else {
        return;
    };
    let staff = world.token(0, "TREASURER");
    world
        .run(&format!(
            "INSERT INTO core_number_formats
                 (id, scope_type, scope_id, subject, pattern, reset_period, padding, next_value)
             VALUES (gen_random_uuid(), 'INSTITUTION', '{}', 'RECEIPT', 'BKT-{{SEQ:3}}', 'MONTHLY', 3, 1)",
            world.school
        ))
        .await;
    let bill = world
        .ok(
            &staff,
            "POST",
            "/invoicing",
            json!({
                "student_id": world.student,
                "items": [{ "label": "SPP", "amount_minor": 300_000 }],
            }),
        )
        .await;
    let id = bill["id"].as_str().unwrap().to_string();
    let pay = async || {
        world
            .ok(
                &staff,
                "POST",
                &format!("/invoicing/{id}/pay"),
                json!({ "channel": "CASH", "amount_minor": 100_000, "reference": null }),
            )
            .await;
    };
    pay().await;
    pay().await;
    // A new month starts the count over.
    world
        .run(&format!(
            "DELETE FROM core_sequences WHERE scope_id = '{}' AND sequence_key = 'receipt'",
            world.school
        ))
        .await;
    world
        .run(&format!(
            "UPDATE core_number_formats SET next_value = 1 WHERE scope_id = '{}'",
            world.school
        ))
        .await;
    pay().await;
    let rows = world
        .ok(
            &staff,
            "GET",
            &format!("/invoicing/{id}/receipts"),
            Value::Null,
        )
        .await;
    let numbers: Vec<&str> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["receipt_number"].as_str().unwrap())
        .collect();
    assert_eq!(numbers, ["BKT-003", "BKT-002", "BKT-001"]);
}
