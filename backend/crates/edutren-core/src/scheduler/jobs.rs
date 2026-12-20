//! Job inti. Logika memakai parameter `now` agar uji memakai jam yang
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

/// Buat satu notifikasi per tagihan yang jatuh tempo dalam tiga hari.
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

/// `mod_invoice_payments` adalah sumber kebenaran; status tagihan yang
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

/// Tagihan gateway yang masih PENDING lebih dari 24 jam kedaluwarsa.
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

/// `spent_today_minor` dihitung ulang saat dibaca memakai `spending_date`,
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

/// Catat penyusutan garis lurus bulan sebelumnya, dibatasi sisa nilai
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

/// Kunci idempotensi lebih tua dari retensi tidak dipakai lagi.
pub async fn idempotency_cleanup(state: &AppState, now: DateTime<Utc>) -> Result<usize, AppError> {
    let cutoff = now - chrono::Duration::hours(IDEMPOTENCY_RETENTION_HOURS);
    let result = sqlx::query("DELETE FROM core_idempotency_keys WHERE created_at < $1")
        .bind(cutoff)
        .execute(&state.pool)
        .await?;
    Ok(usize::try_from(result.rows_affected()).unwrap_or(usize::MAX))
}

/// Token sesi/aktivasi dan hitungan login yang sudah tidak berlaku disimpan
/// sebentar untuk investigasi, lalu dihapus.
const AUTH_ARTIFACT_RETENTION_DAYS: i64 = 30;

/// Penanda nama pada data orang yang sudah dianonimkan.
pub const ANONYMIZED_NAME: &str = "(data dihapus)";

/// Ringkasan satu putaran retensi (F1.06).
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

/// F1.06 (UU PDP): terapkan kebijakan retensi dari `core_security_settings`.
///
/// - Log audit lebih tua dari `audit_retention_days` dihapus. Trigger append-only hanya
///   mengizinkan ini bila `edutren.audit_purge` menyala di transaksi yang sama dan baris
///   berumur > 365 hari (batas bawah keras, migrasi 097).
/// - Refresh token kedaluwarsa/dicabut, token aktivasi terpakai/kedaluwarsa, dan hitungan
///   login usang lebih dari 30 hari dihapus.
/// - Data orang yang dihapus (`deleted_at`) lebih lama dari
///   `deleted_person_retention_days` dianonimkan: identitas dan kontak dikosongkan,
///   baris tetap ada agar referensi riwayat (nilai, transaksi) tidak rusak.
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
    tx.commit().await?;
    Ok(RetentionReport {
        audit_logs,
        refresh_tokens,
        activation_tokens,
        login_attempts,
        persons_anonymized,
    })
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
