//! T-082: job inti. Logika memakai parameter `now` agar uji memakai jam yang
//! dapat dikendalikan; handler registri hanya meneruskan `Utc::now()`.
//!
//! Semua job berjalan dengan RLS dilewati (`tenant::scope` + `bypass`) karena
//! lingkupnya lintas ruang kerja; baris yang ditulis tetap membawa
//! `scope_type`/`scope_id` dari data sumber.

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, Utc};
use edutren_shared::AppError;

use crate::{
    scheduler::{JobDefinition, JobRegistry},
    state::AppState,
    tenant::{self, TenantContext},
};

const REMINDER_WINDOW_DAYS: i64 = 3;
/// Retensi `core_idempotency_keys`; kunci lebih tua dari ini tidak mungkin
/// dipakai ulang oleh klien yang wajar.
const IDEMPOTENCY_RETENTION_HOURS: i64 = 24;

/// Tanggal operasional (Asia/Jakarta, tanpa DST) untuk perbandingan tanggal.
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

/// T-082: buat satu notifikasi per tagihan yang jatuh tempo dalam tiga hari.
/// `dedupe_key` mencegah pengingat berulang pada hari yang sama.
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
                   'Jatuh tempo ' || to_char(i.due_date, 'DD-MM-YYYY') || '. Sisa Rp'
                       || ((i.total_minor - i.paid_minor) / 100)::text || '.',
                   '/invoicing/' || i.id::text,
                   'invoicing.due_reminder',
                   'invoice-due:' || i.id::text || ':' || i.due_date::text,
                   jsonb_build_object('invoice_id', i.id, 'due_date', i.due_date)
            FROM m_invoicing.mod_invoices i
            WHERE i.status IN ('UNPAID', 'PARTIAL')
              AND i.due_date BETWEEN $1 AND $2
              AND i.total_minor > i.paid_minor
            ON CONFLICT DO NOTHING
            "#,
        )
        .bind(today)
        .bind(horizon)
        .execute(&state.pool)
        .await?;
        Ok(usize::try_from(result.rows_affected()).unwrap_or(usize::MAX))
    })
    .await
}

/// T-082: `mod_invoice_payments` adalah sumber kebenaran; status tagihan yang
/// menyimpang (mis. proses terputus) dikembalikan ke nilai yang benar.
pub async fn invoicing_reconcile(state: &AppState, now: DateTime<Utc>) -> Result<usize, AppError> {
    tenant::scope(bypass(), async {
        let result = sqlx::query(
            r#"
            WITH sums AS (
                SELECT i.id, i.total_minor,
                       COALESCE(SUM(p.amount_minor) FILTER (WHERE p.paid_at <= $1), 0) AS paid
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

/// T-045: tagihan gateway yang masih PENDING lebih dari 24 jam kedaluwarsa.
pub async fn invoicing_gateway_reconcile(
    state: &AppState,
    now: DateTime<Utc>,
) -> Result<usize, AppError> {
    let cutoff = now - chrono::Duration::hours(24);
    tenant::scope(bypass(), async {
        let result = sqlx::query(
            "UPDATE m_invoicing.mod_invoice_payment_charges SET status = 'EXPIRED'
             WHERE status = 'PENDING' AND created_at < $1",
        )
        .bind(cutoff)
        .execute(&state.pool)
        .await?;
        Ok(usize::try_from(result.rows_affected()).unwrap_or(usize::MAX))
    })
    .await
}

/// T-082: `spent_today_minor` dihitung ulang saat dibaca memakai `spending_date`,
/// jadi job hanya memverifikasi tidak ada dompet yang menyimpan angka harian
/// basi (indikasi jalur tulis baru yang melewatkan kolom tanggal).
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

/// T-082: catat penyusutan garis lurus bulan sebelumnya, dibatasi sisa nilai
/// perolehan. Idempoten lewat `UNIQUE (asset_id, period)`.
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

/// T-082: kunci idempotensi lebih tua dari retensi tidak dipakai lagi.
pub async fn idempotency_cleanup(state: &AppState, now: DateTime<Utc>) -> Result<usize, AppError> {
    let cutoff = now - chrono::Duration::hours(IDEMPOTENCY_RETENTION_HOURS);
    let result = sqlx::query("DELETE FROM core_idempotency_keys WHERE created_at < $1")
        .bind(cutoff)
        .execute(&state.pool)
        .await?;
    Ok(usize::try_from(result.rows_affected()).unwrap_or(usize::MAX))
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
        // 18:30 UTC = 01:30 WIB tanggal berikutnya.
        assert_eq!(
            local_date(now),
            NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()
        );
    }
}
