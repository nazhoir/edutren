//! Automatic journals, foundation parent bills, the payment gateway adapter,
//! and POS pricing/voids.
//!
//! The tests use a real database; skipped when `DATABASE_URL` is unavailable.

mod common;

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, Request, StatusCode},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform};
use edutren_core::scheduler::jobs;
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::AppError;
use ring::hmac;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

fn auth_for(scope_id: Uuid, user_id: Uuid, role: &str) -> AuthContext {
    AuthContext {
        user_id,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(scope_id),
        role_code: Some(role.to_string()),
        permissions: None,
        is_superadmin: false,
        token_version: 0,
        client_platform: ClientPlatform::Web,
        brand_app_id: None,
        client_ip: None,
        user_agent: None,
    }
}

fn foundation_auth(foundation_id: Uuid, user_id: Uuid) -> AuthContext {
    AuthContext {
        user_id,
        ctx_type: None,
        ctx_id: None,
        foundation_id: Some(foundation_id),
        institution_id: None,
        role_code: Some("FOUNDATION_ADMIN".to_string()),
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

fn foundation_tenant(foundation_id: Uuid) -> TenantContext {
    TenantContext {
        foundation_id: Some(foundation_id),
        institution_id: None,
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
        eprintln!("uji wp102 dilewati: DATABASE_URL tidak di-set");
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
    Some((state, pool))
}

async fn insert_user(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_users (id, email, full_name, password_hash)
         VALUES ($1, $2, 'Penguji', 'x')",
    )
    .bind(id)
    .bind(format!("wp102-{}@example.test", id.simple()))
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

/// Accounts + minimal mappings for automatic journals in one workspace.
async fn seed_accounts(
    pool: &PgPool,
    scope_type: &str,
    scope_id: Uuid,
    keys: &[(&str, &str)],
) -> Vec<(String, Uuid)> {
    let mut accounts = Vec::new();
    for (key, code) in keys {
        let id = Uuid::now_v7();
        tenant::scope(
            bypass(),
            sqlx::query(
                "INSERT INTO mod_accounts (id, scope_type, scope_id, code, name, category)
             VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(id)
            .bind(scope_type)
            .bind(scope_id)
            .bind(format!("{code}-{}", &id.simple().to_string()[..6]))
            .bind(code)
            .bind(if key.contains("REVENUE") {
                "REVENUE"
            } else if *key == "EXPENSE" || *key == "SALARY_EXPENSE" {
                "EXPENSE"
            } else if *key == "CASH" {
                "ASSET"
            } else {
                "LIABILITY"
            })
            .execute(pool),
        )
        .await
        .expect("akun uji");
        tenant::scope(
            bypass(),
            sqlx::query(
                "INSERT INTO mod_journal_account_mappings
                    (id, scope_type, scope_id, mapping_key, account_id)
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(Uuid::now_v7())
            .bind(scope_type)
            .bind(scope_id)
            .bind(key)
            .bind(id)
            .execute(pool),
        )
        .await
        .expect("pemetaan akun");
        accounts.push((key.to_string(), id));
    }
    accounts
}

async fn journal_totals(pool: &PgPool, journal_id: Uuid) -> (i64, i64) {
    tenant::scope(
        bypass(),
        sqlx::query_as(
            "SELECT COALESCE(SUM(debit_minor), 0)::int8, COALESCE(SUM(credit_minor), 0)::int8
             FROM mod_journal_lines WHERE journal_id = $1",
        )
        .bind(journal_id)
        .fetch_one(pool),
    )
    .await
    .expect("total jurnal")
}

/// One source produces exactly one balanced journal; reversing creates a
/// reversing journal and marks the original REVERSED.
#[tokio::test]
async fn jurnal_otomatis_idempoten_dan_balik() {
    let Some((_state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    seed_accounts(
        &pool,
        "INSTITUTION",
        scope,
        &[("CASH", "KAS"), ("REVENUE", "PENDAPATAN")],
    )
    .await;

    let source_id = Uuid::now_v7();
    let lines = [
        edutren_shared::journal::JournalEntryLine {
            mapping_key: "CASH",
            debit_minor: 120_000,
            credit_minor: 0,
        },
        edutren_shared::journal::JournalEntryLine {
            mapping_key: "REVENUE",
            debit_minor: 0,
            credit_minor: 120_000,
        },
    ];
    let mut tx = tenant::scope(
        tenant_for(scope),
        edutren_core::db::begin_tenant_tx(&pool, None, Some(scope)),
    )
    .await
    .expect("transaksi");
    let first = edutren_shared::journal::post_journal_in_tx(
        &mut tx,
        "INSTITUTION",
        scope,
        "uji_sumber",
        source_id,
        "Jurnal uji",
        &lines,
    )
    .await
    .expect("jurnal pertama")
    .expect("jurnal terbentuk");
    let again = edutren_shared::journal::post_journal_in_tx(
        &mut tx,
        "INSTITUTION",
        scope,
        "uji_sumber",
        source_id,
        "Jurnal uji ulang",
        &lines,
    )
    .await
    .expect("jurnal ulang");
    assert_eq!(
        again,
        Some(first),
        "sumber sama harus mengembalikan jurnal yang sama"
    );
    let missing = edutren_shared::journal::post_journal_in_tx(
        &mut tx,
        "INSTITUTION",
        scope,
        "uji_sumber",
        Uuid::now_v7(),
        "Tanpa pemetaan",
        &[
            edutren_shared::journal::JournalEntryLine {
                mapping_key: "CASH",
                debit_minor: 10_000,
                credit_minor: 0,
            },
            edutren_shared::journal::JournalEntryLine {
                mapping_key: "TAX_PAYABLE",
                debit_minor: 0,
                credit_minor: 10_000,
            },
        ],
    )
    .await
    .expect("tanpa pemetaan dilewati");
    assert!(missing.is_none(), "pemetaan belum lengkap harus Ok(None)");
    tx.commit().await.expect("commit");

    let count: i64 = tenant::scope(
        tenant_for(scope),
        sqlx::query_scalar("SELECT count(*) FROM mod_journals WHERE scope_id = $1")
            .bind(scope)
            .fetch_one(&pool),
    )
    .await
    .expect("jumlah jurnal");
    assert_eq!(count, 1);
    assert_eq!(journal_totals(&pool, first).await, (120_000, 120_000));

    let mut tx = tenant::scope(
        tenant_for(scope),
        edutren_core::db::begin_tenant_tx(&pool, None, Some(scope)),
    )
    .await
    .expect("transaksi balik");
    let reversal = edutren_shared::journal::reverse_source_journal_in_tx(
        &mut tx,
        "INSTITUTION",
        scope,
        "uji_sumber",
        source_id,
        "Pembalikan jurnal uji",
    )
    .await
    .expect("jurnal balik")
    .expect("jurnal balik terbentuk");
    let second = edutren_shared::journal::reverse_source_journal_in_tx(
        &mut tx,
        "INSTITUTION",
        scope,
        "uji_sumber",
        source_id,
        "Pembalikan ganda",
    )
    .await
    .expect("balik ganda");
    assert!(second.is_none(), "jurnal tidak dapat dibalik dua kali");
    tx.commit().await.expect("commit balik");

    let status: String = tenant::scope(
        tenant_for(scope),
        sqlx::query_scalar("SELECT status FROM mod_journals WHERE id = $1")
            .bind(first)
            .fetch_one(&pool),
    )
    .await
    .expect("status jurnal");
    assert_eq!(status, "REVERSED");
    assert_eq!(journal_totals(&pool, reversal).await, (120_000, 120_000));
}

/// A foundation parent bill is split into child bills per unit; the parent
/// payment is idempotent and journals each unit's share.
#[tokio::test]
async fn tagihan_induk_terpecah_dan_idempoten() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let foundation = Uuid::now_v7();
    let institution_a = Uuid::now_v7();
    let institution_b = Uuid::now_v7();
    let user = insert_user(&pool).await;
    let tenant_institution_a = Uuid::now_v7();
    let tenant_institution_b = Uuid::now_v7();

    let student = tenant::scope(bypass(), async {
        sqlx::query("INSERT INTO core_foundations (id, code, name) VALUES ($1, $2, 'Yayasan Uji')")
            .bind(foundation)
            .bind(format!("YYS-{}", &foundation.simple().to_string()[..10]))
            .execute(&pool)
            .await
            .expect("yayasan uji");
        for (id, code) in [(institution_a, "A"), (institution_b, "B")] {
            sqlx::query(
                "INSERT INTO core_institutions
                     (id, foundation_id, governance_mode, category, code, name)
                 VALUES ($1, $2, 'MANAGED', 'FORMAL', $3, 'Lembaga Uji')",
            )
            .bind(id)
            .bind(foundation)
            .bind(format!("{code}-{}", &id.simple().to_string()[..10]))
            .execute(&pool)
            .await
            .expect("lembaga uji");
        }
        let student = insert_student(&pool, institution_a).await;
        seed_accounts(
            &pool,
            "INSTITUTION",
            institution_a,
            &[("CASH", "KAS"), ("REVENUE", "PENDAPATAN")],
        )
        .await;
        seed_accounts(
            &pool,
            "INSTITUTION",
            institution_b,
            &[("CASH", "KAS"), ("REVENUE", "PENDAPATAN")],
        )
        .await;
        student
    })
    .await;

    let auth = foundation_auth(foundation, user);
    let created = tenant::scope(
        foundation_tenant(foundation),
        mod_invoicing::parent::create_parent_invoice(
            State(state.clone()),
            auth.clone(),
            Json(mod_invoicing::parent::ParentInvoiceRequest {
                student_id: student,
                items: vec![mod_invoicing::InvoiceItem {
                    label: "Biaya Pendidikan".into(),
                    amount_minor: 100_000,
                }],
                allocations: vec![
                    mod_invoicing::parent::AllocationRequest {
                        institution_id: institution_a,
                        amount_minor: 60_000,
                    },
                    mod_invoicing::parent::AllocationRequest {
                        institution_id: institution_b,
                        amount_minor: 40_000,
                    },
                ],
            }),
        ),
    )
    .await
    .expect("tagihan induk");
    let parent_id = created.0.data.invoice.id;
    assert_eq!(created.0.data.invoice.scope_type, "FOUNDATION");
    assert_eq!(created.0.data.allocations.len(), 2);
    for allocation in &created.0.data.allocations {
        let child = tenant::scope(
            bypass(),
            sqlx::query_as::<_, (String, i64, Uuid)>(
                "SELECT scope_type, total_minor, scope_id FROM mod_invoices WHERE id = $1",
            )
            .bind(allocation.child_invoice_id.expect("tagihan anak"))
            .fetch_one(&pool),
        )
        .await
        .expect("tagihan anak");
        assert_eq!(child.0, "INSTITUTION");
        assert_eq!(child.1, allocation.amount_minor);
    }

    let pay = |amount: i64, key: &str| {
        let state = state.clone();
        let auth = auth.clone();
        let key = key.to_string();
        async move {
            let mut headers = HeaderMap::new();
            headers.insert("idempotency-key", key.parse().expect("header"));
            tenant::scope(
                foundation_tenant(foundation),
                mod_invoicing::parent::pay_parent_invoice(
                    State(state),
                    auth,
                    Path(parent_id),
                    headers,
                    Json(mod_invoicing::PayRequest {
                        channel: "CASH".into(),
                        amount_minor: amount,
                        reference: Some("uji".into()),
                        wallet_minor: None,
                        pin: None,
                        account_id: None,
                        proof_file_key: None,
                    }),
                ),
            )
            .await
        }
    };
    let first = pay(50_000, "pay-1").await.expect("pembayaran pertama");
    assert_eq!(first.0.data.paid_minor, 50_000);
    assert_eq!(first.0.data.status, "PARTIAL");
    let replay = pay(50_000, "pay-1").await.expect("pembayaran ulang");
    assert_eq!(
        replay.0.data.paid_minor, 50_000,
        "replay tidak menagih ganda"
    );
    let second = pay(50_000, "pay-2").await.expect("pelunasan");
    assert_eq!(second.0.data.paid_minor, 100_000);
    assert_eq!(second.0.data.status, "PAID");

    let payments: i64 = tenant::scope(
        bypass(),
        sqlx::query_scalar("SELECT count(*) FROM mod_invoice_payments WHERE invoice_id = $1")
            .bind(parent_id)
            .fetch_one(&pool),
    )
    .await
    .expect("pembayaran induk");
    assert_eq!(payments, 2, "replay idempoten tidak menambah baris");
    let child_paid: Vec<(Uuid, i64, String)> = tenant::scope(
        bypass(),
        sqlx::query_as(
            "SELECT scope_id, paid_minor, status FROM mod_invoices
             WHERE parent_invoice_id = $1 ORDER BY scope_id",
        )
        .bind(parent_id)
        .fetch_all(&pool),
    )
    .await
    .expect("tagihan anak");
    assert_eq!(child_paid.len(), 2);
    for (scope_id, paid, status) in &child_paid {
        let expected = if *scope_id == institution_a {
            60_000
        } else {
            40_000
        };
        assert_eq!(*paid, expected);
        assert_eq!(status, "PAID");
    }

    // Jurnal per unit: A menerima 50k + 10k, B menerima 40k.
    for (institution, expected_journals) in [(institution_a, 2_i64), (institution_b, 1_i64)] {
        let journals: Vec<(Uuid,)> = tenant::scope(
            bypass(),
            sqlx::query_as(
                "SELECT journal_id FROM mod_journal_sources
                 WHERE scope_type = 'INSTITUTION' AND scope_id = $1
                   AND source_type = 'invoice_payment'",
            )
            .bind(institution)
            .fetch_all(&pool),
        )
        .await
        .expect("sumber jurnal unit");
        assert_eq!(
            journals.len() as i64,
            expected_journals,
            "jumlah jurnal unit {institution}"
        );
        for (journal_id,) in journals {
            let (debit, credit) = journal_totals(&pool, journal_id).await;
            assert_eq!(debit, credit, "jurnal unit harus seimbang");
            assert!(debit > 0);
        }
    }

    let total_journaled: i64 = tenant::scope(
        bypass(),
        sqlx::query_scalar(
            "SELECT COALESCE(SUM(l.debit_minor), 0)::int8
             FROM mod_journal_lines l
             JOIN mod_journal_sources s ON s.journal_id = l.journal_id
             WHERE s.source_type = 'invoice_payment'
               AND s.scope_id IN ($1, $2)",
        )
        .bind(institution_a)
        .bind(institution_b)
        .fetch_one(&pool),
    )
    .await
    .expect("total debit jurnal");
    assert_eq!(total_journaled, 100_000);
    let _ = (tenant_institution_a, tenant_institution_b);
}

fn sign(secret: &[u8], body: &[u8]) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret);
    hex::encode(hmac::sign(&key, body).as_ref())
}

/// A wrong signature is rejected, a valid callback records once, a repeated
/// callback is marked duplicate, and the reconciliation job expires old charges.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn webhook_gateway_verifikasi_idempoten_dan_rekonsiliasi() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let user = insert_user(&pool).await;
    let secret = b"rahasia-uji-wp102";
    unsafe {
        std::env::set_var("EDUTREN_PAYMENT_GATEWAY_SECRET", "rahasia-uji-wp102");
        std::env::set_var("EDUTREN_PAYMENT_GATEWAY_PROVIDER", "uji");
    }
    let invoice = tenant::scope(bypass(), async {
        let student = insert_student(&pool, scope).await;
        seed_accounts(
            &pool,
            "INSTITUTION",
            scope,
            &[("CASH", "KAS"), ("REVENUE", "PENDAPATAN")],
        )
        .await;
        insert_invoice(&pool, scope, student, 100_000).await
    })
    .await;
    let charge_ref = format!("uji-ref-{}", Uuid::now_v7().simple());
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO mod_invoice_payment_charges
                (id, scope_type, scope_id, invoice_id, provider, provider_ref, channel,
                 amount_minor, idempotency_key, created_by_user_id)
             VALUES ($1, 'INSTITUTION', $2, $3, 'uji', $4, 'VA', 100000, $5, $6)",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .bind(invoice)
        .bind(&charge_ref)
        .bind(format!("idem-{}", Uuid::now_v7()))
        .bind(user)
        .execute(&pool)
        .await
        .expect("charge uji");
    })
    .await;

    let app = Router::new()
        .nest("/public", mod_invoicing::public_router())
        .with_state(state.clone());
    let body = serde_json::json!({
        "provider": "uji",
        "provider_ref": charge_ref,
        "status": "PAID",
    })
    .to_string();
    let send = |signature: &str| {
        let app = app.clone();
        let body = body.clone();
        let signature = signature.to_string();
        async move {
            let request = Request::builder()
                .method("POST")
                .uri("/public/payments/webhook")
                .header("content-type", "application/json")
                .header("x-payment-signature", signature)
                .body(Body::from(body))
                .expect("request webhook");
            let response = app.oneshot(request).await.expect("router webhook");
            let status = response.status();
            let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
                .await
                .expect("body webhook");
            (
                status,
                serde_json::from_slice::<serde_json::Value>(&bytes).unwrap_or_default(),
            )
        }
    };

    let (status, rejected) = send("deadbeef").await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "tanda tangan salah: {rejected}"
    );
    assert_eq!(rejected["error"]["code"], "INVALID_SIGNATURE");

    let signature = sign(secret, body.as_bytes());
    let (status, first) = send(&signature).await;
    assert_eq!(status, StatusCode::OK, "callback sah: {first}");
    assert_eq!(first["data"]["duplicate"], false);
    let (status, second) = send(&signature).await;
    assert_eq!(status, StatusCode::OK, "callback ulang: {second}");
    assert_eq!(second["data"]["duplicate"], true);

    let (paid, status): (i64, String) = tenant::scope(
        tenant_for(scope),
        sqlx::query_as("SELECT paid_minor, status FROM mod_invoices WHERE id = $1")
            .bind(invoice)
            .fetch_one(&pool),
    )
    .await
    .expect("tagihan setelah webhook");
    assert_eq!(paid, 100_000);
    assert_eq!(status, "PAID");
    let payments: i64 = tenant::scope(
        tenant_for(scope),
        sqlx::query_scalar("SELECT count(*) FROM mod_invoice_payments WHERE invoice_id = $1")
            .bind(invoice)
            .fetch_one(&pool),
    )
    .await
    .expect("pembayaran webhook");
    assert_eq!(payments, 1, "webhook ulang tidak menggandakan pembayaran");
    let journals: i64 = tenant::scope(
        tenant_for(scope),
        sqlx::query_scalar(
            "SELECT count(*) FROM mod_journal_sources
             WHERE scope_type = 'INSTITUTION' AND scope_id = $1
               AND source_type = 'invoice_payment'",
        )
        .bind(scope)
        .fetch_one(&pool),
    )
    .await
    .expect("jurnal webhook");
    assert_eq!(journals, 1);

    // Daily reconciliation: PENDING charges > 24 hours expire, new ones stay.
    let old_id = Uuid::now_v7();
    let fresh_id = Uuid::now_v7();
    tenant::scope(bypass(), async {
        for (id, ref_suffix, age) in [
            (&old_id, "lama", "NOW() - interval '25 hours'"),
            (&fresh_id, "baru", "NOW()"),
        ] {
            sqlx::query(&format!(
                "INSERT INTO mod_invoice_payment_charges
                    (id, scope_type, scope_id, invoice_id, provider, provider_ref, channel,
                     amount_minor, idempotency_key, created_by_user_id, created_at)
                 VALUES ($1, 'INSTITUTION', $2, $3, 'uji', $4, 'QRIS', 1000, $5, $6, {age})"
            ))
            .bind(id)
            .bind(scope)
            .bind(invoice)
            .bind(format!("rec-{ref_suffix}-{}", Uuid::now_v7().simple()))
            .bind(format!("idem-{}", Uuid::now_v7()))
            .bind(user)
            .execute(&pool)
            .await
            .expect("charge rekonsiliasi");
        }
    })
    .await;
    jobs::invoicing_gateway_reconcile(&state, chrono::Utc::now())
        .await
        .expect("job rekonsiliasi");
    let old_status: String = tenant::scope(
        bypass(),
        sqlx::query_scalar("SELECT status FROM mod_invoice_payment_charges WHERE id = $1")
            .bind(old_id)
            .fetch_one(&pool),
    )
    .await
    .expect("status charge lama");
    let fresh_status: String = tenant::scope(
        bypass(),
        sqlx::query_scalar("SELECT status FROM mod_invoice_payment_charges WHERE id = $1")
            .bind(fresh_id)
            .fetch_one(&pool),
    )
    .await
    .expect("status charge baru");
    assert_eq!(old_status, "EXPIRED");
    assert_eq!(fresh_status, "PENDING");
    unsafe {
        std::env::remove_var("EDUTREN_PAYMENT_GATEWAY_SECRET");
        std::env::remove_var("EDUTREN_PAYMENT_GATEWAY_PROVIDER");
    }
}

/// Endpoint charge VA/QRIS mensyaratkan kapabilitas `payments.gateway`.
#[tokio::test]
async fn gateway_charge_wajib_kapabilitas() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let user = insert_user(&pool).await;
    let scope_enabled = Uuid::now_v7();
    let scope_disabled = Uuid::now_v7();
    let (invoice_enabled, invoice_disabled) = tenant::scope(bypass(), async {
        let enabled = insert_invoice(
            &pool,
            scope_enabled,
            insert_student(&pool, scope_enabled).await,
            80_000,
        )
        .await;
        let disabled = insert_invoice(
            &pool,
            scope_disabled,
            insert_student(&pool, scope_disabled).await,
            80_000,
        )
        .await;
        for module in ["invoicing", "payments_gateway"] {
            sqlx::query(
                "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
                 VALUES ($1, 'INSTITUTION', $2, $3)",
            )
            .bind(Uuid::now_v7())
            .bind(scope_enabled)
            .bind(module)
            .execute(&pool)
            .await
            .expect("modul aktif");
        }
        (enabled, disabled)
    })
    .await;

    let charge = tenant::scope(
        tenant_for(scope_enabled),
        mod_invoicing::gateway::create_gateway_charge(
            State(state.clone()),
            auth_for(scope_enabled, user, "INSTITUTION_ADMIN"),
            Path(invoice_enabled),
            Json(mod_invoicing::gateway::ChargeRequest {
                channel: "QRIS".into(),
                amount_minor: None,
            }),
        ),
    )
    .await
    .expect("charge gateway");
    assert_eq!(charge.0.data.channel, "QRIS");
    assert_eq!(charge.0.data.amount_minor, 80_000);
    assert!(!charge.0.data.provider_ref.is_empty());

    let blocked = tenant::scope(
        tenant_for(scope_disabled),
        mod_invoicing::gateway::create_gateway_charge(
            State(state.clone()),
            auth_for(scope_disabled, user, "INSTITUTION_ADMIN"),
            Path(invoice_disabled),
            Json(mod_invoicing::gateway::ChargeRequest {
                channel: "VA".into(),
                amount_minor: None,
            }),
        ),
    )
    .await;
    assert!(
        matches!(&blocked, Err(AppError::Conflict { code, .. }) if *code == "GATEWAY_UNAVAILABLE"),
        "tanpa modul penyedia harus GATEWAY_UNAVAILABLE, dapat {blocked:?}"
    );
}

/// POS prices from the master, overrides only with `StoreManage`, and a void through
/// approval restores stock + wallet + reverses the journal in one transaction.
#[tokio::test]
async fn pos_harga_master_dan_void_approval() {
    let Some((_state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let user = insert_user(&pool).await;
    let approver = insert_user(&pool).await;
    let warehouse = Uuid::now_v7();
    let item = Uuid::now_v7();
    let wallet = Uuid::now_v7();
    tenant::scope(bypass(), async {
        common::insert_school(&pool, scope).await;
        sqlx::query(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
             VALUES ($1, 'INSTITUTION', $2, 'inventory')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .execute(&pool)
        .await
        .expect("modul inventory");
        sqlx::query(
            "INSERT INTO mod_inventory_warehouses (id, scope_type, scope_id, code, name)
             VALUES ($1, 'INSTITUTION', $2, 'GD-1', 'Gudang Uji')",
        )
        .bind(warehouse)
        .bind(scope)
        .execute(&pool)
        .await
        .expect("gudang");
        sqlx::query(
            "INSERT INTO mod_inventory_items
                (id, scope_type, scope_id, warehouse_id, sku, name, unit, price_minor)
             VALUES ($1, 'INSTITUTION', $2, $3, 'SKU-1', 'Buku Tulis', 'pcs', 2500)",
        )
        .bind(item)
        .bind(scope)
        .bind(warehouse)
        .execute(&pool)
        .await
        .expect("barang");
        sqlx::query("INSERT INTO mod_inventory_stock (item_id, quantity) VALUES ($1, 10)")
            .bind(item)
            .execute(&pool)
            .await
            .expect("stok");
        sqlx::query(
            "INSERT INTO mod_wallets
                (id, scope_type, scope_id, person_id, person_type, balance_minor, card_uid)
             VALUES ($1, 'INSTITUTION', $2, $3, 'STUDENT', 20000, 'A1B2C3D4')",
        )
        .bind(wallet)
        .bind(scope)
        .bind(Uuid::now_v7())
        .execute(&pool)
        .await
        .expect("dompet");
        seed_accounts(
            &pool,
            "INSTITUTION",
            scope,
            &[
                ("CASH", "KAS"),
                ("WALLET_LIABILITY", "DOMWAL"),
                ("REVENUE", "PENDAPATAN"),
            ],
        )
        .await;
    })
    .await;
    // A new state so the module cache sees the freshly seeded inventory row.
    let state = AppState::new(
        pool.clone(),
        AppConfig::from_env().expect("konfigurasi uji"),
    );
    let finance = auth_for(scope, user, "TREASURER");
    let sale_request = |nonce: &str, price: Option<i64>| mod_pos::SaleRequest {
        items: vec![mod_pos::SaleItem {
            product_id: None,
            item_id: Some(item),
            item_name: None,
            quantity: 2,
            price_minor: price,
        }],
        payment_method: "WALLET_CARD".into(),
        cash_received_minor: None,
        client_nonce: nonce.into(),
        wallet_id: Some(wallet),
        card_uid: Some("A1B2C3D4".into()),
        fingerprint_template: None,
        pin: None,
    };

    let overridden = tenant::scope(
        tenant_for(scope),
        mod_pos::create_sale(
            State(state.clone()),
            finance.clone(),
            Json(sale_request("nonce-tolak", Some(1))),
        ),
    )
    .await;
    assert!(
        matches!(&overridden, Err(AppError::Forbidden { .. })),
        "override harga tanpa StoreManage harus ditolak, dapat {overridden:?}"
    );

    let sale = tenant::scope(
        tenant_for(scope),
        mod_pos::create_sale(
            State(state.clone()),
            finance.clone(),
            Json(sale_request("nonce-1", None)),
        ),
    )
    .await
    .expect("penjualan POS");
    let sale_id = sale.0.data.id;
    assert_eq!(sale.0.data.total_minor, 5_000, "harga dari master barang");

    let (stock, balance): (i64, i64) = tenant::scope(bypass(), async {
        let stock: i64 =
            sqlx::query_scalar("SELECT quantity FROM mod_inventory_stock WHERE item_id = $1")
                .bind(item)
                .fetch_one(&pool)
                .await
                .expect("stok setelah jual");
        let balance: i64 =
            sqlx::query_scalar("SELECT balance_minor FROM mod_wallets WHERE id = $1")
                .bind(wallet)
                .fetch_one(&pool)
                .await
                .expect("saldo setelah jual");
        (stock, balance)
    })
    .await;
    assert_eq!(stock, 8);
    assert_eq!(balance, 15_000);
    let journal_id: Uuid = tenant::scope(
        bypass(),
        sqlx::query_scalar(
            "SELECT journal_id FROM mod_journal_sources
             WHERE scope_type = 'INSTITUTION' AND scope_id = $1
               AND source_type = 'pos_sale' AND source_id = $2",
        )
        .bind(scope)
        .bind(sale_id)
        .fetch_one(&pool),
    )
    .await
    .expect("jurnal POS");
    assert_eq!(journal_totals(&pool, journal_id).await, (5_000, 5_000));

    let void = tenant::scope(
        tenant_for(scope),
        mod_pos::request_void(
            State(state.clone()),
            finance.clone(),
            Path(sale_id),
            Json(mod_pos::VoidRequest {
                reason: "Salah input".into(),
            }),
        ),
    )
    .await
    .expect("permintaan void");
    let request_id = void.0.data["void_request_id"].as_str().expect("id void");
    let request_id: Uuid = request_id.parse().expect("uuid void");
    let duplicate = tenant::scope(
        tenant_for(scope),
        mod_pos::request_void(
            State(state.clone()),
            finance.clone(),
            Path(sale_id),
            Json(mod_pos::VoidRequest {
                reason: "Ulangi".into(),
            }),
        ),
    )
    .await;
    assert!(
        matches!(&duplicate, Err(AppError::Conflict { code, .. }) if *code == "VOID_PENDING"),
        "void ganda harus VOID_PENDING, dapat {duplicate:?}"
    );
    let (category_id, approval_status): (Option<Uuid>, String) = tenant::scope(bypass(), async {
        let (category_id, status): (Option<Uuid>, String) = sqlx::query_as(
            "SELECT a.category_id, a.status FROM mod_approval_requests a
                 JOIN mod_pos_void_requests v ON v.approval_id = a.id
                 WHERE v.id = $1",
        )
        .bind(request_id)
        .fetch_one(&pool)
        .await
        .expect("approval void");
        (category_id, status)
    })
    .await;
    assert!(category_id.is_some(), "approval void harus punya kategori");
    assert_eq!(approval_status, "PENDING");

    let approver_auth = auth_for(scope, approver, "INSTITUTION_ADMIN");
    let applied = tenant::scope(
        tenant_for(scope),
        mod_pos::apply_void_decision(&state, &approver_auth, request_id, "APPROVED"),
    )
    .await
    .expect("terapkan void");
    assert!(applied);
    let again = tenant::scope(
        tenant_for(scope),
        mod_pos::apply_void_decision(&state, &approver_auth, request_id, "APPROVED"),
    )
    .await
    .expect("terapkan void ulang");
    assert!(!again, "void tidak dapat diterapkan dua kali");

    let (sale_status, stock, balance, void_status): (String, i64, i64, String) =
        tenant::scope(bypass(), async {
            let sale_status: String =
                sqlx::query_scalar("SELECT status FROM mod_pos_sales WHERE id = $1")
                    .bind(sale_id)
                    .fetch_one(&pool)
                    .await
                    .expect("status penjualan");
            let stock: i64 =
                sqlx::query_scalar("SELECT quantity FROM mod_inventory_stock WHERE item_id = $1")
                    .bind(item)
                    .fetch_one(&pool)
                    .await
                    .expect("stok setelah void");
            let balance: i64 =
                sqlx::query_scalar("SELECT balance_minor FROM mod_wallets WHERE id = $1")
                    .bind(wallet)
                    .fetch_one(&pool)
                    .await
                    .expect("saldo setelah void");
            let void_status: String =
                sqlx::query_scalar("SELECT status FROM mod_pos_void_requests WHERE id = $1")
                    .bind(request_id)
                    .fetch_one(&pool)
                    .await
                    .expect("status void");
            (sale_status, stock, balance, void_status)
        })
        .await;
    assert_eq!(sale_status, "VOIDED");
    assert_eq!(stock, 10, "stok kembali");
    assert_eq!(balance, 20_000, "saldo dompet kembali");
    assert_eq!(void_status, "APPLIED");
    let original_status: String = tenant::scope(
        bypass(),
        sqlx::query_scalar("SELECT status FROM mod_journals WHERE id = $1")
            .bind(journal_id)
            .fetch_one(&pool),
    )
    .await
    .expect("status jurnal asal");
    assert_eq!(original_status, "REVERSED");
}
