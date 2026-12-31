//! Atomic and idempotent bill payments, auto-debit
//! mandates, bill corrections, and expense claims reimbursed through payslips.
//!
//! The tests use a real database; skipped when `DATABASE_URL` is unavailable.

mod common;

use axum::{
    Json,
    extract::{Path, State},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::AppError;
use sqlx::PgPool;
use uuid::Uuid;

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

fn tenant_for(scope_id: Uuid) -> TenantContext {
    TenantContext {
        foundation_id: None,
        institution_id: Some(scope_id),
        bypass: false,
    }
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji billing dilewati: DATABASE_URL tidak di-set");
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
    // The wallet port (F3.02) must be registered as at server startup.
    mod_wallet::register_ports();
    Some((state, pool))
}

async fn insert_user(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_users (id, email, full_name, password_hash)
         VALUES ($1, $2, 'Penguji', 'x')",
    )
    .bind(id)
    .bind(format!("uji-{}@example.test", id.simple()))
    .execute(pool)
    .await
    .expect("pengguna uji");
    id
}

async fn insert_student(pool: &PgPool, scope_id: Uuid) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
         VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Uji', '2010-01-01')",
    )
    .bind(id)
    .bind(scope_id)
    .bind(format!("N{}", &id.simple().to_string()[..18]))
    .execute(pool)
    .await
    .expect("siswa uji");
    id
}

async fn insert_invoice(pool: &PgPool, scope_id: Uuid, student_id: Uuid, total: i64) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO mod_invoices
            (id, scope_type, scope_id, invoice_number, student_id, total_minor)
         VALUES ($1, 'INSTITUTION', $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(scope_id)
    .bind(format!("INV-{id}"))
    .bind(student_id)
    .bind(total)
    .execute(pool)
    .await
    .expect("tagihan uji");
    id
}

async fn cleanup_scope(pool: &PgPool, scope_id: Uuid) {
    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM mod_invoice_payments WHERE invoice_id IN (SELECT id FROM mod_invoices WHERE scope_id = $1)")
            .bind(scope_id)
            .execute(pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_invoice_adjustments WHERE invoice_id IN (SELECT id FROM mod_invoices WHERE scope_id = $1)")
            .bind(scope_id)
            .execute(pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_invoices WHERE scope_id = $1")
            .bind(scope_id)
            .execute(pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_students WHERE scope_id = $1")
            .bind(scope_id)
            .execute(pool)
            .await
            .ok();
    })
    .await;
}

/// 20 parallel payments whose total exactly settles the invoice.
#[tokio::test]
async fn pembayaran_paralel_melunasi_tanpa_selisih() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let user = insert_user(&pool).await;
    let invoice = tenant::scope(bypass(), async {
        let student = insert_student(&pool, scope).await;
        insert_invoice(&pool, scope, student, 100_000).await
    })
    .await;

    let mut tasks = Vec::new();
    for _ in 0..20 {
        let state = state.clone();
        let auth = auth_for(scope, user);
        tasks.push(tokio::spawn(async move {
            tenant::scope(
                tenant_for(scope),
                mod_invoicing::record_payment(&state, &auth, invoice, "CASH", 5_000),
            )
            .await
        }));
    }
    for task in tasks {
        task.await.expect("task pembayaran").expect("pembayaran");
    }

    let (paid, status): (i64, String) = tenant::scope(
        tenant_for(scope),
        sqlx::query_as("SELECT paid_minor, status FROM mod_invoices WHERE id = $1")
            .bind(invoice)
            .fetch_one(&pool),
    )
    .await
    .expect("tagihan akhir");
    let payments: i64 = tenant::scope(
        tenant_for(scope),
        sqlx::query_scalar("SELECT count(*) FROM mod_invoice_payments WHERE invoice_id = $1")
            .bind(invoice)
            .fetch_one(&pool),
    )
    .await
    .expect("jumlah pembayaran");
    assert_eq!(paid, 100_000);
    assert_eq!(status, "PAID");
    assert_eq!(payments, 20);

    cleanup_scope(&pool, scope).await;
}

/// The same idempotency key does not charge twice.
#[tokio::test]
async fn pembayaran_ulang_dengan_key_sama_tidak_menggandakan() {
    let Some((_state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let user = insert_user(&pool).await;
    let invoice = tenant::scope(bypass(), async {
        let student = insert_student(&pool, scope).await;
        insert_invoice(&pool, scope, student, 100_000).await
    })
    .await;
    let auth = auth_for(scope, user);

    let mut tx = tenant::scope(
        tenant_for(scope),
        edutren_core::db::begin_tenant_tx(&pool, None, Some(scope)),
    )
    .await
    .expect("transaksi");
    mod_invoicing::record_payment_in_tx(&mut tx, &auth, invoice, "CASH", 40_000, "key-uji-1", None)
        .await
        .expect("pembayaran pertama");
    tx.commit().await.expect("commit");

    let mut tx = tenant::scope(
        tenant_for(scope),
        edutren_core::db::begin_tenant_tx(&pool, None, Some(scope)),
    )
    .await
    .expect("transaksi ulang");
    let row = mod_invoicing::record_payment_in_tx(
        &mut tx,
        &auth,
        invoice,
        "CASH",
        40_000,
        "key-uji-1",
        None,
    )
    .await
    .expect("pembayaran ulang");
    tx.commit().await.expect("commit ulang");

    assert_eq!(row.paid_minor, 40_000);
    let payments: i64 = tenant::scope(
        tenant_for(scope),
        sqlx::query_scalar("SELECT count(*) FROM mod_invoice_payments WHERE invoice_id = $1")
            .bind(invoice)
            .fetch_one(&pool),
    )
    .await
    .expect("jumlah pembayaran");
    assert_eq!(payments, 1);

    cleanup_scope(&pool, scope).await;
}

async fn insert_wallet(pool: &PgPool, scope_id: Uuid, person_id: Uuid, balance: i64) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO mod_wallets (id, scope_type, scope_id, person_id, person_type, balance_minor)
         VALUES ($1, 'INSTITUTION', $2, $3, 'STUDENT', $4)",
    )
    .bind(id)
    .bind(scope_id)
    .bind(person_id)
    .bind(balance)
    .execute(pool)
    .await
    .expect("dompet uji");
    id
}

async fn insert_person(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_persons (id, nik, full_name, birth_date)
         VALUES ($1, $2, 'Wali Uji', '1980-01-01')",
    )
    .bind(id)
    .bind(format!("P{}", &id.simple().to_string()[..18]))
    .execute(pool)
    .await
    .expect("orang uji");
    id
}

/// Rejected without an auto-debit mandate; with a mandate the debit + payment
/// recording happen in one transaction.
#[tokio::test]
async fn auto_debit_wajib_mandat_dan_atomik() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let user = insert_user(&pool).await;
    let guardian = tenant::scope(bypass(), insert_person(&pool)).await;
    let (wallet, invoice) = tenant::scope(bypass(), async {
        // A pupil written before the workspace exists would get no profile.
        common::insert_school(&pool, scope).await;
        let student = insert_student(&pool, scope).await;
        let owner = insert_person(&pool).await;
        let invoice = insert_invoice(&pool, scope, student, 60_000).await;
        sqlx::query("UPDATE mod_invoices SET person_id = $1 WHERE id = $2")
            .bind(owner)
            .bind(invoice)
            .execute(&pool)
            .await
            .expect("pemilik tagihan");
        (insert_wallet(&pool, scope, owner, 100_000).await, invoice)
    })
    .await;
    let auth = auth_for(scope, user);

    let without = tenant::scope(
        tenant_for(scope),
        mod_wallet::auto_debit(
            State(state.clone()),
            auth.clone(),
            Path(wallet),
            Json(mod_wallet::AutoDebitRequest {
                invoice_id: invoice,
            }),
        ),
    )
    .await;
    assert!(
        matches!(&without, Err(AppError::Forbidden { code, .. }) if *code == "MANDATE_REQUIRED"),
        "tanpa mandat harus MANDATE_REQUIRED, dapat {without:?}"
    );

    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO mod_wallet_mandates
                (id, wallet_id, guardian_person_id, period_limit_minor)
             VALUES ($1, $2, $3, 200000)",
        )
        .bind(Uuid::now_v7())
        .bind(wallet)
        .bind(guardian)
        .execute(&pool)
        .await
        .expect("mandat uji");
    })
    .await;

    let _ = tenant::scope(
        tenant_for(scope),
        mod_wallet::auto_debit(
            State(state.clone()),
            auth.clone(),
            Path(wallet),
            Json(mod_wallet::AutoDebitRequest {
                invoice_id: invoice,
            }),
        ),
    )
    .await
    .expect("auto-debit dengan mandat");

    let balance: i64 = tenant::scope(
        tenant_for(scope),
        sqlx::query_scalar("SELECT balance_minor FROM mod_wallets WHERE id = $1")
            .bind(wallet)
            .fetch_one(&pool),
    )
    .await
    .expect("saldo");
    let (paid, status): (i64, String) = tenant::scope(
        tenant_for(scope),
        sqlx::query_as("SELECT paid_minor, status FROM mod_invoices WHERE id = $1")
            .bind(invoice)
            .fetch_one(&pool),
    )
    .await
    .expect("tagihan");
    assert_eq!(balance, 40_000);
    assert_eq!(paid, 60_000);
    assert_eq!(status, "PAID");

    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM mod_wallet_transactions WHERE wallet_id = $1")
            .bind(wallet)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_wallet_mandates WHERE wallet_id = $1")
            .bind(wallet)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_wallets WHERE id = $1")
            .bind(wallet)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM core_persons WHERE id = $1")
            .bind(guardian)
            .execute(&pool)
            .await
            .ok();
    })
    .await;
    cleanup_scope(&pool, scope).await;
}

/// An approved credit note reduces the payment and returns the
/// money to the wallet through a REVERSAL transaction.
#[tokio::test]
async fn credit_note_mengembalikan_dana_dan_mencatat_reversal() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let user = insert_user(&pool).await;
    let auth = auth_for(scope, user);
    let (wallet, invoice) = tenant::scope(bypass(), async {
        // A pupil written before the workspace exists would get no profile.
        common::insert_school(&pool, scope).await;
        let student = insert_student(&pool, scope).await;
        let invoice = insert_invoice(&pool, scope, student, 100_000).await;
        (insert_wallet(&pool, scope, student, 0).await, invoice)
    })
    .await;
    tenant::scope(
        tenant_for(scope),
        mod_invoicing::record_payment(&state, &auth, invoice, "CASH", 100_000),
    )
    .await
    .expect("pelunasan");

    let adjustment = tenant::scope(bypass(), async {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_invoice_adjustments
                (id, invoice_id, kind, amount_minor, reason, refund_wallet_id, requested_by_user_id)
             VALUES ($1, $2, 'CREDIT_NOTE', 40000, 'Koreksi uji', $3, $4)",
        )
        .bind(id)
        .bind(invoice)
        .bind(wallet)
        .bind(user)
        .execute(&pool)
        .await
        .expect("credit note uji");
        id
    })
    .await;

    let applied = tenant::scope(
        tenant_for(scope),
        mod_invoicing::apply_adjustment_decision(&state, &auth, adjustment, "APPROVED"),
    )
    .await
    .expect("terapkan credit note");
    assert!(applied);

    let (paid, status): (i64, String) = tenant::scope(
        tenant_for(scope),
        sqlx::query_as("SELECT paid_minor, status FROM mod_invoices WHERE id = $1")
            .bind(invoice)
            .fetch_one(&pool),
    )
    .await
    .expect("tagihan");
    let balance: i64 = tenant::scope(
        tenant_for(scope),
        sqlx::query_scalar("SELECT balance_minor FROM mod_wallets WHERE id = $1")
            .bind(wallet)
            .fetch_one(&pool),
    )
    .await
    .expect("saldo");
    let reversals: i64 = tenant::scope(
        tenant_for(scope),
        sqlx::query_scalar(
            "SELECT count(*) FROM mod_wallet_transactions
             WHERE wallet_id = $1 AND tx_type = 'REVERSAL'",
        )
        .bind(wallet)
        .fetch_one(&pool),
    )
    .await
    .expect("reversal");
    assert_eq!(paid, 60_000);
    assert_eq!(status, "PARTIAL");
    assert_eq!(balance, 40_000);
    assert_eq!(reversals, 1);

    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM mod_wallet_transactions WHERE wallet_id = $1")
            .bind(wallet)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_wallets WHERE id = $1")
            .bind(wallet)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_invoice_adjustments WHERE invoice_id = $1")
            .bind(invoice)
            .execute(&pool)
            .await
            .ok();
    })
    .await;
    cleanup_scope(&pool, scope).await;
}

/// Claims included in a payslip are marked and can no longer be paid manually.
#[tokio::test]
async fn klaim_masuk_slip_ditandai_dan_ditolak_dibayar_manual() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let user = insert_user(&pool).await;
    let auth = auth_for(scope, user);
    let (run, employee, claim, approval) = tenant::scope(bypass(), async {
        let run = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_payroll_runs (id, scope_type, scope_id, period)
             VALUES ($1, 'INSTITUTION', $2, TO_CHAR(NOW(), 'YYYY-MM'))",
        )
        .bind(run)
        .bind(scope)
        .execute(&pool)
        .await
        .expect("periode gaji");
        sqlx::query(
            "INSERT INTO mod_payroll_rate_configs
                (id, scope_type, scope_id, effective_from, source,
                 teaching_rate_minor, substitute_rate_minor,
                 bpjs_kesehatan_employee_bp, bpjs_kesehatan_employer_bp, bpjs_kesehatan_cap_minor,
                 bpjs_jht_employee_bp, bpjs_jht_employer_bp, bpjs_jp_employee_bp, bpjs_jp_employer_bp,
                 bpjs_jp_cap_minor, bpjs_jkk_employer_bp, bpjs_jkm_employer_bp)
             VALUES ($1, 'INSTITUTION', $2, '2026-01-01', 'uji',
                 50000, 75000, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .execute(&pool)
        .await
        .expect("tarif payroll uji");
        let employee = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_employees (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Pegawai Uji', '1990-01-01')",
        )
        .bind(employee)
        .bind(scope)
        .bind(format!("E{}", &employee.simple().to_string()[..18]))
        .execute(&pool)
        .await
        .expect("pegawai uji");
        let approval = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_approval_requests
                (id, scope_type, scope_id, module_code, entity_id, stage, status, requester_id)
             VALUES ($1, 'INSTITUTION', $2, 'expenses', $3, 'CLAIM', 'APPROVED', $4)",
        )
        .bind(approval)
        .bind(scope)
        .bind(employee)
        .bind(user)
        .execute(&pool)
        .await
        .expect("approval uji");
        let claim = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_expense_claims
                (id, scope_type, scope_id, employee_id, amount_minor, receipt_key, status, approval_id)
             VALUES ($1, 'INSTITUTION', $2, $3, 75000, 'nota-uji', 'APPROVED', $4)",
        )
        .bind(claim)
        .bind(scope)
        .bind(employee)
        .bind(approval)
        .execute(&pool)
        .await
        .expect("klaim uji");
        (run, employee, claim, approval)
    })
    .await;

    let _ = tenant::scope(
        tenant_for(scope),
        mod_payroll::create_payslip(
            State(state.clone()),
            auth.clone(),
            Path(run),
            Json(mod_payroll::PayslipRequest {
                employee_id: employee,
                base_minor: 1_000_000,
                teaching_hours: 0,
                substitute_hours: 0,
            }),
        ),
    )
    .await
    .expect("slip gaji");

    let (status, expenses): (String, i64) = tenant::scope(
        tenant_for(scope),
        sqlx::query_as(
            "SELECT c.status, p.expenses_minor
             FROM mod_expense_claims c JOIN mod_payslips p ON p.employee_id = c.employee_id
             WHERE c.id = $1",
        )
        .bind(claim)
        .fetch_one(&pool),
    )
    .await
    .expect("klaim setelah slip");
    assert_eq!(status, "REIMBURSED_IN_PAYROLL");
    assert_eq!(expenses, 75_000);

    let manual = tenant::scope(
        tenant_for(scope),
        mod_expenses::pay(State(state.clone()), auth.clone(), Path(claim)),
    )
    .await;
    assert!(
        matches!(&manual, Err(AppError::Conflict { code, .. }) if *code == "REIMBURSED_IN_PAYROLL"),
        "pembayaran manual harus ditolak, dapat {manual:?}"
    );

    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM mod_payslips WHERE employee_id = $1")
            .bind(employee)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_expense_claims WHERE id = $1")
            .bind(claim)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_approval_requests WHERE id = $1")
            .bind(approval)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_payroll_rate_configs WHERE scope_id = $1")
            .bind(scope)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_payroll_runs WHERE id = $1")
            .bind(run)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_employees WHERE id = $1")
            .bind(employee)
            .execute(&pool)
            .await
            .ok();
    })
    .await;
}

/// The credit note endpoint creates a `PENDING` adjustment with an
/// `INVOICE_ADJUSTMENT` approval request; once decided, the invoice is corrected.
#[tokio::test]
async fn credit_note_meminta_approval_lalu_mengoreksi_tagihan() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let requester = insert_user(&pool).await;
    let auth = auth_for(scope, requester);
    let invoice = tenant::scope(bypass(), async {
        let student = insert_student(&pool, scope).await;
        insert_invoice(&pool, scope, student, 100_000).await
    })
    .await;
    tenant::scope(
        tenant_for(scope),
        mod_invoicing::record_payment(&state, &auth, invoice, "CASH", 100_000),
    )
    .await
    .expect("pelunasan");

    let response = tenant::scope(
        tenant_for(scope),
        mod_invoicing::credit_note(
            State(state.clone()),
            auth.clone(),
            Path(invoice),
            Json(mod_invoicing::CreditNoteRequest {
                amount_minor: 40_000,
                reason: "Koreksi uji".to_string(),
                refund_wallet_id: None,
            }),
        ),
    )
    .await
    .expect("permintaan credit note");
    let adjustment: Uuid = response.0.data["adjustment_id"]
        .as_str()
        .expect("adjustment_id")
        .parse()
        .expect("uuid");

    let (status, approval_id): (String, Option<Uuid>) = tenant::scope(
        tenant_for(scope),
        sqlx::query_as("SELECT status, approval_id FROM mod_invoice_adjustments WHERE id = $1")
            .bind(adjustment)
            .fetch_one(&pool),
    )
    .await
    .expect("penyesuaian");
    assert_eq!(status, "PENDING");
    let approval_id = approval_id.expect("approval_id terisi");

    let (module, category): (String, String) = tenant::scope(
        tenant_for(scope),
        sqlx::query_as(
            "SELECT r.module_code, c.code FROM mod_approval_requests r
             JOIN mod_approval_categories c ON c.id = r.category_id
             WHERE r.id = $1",
        )
        .bind(approval_id)
        .fetch_one(&pool),
    )
    .await
    .expect("approval");
    assert_eq!(module, "invoicing");
    assert_eq!(category, "INVOICE_ADJUSTMENT");

    let approver = insert_user(&pool).await;
    let approver_auth = auth_for(scope, approver);
    tenant::scope(
        tenant_for(scope),
        mod_approvals::decide_request(&state, &approver_auth, approval_id, "APPROVED", None),
    )
    .await
    .expect("keputusan approval");
    let applied = tenant::scope(
        tenant_for(scope),
        mod_invoicing::apply_adjustment_decision(&state, &approver_auth, adjustment, "APPROVED"),
    )
    .await
    .expect("terapkan penyesuaian");
    assert!(applied);

    let paid: i64 = tenant::scope(
        tenant_for(scope),
        sqlx::query_scalar("SELECT paid_minor FROM mod_invoices WHERE id = $1")
            .bind(invoice)
            .fetch_one(&pool),
    )
    .await
    .expect("tagihan");
    assert_eq!(paid, 60_000);

    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM core_integration_outbox WHERE payload->>'entity_id' = $1")
            .bind(approval_id.to_string())
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_approval_requests WHERE id = $1")
            .bind(approval_id)
            .execute(&pool)
            .await
            .ok();
        sqlx::query(
            "DELETE FROM mod_approval_steps WHERE category_id IN
                 (SELECT id FROM mod_approval_categories WHERE scope_id = $1)",
        )
        .bind(scope)
        .execute(&pool)
        .await
        .ok();
        sqlx::query("DELETE FROM mod_approval_categories WHERE scope_id = $1")
            .bind(scope)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_invoice_adjustments WHERE id = $1")
            .bind(adjustment)
            .execute(&pool)
            .await
            .ok();
    })
    .await;
    cleanup_scope(&pool, scope).await;
}
