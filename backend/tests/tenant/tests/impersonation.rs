//! "Masuk sebagai" (K-122): an administrator works in the account of an employee, student, or
//! guardian. What they do carries both names, what belongs to the owner stays closed, and nobody
//! gets further than the workspace they manage. Real database; skipped without `DATABASE_URL`.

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

struct Account {
    user: Uuid,
    membership: Uuid,
}

struct World {
    app: Router,
    pool: PgPool,
    school: Uuid,
    other_school: Uuid,
    admin: Account,
    second_admin: Account,
    /// Writes announcements here, and is an administrator nowhere.
    staff: Account,
    student: Account,
    guardian: Account,
    /// Works here, and manages the other school.
    admin_elsewhere: Account,
    invited: Account,
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn account(pool: &PgPool, school: Uuid, name: &str, role: &str, active: bool) -> Account {
    let user = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_users (id, email, full_name, password_hash, is_active)
         VALUES ($1, $2, $3, 'x', $4)",
    )
    .bind(user)
    .bind(format!("{}@uji.test", user.simple()))
    .bind(name)
    .bind(active)
    .execute(pool)
    .await
    .expect("akun uji");
    Account {
        user,
        membership: member(pool, user, school, role).await,
    }
}

async fn member(pool: &PgPool, user: Uuid, school: Uuid, role: &str) -> Uuid {
    let id = Uuid::now_v7();
    let scope = match role {
        "STUDENT" | "GUARDIAN" => role,
        _ => "INSTITUTION",
    };
    sqlx::query(
        "INSERT INTO core_context_memberships (id, user_id, scope_type, institution_id, role_code)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(user)
    .bind(scope)
    .bind(school)
    .bind(role)
    .execute(pool)
    .await
    .expect("penugasan uji");
    id
}

async fn world() -> Option<World> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji masuk sebagai dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    let state = AppState::new(pool.clone(), config);
    let app = Router::new()
        .merge(edutren_api::api_v1_router())
        .nest("/counseling", mod_counseling::router())
        .nest("/wallet", mod_wallet::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state);
    let (school, other_school) = (Uuid::now_v7(), Uuid::now_v7());
    tenant::scope(bypass(), async {
        common::insert_school(&pool, school).await;
        common::insert_school(&pool, other_school).await;
        let admin = account(&pool, school, "Admin Uji", "INSTITUTION_ADMIN", true).await;
        let second_admin = account(&pool, school, "Admin Dua", "INSTITUTION_ADMIN", true).await;
        let staff = account(&pool, school, "Humas Uji", "HUMAS", true).await;
        // The same person also works at a school this administrator does not manage.
        member(&pool, staff.user, other_school, "HUMAS").await;
        let student = account(&pool, school, "Siswa Uji", "STUDENT", true).await;
        let guardian = account(&pool, school, "Wali Uji", "GUARDIAN", true).await;
        let admin_elsewhere = account(&pool, school, "Guru Uji", "TEACHER", true).await;
        member(
            &pool,
            admin_elsewhere.user,
            other_school,
            "INSTITUTION_ADMIN",
        )
        .await;
        let invited = account(&pool, school, "Undangan Uji", "TEACHER", false).await;
        Some(World {
            app,
            pool: pool.clone(),
            school,
            other_school,
            admin,
            second_admin,
            staff,
            student,
            guardian,
            admin_elsewhere,
            invited,
        })
    })
    .await
}

impl World {
    fn own_token(&self, account: &Account, role: &str) -> String {
        let claims = JwtClaims {
            sub: account.user,
            ctx_type: Some(ContextScopeType::Institution),
            ctx_id: Some(account.membership),
            foundation_id: None,
            institution_id: Some(self.school),
            role_code: Some(role.into()),
            is_superadmin: false,
            token_version: 0,
            permissions: None,
            exp: 4_000_000_000,
            iat: 0,
        };
        let secret = std::env::var("JWT_ACCESS_SECRET").unwrap();
        encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(secret.as_bytes()),
        )
        .unwrap()
    }

    fn admin_token(&self) -> String {
        self.own_token(&self.admin, "INSTITUTION_ADMIN")
    }

    async fn call(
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
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn start(&self, membership: Uuid, reason: &str) -> (StatusCode, Value) {
        self.call(
            &self.admin_token(),
            "POST",
            "/auth/impersonations",
            json!({ "membership_id": membership, "reason": reason }),
        )
        .await
    }

    async fn visit(&self, account: &Account) -> String {
        let (status, body) = self
            .start(account.membership, "Membantu laporan rapor")
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body["data"]["access_token"].as_str().unwrap().to_string()
    }

    async fn audit(&self, action: &str) -> Vec<(Option<Uuid>, Option<Uuid>)> {
        tenant::scope(bypass(), async {
            sqlx::query_as(
                "SELECT actor_user_id, impersonator_user_id FROM core_audit_logs
                 WHERE institution_id = $1 AND action = $2 ORDER BY id",
            )
            .bind(self.school)
            .bind(action)
            .fetch_all(&self.pool)
            .await
            .unwrap()
        })
        .await
    }
}

fn code(body: &Value) -> &str {
    body["error"]["code"].as_str().unwrap_or_default()
}

#[tokio::test]
async fn an_administrator_sees_the_account_of_staff_students_and_guardians() {
    let Some(w) = world().await else { return };
    for (account, role) in [
        (&w.staff, "HUMAS"),
        (&w.student, "STUDENT"),
        (&w.guardian, "GUARDIAN"),
    ] {
        let token = w.visit(account).await;
        let (status, me) = w.call(&token, "GET", "/auth/me", Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{role}: {me}");
        assert_eq!(me["data"]["user_id"], json!(account.user));
        assert_eq!(me["data"]["active_context"]["role_code"], role);
        assert_eq!(me["data"]["impersonation"]["admin_name"], "Admin Uji");
        assert_eq!(
            me["data"]["impersonation"]["reason"],
            "Membantu laporan rapor"
        );
    }
    // The owner's own session says nothing of the kind.
    let (_, me) = w
        .call(
            &w.own_token(&w.staff, "HUMAS"),
            "GET",
            "/auth/me",
            Value::Null,
        )
        .await;
    assert!(me["data"].get("impersonation").is_none(), "{me}");
}

#[tokio::test]
async fn what_the_administrator_does_carries_both_names() {
    let Some(w) = world().await else { return };
    let token = w.visit(&w.staff).await;
    let (status, body) = w
        .call(
            &token,
            "POST",
            "/announcements",
            json!({ "title": "Libur", "body": "Besok libur." }),
        )
        .await;
    assert!(status.is_success(), "{body}");
    let (status, _) = w
        .call(
            &w.own_token(&w.staff, "HUMAS"),
            "POST",
            "/announcements",
            json!({ "title": "Masuk", "body": "Lusa masuk." }),
        )
        .await;
    assert!(status.is_success());
    assert_eq!(
        w.audit("ANNOUNCEMENT_PUBLISHED").await,
        [
            (Some(w.staff.user), Some(w.admin.user)),
            (Some(w.staff.user), None)
        ],
    );
    assert_eq!(
        w.audit("IMPERSONATION_STARTED").await,
        [(Some(w.admin.user), None)]
    );

    // The log shows it, also when looking for what the administrator did.
    let (status, logs) = w
        .call(
            &w.admin_token(),
            "GET",
            &format!(
                "/audit-logs?actor_user_id={}&action=ANNOUNCEMENT_PUBLISHED",
                w.admin.user
            ),
            Value::Null,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{logs}");
    assert_eq!(logs["data"][0]["impersonator_name"], "Admin Uji");
    assert_eq!(logs["data"][0]["actor_name"], "Humas Uji");
    assert_eq!(
        logs["data"][0]["impersonator_user_id"],
        json!(w.admin.user),
        "{logs}"
    );

    // The owner is told who came and why, and the message stays unread while the admin looks.
    let own = w.own_token(&w.staff, "HUMAS");
    w.call(&token, "POST", "/notifications/read-all", json!({}))
        .await;
    let (_, messages) = w.call(&own, "GET", "/notifications", Value::Null).await;
    let told = messages["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["title"] == "Admin membuka akun Anda")
        .unwrap_or_else(|| panic!("{messages}"));
    let text = told["body"].as_str().unwrap();
    assert!(text.contains("Admin Uji") && text.contains("Membantu laporan rapor"));
    assert!(told["read_at"].is_null());
}

#[tokio::test]
async fn what_belongs_to_the_owner_stays_closed() {
    let Some(w) = world().await else { return };
    let token = w.visit(&w.staff).await;
    for (method, path) in [
        ("POST", "/auth/password"),
        ("POST", "/auth/impersonations"),
        ("POST", "/auth/mfa/enroll"),
        ("GET", "/auth/mfa/status"),
        ("GET", "/sso/authorize"),
        ("GET", "/counseling/cases"),
        ("POST", "/wallet/0198/pin"),
        ("POST", "/notifications/push-tokens"),
    ] {
        let (status, body) = w.call(&token, method, path, json!({})).await;
        assert_eq!(
            (status, code(&body)),
            (StatusCode::FORBIDDEN, "OWNER_ONLY"),
            "{path}"
        );
    }
}

#[tokio::test]
async fn nobody_reaches_further_than_the_workspace_they_manage() {
    let Some(w) = world().await else { return };
    // Administrators, here or elsewhere, and accounts nobody activated.
    for (account, expected) in [
        (&w.second_admin, "CANNOT_IMPERSONATE_ADMIN"),
        (&w.admin_elsewhere, "CANNOT_IMPERSONATE_ADMIN"),
        (&w.admin, "CANNOT_IMPERSONATE_SELF"),
        (&w.invited, "ACCOUNT_NOT_ACTIVE"),
    ] {
        let (_, body) = w.start(account.membership, "Membantu laporan").await;
        assert_eq!(code(&body), expected, "{body}");
    }
    let (status, body) = w.start(w.staff.membership, "  ab ").await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "REASON_REQUIRED")
    );

    // A role at the other school: not to be opened from here, and not to be changed to.
    let elsewhere: Uuid = tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT id FROM core_context_memberships WHERE user_id = $1 AND institution_id = $2",
        )
        .bind(w.staff.user)
        .bind(w.other_school)
        .fetch_one(&w.pool)
        .await
        .unwrap()
    })
    .await;
    let (_, body) = w.start(elsewhere, "Membantu laporan").await;
    assert_eq!(code(&body), "MEMBERSHIP_NOT_FOUND");
    let token = w.visit(&w.staff).await;
    let (_, me) = w.call(&token, "GET", "/auth/me", Value::Null).await;
    assert_eq!(
        me["data"]["available_contexts"].as_array().unwrap().len(),
        1
    );
    let (_, body) = w
        .call(
            &token,
            "POST",
            "/auth/switch-context",
            json!({ "membership_id": elsewhere }),
        )
        .await;
    assert_eq!(code(&body), "CONTEXT_NOT_ACCESSIBLE");

    // Only administrators.
    for (account, role) in [(&w.staff, "HUMAS"), (&w.admin_elsewhere, "TEACHER")] {
        let (status, _) = w
            .call(
                &w.own_token(account, role),
                "POST",
                "/auth/impersonations",
                json!({ "membership_id": w.student.membership, "reason": "Ingin tahu saja" }),
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
}

#[tokio::test]
async fn another_role_of_the_same_person_keeps_the_visit() {
    let Some(w) = world().await else { return };
    let second = tenant::scope(
        bypass(),
        member(&w.pool, w.staff.user, w.school, "GUARDIAN"),
    )
    .await;
    let token = w.visit(&w.staff).await;
    let (status, body) = w
        .call(
            &token,
            "POST",
            "/auth/switch-context",
            json!({ "membership_id": second }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let token = body["data"]["access_token"].as_str().unwrap();
    let (_, me) = w.call(token, "GET", "/auth/me", Value::Null).await;
    assert_eq!(me["data"]["active_context"]["role_code"], "GUARDIAN");
    assert_eq!(me["data"]["impersonation"]["admin_name"], "Admin Uji");
}

#[tokio::test]
async fn a_visit_ends_and_its_token_with_it() {
    let Some(w) = world().await else { return };
    let ended = async |token: &str| {
        let (status, body) = w.call(token, "GET", "/auth/me", Value::Null).await;
        assert_eq!(
            (status, code(&body)),
            (StatusCode::UNAUTHORIZED, "IMPERSONATION_ENDED")
        );
    };
    let token = w.visit(&w.student).await;
    let (status, _) = w
        .call(&token, "POST", "/auth/impersonations/stop", json!({}))
        .await;
    assert_eq!(status, StatusCode::OK);
    ended(&token).await;
    assert_eq!(
        w.audit("IMPERSONATION_ENDED").await,
        [(Some(w.student.user), Some(w.admin.user))]
    );

    // Signing out from there leaves the owner signed in.
    let token = w.visit(&w.student).await;
    let (status, _) = w.call(&token, "POST", "/auth/logout", json!({})).await;
    assert_eq!(status, StatusCode::OK);
    ended(&token).await;
    let (status, _) = w
        .call(
            &w.own_token(&w.student, "STUDENT"),
            "GET",
            "/auth/me",
            Value::Null,
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    // A second visit closes the first.
    let first = w.visit(&w.student).await;
    let second = w.visit(&w.guardian).await;
    ended(&first).await;

    // An administrator who loses the role, or signs out everywhere, is out here too.
    sqlx::query("UPDATE core_users SET token_version = token_version + 1 WHERE id = $1")
        .bind(w.admin.user)
        .execute(&w.pool)
        .await
        .unwrap();
    ended(&second).await;
}

/// The record of a student offers their own account and those of their guardians, nobody else's.
#[tokio::test]
async fn a_record_offers_the_accounts_that_belong_to_it() {
    let Some(w) = world().await else { return };
    let (pupil, parent) = (Uuid::now_v7(), Uuid::now_v7());
    tenant::scope(bypass(), async {
        for (person, account, name) in [
            (pupil, &w.student, "Siswa Uji"),
            (parent, &w.guardian, "Wali Uji"),
        ] {
            sqlx::query(
                "INSERT INTO core_persons (id, owner_institution_id, nik, full_name, birth_date)
                 VALUES ($1, $2, $4, $3, '2010-01-01')",
            )
            .bind(person)
            .bind(w.school)
            .bind(name)
            .bind(&person.simple().to_string()[16..])
            .execute(&w.pool)
            .await
            .expect("orang uji");
            sqlx::query("UPDATE core_users SET person_id = $1 WHERE id = $2")
                .bind(person)
                .bind(account.user)
                .execute(&w.pool)
                .await
                .expect("akun milik orang");
        }
        sqlx::query(
            "INSERT INTO core_guardianships (guardian_person_id, student_person_id)
             VALUES ($1, $2)",
        )
        .bind(parent)
        .bind(pupil)
        .execute(&w.pool)
        .await
        .expect("hubungan wali");
    })
    .await;
    for (person, expected) in [
        (pupil, vec![w.student.user, w.guardian.user]),
        (parent, vec![w.guardian.user]),
    ] {
        let path = format!("/auth/users?portal=true&person_id={person}");
        let (status, body) = w.call(&w.admin_token(), "GET", &path, Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let mut found: Vec<Uuid> = body["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["user_id"].as_str().unwrap().parse().unwrap())
            .collect();
        let mut expected = expected;
        found.sort();
        expected.sort();
        assert_eq!(found, expected);
    }
}
