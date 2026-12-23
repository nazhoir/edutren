//! DB-locked scheduler, notification service, and core jobs.
//!
//! The tests use a real database; skipped when `DATABASE_URL` is not set.

mod common;

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use chrono::{DateTime, Duration, Utc};
use edutren_core::config::AppConfig;
use edutren_core::db::{begin_tenant_tx, create_pg_pool};
use edutren_core::middleware::{AuthContext, ClientPlatform};
use edutren_core::notifications::{self, NotifyEvent};
use edutren_core::registry::ScopeType;
use edutren_core::scheduler::{self, JobDefinition, JobFuture, jobs};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use sqlx::PgPool;
use uuid::Uuid;

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

fn auth_for(scope_id: Uuid, user_id: Uuid) -> AuthContext {
    AuthContext {
        user_id,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(scope_id),
        role_code: Some("INSTITUTION_ADMIN".to_string()),
        permissions: None,
        is_superadmin: false,
        token_version: 0,
        client_platform: ClientPlatform::Web,
        brand_app_id: None,
        client_ip: None,
        user_agent: None,
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji scheduler dilewati: DATABASE_URL tidak di-set");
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
    state.modules.sync_catalog().await.expect("sinkron katalog");
    Some((state, pool))
}

async fn insert_workspace(pool: &PgPool) -> (Uuid, Uuid, Uuid) {
    let scope_id = Uuid::now_v7();
    let user_id = Uuid::now_v7();
    let student_id = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions
                (id, governance_mode, category, sub_type, code, name, timezone)
             VALUES ($1, 'STANDALONE', 'FORMAL', 'SMA', $2, 'SMA Uji Scheduler', 'Asia/Jakarta')",
        )
        .bind(scope_id)
        .bind(format!("SMA-SC-{}", &scope_id.simple().to_string()[16..32]))
        .execute(pool)
        .await
        .expect("lembaga uji");
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Admin Uji Scheduler', 'x')",
        )
        .bind(user_id)
        .bind(format!("scheduler-{user_id}@uji.local"))
        .execute(pool)
        .await
        .expect("pengguna uji");
        sqlx::query(
            "INSERT INTO mod_students
                (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Uji', '2010-01-01')",
        )
        .bind(student_id)
        .bind(scope_id)
        .bind(format!("NIK-{}", &student_id.simple().to_string()[16..32]))
        .execute(pool)
        .await
        .expect("siswa uji");
    })
    .await;
    (scope_id, user_id, student_id)
}

async fn cleanup(pool: &PgPool, scope_id: Uuid, user_id: Uuid, student_id: Uuid) {
    tenant::scope(bypass(), async {
        for table in [
            "mod_asset_depreciations",
            "mod_invoice_payments",
            "mod_invoice_ledgers",
            "mod_invoices",
            "mod_assets",
            "mod_wallets",
            "core_notification_preferences",
            "core_push_tokens",
            "core_notifications",
        ] {
            // `core_scheduled_jobs`/`core_job_runs` are global; every test deletes
            // its own rows so it does not touch operator-owned jobs.
            let sql = if table.starts_with("core_notification") || table == "core_push_tokens" {
                format!("DELETE FROM {table} WHERE scope_id = $1")
            } else if table == "mod_invoice_payments" {
                "DELETE FROM mod_invoice_payments WHERE invoice_id IN
                    (SELECT id FROM mod_invoices WHERE scope_id = $1)"
                    .to_string()
            } else if table == "mod_invoice_ledgers" {
                "DELETE FROM mod_invoice_ledgers WHERE invoice_id IN
                    (SELECT id FROM mod_invoices WHERE scope_id = $1)"
                    .to_string()
            } else if table == "mod_asset_depreciations" {
                "DELETE FROM mod_asset_depreciations WHERE asset_id IN
                    (SELECT id FROM mod_assets WHERE scope_id = $1)"
                    .to_string()
            } else {
                format!("DELETE FROM {table} WHERE scope_id = $1")
            };
            let _ = sqlx::query(&sql).bind(scope_id).execute(pool).await;
        }
        let _ = sqlx::query("DELETE FROM mod_students WHERE id = $1")
            .bind(student_id)
            .execute(pool)
            .await;
    })
    .await;
    let _ = sqlx::query("DELETE FROM core_institutions WHERE id = $1")
        .bind(scope_id)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM core_users WHERE id = $1")
        .bind(user_id)
        .execute(pool)
        .await;
}

fn fixed_now() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-12-15T03:00:00Z")
        .unwrap()
        .with_timezone(&Utc)
}

/// The job/lock/queue tables are shared state; tests that write them run one at a time
/// in this file so they do not interfere with each other in parallel.
static CATALOG_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn scheduler_runs_a_due_job_only_once_and_records_it() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some((state, pool)) = setup().await else {
        return;
    };
    let runs = Arc::new(AtomicUsize::new(0));
    let counter = runs.clone();
    state
        .jobs
        .register(JobDefinition {
            code: "test.echo",
            name: "Echo uji",
            module_code: None,
            cron: "0 0 1 1 *",
            handler: Arc::new(move |_state| {
                let counter = counter.clone();
                let future: JobFuture = Box::pin(async move {
                    counter.fetch_add(1, Ordering::SeqCst);
                    Ok(1)
                });
                future
            }),
        })
        .await;
    // Leftovers from earlier tests are deleted first; `code` is unique.
    let _ = sqlx::query("DELETE FROM core_scheduled_jobs WHERE code = 'test.echo'")
        .execute(&pool)
        .await;
    let now = fixed_now();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_scheduled_jobs (id, code, name, cron, next_run_at)
             VALUES ($1, 'test.echo', 'Echo uji', '0 0 1 1 *', $2)",
        )
        .bind(Uuid::now_v7())
        .bind(now - Duration::minutes(1))
        .execute(&pool)
        .await
        .expect("job uji");
    })
    .await;

    let (first, second) = tokio::join!(scheduler::tick(&state, now), scheduler::tick(&state, now));
    let executed =
        usize::from(first.expect("tick pertama")) + usize::from(second.expect("tick kedua"));
    assert_eq!(
        executed, 1,
        "dua instance tidak boleh menjalankan job yang sama"
    );
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    let run_rows: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core_job_runs r
         JOIN core_scheduled_jobs j ON j.id = r.job_id
         WHERE j.code = 'test.echo' AND r.status = 'SUCCEEDED'",
    )
    .fetch_one(&pool)
    .await
    .expect("log job");
    assert_eq!(run_rows, 1);
    let (locked, next_run): (Option<String>, DateTime<Utc>) = sqlx::query_as(
        "SELECT locked_by, next_run_at FROM core_scheduled_jobs WHERE code = 'test.echo'",
    )
    .fetch_one(&pool)
    .await
    .expect("job terjadwal");
    assert!(locked.is_none(), "kunci harus dilepas setelah selesai");
    assert!(next_run > now, "jadwal berikutnya harus di masa depan");

    tenant::scope(bypass(), async {
        sqlx::query(
            "DELETE FROM core_job_runs WHERE job_id IN
                     (SELECT id FROM core_scheduled_jobs WHERE code = 'test.echo')",
        )
        .execute(&pool)
        .await
        .expect("hapus log uji");
        sqlx::query("DELETE FROM core_scheduled_jobs WHERE code = 'test.echo'")
            .execute(&pool)
            .await
            .expect("hapus job uji");
    })
    .await;
}

#[tokio::test]
async fn failure_is_recorded_and_retried_with_backoff() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some((state, pool)) = setup().await else {
        return;
    };
    state
        .jobs
        .register(JobDefinition {
            code: "test.fail",
            name: "Gagal uji",
            module_code: None,
            cron: "0 0 1 1 *",
            handler: Arc::new(|_state| {
                let future: JobFuture =
                    Box::pin(
                        async move { Err(edutren_shared::AppError::Internal("gagal uji".into())) },
                    );
                future
            }),
        })
        .await;
    // Leftovers from earlier tests are deleted first; `code` is unique.
    let _ = sqlx::query("DELETE FROM core_scheduled_jobs WHERE code = 'test.fail'")
        .execute(&pool)
        .await;
    let now = fixed_now();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_scheduled_jobs (id, code, name, cron, next_run_at)
             VALUES ($1, 'test.fail', 'Gagal uji', '0 0 1 1 *', $2)",
        )
        .bind(Uuid::now_v7())
        .bind(now - Duration::minutes(1))
        .execute(&pool)
        .await
        .expect("job uji");
    })
    .await;

    assert!(scheduler::tick(&state, now).await.expect("tick"));
    let (status, attempts, next_run, error): (String, i32, DateTime<Utc>, Option<String>) =
        sqlx::query_as(
            "SELECT last_status, attempts, next_run_at, last_error
             FROM core_scheduled_jobs WHERE code = 'test.fail'",
        )
        .fetch_one(&pool)
        .await
        .expect("job gagal");
    assert_eq!(status, "FAILED");
    assert_eq!(attempts, 1);
    assert!(next_run > now && next_run <= now + Duration::minutes(5));
    assert!(error.unwrap_or_default().contains("gagal uji"));
    let run_status: String = sqlx::query_scalar(
        "SELECT r.status FROM core_job_runs r
         JOIN core_scheduled_jobs j ON j.id = r.job_id
         WHERE j.code = 'test.fail' ORDER BY r.started_at DESC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .expect("log gagal");
    assert_eq!(run_status, "FAILED");

    tenant::scope(bypass(), async {
        sqlx::query(
            "DELETE FROM core_job_runs WHERE job_id IN
                     (SELECT id FROM core_scheduled_jobs WHERE code = 'test.fail')",
        )
        .execute(&pool)
        .await
        .expect("hapus log uji");
        sqlx::query("DELETE FROM core_scheduled_jobs WHERE code = 'test.fail'")
            .execute(&pool)
            .await
            .expect("hapus job uji");
    })
    .await;
}

#[tokio::test]
async fn notification_preferences_gate_email_delivery() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope_id, user_id, student_id) = insert_workspace(&pool).await;

    let mut tx = begin_tenant_tx(&pool, None, Some(scope_id))
        .await
        .expect("tx");
    sqlx::query(
        "INSERT INTO core_notification_preferences
            (id, user_id, scope_type, scope_id, channel, enabled)
         VALUES ($1, $2, 'INSTITUTION', $3, 'EMAIL', FALSE)",
    )
    .bind(Uuid::now_v7())
    .bind(user_id)
    .bind(scope_id)
    .execute(&mut *tx)
    .await
    .expect("preferensi email mati");

    let mut vars = serde_json::Map::new();
    vars.insert("stage".into(), serde_json::json!("REVIEW"));
    vars.insert("module".into(), serde_json::json!("expenses"));
    let first = notifications::publish(
        &state,
        &mut tx,
        NotifyEvent {
            scope_type: ScopeType::Institution,
            scope_id,
            user_id: Some(user_id),
            role_code: None,
            audience: "admin",
            kind: "INFO",
            event_code: "approval.request.decided",
            link: Some("/approvals/1"),
            dedupe_key: Some("uji-pref-1"),
            vars: vars.clone(),
        },
    )
    .await
    .expect("notifikasi pertama")
    .expect("notifikasi tersimpan");
    let queued: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core_integration_outbox
         WHERE target = 'notifications' AND payload->>'notification_id' = $1",
    )
    .bind(first.to_string())
    .fetch_one(&mut *tx)
    .await
    .expect("antrean email");
    assert_eq!(queued, 0, "email dimatikan oleh preferensi");

    // Preference turned on: the email goes into the outbox queue.
    sqlx::query(
        "UPDATE core_notification_preferences SET enabled = TRUE
         WHERE user_id = $1 AND scope_id = $2 AND channel = 'EMAIL'",
    )
    .bind(user_id)
    .bind(scope_id)
    .execute(&mut *tx)
    .await
    .expect("preferensi email hidup");
    let second = notifications::publish(
        &state,
        &mut tx,
        NotifyEvent {
            scope_type: ScopeType::Institution,
            scope_id,
            user_id: Some(user_id),
            role_code: None,
            audience: "admin",
            kind: "INFO",
            event_code: "approval.request.decided",
            link: Some("/approvals/2"),
            dedupe_key: Some("uji-pref-2"),
            vars,
        },
    )
    .await
    .expect("notifikasi kedua")
    .expect("notifikasi tersimpan");
    let queued: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core_integration_outbox
         WHERE target = 'notifications' AND payload->>'notification_id' = $1",
    )
    .bind(second.to_string())
    .fetch_one(&mut *tx)
    .await
    .expect("antrean email kedua");
    assert_eq!(queued, 1, "email aktif masuk antrean outbox");

    // Dedupe: the same key does not write twice.
    let duplicate = notifications::publish(
        &state,
        &mut tx,
        NotifyEvent {
            scope_type: ScopeType::Institution,
            scope_id,
            user_id: Some(user_id),
            role_code: None,
            audience: "admin",
            kind: "INFO",
            event_code: "approval.request.decided",
            link: Some("/approvals/2"),
            dedupe_key: Some("uji-pref-2"),
            vars: serde_json::Map::new(),
        },
    )
    .await
    .expect("publikasi duplikat");
    assert!(duplicate.is_none());
    tx.commit().await.expect("commit notifikasi");

    tenant::scope(bypass(), async {
        let _ = sqlx::query(
            "DELETE FROM core_integration_outbox WHERE target = 'notifications'
             AND payload->>'notification_id' IN
                 (SELECT id::text FROM core_notifications WHERE scope_id = $1)",
        )
        .bind(scope_id)
        .execute(&pool)
        .await;
    })
    .await;
    cleanup(&pool, scope_id, user_id, student_id).await;
}

#[tokio::test]
async fn core_jobs_act_on_their_due_data() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope_id, user_id, student_id) = insert_workspace(&pool).await;
    let now = fixed_now();
    let today = jobs::local_date(now);
    let invoice_id = Uuid::now_v7();
    let wallet_id = Uuid::now_v7();
    let asset_id = Uuid::now_v7();

    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO mod_invoices
                (id, scope_type, scope_id, invoice_number, student_id, total_minor, due_date)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, 10_000, $5)",
        )
        .bind(invoice_id)
        .bind(scope_id)
        .bind(format!("INV-{}", &invoice_id.simple().to_string()[16..32]))
        .bind(student_id)
        .bind(today + Duration::days(2))
        .execute(&pool)
        .await
        .expect("tagihan uji");
        // The full payment is already recorded, but the bill status lagged behind.
        sqlx::query(
            "INSERT INTO mod_invoice_payments
                (id, invoice_id, amount_minor, channel, idempotency_key, paid_by_user_id, paid_at,
                 receipt_number)
             VALUES ($1, $2, 10_000, 'CASH', $3, $4, $5, 'KW/UJI/1')",
        )
        .bind(Uuid::now_v7())
        .bind(invoice_id)
        .bind(format!("pay-{}", invoice_id.simple()))
        .bind(user_id)
        .bind(now - Duration::hours(1))
        .execute(&pool)
        .await
        .expect("pembayaran uji");
        sqlx::query(
            "INSERT INTO mod_wallets
                (id, scope_type, scope_id, person_id, person_type, balance_minor,
                 spent_today_minor, spending_date)
             VALUES ($1, 'INSTITUTION', $2, $3, 'STUDENT', 5000, 500, $4)",
        )
        .bind(wallet_id)
        .bind(scope_id)
        .bind(student_id)
        .bind(today - Duration::days(1))
        .execute(&pool)
        .await
        .expect("dompet uji");
        sqlx::query(
            "INSERT INTO mod_assets
                (id, scope_type, scope_id, asset_code, name, purchase_minor,
                 useful_life_months, acquired_at)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Laptop Uji', 1_200_000, 12, $4)",
        )
        .bind(asset_id)
        .bind(scope_id)
        .bind(format!("AST-{}", &asset_id.simple().to_string()[16..32]))
        .bind(today - Duration::days(90))
        .execute(&pool)
        .await
        .expect("aset uji");
        sqlx::query(
            "INSERT INTO core_idempotency_keys
                (id, user_id, idem_key, method, path, request_hash, created_at)
             VALUES ($1, $2, 'kunci-lama', 'POST', '/uji', 'hash', $3 - INTERVAL '2 days')",
        )
        .bind(Uuid::now_v7())
        .bind(user_id)
        .bind(now)
        .execute(&pool)
        .await
        .expect("kunci idempotensi uji");
    })
    .await;

    // Reminder: one notification, then idempotent on the same day.
    let created = jobs::invoicing_due_reminders(&state, now)
        .await
        .expect("pengingat");
    assert!(created >= 1);
    let reminded: bool = tenant::scope(
        bypass(),
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM core_notifications
         WHERE scope_id = $1 AND event_code = 'invoicing.due_reminder'
           AND payload->>'invoice_id' = $2)",
        )
        .bind(scope_id)
        .bind(invoice_id.to_string())
        .fetch_one(&pool),
    )
    .await
    .expect("pengingat tagihan uji");
    assert!(reminded, "tagihan uji harus mendapat pengingat");
    let again = jobs::invoicing_due_reminders(&state, now)
        .await
        .expect("pengingat ulang");
    assert_eq!(again, 0, "dedupe mencegah pengingat ganda");

    // Reconciliation: the invoice status returns to PAID from the payment records.
    let fixed = jobs::invoicing_reconcile(&state, now)
        .await
        .expect("rekonsiliasi");
    assert!(fixed >= 1);
    let (status, paid): (String, i64) = tenant::scope(
        bypass(),
        sqlx::query_as("SELECT status, paid_minor FROM mod_invoices WHERE id = $1")
            .bind(invoice_id)
            .fetch_one(&pool),
    )
    .await
    .expect("tagihan setelah rekonsiliasi");
    assert_eq!(status, "PAID");
    assert_eq!(paid, 10_000);

    // Verifikasi penghitung dompet basi.
    let stale = jobs::wallet_daily_reset(&state, now)
        .await
        .expect("verifikasi dompet");
    assert!(stale >= 1);

    // Depreciation of the previous month, idempotent.
    jobs::assets_depreciation(&state, now)
        .await
        .expect("penyusutan");
    jobs::assets_depreciation(&state, now)
        .await
        .expect("penyusutan ulang");
    let rows: Vec<(i64, i64)> = tenant::scope(bypass(), sqlx::query_as(
        "SELECT amount_minor, count(*) OVER () FROM mod_asset_depreciations WHERE asset_id = $1",
    )
    .bind(asset_id)
    .fetch_all(&pool))
    .await
    .expect("nilai penyusutan");
    assert_eq!(rows.len(), 1, "periode yang sama tidak dicatat dua kali");
    assert_eq!(rows[0].0, 100_000);

    // Cleanup of old idempotency keys.
    let removed = jobs::idempotency_cleanup(&state, now)
        .await
        .expect("pembersihan");
    assert!(removed >= 1);
    let left: i64 = tenant::scope(bypass(), sqlx::query_scalar(
        "SELECT count(*) FROM core_idempotency_keys WHERE user_id = $1 AND idem_key = 'kunci-lama'",
    )
    .bind(user_id)
    .fetch_one(&pool))
    .await
    .expect("sisa kunci");
    assert_eq!(left, 0);

    tenant::scope(bypass(), async {
        let _ = sqlx::query(
            "DELETE FROM core_integration_outbox WHERE target = 'notifications'
             AND payload->>'notification_id' IN
                 (SELECT id::text FROM core_notifications WHERE scope_id = $1)",
        )
        .bind(scope_id)
        .execute(&pool)
        .await;
    })
    .await;
    cleanup(&pool, scope_id, user_id, student_id).await;
}

#[tokio::test]
async fn approval_notifies_approver_and_requester() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope_id, approver_id, student_id) = insert_workspace(&pool).await;
    let requester_id = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Pemohon Uji', 'x')",
        )
        .bind(requester_id)
        .bind(format!("requester-{requester_id}@uji.local"))
        .execute(&pool)
        .await
        .expect("pemohon uji");
    })
    .await;
    let requester = auth_for(scope_id, requester_id);
    let approver = auth_for(scope_id, approver_id);
    let entity_id = Uuid::now_v7();

    let request_id = mod_approvals::issue_request_with_category(
        &state, &requester, "expenses", entity_id, "REVIEW", None, None,
    )
    .await
    .expect("permintaan approval");
    let for_approver: i64 = tenant::scope(
        bypass(),
        sqlx::query_scalar(
            "SELECT count(*) FROM core_notifications
         WHERE scope_id = $1 AND event_code = 'approval.request.created'
           AND role_code = 'INSTITUTION_ADMIN'",
        )
        .bind(scope_id)
        .fetch_one(&pool),
    )
    .await
    .expect("notifikasi approver");
    assert_eq!(for_approver, 1);

    // In production the approve endpoint runs under the approver's `tenant_scope`.
    tenant::scope(
        TenantContext {
            foundation_id: None,
            institution_id: Some(scope_id),
            bypass: false,
        },
        mod_approvals::decide_request(&state, &approver, request_id, "APPROVED", None),
    )
    .await
    .expect("keputusan approval");
    let for_requester: i64 = tenant::scope(
        bypass(),
        sqlx::query_scalar(
            "SELECT count(*) FROM core_notifications
         WHERE scope_id = $1 AND event_code = 'approval.request.decided'
           AND user_id = $2",
        )
        .bind(scope_id)
        .bind(requester_id)
        .fetch_one(&pool),
    )
    .await
    .expect("notifikasi pemohon");
    assert_eq!(for_requester, 1);

    tenant::scope(bypass(), async {
        let _ = sqlx::query(
            "DELETE FROM core_integration_outbox WHERE target = 'notifications'
             AND payload->>'notification_id' IN
                 (SELECT id::text FROM core_notifications WHERE scope_id = $1)",
        )
        .bind(scope_id)
        .execute(&pool)
        .await;
        let _ = sqlx::query("DELETE FROM mod_approval_requests WHERE id = $1")
            .bind(request_id)
            .execute(&pool)
            .await;
    })
    .await;
    cleanup(&pool, scope_id, approver_id, student_id).await;
    let _ = sqlx::query("DELETE FROM core_users WHERE id = $1")
        .bind(requester_id)
        .execute(&pool)
        .await;
}
