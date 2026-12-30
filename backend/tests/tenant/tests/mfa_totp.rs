//! MFA TOTP + recovery codes + per-role policy. Skipped without
//! `DATABASE_URL`.
mod common;

use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_identity::auth::{hash_password, router as auth_router};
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

fn suffix() -> String {
    Uuid::new_v4().simple().to_string()[..12].to_string()
}

const PASSWORD: &str = "Rahasia#123";

async fn setup() -> Option<PgPool> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji MFA dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    Some(pool)
}

struct Fixture {
    pool: PgPool,
    state: AppState,
    institution: Uuid,
    admin_email: String,
    finance_email: String,
}

/// Test users: one institution admin and one finance staff member.
async fn fixture() -> Option<Fixture> {
    let pool = setup().await?;
    let institution = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_institutions
                 (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, NULL, 'STANDALONE', 'FORMAL', $2, 'Lembaga MFA')",
        )
        .bind(institution)
        .bind(format!("MFA-{}", suffix()))
        .execute(&pool),
    )
    .await
    .expect("lembaga uji");

    let hash = hash_password(PASSWORD).expect("hash sandi uji");
    let mut emails = Vec::new();
    for role in ["INSTITUTION_ADMIN", "FINANCE"] {
        let user = Uuid::now_v7();
        let email = format!("{}-{}@uji.local", role.to_lowercase(), suffix());
        tenant::scope(
            bypass(),
            sqlx::query(
                "INSERT INTO core_users (id, email, full_name, password_hash)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(user)
            .bind(&email)
            .bind(role)
            .bind(&hash)
            .execute(&pool),
        )
        .await
        .expect("pengguna uji");
        tenant::scope(
            bypass(),
            sqlx::query(
                "INSERT INTO core_context_memberships
                     (id, user_id, scope_type, institution_id, role_code)
                 VALUES ($1, $2, 'INSTITUTION', $3, $4)",
            )
            .bind(Uuid::now_v7())
            .bind(user)
            .bind(institution)
            .bind(role)
            .execute(&pool),
        )
        .await
        .expect("keanggotaan uji");
        emails.push(email);
    }
    let finance_email = emails.pop().expect("email keuangan");
    let admin_email = emails.pop().expect("email admin");

    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    config.revalidate_sessions = false;
    let state = AppState::new(pool.clone(), config);

    Some(Fixture {
        pool,
        state,
        institution,
        admin_email,
        finance_email,
    })
}

fn api(state: &AppState) -> Router {
    // Like production: /api/v1 routes run under `tenant_scope` (context from the token).
    auth_router()
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            edutren_core::middleware::tenant_scope,
        ))
        .with_state(state.clone())
}

async fn call(
    app: &Router,
    token: Option<&str>,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let request = match body {
        Some(body) => builder
            .header("content-type", "application/json")
            .body(Body::from(body.to_string())),
        None => builder.body(Body::empty()),
    }
    .expect("request uji");
    let response = app.clone().oneshot(request).await.expect("router uji");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("body uji");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn login(app: &Router, email: &str) -> (StatusCode, Value) {
    call(
        app,
        None,
        "POST",
        "/login",
        Some(json!({ "identifier": email, "password": PASSWORD })),
    )
    .await
}

fn base32_decode(value: &str) -> Vec<u8> {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut buffer: u32 = 0;
    let mut bits = 0u32;
    let mut out = Vec::new();
    for ch in value.chars().filter(|c| *c != '=') {
        let index = ALPHABET
            .iter()
            .position(|candidate| char::from(*candidate).eq_ignore_ascii_case(&ch))
            .expect("alfabet base32");
        buffer = (buffer << 5) | index as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    out
}

/// The current TOTP code for a base32 secret (SHA-1, 6 digits, 30 s step).
fn totp(secret_b32: &str) -> String {
    let key = ring::hmac::Key::new(
        ring::hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
        &base32_decode(secret_b32),
    );
    let step = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("jam sistem")
        .as_secs()
        / 30;
    let tag = ring::hmac::sign(&key, &step.to_be_bytes());
    let bytes = tag.as_ref();
    let offset = usize::from(bytes[bytes.len() - 1] & 0x0f);
    let binary = (u32::from(bytes[offset]) & 0x7f) << 24
        | u32::from(bytes[offset + 1]) << 16
        | u32::from(bytes[offset + 2]) << 8
        | u32::from(bytes[offset + 3]);
    format!("{:06}", binary % 1_000_000)
}

fn challenge_of(body: &Value) -> String {
    body["data"]["mfa_challenge"]
        .as_str()
        .expect("mfa_challenge")
        .to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn kebijakan_peran_memaksa_pendaftaran_dan_totp_menjadi_sesi() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);

    // The admin signs in normally and then requires MFA for the FINANCE role.
    let (status, admin) = login(&app, &fx.admin_email).await;
    assert_eq!(status, StatusCode::OK, "login admin: {admin}");
    assert!(
        admin["data"]["mfa_challenge"].is_null(),
        "admin belum mengaktifkan MFA"
    );
    let admin_token = admin["data"]["access_token"]
        .as_str()
        .expect("token admin")
        .to_string();

    let (status, updated) = call(
        &app,
        Some(&admin_token),
        "PUT",
        "/mfa/policy",
        Some(json!({ "role_code": "finance", "required": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "kebijakan: {updated}");

    let (status, policy) = call(&app, Some(&admin_token), "GET", "/mfa/policy", None).await;
    assert_eq!(status, StatusCode::OK, "daftar kebijakan: {policy}");
    let rows = policy["data"].as_array().expect("array kebijakan");
    let finance = rows
        .iter()
        .find(|row| row["role_code"] == "FINANCE")
        .expect("baris FINANCE");
    assert_eq!(finance["required"], true);
    let admin_row = rows
        .iter()
        .find(|row| row["role_code"] == "ADMIN")
        .expect("baris ADMIN");
    assert_eq!(admin_row["required"], false);

    let (status, unknown) = call(
        &app,
        Some(&admin_token),
        "PUT",
        "/mfa/policy",
        Some(json!({ "role_code": "TUKANG_SAPU", "required": true })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "peran asing: {unknown}");
    assert_eq!(unknown["error"]["code"], "ROLE_CODE_UNKNOWN");

    // Finance staff login: the password is correct, but the session is held until MFA.
    let (status, held) = login(&app, &fx.finance_email).await;
    assert_eq!(status, StatusCode::OK, "login ditahan: {held}");
    assert_eq!(held["data"]["access_token"], "");
    assert_eq!(held["data"]["mfa_enrollment_required"], true);
    let challenge = challenge_of(&held);

    // That challenge is used to enroll TOTP.
    let (status, enrolled) = call(
        &app,
        None,
        "POST",
        "/mfa/enroll",
        Some(json!({ "challenge": challenge })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "daftar MFA: {enrolled}");
    let secret = enrolled["data"]["secret"]
        .as_str()
        .expect("rahasia")
        .to_string();
    let codes: Vec<String> = enrolled["data"]["recovery_codes"]
        .as_array()
        .expect("kode pemulihan")
        .iter()
        .map(|code| code.as_str().expect("kode").to_string())
        .collect();
    assert_eq!(codes.len(), 8, "delapan kode pemulihan");
    assert!(
        enrolled["data"]["otpauth_url"]
            .as_str()
            .expect("uri")
            .starts_with("otpauth://totp/Edutren:")
    );

    let (status, session) = call(
        &app,
        None,
        "POST",
        "/mfa/verify",
        Some(json!({ "challenge": challenge, "code": totp(&secret) })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "verifikasi TOTP: {session}");
    let token = session["data"]["access_token"]
        .as_str()
        .expect("token sesi")
        .to_string();
    assert!(!token.is_empty());

    let (status, status_body) = call(&app, Some(&token), "GET", "/mfa/status", None).await;
    assert_eq!(status, StatusCode::OK, "status: {status_body}");
    assert_eq!(status_body["data"]["enabled"], true);
    assert_eq!(status_body["data"]["required_by_policy"], true);
    assert_eq!(status_body["data"]["recovery_codes_left"], 8);

    // Next login: a challenge without the enrollment requirement; recovery codes
    // work once.
    let (status, held) = login(&app, &fx.finance_email).await;
    assert_eq!(status, StatusCode::OK, "login kedua: {held}");
    assert!(
        held["data"]["mfa_enrollment_required"].is_null(),
        "tidak wajib mendaftar lagi"
    );
    let challenge = challenge_of(&held);
    let (status, session) = call(
        &app,
        None,
        "POST",
        "/mfa/verify",
        Some(json!({ "challenge": challenge, "code": codes[0] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "kode pemulihan: {session}");
    let (status, replay) = call(
        &app,
        None,
        "POST",
        "/mfa/verify",
        Some(json!({ "challenge": challenge, "code": codes[0] })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "kode dipakai ulang: {replay}"
    );
    assert_eq!(replay["error"]["code"], "MFA_CODE_INVALID");

    let (_status, held) = login(&app, &fx.finance_email).await;
    let challenge = challenge_of(&held);
    let (status, wrong) = call(
        &app,
        None,
        "POST",
        "/mfa/verify",
        Some(json!({ "challenge": challenge, "code": "000000" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "kode salah: {wrong}");
    assert_eq!(wrong["error"]["code"], "MFA_CODE_INVALID");

    // Disabling MFA needs the password and a valid code.
    let (status, session) = call(
        &app,
        None,
        "POST",
        "/mfa/verify",
        Some(json!({ "challenge": challenge_of(&login(&app, &fx.finance_email).await.1), "code": totp(&secret) })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "sesi baru: {session}");
    let token = session["data"]["access_token"]
        .as_str()
        .expect("token")
        .to_string();
    let (status, denied) = call(
        &app,
        Some(&token),
        "POST",
        "/mfa/disable",
        Some(json!({ "password": "salah-sekali", "code": totp(&secret) })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "sandi salah: {denied}");
    assert_eq!(denied["error"]["code"], "INVALID_CREDENTIALS");

    let (status, disabled) = call(
        &app,
        Some(&token),
        "POST",
        "/mfa/disable",
        Some(json!({ "password": PASSWORD, "code": totp(&secret) })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "nonaktifkan: {disabled}");

    // The policy still applies: login is held again and enrollment is requested.
    let (_status, held) = login(&app, &fx.finance_email).await;
    assert_eq!(held["data"]["mfa_enrollment_required"], true);

    let audited: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM core_audit_logs
          WHERE action IN ('MFA_ENROLLED', 'MFA_LOGIN_VERIFIED', 'MFA_DISABLED')
            AND (institution_id = $1 OR institution_id IS NULL)",
    )
    .bind(fx.institution)
    .fetch_one(&fx.pool)
    .await
    .expect("audit MFA");
    assert!(audited >= 3, "jejak audit MFA tersimpan");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pendaftaran_sukarela_lewat_sesi_aktif() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);

    // Without a policy, login becomes a session immediately.
    let (status, session) = login(&app, &fx.finance_email).await;
    assert_eq!(status, StatusCode::OK, "login: {session}");
    assert!(session["data"]["mfa_challenge"].is_null());
    let token = session["data"]["access_token"]
        .as_str()
        .expect("token")
        .to_string();

    let (status, enrolled) = call(&app, Some(&token), "POST", "/mfa/enroll", Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "daftar sukarela: {enrolled}");
    let secret = enrolled["data"]["secret"]
        .as_str()
        .expect("rahasia")
        .to_string();

    let (status, confirmed) = call(
        &app,
        Some(&token),
        "POST",
        "/mfa/verify",
        Some(json!({ "code": totp(&secret) })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "konfirmasi: {confirmed}");
    let _token = confirmed["data"]["access_token"]
        .as_str()
        .expect("token baru")
        .to_string();

    // Once enabled, login always needs MFA even without a role policy.
    let (status, held) = login(&app, &fx.finance_email).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        held["data"]["mfa_enrollment_required"].is_null(),
        "tidak wajib mendaftar lagi"
    );
    let challenge = challenge_of(&held);

    // Re-enrolling while already enabled is rejected.
    let (status, conflict) = call(
        &app,
        None,
        "POST",
        "/mfa/enroll",
        Some(json!({ "challenge": challenge })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "sudah aktif: {conflict}");
    assert_eq!(conflict["error"]["code"], "MFA_ALREADY_ENABLED");

    let (status, session) = call(
        &app,
        None,
        "POST",
        "/mfa/verify",
        Some(json!({ "challenge": challenge, "code": totp(&secret) })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "verifikasi: {session}");
    let token = session["data"]["access_token"]
        .as_str()
        .expect("token")
        .to_string();

    let (status, disabled) = call(
        &app,
        Some(&token),
        "POST",
        "/mfa/disable",
        Some(json!({ "password": PASSWORD, "code": totp(&secret) })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "nonaktif: {disabled}");

    let (status, session) = login(&app, &fx.finance_email).await;
    assert_eq!(status, StatusCode::OK, "login setelah nonaktif: {session}");
    assert!(session["data"]["access_token"].as_str().is_some());
    assert!(session["data"]["mfa_challenge"].is_null());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tebakan_kode_mfa_dikunci_setelah_ambang_gagal() {
    let _settings = common::lock_security_settings().await;
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);

    // Enable voluntary MFA for finance staff.
    let (status, session) = login(&app, &fx.finance_email).await;
    assert_eq!(status, StatusCode::OK, "login: {session}");
    let token = session["data"]["access_token"]
        .as_str()
        .expect("token")
        .to_string();
    let (status, enrolled) = call(&app, Some(&token), "POST", "/mfa/enroll", Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "daftar: {enrolled}");
    let secret = enrolled["data"]["secret"]
        .as_str()
        .expect("rahasia")
        .to_string();
    let (status, confirmed) = call(
        &app,
        Some(&token),
        "POST",
        "/mfa/verify",
        Some(json!({ "code": totp(&secret) })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "konfirmasi: {confirmed}");

    let user_id: Uuid = tenant::scope(
        bypass(),
        sqlx::query_scalar("SELECT id FROM core_users WHERE email = $1")
            .bind(&fx.finance_email)
            .fetch_one(&fx.pool),
    )
    .await
    .expect("id pengguna");
    let max: i32 = tenant::scope(
        bypass(),
        sqlx::query_scalar(
            "SELECT login_max_failures_account FROM core_security_settings WHERE id = 1",
        )
        .fetch_one(&fx.pool),
    )
    .await
    .expect("ambang gagal");

    // Wrong guesses up to the threshold: every attempt is rejected as a wrong code.
    let challenge = challenge_of(&login(&app, &fx.finance_email).await.1);
    for attempt in 1..=max {
        let (status, wrong) = call(
            &app,
            None,
            "POST",
            "/mfa/verify",
            Some(json!({ "challenge": challenge, "code": "000000" })),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "tebakan {attempt}: {wrong}"
        );
    }

    // After the threshold, even the correct code is rejected until the lock period ends.
    let (status, locked) = call(
        &app,
        None,
        "POST",
        "/mfa/verify",
        Some(json!({ "challenge": challenge, "code": totp(&secret) })),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "terkunci: {locked}");
    assert_eq!(locked["error"]["code"], "LOGIN_LOCKED");

    // The lock is released (simulating the end of the lock period): the correct code is accepted
    // and the failure count is cleared.
    let key = format!("mfa:{user_id}");
    tenant::scope(
        bypass(),
        sqlx::query(
            "UPDATE core_login_attempts SET locked_until = NOW() - INTERVAL '1 second'
              WHERE key_kind = 'ACCOUNT' AND key_value = $1",
        )
        .bind(&key)
        .execute(&fx.pool),
    )
    .await
    .expect("lepas kunci");
    let (status, session) = call(
        &app,
        None,
        "POST",
        "/mfa/verify",
        Some(json!({ "challenge": challenge, "code": totp(&secret) })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "setelah kunci habis: {session}");
    let left: i64 = tenant::scope(
        bypass(),
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM core_login_attempts
              WHERE key_kind = 'ACCOUNT' AND key_value = $1",
        )
        .bind(&key)
        .fetch_one(&fx.pool),
    )
    .await
    .expect("sisa hitungan");
    assert_eq!(left, 0, "hitungan gagal MFA dibersihkan setelah berhasil");
}
