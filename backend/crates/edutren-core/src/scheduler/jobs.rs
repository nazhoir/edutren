//! Core jobs. The logic takes a `now` parameter so tests use a
//! controllable clock; registry handlers just pass `Utc::now()`.
//!
//! All jobs run with RLS bypassed (`tenant::scope` + `bypass`) because
//! their scope spans workspaces; rows written still carry
//! `scope_type`/`scope_id` from the source data.

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, Utc};
use edutren_shared::AppError;
use uuid::Uuid;

use crate::{
    registry::ScopeType,
    scheduler::{JobDefinition, JobRegistry},
    state::AppState,
    tenant::{self, TenantContext},
};

const REMINDER_WINDOW_DAYS: i64 = 3;
/// Retention of `core_idempotency_keys`; keys older than this cannot
/// be reused by a reasonable client.
const IDEMPOTENCY_RETENTION_HOURS: i64 = 24;

/// Operational date (Asia/Jakarta, no DST) for date comparisons.
pub fn local_date(now: DateTime<Utc>) -> NaiveDate {
    let jakarta = FixedOffset::east_opt(7 * 3600).expect("offset WIB valid");
    now.with_timezone(&jakarta).date_naive()
}

pub fn core_registry() -> JobRegistry {
    use crate::scheduler::JobFuture;
    JobRegistry::with(vec![
        JobDefinition {
            code: "invoicing.due_reminders",
            name: "Pengingat tagihan mendekati jatuh tempo",
            module_code: Some("invoicing"),
            cron: "0 1 * * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move { invoicing_due_reminders(&state, Utc::now()).await })
                    as JobFuture
            }),
        },
        JobDefinition {
            code: "invoicing.billing_items",
            name: "Penerbitan otomatis item tagihan",
            module_code: Some("invoicing"),
            cron: "5 * * * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move { crate::billing::run_due(&state, Utc::now()).await })
                    as JobFuture
            }),
        },
        JobDefinition {
            code: "core.notification_digest",
            name: "Ringkasan harian notifikasi lewat email",
            module_code: None,
            // 17.00 WIB.
            cron: "0 10 * * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move { crate::notifications::send_digests(&state).await })
                    as JobFuture
            }),
        },
        JobDefinition {
            code: "invoicing.reconcile",
            name: "Rekonsiliasi status tagihan dengan pembayaran",
            module_code: Some("invoicing"),
            cron: "0 * * * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move { invoicing_reconcile(&state, Utc::now()).await }) as JobFuture
            }),
        },
        JobDefinition {
            code: "invoicing.gateway_reconcile",
            name: "Rekonsiliasi harian tagihan pembayaran gateway",
            module_code: Some("invoicing"),
            cron: "15 17 * * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move { invoicing_gateway_reconcile(&state, Utc::now()).await })
                    as JobFuture
            }),
        },
        JobDefinition {
            code: "wallet.daily_reset",
            name: "Verifikasi penghitung belanja harian dompet",
            module_code: Some("wallet"),
            cron: "5 17 * * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move { wallet_daily_reset(&state, Utc::now()).await }) as JobFuture
            }),
        },
        JobDefinition {
            code: "assets.depreciation",
            name: "Penyusutan aset bulanan",
            module_code: Some("assets"),
            cron: "30 17 1 * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move { assets_depreciation(&state, Utc::now()).await }) as JobFuture
            }),
        },
        JobDefinition {
            code: "assets.loans_overdue",
            name: "Tandai peminjaman aset yang terlambat",
            module_code: Some("assets"),
            cron: "10 17 * * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move {
                    mark_overdue(
                        &state,
                        "m_assets.mod_asset_loans",
                        ("due_at", "returned_at"),
                        Utc::now(),
                    )
                    .await
                }) as JobFuture
            }),
        },
        JobDefinition {
            code: "library.loans_overdue",
            name: "Tandai peminjaman buku yang terlambat",
            module_code: Some("library"),
            cron: "12 17 * * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move {
                    mark_overdue(
                        &state,
                        "m_library.lib_circulations",
                        ("due_on", "returned_on"),
                        Utc::now(),
                    )
                    .await
                }) as JobFuture
            }),
        },
        JobDefinition {
            code: "time_off.substitutes_close",
            name: "Tutup kebutuhan guru pengganti yang sudah lewat",
            module_code: Some("time_off"),
            cron: "14 17 * * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move { close_past_substitutes(&state, Utc::now()).await })
                    as JobFuture
            }),
        },
        JobDefinition {
            code: "core.license_status",
            name: "Cek status lisensi Edutren ke console",
            module_code: None,
            cron: "40 18 * * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(
                    async move { crate::license::license_status_check(&state, Utc::now()).await },
                ) as JobFuture
            }),
        },
        JobDefinition {
            code: crate::system_version::JOB_CODE,
            name: "Cek versi terbaru Edutren",
            module_code: None,
            cron: crate::system_version::DEFAULT_CRON,
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move {
                    crate::system_version::check_latest_version(&state, Utc::now()).await
                }) as JobFuture
            }),
        },
        JobDefinition {
            code: "core.data_retention",
            name: "Retensi data pribadi dan log audit (UU PDP)",
            module_code: None,
            cron: "30 2 * * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move {
                    data_retention(&state, Utc::now())
                        .await
                        .map(|report| usize::try_from(report.total()).unwrap_or(usize::MAX))
                }) as JobFuture
            }),
        },
        JobDefinition {
            code: "id_cards.expire_overdue",
            name: "Kedaluwarsa otomatis kartu identitas lewat masa berlaku",
            module_code: Some("id_cards"),
            cron: "0 17 * * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move { id_cards_expire_overdue(&state, Utc::now()).await })
                    as JobFuture
            }),
        },
        JobDefinition {
            code: crate::backups::JOB_CODE,
            name: "Cadangan terjadwal per yayasan dan lembaga",
            module_code: None,
            cron: "* * * * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move { crate::backups::run_due_backups(&state, Utc::now()).await })
                    as JobFuture
            }),
        },
        JobDefinition {
            code: "core.idempotency_cleanup",
            name: "Pembersihan kunci idempotensi kedaluwarsa",
            module_code: None,
            cron: "15 * * * *",
            handler: std::sync::Arc::new(|state: AppState| {
                Box::pin(async move { idempotency_cleanup(&state, Utc::now()).await }) as JobFuture
            }),
        },
    ])
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

/// Create one notification per bill due within three days.
/// `dedupe_key` prevents repeated reminders on the same day.
pub async fn invoicing_due_reminders(
    state: &AppState,
    now: DateTime<Utc>,
) -> Result<usize, AppError> {
    let today = local_date(now);
    let horizon = today + chrono::Duration::days(REMINDER_WINDOW_DAYS);
    tenant::scope(bypass(), async {
        let result = sqlx::query(
            r#"
            INSERT INTO core_notifications
                (id, scope_type, scope_id, audience, role_code, kind, title, body, link,
                 event_code, dedupe_key, payload)
            SELECT gen_random_uuid(), i.scope_type, i.scope_id, 'admin', 'INSTITUTION_ADMIN',
                   'WARNING',
                   'Tagihan ' || i.invoice_number || ' mendekati jatuh tempo',
                   'Jatuh tempo ' || to_char(due.day, 'DD-MM-YYYY') || '. Sisa Rp'
                       || ((i.total_minor - i.paid_minor) / 100)::text || '.',
                   '/modules/invoicing/invoices/' || i.id::text,
                   'invoicing.due_reminder',
                   'invoice-due:' || i.id::text || ':' || due.day::text,
                   jsonb_build_object('invoice_id', i.id, 'due_date', due.day)
            FROM m_invoicing.mod_invoices i
            -- Staff change `due_on`; `due_date` is the fallback every invoice has.
            CROSS JOIN LATERAL (SELECT COALESCE(i.due_on, i.due_date) AS day) due
            WHERE i.status IN ('UNPAID', 'PARTIAL')
              AND due.day BETWEEN $1 AND $2
              AND i.total_minor > i.paid_minor
            ON CONFLICT DO NOTHING
            "#,
        )
        .bind(today)
        .bind(horizon)
        .execute(&state.pool)
        .await?;
        remind_guardians(state, today, horizon).await?;
        Ok(usize::try_from(result.rows_affected()).unwrap_or(usize::MAX))
    })
    .await
}

/// The same bills, told to the guardians who pay them. The outbox key keeps it to one message
/// per bill and due date.
async fn remind_guardians(
    state: &AppState,
    today: chrono::NaiveDate,
    horizon: chrono::NaiveDate,
) -> Result<(), AppError> {
    type Due = (Uuid, String, Uuid, Uuid, String, chrono::NaiveDate, i64);
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let bills: Vec<Due> = sqlx::query_as(
        "SELECT i.id, i.scope_type, i.scope_id, i.student_id, i.invoice_number, due.day,
                i.total_minor - i.paid_minor
         FROM m_invoicing.mod_invoices i
         CROSS JOIN LATERAL (SELECT COALESCE(i.due_on, i.due_date) AS day) due
         WHERE i.status IN ('UNPAID', 'PARTIAL') AND i.student_id IS NOT NULL
           AND due.day BETWEEN $1 AND $2 AND i.total_minor > i.paid_minor
           AND NOT EXISTS (
                SELECT 1 FROM core_integration_outbox o
                WHERE o.idempotency_key =
                      'guardian_notices:invoice-due-guardian:' || i.id::text || ':' || due.day::text)",
    )
    .bind(today)
    .bind(horizon)
    .fetch_all(&mut *tx)
    .await?;
    for (id, scope_type, scope_id, student_id, number, day, rest) in bills {
        let institution = scope_type == ScopeType::Institution.as_str();
        crate::notifications::GuardianNotice {
            foundation_id: (!institution).then_some(scope_id),
            institution_id: institution.then_some(scope_id),
            student_id,
            event_code: "invoicing.due_reminder.guardian".into(),
            link: "/guardian/invoices".into(),
            dedupe_key: format!("invoice-due-guardian:{id}:{day}"),
            vars: serde_json::Map::from_iter([
                ("invoice_number".to_string(), number.into()),
                (
                    "due_date".to_string(),
                    day.format("%d-%m-%Y").to_string().into(),
                ),
                (
                    "outstanding".to_string(),
                    edutren_shared::money::rupiah(rest).into(),
                ),
            ]),
        }
        .enqueue(&mut tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// `mod_invoice_payments` minus the applied credit notes is the source of truth; bill statuses that
/// diverge (e.g. an interrupted process) are restored to the correct value.
pub async fn invoicing_reconcile(state: &AppState, now: DateTime<Utc>) -> Result<usize, AppError> {
    tenant::scope(bypass(), async {
        let result = sqlx::query(
            r#"
            WITH sums AS (
                SELECT i.id, i.total_minor,
                       COALESCE(SUM(p.amount_minor) FILTER (WHERE p.paid_at <= $1), 0)
                         - COALESCE((SELECT SUM(a.amount_minor)
                                     FROM m_invoicing.mod_invoice_adjustments a
                                     WHERE a.invoice_id = i.id AND a.kind = 'CREDIT_NOTE'
                                       AND a.status = 'APPLIED'), 0) AS paid
                FROM m_invoicing.mod_invoices i
                LEFT JOIN m_invoicing.mod_invoice_payments p ON p.invoice_id = i.id
                WHERE i.status IN ('UNPAID', 'PARTIAL', 'PAID')
                  AND i.voided_at IS NULL
                GROUP BY i.id, i.total_minor
            )
            UPDATE m_invoicing.mod_invoices i
            SET paid_minor = s.paid,
                status = CASE
                    WHEN s.paid >= s.total_minor THEN 'PAID'
                    WHEN s.paid > 0 THEN 'PARTIAL'
                    ELSE 'UNPAID'
                END
            FROM sums s
            WHERE i.id = s.id
              AND (i.paid_minor <> s.paid OR (i.status <> 'PAID' AND s.paid >= s.total_minor))
            "#,
        )
        .bind(now)
        .execute(&state.pool)
        .await?;
        Ok(usize::try_from(result.rows_affected()).unwrap_or(usize::MAX))
    })
    .await
}

/// Online payments left PENDING a day past their end expire. `invoicing.online_payments` asks the
/// provider before that; this also closes the ones whose connection is gone.
pub async fn invoicing_gateway_reconcile(
    state: &AppState,
    now: DateTime<Utc>,
) -> Result<usize, AppError> {
    let cutoff = now - chrono::Duration::hours(24);
    tenant::scope(bypass(), async {
        let result = sqlx::query(
            "UPDATE m_invoicing.mod_invoice_payment_charges SET status = 'EXPIRED'
             WHERE status = 'PENDING' AND COALESCE(expires_at, created_at) < $1",
        )
        .bind(cutoff)
        .execute(&state.pool)
        .await?;
        Ok(usize::try_from(result.rows_affected()).unwrap_or(usize::MAX))
    })
    .await
}

/// `spent_today_minor` is recomputed on read using `spending_date`,
/// so the job only verifies that no wallet stores a stale daily figure
/// (a sign of a new write path that skips the date column).
pub async fn wallet_daily_reset(state: &AppState, now: DateTime<Utc>) -> Result<usize, AppError> {
    let today = local_date(now);
    tenant::scope(bypass(), async {
        let stale: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM m_wallet.mod_wallets
             WHERE spent_today_minor > 0
               AND (spending_date IS NULL OR spending_date <> $1)",
        )
        .bind(today)
        .fetch_one(&state.pool)
        .await?;
        if stale > 0 {
            tracing::warn!(
                stale,
                "wallet.daily_reset: dompet menyimpan belanja harian basi"
            );
        }
        Ok(usize::try_from(stale).unwrap_or(usize::MAX))
    })
    .await
}

/// Record straight-line depreciation for the previous month, capped at the remaining
/// acquisition value. Idempotent through `UNIQUE (asset_id, period)`.
pub async fn assets_depreciation(state: &AppState, now: DateTime<Utc>) -> Result<usize, AppError> {
    let period = previous_month(local_date(now));
    tenant::scope(bypass(), async {
        let result = sqlx::query(
            r#"
            INSERT INTO m_assets.mod_asset_depreciations (id, asset_id, period, amount_minor)
            SELECT gen_random_uuid(), a.id, p.period,
                   LEAST(
                       a.purchase_minor / a.useful_life_months,
                       GREATEST(
                           a.purchase_minor - COALESCE(
                               (SELECT SUM(d.amount_minor) FROM m_assets.mod_asset_depreciations d
                                WHERE d.asset_id = a.id),
                               0
                           ),
                           0
                       )
                   )
            FROM m_assets.mod_assets a
            CROSS JOIN (SELECT $1::date AS period) p
            WHERE a.status <> 'DISPOSED'
              AND a.acquired_at < p.period
            ON CONFLICT (asset_id, period) DO NOTHING
            "#,
        )
        .bind(period)
        .execute(&state.pool)
        .await?;
        Ok(usize::try_from(result.rows_affected()).unwrap_or(usize::MAX))
    })
    .await
}

fn previous_month(date: NaiveDate) -> NaiveDate {
    let first = date.with_day(1).expect("tanggal 1 valid");
    let last_of_previous = first - chrono::Duration::days(1);
    last_of_previous.with_day(1).expect("tanggal 1 valid")
}

/// Idempotency keys older than the retention are no longer used.
pub async fn idempotency_cleanup(state: &AppState, now: DateTime<Utc>) -> Result<usize, AppError> {
    let cutoff = now - chrono::Duration::hours(IDEMPOTENCY_RETENTION_HOURS);
    let result = sqlx::query("DELETE FROM core_idempotency_keys WHERE created_at < $1")
        .bind(cutoff)
        .execute(&state.pool)
        .await?;
    Ok(usize::try_from(result.rows_affected()).unwrap_or(usize::MAX))
}

/// Expired session/activation tokens and login counts are kept
/// briefly for investigation, then deleted.
const AUTH_ARTIFACT_RETENTION_DAYS: i64 = 30;

/// Name marker for personal data that has been anonymized.
pub const ANONYMIZED_NAME: &str = "(data dihapus)";

/// Summary of one retention round (F1.06).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RetentionReport {
    pub audit_logs: u64,
    pub refresh_tokens: u64,
    pub activation_tokens: u64,
    pub login_attempts: u64,
    pub persons_anonymized: u64,
}

impl RetentionReport {
    pub fn total(&self) -> u64 {
        self.audit_logs
            + self.refresh_tokens
            + self.activation_tokens
            + self.login_attempts
            + self.persons_anonymized
    }
}

/// F1.06 (UU PDP): apply the retention policy from `core_security_settings`.
///
/// - Audit logs older than `audit_retention_days` are deleted. The append-only trigger only
///   allows this when `edutren.audit_purge` is on in the same transaction and the rows
///   are > 365 days old (hard lower bound, migration 097).
/// - Expired/revoked refresh tokens, used/expired activation tokens, and stale
///   login counts older than 30 days are deleted.
/// - Deleted personal data (`deleted_at`) older than
///   `deleted_person_retention_days` is anonymized: identity and contact are cleared,
///   the row stays so history references (grades, transactions) are not broken. Their photos
///   and identity documents are deleted.
pub async fn data_retention(
    state: &AppState,
    now: DateTime<Utc>,
) -> Result<RetentionReport, AppError> {
    let settings = crate::security::load(&state.pool).await?;
    let audit_cutoff = now - chrono::Duration::days(i64::from(settings.audit_retention_days));
    let auth_cutoff = now - chrono::Duration::days(AUTH_ARTIFACT_RETENTION_DAYS);
    let person_cutoff =
        now - chrono::Duration::days(i64::from(settings.deleted_person_retention_days));

    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    sqlx::query("SELECT set_config('edutren.audit_purge', 'on', true)")
        .execute(&mut *tx)
        .await?;
    let audit_logs = sqlx::query("DELETE FROM core_audit_logs WHERE created_at < $1")
        .bind(audit_cutoff)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    sqlx::query("SELECT set_config('edutren.audit_purge', 'off', true)")
        .execute(&mut *tx)
        .await?;
    let refresh_tokens =
        sqlx::query("DELETE FROM core_refresh_tokens WHERE expires_at < $1 OR revoked_at < $1")
            .bind(auth_cutoff)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    let activation_tokens =
        sqlx::query("DELETE FROM core_activation_tokens WHERE expires_at < $1 OR used_at < $1")
            .bind(auth_cutoff)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    let login_attempts = sqlx::query(
        "DELETE FROM core_login_attempts
          WHERE updated_at < $1 AND (locked_until IS NULL OR locked_until < $2)",
    )
    .bind(auth_cutoff)
    .bind(now)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let persons_anonymized = sqlx::query(
        "UPDATE core_persons SET
             nik = 'X' || substr(replace(id::text, '-', ''), 1, 19),
             kk_number = NULL,
             full_name = $2,
             birth_place = '-',
             birth_date = DATE '1900-01-01',
             religion = NULL,
             blood_type = NULL,
             email = NULL,
             phone = NULL,
             address_line = NULL,
             mother_name = NULL,
             father_name = NULL,
             marital_status = NULL,
             spouse_name = NULL,
             photo_key = NULL,
             updated_at = NOW()
          WHERE deleted_at IS NOT NULL AND deleted_at < $1 AND full_name <> $2",
    )
    .bind(person_cutoff)
    .bind(ANONYMIZED_NAME)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    // Their photos and identity documents go too, content included.
    let files: Vec<(
        uuid::Uuid,
        String,
        String,
        Option<String>,
        String,
        uuid::Uuid,
    )> = sqlx::query_as(
        "WITH gone AS (
             DELETE FROM core_person_documents d USING core_persons p
              WHERE p.id = d.person_id AND p.deleted_at IS NOT NULL AND p.full_name = $1
             RETURNING d.file_key, d.scope_type, d.scope_id)
         DELETE FROM core_private_files f USING gone
          WHERE gone.file_key = 'file:' || f.id::text
            AND f.scope_type = gone.scope_type AND f.scope_id = gone.scope_id
         RETURNING f.id, f.storage_key, f.storage_backend, f.external_key,
                   f.scope_type::text, f.scope_id",
    )
    .bind(ANONYMIZED_NAME)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    for (id, storage_key, backend, external_key, scope_type, scope_id) in &files {
        crate::files::discard_content(
            state,
            *id,
            storage_key,
            backend,
            external_key.as_deref(),
            (scope_type, *scope_id),
        )
        .await;
    }
    Ok(RetentionReport {
        audit_logs,
        refresh_tokens,
        activation_tokens,
        login_attempts,
        persons_anonymized,
    })
}

/// Loans that should have been back before today, in both directions: a due date that was moved
/// forward makes the loan a normal one again. The names are constants of this file.
pub async fn mark_overdue(
    state: &AppState,
    table: &'static str,
    (due, returned): (&'static str, &'static str),
    now: DateTime<Utc>,
) -> Result<usize, AppError> {
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let updated = sqlx::query(&format!(
        "UPDATE {table} SET status = CASE WHEN {due} < $1 THEN 'OVERDUE' ELSE 'LOANED' END
         WHERE {returned} IS NULL AND status <> 'RETURNED'
           AND status IS DISTINCT FROM CASE WHEN {due} < $1 THEN 'OVERDUE' ELSE 'LOANED' END"
    ))
    .bind(local_date(now))
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    Ok(usize::try_from(updated).unwrap_or(usize::MAX))
}

/// A leave that is over no longer needs a substitute.
pub async fn close_past_substitutes(
    state: &AppState,
    now: DateTime<Utc>,
) -> Result<usize, AppError> {
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let updated = sqlx::query(
        "UPDATE m_time_off.mod_substitute_triggers SET status = 'CLOSED'
         WHERE status <> 'CLOSED' AND end_date < $1",
    )
    .bind(local_date(now))
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    Ok(usize::try_from(updated).unwrap_or(usize::MAX))
}

/// Flips `ACTIVE` ID cards past `valid_until` (WIB operational date) to `EXPIRED`.
pub async fn id_cards_expire_overdue(
    state: &AppState,
    now: DateTime<Utc>,
) -> Result<usize, AppError> {
    let today = local_date(now);
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let table_exists: bool =
        sqlx::query_scalar("SELECT to_regclass('m_id_cards.mod_id_cards') IS NOT NULL")
            .fetch_one(&mut *tx)
            .await?;
    if !table_exists {
        return Ok(0);
    }
    // scope-lint: allow — scheduled maintenance job expiring overdue ID cards across tenants.
    let updated = sqlx::query(
        "UPDATE m_id_cards.mod_id_cards
         SET status = 'EXPIRED'
         WHERE status = 'ACTIVE' AND valid_until IS NOT NULL AND valid_until < $1",
    )
    .bind(today)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    Ok(usize::try_from(updated).unwrap_or(usize::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previous_month_crosses_year_boundary() {
        assert_eq!(
            previous_month(NaiveDate::from_ymd_opt(2027, 1, 15).unwrap()),
            NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
        );
        assert_eq!(
            previous_month(NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()),
            NaiveDate::from_ymd_opt(2026, 2, 1).unwrap()
        );
    }

    #[test]
    fn local_date_uses_jakarta() {
        let now = DateTime::parse_from_rfc3339("2026-12-15T18:30:00Z")
            .unwrap()
            .with_timezone(&Utc);
        // 18:30 UTC = 01:30 WIB on the next day.
        assert_eq!(
            local_date(now),
            NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()
        );
    }
}
