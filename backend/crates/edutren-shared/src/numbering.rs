//! Document numbering (K-51): one token render engine and one issuer
//! (`core_number_formats` + `core_sequences`). Used by the
//! `/api/v1/number-formats/preview` preview and all number issuers (invoices, journals, POS, letters).
//!
//! Recognized tokens (processed in order): `{TAHUN}`, `{TAHUN_MASUK}`, `{TAHUN_HIJRIAH}`, `{YY}`, `{BULAN}`, `{BULAN_ROMAWI}`, `{TANGGAL}`, `{KLASIFIKASI}`, `{KODE_PRODI}`, `{PROGRAM}`, `{KODE_LEMBAGA}`, `{KODE_UNIT}`, `{SEQ}`, `{SEQ:n}`, `{SEQ5}`, plus Indonesian lowercase aliases `{nomor}`, `{kode_unit}`, `{kode_surat}`, `{bulan}`, `{bulan_romawi}`, `{tahun}`, `{tanggal}`.
use chrono::{DateTime, Datelike, Utc};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use crate::AppError;

pub const ROMAN: [&str; 12] = [
    "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII",
];

/// Non-sequence token values for one render.
#[derive(Debug, Clone, Default)]
pub struct PatternContext<'a> {
    pub classification: Option<&'a str>,
    pub prodi_code: Option<&'a str>,
    pub program: Option<&'a str>,
    pub institution_code: Option<&'a str>,
    pub unit_code: Option<&'a str>,
}

/// Format subject for one document type. Known type → its subject; empty or
/// unknown → `LETTER` (legacy behavior: all letters use the letter subject).
pub fn subject_for_kind(kind: &str) -> &'static str {
    match kind.trim().to_ascii_uppercase().as_str() {
        "INVOICE" | "INVOICES" => "INVOICE",
        "RECEIPT" => "RECEIPT",
        "JOURNAL" => "JOURNAL",
        "POS_SALE" | "POS" => "POS_SALE",
        "STUDENT" | "NIS" | "NIM" => "STUDENT",
        "EMPLOYEE" | "NIP" => "EMPLOYEE",
        "FOUNDATION_PERSON" | "NIY" => "FOUNDATION_PERSON",
        "CERTIFICATE" => "CERTIFICATE",
        "TRANSFER" => "TRANSFER",
        _ => "LETTER",
    }
}

/// Normalize a document type: uppercase, no surrounding spaces; empty → `None`.
pub fn normalize_kind(raw: Option<&str>) -> Option<String> {
    raw.map(|k| k.trim().to_ascii_uppercase())
        .filter(|k| !k.is_empty())
}

/// Render a tokenized number pattern without advancing the sequence.
pub fn render_pattern_at(
    pattern: &str,
    seq: i64,
    padding: usize,
    ctx: &PatternContext<'_>,
    now: DateTime<Utc>,
) -> String {
    let year = now.year();
    let yy = format!("{:02}", year % 100);
    let hijri = year - 578; // approximate Hijri year for quick numbering
    let month_roman = ROMAN[(now.month() as usize).saturating_sub(1).min(11)];

    let month_str = format!("{:02}", now.month());
    let day_str = format!("{:02}-{:02}-{year:04}", now.day(), now.month());
    let cls = ctx.classification.unwrap_or("PP.03");
    let inst = ctx.institution_code.unwrap_or("LEMBAGA");
    let unit = ctx.unit_code.or(ctx.prodi_code).unwrap_or(inst);

    let out = pattern
        .replace("{TAHUN_MASUK}", &year.to_string())
        .replace("{TAHUN_HIJRIAH}", &hijri.to_string())
        .replace("{TAHUN}", &year.to_string())
        .replace("{tahun}", &year.to_string())
        .replace("{YY}", &yy)
        .replace("{BULAN_ROMAWI}", month_roman)
        .replace("{bulan_romawi}", month_roman)
        .replace("{BULAN}", &month_str)
        .replace("{bulan}", &month_str)
        .replace("{TANGGAL}", &day_str)
        .replace("{tanggal}", &day_str)
        .replace("{KLASIFIKASI}", cls)
        .replace("{kode_surat}", cls)
        .replace("{KODE_PRODI}", ctx.prodi_code.unwrap_or("101"))
        .replace("{PROGRAM}", ctx.program.unwrap_or("UMUM"))
        .replace("{KODE_LEMBAGA}", inst)
        .replace("{KODE_UNIT}", unit)
        .replace("{kode_unit}", unit)
        .replace("{nomor}", "{SEQ}");

    let out = replace_seq_tokens(&out, seq, padding);
    out.replace(
        "{SEQ}",
        &format!("{seq:0width$}", width = padding.clamp(1, 10)),
    )
}

/// Replace `{SEQ:n}` and `{SEQn}`; unknown tokens are left as they are.
fn replace_seq_tokens(input: &str, seq: i64, padding: usize) -> String {
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    while let Some(rel) = input[cursor..].find("{SEQ") {
        let start = cursor + rel;
        let Some(close_rel) = input[start..].find('}') else {
            break;
        };
        let end = start + close_rel;
        let token = &input[start + 4..end];
        out.push_str(&input[cursor..start]);
        let width = if let Some(rest) = token.strip_prefix(':') {
            rest.parse::<usize>().ok().map(|w| w.clamp(1, 10))
        } else if token.is_empty() {
            Some(padding.clamp(1, 10))
        } else {
            token.parse::<usize>().ok().map(|w| w.clamp(1, 10))
        };
        match width {
            Some(w) => out.push_str(&format!("{seq:0w$}")),
            None => out.push_str(&input[start..=end]),
        }
        cursor = end + 1;
    }
    out.push_str(&input[cursor..]);
    out
}

/// Render for the current time.
pub fn render_pattern(
    pattern: &str,
    seq: i32,
    padding: usize,
    classification: Option<&str>,
    prodi_code: Option<&str>,
    program: Option<&str>,
) -> String {
    render_pattern_at(
        pattern,
        seq as i64,
        padding,
        &PatternContext {
            classification,
            prodi_code,
            program,
            institution_code: None,
            unit_code: None,
        },
        indonesian_now(),
    )
}

/// Default format when the (subject, kind) pattern is not configured yet (legacy behavior kept).
pub fn default_pattern(subject: &str) -> &'static str {
    match subject {
        "JOURNAL" => "JRN/{TAHUN}/{BULAN}/{SEQ:5}",
        "POS_SALE" => "POS/{TAHUN}/{BULAN}/{SEQ:5}",
        "POS_PURCHASE" => "PB/{TAHUN}/{BULAN}/{SEQ:5}",
        "POS_CONSIGNMENT_PAYOUT" => "BT/{TAHUN}/{BULAN}/{SEQ:5}",
        "INVOICE" => "INV/{TAHUN}/{BULAN}/{SEQ:5}",
        "RECEIPT" => "KW/{TAHUN}/{BULAN}/{SEQ:5}",
        "CERTIFICATE" => "SERT/{TAHUN}/{BULAN}/{SEQ:5}",
        "LETTER" => "SURAT/{TAHUN}/{BULAN}/{SEQ:5}",
        _ => "{SEQ:5}",
    }
}

/// Reset period used when the (subject) format is not configured yet. Person numbers
/// (NIS, NIP) identify a person for good, so they never restart; documents restart monthly.
pub fn default_reset(subject: &str) -> &'static str {
    match subject {
        "STUDENT" | "EMPLOYEE" => "NEVER",
        _ => "MONTHLY",
    }
}

/// Where the short codes of one list live, e.g. `AST-0007` in `m_assets.mod_assets.asset_code`.
pub struct CodeList {
    pub table: &'static str,
    pub column: &'static str,
    /// Letters before the dash.
    pub prefix: &'static str,
    pub digits: usize,
}

/// The code after the highest one of this workspace, for a record saved without one. Codes typed
/// by hand in another form are left out of the count; two saves at once wait for each other.
pub async fn next_code(
    conn: &mut PgConnection,
    list: &CodeList,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<String, AppError> {
    let CodeList {
        table,
        column,
        prefix,
        digits,
    } = list;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("code:{table}:{scope_id}"))
        .execute(&mut *conn)
        .await?;
    let last: i64 = sqlx::query_scalar(&format!(
        "SELECT COALESCE(MAX(substring({column} FROM $1)::bigint), 0)
         FROM {table} WHERE scope_type = $2 AND scope_id = $3"
    ))
    .bind(format!("^{prefix}-([0-9]{{1,9}})$"))
    .bind(scope_type)
    .bind(scope_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(format!("{prefix}-{:0digits$}", last + 1))
}

/// Format that applies to `(subject, kind)` in one transaction: the kind-specific
/// format in the active scope → the subject default in the active scope → the foundation format →
/// `default_pattern(subject)`. Scope order: the active workspace, then the foundation.
async fn resolve_format_tx(
    conn: &mut PgConnection,
    scope_id: Uuid,
    foundation_id: Option<Uuid>,
    subject: &str,
    kind: Option<&str>,
) -> Result<(String, String, i16), AppError> {
    let mut ids = vec![scope_id];
    if let Some(foundation) = foundation_id
        && foundation != scope_id
    {
        ids.push(foundation);
    }
    let row: Option<(String, String, i16)> = sqlx::query_as(
        r#"
        SELECT pattern, reset_period, padding FROM core_number_formats
        WHERE subject = $1 AND scope_id = ANY($2)
          AND (kind = $3 OR kind IS NULL)
        ORDER BY (scope_id = $4) DESC, (kind IS NOT NULL) DESC, updated_at DESC
        LIMIT 1
        "#,
    )
    .bind(subject)
    .bind(&ids)
    .bind(kind)
    .bind(scope_id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row.unwrap_or_else(|| {
        (
            default_pattern(subject).to_string(),
            "MONTHLY".to_string(),
            5,
        )
    }))
}

/// Like `next_number`, but picks the `kind`-specific format when it exists (falling back
/// to the subject format). Sequence key `(scope, subject, period)`.
pub async fn next_number_with_kind(
    conn: &mut PgConnection,
    scope_id: Uuid,
    foundation_id: Option<Uuid>,
    subject: &str,
    kind: Option<&str>,
    ctx: &PatternContext<'_>,
) -> Result<String, AppError> {
    let kind = normalize_kind(kind);
    let kind = kind.as_deref();
    let now = indonesian_now();
    let (pattern, reset_period, padding) =
        resolve_format_tx(&mut *conn, scope_id, foundation_id, subject, kind).await?;
    let bucket = period_key(&reset_period, now);
    // One sequence source per subject (K-51): different kinds take the next sequence
    // number from the same bucket, only their patterns differ.
    let sequence_key = subject.to_ascii_lowercase();
    let row = sqlx::query(
        r#"
        INSERT INTO core_sequences (id, scope_id, sequence_key, period_key, current_value)
        VALUES ($1, $2, $3, $4, 1)
        ON CONFLICT (scope_id, sequence_key, period_key)
        DO UPDATE SET current_value = core_sequences.current_value + 1, updated_at = NOW()
        RETURNING current_value
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_id)
    .bind(&sequence_key)
    .bind(&bucket)
    .fetch_one(&mut *conn)
    .await?;
    let seq: i64 = row.get("current_value");
    Ok(render_pattern_at(&pattern, seq, padding as usize, ctx, now))
}

/// Render the next number for `(scope_id, subject)` + advance `next_value` atomically
/// in the caller's transaction. The format is taken from `core_number_formats`
/// (this scope or the foundation); when not configured, `default_pattern(subject)` is used.
pub async fn next_number(
    conn: &mut PgConnection,
    scope_id: Uuid,
    foundation_id: Option<Uuid>,
    subject: &str,
    ctx: &PatternContext<'_>,
) -> Result<String, AppError> {
    let now = indonesian_now();
    let mut ids = vec![scope_id];
    if let Some(foundation) = foundation_id
        && foundation != scope_id
    {
        ids.push(foundation);
    }
    let configured: Option<(String, String, i16, i32)> = sqlx::query_as(
        r#"
        SELECT pattern, reset_period, padding, next_value FROM core_number_formats
        WHERE subject = $1 AND scope_id = ANY($2) AND kind IS NULL
        ORDER BY (scope_id = $3) DESC, updated_at DESC
        LIMIT 1
        FOR UPDATE
        "#,
    )
    .bind(subject)
    .bind(&ids)
    .bind(scope_id)
    .fetch_optional(&mut *conn)
    .await?;
    let (pattern, reset_period, padding, configured_next) = match configured {
        Some((pattern, reset, padding, next)) => (pattern, reset, padding, Some(next)),
        None => (
            default_pattern(subject).to_string(),
            default_reset(subject).to_string(),
            5,
            None,
        ),
    };
    let bucket = period_key(&reset_period, now);
    let row = sqlx::query(
        r#"
        INSERT INTO core_sequences (id, scope_id, sequence_key, period_key, current_value)
        VALUES ($1, $2, $3, $4, 1)
        ON CONFLICT (scope_id, sequence_key, period_key)
        DO UPDATE SET current_value = core_sequences.current_value + 1, updated_at = NOW()
        RETURNING current_value
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_id)
    .bind(subject.to_ascii_lowercase())
    .bind(&bucket)
    .fetch_one(&mut *conn)
    .await?;
    let mut seq: i64 = row.get("current_value");
    if let Some(next) = configured_next {
        // A manually higher `next_value` wins; a lower one is ignored to avoid duplicates.
        if next as i64 > seq {
            seq = next as i64;
            sqlx::query("UPDATE core_sequences SET current_value = $1 WHERE scope_id = $2 AND sequence_key = $3 AND period_key = $4")
                .bind(seq)
                .bind(scope_id)
                .bind(subject.to_ascii_lowercase())
                .bind(&bucket)
                .execute(&mut *conn)
                .await?;
        }
        sqlx::query(
            "UPDATE core_number_formats SET next_value = $1, updated_at = NOW()
             WHERE subject = $2 AND scope_id = ANY($3) AND kind IS NULL",
        )
        .bind((seq + 1) as i32)
        .bind(subject)
        .bind(&ids)
        .execute(&mut *conn)
        .await?;
    }
    Ok(render_pattern_at(&pattern, seq, padding as usize, ctx, now))
}

/// Like [`next_number`], but skips a candidate that `taken_sql` reports as already used
/// (a number typed by hand before the sequence existed). `taken_sql` must take `$1` = scope id,
/// `$2` = the candidate number, and return one boolean.
pub async fn next_unused_number(
    conn: &mut PgConnection,
    scope_id: Uuid,
    foundation_id: Option<Uuid>,
    subject: &str,
    taken_sql: &str,
) -> Result<String, AppError> {
    loop {
        let number = next_number(
            &mut *conn,
            scope_id,
            foundation_id,
            subject,
            &PatternContext::default(),
        )
        .await?;
        let taken: bool = sqlx::query_scalar(taken_sql)
            .bind(scope_id)
            .bind(&number)
            .fetch_one(&mut *conn)
            .await?;
        if !taken {
            return Ok(number);
        }
    }
}

/// Subjects recognized across the system (`core_number_formats` table).
pub const SUBJECTS: [&str; 10] = [
    "FOUNDATION_PERSON",
    "STUDENT",
    "EMPLOYEE",
    "LETTER",
    "CERTIFICATE",
    "TRANSFER",
    "INVOICE",
    "RECEIPT",
    "JOURNAL",
    "POS_SALE",
];

/// `sequence_key` di `core_sequences` → subjek `core_number_formats`.
pub fn subject_for_key(sequence_key: &str) -> &'static str {
    match sequence_key {
        "invoice" => "INVOICE",
        "receipt" => "RECEIPT",
        "journal" => "JOURNAL",
        "pos_sale" => "POS_SALE",
        "letter" => "LETTER",
        "student" => "STUDENT",
        "employee" => "EMPLOYEE",
        "foundation_person" => "FOUNDATION_PERSON",
        "certificate" => "CERTIFICATE",
        "transfer" => "TRANSFER",
        "registration" => "REGISTRATION",
        _ => "LETTER",
    }
}

/// The clock whose year and month go into a number. A letter written at 02.00 on 1 January belongs
/// to the new year, though it is still December in UTC.
pub fn indonesian_now() -> DateTime<Utc> {
    Utc::now() + chrono::Duration::hours(7)
}

/// Period key for resetting the sequence (`NEVER` → one bucket, `YEARLY`, `MONTHLY`).
pub fn period_key(reset_period: &str, now: DateTime<Utc>) -> String {
    match reset_period {
        "MONTHLY" => format!("{:04}-{:02}", now.year(), now.month()),
        "YEARLY" => format!("{:04}", now.year()),
        _ => "ALL".to_string(),
    }
}

/// Shared auto-numbering engine used by Letters, Sign, Invoicing, POS, Certificates, and SIAKAD.
pub struct SequenceNumberEngine;

impl SequenceNumberEngine {
    /// Atomically increments the counter for `(scope_id, sequence_key, period_key)` inside
    /// a DB transaction, then renders the number with the pattern stored in
    /// `core_number_formats` for this scope (fallback: `{prefix}/{YYYY}/{MM}/{seq:05}`).
    ///
    /// `reset_period` determines the `period_key`: `NEVER` → `ALL`, `YEARLY` → `YYYY`,
    /// `MONTHLY` → `YYYY-MM`. When no row exists the legacy monthly key is used.
    pub async fn next_formatted(
        conn: &mut PgConnection,
        scope_id: Uuid,
        sequence_key: &str,
        prefix: &str,
    ) -> Result<String, AppError> {
        let subject = subject_for_key(sequence_key);
        let now = indonesian_now();
        let configured: Option<(String, String, i16)> = sqlx::query_as(
            "SELECT pattern, reset_period, padding FROM core_number_formats
             WHERE subject = $1 AND scope_id = $2
             FOR UPDATE",
        )
        .bind(subject)
        .bind(scope_id)
        .fetch_optional(&mut *conn)
        .await?;

        let bucket = match configured.as_ref() {
            Some((_, reset, _)) => period_key(reset, now),
            None => format!("{:04}-{:02}", now.year(), now.month()),
        };
        let row = sqlx::query(
            r#"
            INSERT INTO core_sequences (id, scope_id, sequence_key, period_key, current_value)
            VALUES ($1, $2, $3, $4, 1)
            ON CONFLICT (scope_id, sequence_key, period_key)
            DO UPDATE SET current_value = core_sequences.current_value + 1,
                          updated_at = NOW()
            RETURNING current_value
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(scope_id)
        .bind(sequence_key)
        .bind(&bucket)
        .fetch_one(&mut *conn)
        .await?;
        let seq: i64 = row.get("current_value");

        match configured {
            Some((pattern, _, padding)) => Ok(render_pattern_at(
                &pattern,
                seq,
                padding as usize,
                &PatternContext::default(),
                now,
            )),
            None => Ok(format!(
                "{}/{}/{:02}/{:05}",
                prefix,
                now.year(),
                now.month(),
                seq
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(year: i32, month: u32) -> DateTime<Utc> {
        chrono::TimeZone::with_ymd_and_hms(&Utc, year, month, 5, 0, 0, 0).unwrap()
    }

    #[test]
    fn renders_all_tokens() {
        let ctx = PatternContext {
            classification: Some("PP.03"),
            prodi_code: Some("101"),
            program: Some("SMA"),
            institution_code: Some("LK-01"),
            unit_code: Some("SMK"),
        };
        let out = render_pattern_at(
            "{SEQ:3}/{KLASIFIKASI}/SMAAH/{BULAN_ROMAWI}/{TAHUN}/{BULAN}/{YY}/{KODE_PRODI}/{PROGRAM}/{KODE_LEMBAGA}/{KODE_UNIT}",
            7,
            4,
            &ctx,
            at(2026, 3),
        );
        assert_eq!(out, "007/PP.03/SMAAH/III/2026/03/26/101/SMA/LK-01/SMK");
    }

    #[test]
    fn renders_indonesian_lowercase_tokens() {
        let ctx = PatternContext {
            classification: Some("UND"),
            unit_code: Some("HUMAS"),
            ..Default::default()
        };
        let out = render_pattern_at(
            "{nomor}/{kode_unit}/{kode_surat}/{bulan}/{bulan_romawi}/{tahun}/{tanggal}",
            12,
            3,
            &ctx,
            at(2026, 3),
        );
        assert_eq!(out, "012/HUMAS/UND/03/III/2026/05-03-2026");
    }

    #[test]
    fn seq_variants_and_unknown_tokens_survive() {
        let ctx = PatternContext::default();
        assert_eq!(
            render_pattern_at("A-{SEQ5}-{SEQ}-{SEQ:2}-{SEQ:x}", 12, 4, &ctx, at(2026, 1)),
            "A-00012-0012-12-{SEQ:x}"
        );
        assert_eq!(
            render_pattern_at("INV/{TAHUN}/{BULAN}/{SEQ:5}", 42, 4, &ctx, at(2026, 9)),
            "INV/2026/09/00042"
        );
    }

    #[test]
    fn period_buckets_and_defaults() {
        let now = at(2026, 11);
        assert_eq!(period_key("NEVER", now), "ALL");
        assert_eq!(period_key("YEARLY", now), "2026");
        assert_eq!(period_key("MONTHLY", now), "2026-11");
        assert_eq!(default_pattern("INVOICE"), "INV/{TAHUN}/{BULAN}/{SEQ:5}");
        assert_eq!(default_pattern("STUDENT"), "{SEQ:5}");
        assert_eq!(subject_for_key("invoice"), "INVOICE");
        assert_eq!(subject_for_key("pos_sale"), "POS_SALE");
        assert_eq!(subject_for_key("letter"), "LETTER");
    }

    #[test]
    fn person_numbers_never_restart_by_default() {
        assert_eq!(default_reset("STUDENT"), "NEVER");
        assert_eq!(default_reset("EMPLOYEE"), "NEVER");
        assert_eq!(default_reset("INVOICE"), "MONTHLY");
        assert_eq!(period_key(default_reset("STUDENT"), at(2026, 11)), "ALL");
    }

    #[test]
    fn kind_selects_subject_and_is_normalized() {
        assert_eq!(subject_for_kind("UNDANGAN"), "LETTER");
        assert_eq!(subject_for_kind("invoice"), "INVOICE");
        assert_eq!(subject_for_kind(""), "LETTER");
        assert_eq!(normalize_kind(Some(" undangan ")), Some("UNDANGAN".into()));
        assert_eq!(normalize_kind(Some("  ")), None);
        assert_eq!(normalize_kind(None), None);
    }
}
