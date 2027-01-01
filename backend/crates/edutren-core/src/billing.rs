//! Billing items: who a charge applies to, when it is issued, and issuing it.
//!
//! The kernel owns this because it reads students and classes across modules and because the
//! scheduler issues due items without the invoicing module's process. The HTTP endpoints are in
//! `mod-invoicing/src/billing.rs`.
//!
//! Every query here runs in a system transaction and carries its own scope predicate: a
//! Foundation item covers the institutions of that Foundation, an institution item only its own
//! students. Bills always belong to the student's institution.

use chrono::{DateTime, Datelike, Days, Months, NaiveDate, Utc};
use edutren_shared::{AppError, AuditEntry, AuditRecorder, SequenceNumberEngine};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, types::Json};
use uuid::Uuid;

use crate::{
    db::begin_system_tx, registry::ScopeType, scheduler::jobs::local_date, state::AppState,
};

/// Period key of an item without a schedule: each student is billed once.
pub const ONCE: &str = "ONCE";
/// Upper bound of issued periods in one scheduler run; the rest follows in the next run.
const MAX_ISSUES_PER_RUN: usize = 400;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassRef {
    pub institution_id: Uuid,
    /// Class name, not its id: a class gets a new row every semester.
    pub name: String,
}

/// Students a billing item applies to. Different criteria narrow each other, values of one
/// criterion widen it (class and grade level count as one criterion). `student_ids` are added
/// on top and `excluded_student_ids` removed at the end.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Audience {
    /// Every active student. Must be asked for: an empty audience is an error.
    pub everyone: bool,
    pub institution_ids: Vec<Uuid>,
    pub classes: Vec<ClassRef>,
    pub grade_level_ids: Vec<Uuid>,
    pub entry_years: Vec<i32>,
    pub genders: Vec<String>,
    pub student_ids: Vec<Uuid>,
    pub excluded_student_ids: Vec<Uuid>,
}

impl Audience {
    fn by_criteria(&self) -> bool {
        self.everyone
            || !(self.institution_ids.is_empty()
                && self.classes.is_empty()
                && self.grade_level_ids.is_empty()
                && self.entry_years.is_empty()
                && self.genders.is_empty())
    }

    pub fn validate(&self) -> Result<(), AppError> {
        if !self.by_criteria() && self.student_ids.is_empty() {
            return Err(AppError::bad_request(
                "BILLING_AUDIENCE_EMPTY",
                "Pilih siapa yang ditagih: semua siswa, menurut kriteria, atau nama tertentu.",
            ));
        }
        if self
            .genders
            .iter()
            .any(|g| !matches!(g.as_str(), "L" | "P"))
        {
            return Err(AppError::bad_request(
                "BILLING_GENDER_INVALID",
                "Jenis kelamin harus L atau P.",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ScheduleKind {
    Manual,
    Daily,
    Weekly,
    Monthly,
    Semester,
    Yearly,
    Dates,
}

impl ScheduleKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "MANUAL",
            Self::Daily => "DAILY",
            Self::Weekly => "WEEKLY",
            Self::Monthly => "MONTHLY",
            Self::Semester => "SEMESTER",
            Self::Yearly => "YEARLY",
            Self::Dates => "DATES",
        }
    }

    fn parse(value: &str) -> Result<Self, AppError> {
        [
            Self::Manual,
            Self::Daily,
            Self::Weekly,
            Self::Monthly,
            Self::Semester,
            Self::Yearly,
            Self::Dates,
        ]
        .into_iter()
        .find(|kind| kind.as_str() == value)
        .ok_or_else(|| AppError::Internal(format!("jadwal tagihan tidak dikenal: {value}")))
    }

    fn months(self) -> Option<u32> {
        match self {
            Self::Monthly => Some(1),
            Self::Semester => Some(6),
            Self::Yearly => Some(12),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedule {
    pub kind: ScheduleKind,
    /// First issue date; the later ones are counted from it.
    #[serde(default)]
    pub starts_on: Option<NaiveDate>,
    #[serde(default)]
    pub ends_on: Option<NaiveDate>,
    /// Daily only: 1 = Monday to 7 = Sunday. Empty = every day.
    #[serde(default)]
    pub weekdays: Vec<i16>,
    /// `DATES` only.
    #[serde(default)]
    pub run_dates: Vec<NaiveDate>,
}

impl Schedule {
    /// Drops the fields that do not belong to the kind and checks the rest.
    pub fn normalized(mut self) -> Result<Self, AppError> {
        if self.kind != ScheduleKind::Daily {
            self.weekdays.clear();
        }
        if self.kind != ScheduleKind::Dates {
            self.run_dates.clear();
        }
        if matches!(self.kind, ScheduleKind::Manual | ScheduleKind::Dates) {
            self.starts_on = None;
            self.ends_on = None;
        }
        self.weekdays.sort_unstable();
        self.weekdays.dedup();
        self.run_dates.sort_unstable();
        self.run_dates.dedup();
        if self.weekdays.iter().any(|day| !(1..=7).contains(day)) {
            return Err(AppError::bad_request(
                "BILLING_WEEKDAY_INVALID",
                "Hari terbit harus Senin sampai Minggu.",
            ));
        }
        match self.kind {
            ScheduleKind::Manual => {}
            ScheduleKind::Dates if self.run_dates.is_empty() => {
                return Err(AppError::bad_request(
                    "BILLING_DATES_EMPTY",
                    "Isi minimal satu tanggal terbit.",
                ));
            }
            ScheduleKind::Dates => {}
            _ if self.starts_on.is_none() => {
                return Err(AppError::bad_request(
                    "BILLING_START_REQUIRED",
                    "Isi tanggal terbit pertama.",
                ));
            }
            _ => {}
        }
        if let (Some(start), Some(end)) = (self.starts_on, self.ends_on)
            && end < start
        {
            return Err(AppError::bad_request(
                "BILLING_END_BEFORE_START",
                "Tanggal berakhir tidak boleh sebelum tanggal terbit pertama.",
            ));
        }
        Ok(self)
    }

    /// The first issue date on or after `from`, or `None` when the schedule is over.
    pub fn next_on_or_after(&self, from: NaiveDate) -> Option<NaiveDate> {
        let next = match self.kind {
            ScheduleKind::Manual => None,
            ScheduleKind::Dates => self.run_dates.iter().copied().find(|date| *date >= from),
            ScheduleKind::Daily => {
                let first = from.max(self.starts_on?);
                (0..7)
                    .filter_map(|offset| first.checked_add_days(Days::new(offset)))
                    .find(|date| {
                        let day = i16::try_from(date.weekday().number_from_monday()).unwrap_or(0);
                        self.weekdays.is_empty() || self.weekdays.contains(&day)
                    })
            }
            ScheduleKind::Weekly => {
                let start = self.starts_on?;
                let behind = (from - start).num_days().max(0);
                let weeks = u64::try_from((behind + 6) / 7).ok()?;
                start.checked_add_days(Days::new(weeks * 7))
            }
            ScheduleKind::Monthly | ScheduleKind::Semester | ScheduleKind::Yearly => {
                let start = self.starts_on?;
                let step = self.kind.months()?;
                let months = (from.year() - start.year()) * 12 + from.month0().cast_signed()
                    - start.month0().cast_signed();
                let passed = u32::try_from(months.max(0)).ok()? / step;
                // Counted from the first date, so the 31st returns after a short month.
                (passed..passed + 2)
                    .filter_map(|n| start.checked_add_months(Months::new(n * step)))
                    .find(|date| *date >= from)
            }
        }?;
        self.ends_on.is_none_or(|end| next <= end).then_some(next)
    }
}

const MONTHS: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];

/// A date as people write it, e.g. "10 Januari 2027".
pub fn long_date(on: NaiveDate) -> String {
    format!(
        "{} {} {}",
        on.day(),
        MONTHS[on.month0() as usize],
        on.year()
    )
}

/// Bill title, e.g. "SPP Januari 2027". Semesters follow the school year: July to December is
/// odd, January to June even.
pub fn bill_title(name: &str, kind: ScheduleKind, on: NaiveDate) -> String {
    let month = MONTHS[on.month0() as usize];
    let year = on.year();
    match kind {
        ScheduleKind::Manual => name.to_string(),
        ScheduleKind::Daily | ScheduleKind::Dates => format!("{name} {}", long_date(on)),
        ScheduleKind::Weekly => format!("{name} pekan {}", long_date(on)),
        ScheduleKind::Monthly => format!("{name} {month} {year}"),
        ScheduleKind::Semester if on.month() >= 7 => {
            format!("{name} Semester Ganjil {year}/{}", year + 1)
        }
        ScheduleKind::Semester => format!("{name} Semester Genap {}/{year}", year - 1),
        ScheduleKind::Yearly => format!("{name} {year}"),
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct BillingItem {
    pub id: Uuid,
    pub scope_type: String,
    pub scope_id: Uuid,
    pub name: String,
    pub amount_minor: i64,
    pub audience: Json<Audience>,
    pub schedule_kind: String,
    pub starts_on: Option<NaiveDate>,
    pub ends_on: Option<NaiveDate>,
    pub weekdays: Vec<i16>,
    pub run_dates: Vec<NaiveDate>,
    pub due_days: i32,
    pub status: String,
    pub next_run_on: Option<NaiveDate>,
    pub last_run_on: Option<NaiveDate>,
}

pub const ITEM_COLUMNS: &str = "id, scope_type, scope_id, name, amount_minor, audience, \
     schedule_kind, starts_on, ends_on, weekdays, run_dates, due_days, status, next_run_on, \
     last_run_on";

impl BillingItem {
    pub fn schedule(&self) -> Result<Schedule, AppError> {
        Ok(Schedule {
            kind: ScheduleKind::parse(&self.schedule_kind)?,
            starts_on: self.starts_on,
            ends_on: self.ends_on,
            weekdays: self.weekdays.clone(),
            run_dates: self.run_dates.clone(),
        })
    }

    pub fn scope(&self) -> ScopeType {
        if self.scope_type == ScopeType::Foundation.as_str() {
            ScopeType::Foundation
        } else {
            ScopeType::Institution
        }
    }
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Recipient {
    pub student_id: Uuid,
    pub full_name: String,
    pub nis: Option<String>,
    pub gender: Option<String>,
    pub entry_year: Option<i32>,
    pub class_name: Option<String>,
    pub institution_id: Uuid,
    pub institution_name: String,
    #[serde(skip)]
    pub person_id: Uuid,
    /// The institution uses the invoicing module; without it nobody there could take payment.
    #[serde(skip)]
    pub billable: bool,
}

/// Active students of a workspace (`$1` scope type, `$2` scope id) with their current classes:
/// the memberships of the active semester, else the class on the student row, else the class
/// name typed on the student (institutions that do not use study groups).
const STUDENT_POOL: &str = r#"
    SELECT s.id AS student_id, s.full_name, s.nis, s.gender, s.person_id,
           COALESCE(s.entry_year, EXTRACT(YEAR FROM s.enrolled_on))::int AS entry_year,
           s.scope_id AS institution_id, i.name AS institution_name,
           n.class_names, c.grades AS grade_ids,
           array_to_string(n.class_names, ', ') AS class_name,
           EXISTS (SELECT 1 FROM core_workspace_modules w
                   WHERE w.scope_type = 'INSTITUTION' AND w.scope_id = s.scope_id
                     AND w.module_code = 'invoicing' AND w.is_enabled) AS billable
    FROM m_students.mod_students s
    JOIN core_institutions i ON i.id = s.scope_id AND i.deleted_at IS NULL
    LEFT JOIN LATERAL (
        SELECT array_agg(DISTINCT g.name ORDER BY g.name) AS names,
               array_agg(DISTINCT g.grade_level_id) AS grades
        FROM m_academic.edu_study_groups g
        WHERE g.id = ANY (COALESCE(
            (SELECT array_agg(m.study_group_id)
             FROM m_academic.edu_study_group_memberships m
             JOIN m_academic.edu_study_groups mg ON mg.id = m.study_group_id
             JOIN m_academic.edu_academic_periods p ON p.id = mg.period_id
             WHERE m.student_id = s.id AND p.is_active),
            ARRAY[s.study_group_id]))
    ) c ON TRUE
    CROSS JOIN LATERAL (
        SELECT COALESCE(c.names::text[], CASE WHEN btrim(s.grade) <> '' THEN ARRAY[btrim(s.grade)] END) AS class_names
    ) n
    WHERE s.scope_type = 'INSTITUTION' AND s.status = 'ACTIVE' AND s.person_id IS NOT NULL
      AND (($1 = 'INSTITUTION' AND s.scope_id = $2) OR ($1 = 'FOUNDATION' AND i.foundation_id = $2))
      AND EXISTS (SELECT 1 FROM core_person_roles r
                  WHERE r.person_id = s.person_id AND r.role = 'STUDENT'
                    AND r.scope_type = 'INSTITUTION' AND r.scope_id = s.scope_id
                    AND r.valid_to IS NULL)
"#;

/// The students of an audience, and the names of institutions left out because their invoicing
/// module is off.
pub async fn recipients(
    conn: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    audience: &Audience,
) -> Result<(Vec<Recipient>, Vec<String>), AppError> {
    let class_institutions: Vec<Uuid> = audience.classes.iter().map(|c| c.institution_id).collect();
    let class_names: Vec<&str> = audience.classes.iter().map(|c| c.name.as_str()).collect();
    let sql = format!(
        r#"
        WITH pool AS ({STUDENT_POOL})
        SELECT student_id, full_name, nis, gender, person_id, entry_year, institution_id,
               institution_name, class_name, billable
        FROM pool
        WHERE (student_id = ANY ($10)
               OR ($3
                   AND (cardinality($4::uuid[]) = 0 OR institution_id = ANY ($4))
                   AND ((cardinality($5::uuid[]) = 0 AND cardinality($7::uuid[]) = 0)
                        OR grade_ids && $7
                        OR EXISTS (SELECT 1 FROM unnest($5::uuid[], $6::text[]) AS k(institution, name)
                                   WHERE k.institution = pool.institution_id
                                     AND k.name = ANY (pool.class_names)))
                   AND (cardinality($8::int[]) = 0 OR entry_year = ANY ($8))
                   AND (cardinality($9::text[]) = 0 OR gender = ANY ($9))))
          AND student_id <> ALL ($11)
        ORDER BY institution_name, institution_id, full_name, student_id
        "#
    );
    let rows: Vec<Recipient> = sqlx::query_as(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(audience.by_criteria())
        .bind(&audience.institution_ids)
        .bind(class_institutions)
        .bind(class_names)
        .bind(&audience.grade_level_ids)
        .bind(&audience.entry_years)
        .bind(&audience.genders)
        .bind(&audience.student_ids)
        .bind(&audience.excluded_student_ids)
        .fetch_all(conn)
        .await?;
    let (billable, off): (Vec<_>, Vec<_>) = rows.into_iter().partition(|row| row.billable);
    let mut skipped: Vec<String> = off.into_iter().map(|row| row.institution_name).collect();
    skipped.dedup();
    Ok((billable, skipped))
}

/// Active students whose name or NIS matches, for picking recipients by name.
pub async fn search_students(
    conn: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    query: &str,
    limit: i64,
) -> Result<Vec<Recipient>, AppError> {
    let sql = format!(
        "WITH pool AS ({STUDENT_POOL})
         SELECT student_id, full_name, nis, gender, person_id, entry_year, institution_id,
                institution_name, class_name, billable
         FROM pool WHERE full_name ILIKE $3 OR nis ILIKE $3
         ORDER BY full_name, student_id LIMIT $4"
    );
    let escaped = query
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    Ok(sqlx::query_as(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(format!("%{escaped}%"))
        .bind(limit)
        .fetch_all(conn)
        .await?)
}

/// Names of chosen students, also ones that are no longer active, for showing a saved item.
pub async fn student_names(
    conn: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    ids: &[Uuid],
) -> Result<Vec<(Uuid, String)>, AppError> {
    Ok(sqlx::query_as(
        "SELECT s.id, s.full_name FROM m_students.mod_students s
         JOIN core_institutions i ON i.id = s.scope_id
         WHERE s.id = ANY ($3) AND s.scope_type = 'INSTITUTION'
           AND (($1 = 'INSTITUTION' AND s.scope_id = $2) OR ($1 = 'FOUNDATION' AND i.foundation_id = $2))
         ORDER BY s.full_name",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(ids)
    .fetch_all(conn)
    .await?)
}

#[derive(Debug, Serialize, FromRow)]
pub struct InstitutionOption {
    pub id: Uuid,
    pub name: String,
    pub billable: bool,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ClassOption {
    pub institution_id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct GradeOption {
    pub id: Uuid,
    pub name: String,
    /// Empty for a grade level the Foundation shares with its institutions.
    pub institution_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct AudienceOptions {
    pub institutions: Vec<InstitutionOption>,
    pub classes: Vec<ClassOption>,
    pub grade_levels: Vec<GradeOption>,
    pub entry_years: Vec<i32>,
}

/// Values to choose from: only classes, grades, and years that have active students.
pub async fn audience_options(
    conn: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<AudienceOptions, AppError> {
    let institutions = sqlx::query_as(
        "SELECT i.id, i.name,
                EXISTS (SELECT 1 FROM core_workspace_modules w
                        WHERE w.scope_type = 'INSTITUTION' AND w.scope_id = i.id
                          AND w.module_code = 'invoicing' AND w.is_enabled) AS billable
         FROM core_institutions i
         WHERE i.deleted_at IS NULL
           AND (($1 = 'INSTITUTION' AND i.id = $2) OR ($1 = 'FOUNDATION' AND i.foundation_id = $2))
         ORDER BY i.name, i.id",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *conn)
    .await?;
    let classes = sqlx::query_as(&format!(
        "WITH pool AS ({STUDENT_POOL})
         SELECT DISTINCT institution_id, name FROM pool, unnest(class_names) AS name
         ORDER BY institution_id, name"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *conn)
    .await?;
    let grade_levels = sqlx::query_as(&format!(
        "WITH pool AS ({STUDENT_POOL})
         SELECT g.id, g.name,
                CASE WHEN g.scope_type = 'INSTITUTION' THEN g.scope_id END AS institution_id
         FROM m_academic.edu_grade_levels g
         WHERE g.id IN (SELECT unnest(grade_ids) FROM pool)
         ORDER BY g.sequence, g.name, g.id"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *conn)
    .await?;
    let entry_years = sqlx::query_scalar(&format!(
        "WITH pool AS ({STUDENT_POOL})
         SELECT DISTINCT entry_year FROM pool WHERE entry_year IS NOT NULL ORDER BY 1 DESC"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(AudienceOptions {
        institutions,
        classes,
        grade_levels,
        entry_years,
    })
}

/// Reads one item of the workspace and locks it, so an issue by hand and the scheduler wait
/// for each other.
pub async fn lock_item(
    conn: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    id: Uuid,
) -> Result<BillingItem, AppError> {
    sqlx::query_as(&format!(
        "SELECT {ITEM_COLUMNS} FROM m_invoicing.mod_billing_items
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| AppError::not_found("BILLING_ITEM_NOT_FOUND", "Item tagihan tidak ditemukan."))
}

#[derive(Debug, Clone, Serialize)]
pub struct Issued {
    pub title: String,
    /// Bills made now.
    pub created: usize,
    /// Recipients that already had the bill of this period.
    pub already_billed: usize,
    pub total_minor: i64,
    pub skipped_institutions: Vec<String>,
}

/// Who and what triggered an issue.
#[derive(Debug, Clone, Copy)]
pub enum Trigger {
    User(Uuid),
    Schedule,
}

/// Makes the bills of one item and period for the students that do not have them yet. The
/// caller holds the item's row lock.
///
/// `issued_on` is the issue date of the period: the title and the period key come from it. The
/// due date counts from `today`, so a late catch-up still leaves time to pay.
pub async fn issue(
    conn: &mut PgConnection,
    item: &BillingItem,
    issued_on: NaiveDate,
    today: NaiveDate,
    trigger: Trigger,
) -> Result<Issued, AppError> {
    let kind = ScheduleKind::parse(&item.schedule_kind)?;
    let period = match kind {
        ScheduleKind::Manual => ONCE.to_string(),
        _ => issued_on.to_string(),
    };
    let title = bill_title(&item.name, kind, issued_on);
    let due_on = today + chrono::Duration::days(i64::from(item.due_days));
    let (all, skipped_institutions) =
        recipients(&mut *conn, item.scope(), item.scope_id, &item.audience).await?;
    let billed: Vec<Uuid> = sqlx::query_scalar(
        "SELECT student_id FROM m_invoicing.mod_invoices
         WHERE billing_item_id = $1 AND billing_period = $2",
    )
    .bind(item.id)
    .bind(&period)
    .fetch_all(&mut *conn)
    .await?;
    let billed: std::collections::HashSet<Uuid> = billed.into_iter().collect();
    let total_recipients = all.len();
    let mut new: Vec<Recipient> = all
        .into_iter()
        .filter(|row| !billed.contains(&row.student_id))
        .collect();
    let already_billed = total_recipients - new.len();
    // One order of institutions for every issue, so two issues never wait for each other's
    // number sequence. The sort is stable: names stay alphabetical.
    new.sort_by_key(|row| row.institution_id);

    if !new.is_empty() {
        let mut numbers = Vec::with_capacity(new.len());
        for row in &new {
            numbers.push(
                SequenceNumberEngine::next_formatted(
                    &mut *conn,
                    row.institution_id,
                    "invoice",
                    "INV",
                )
                .await?,
            );
        }
        let ids: Vec<Uuid> = new.iter().map(|_| Uuid::now_v7()).collect();
        sqlx::query(
            "INSERT INTO m_invoicing.mod_invoices
                (id, scope_type, scope_id, invoice_number, student_id, person_id, total_minor,
                 title, due_on, due_date, billing_item_id, billing_period)
             SELECT n.id, 'INSTITUTION', n.scope_id, n.number, n.student_id, n.person_id, $6,
                    $7, $8, $8, $9, $10
             FROM unnest($1::uuid[], $2::uuid[], $3::text[], $4::uuid[], $5::uuid[])
                  AS n(id, scope_id, number, student_id, person_id)",
        )
        .bind(&ids)
        .bind(new.iter().map(|r| r.institution_id).collect::<Vec<_>>())
        .bind(numbers)
        .bind(new.iter().map(|r| r.student_id).collect::<Vec<_>>())
        .bind(new.iter().map(|r| r.person_id).collect::<Vec<_>>())
        .bind(item.amount_minor)
        .bind(&title)
        .bind(due_on)
        .bind(item.id)
        .bind(&period)
        .execute(&mut *conn)
        .await?;
        sqlx::query(
            "INSERT INTO m_invoicing.mod_invoice_ledgers (id, invoice_id, label, amount_minor)
             SELECT gen_random_uuid(), n.id, $2, $3 FROM unnest($1::uuid[]) AS n(id)",
        )
        .bind(&ids)
        .bind(&item.name)
        .bind(item.amount_minor)
        .execute(&mut *conn)
        .await?;
    }

    let created = new.len();
    let total_minor = i64::try_from(created)
        .ok()
        .and_then(|count| item.amount_minor.checked_mul(count))
        .ok_or_else(|| AppError::Internal("total tagihan melebihi batas".into()))?;
    sqlx::query(
        "INSERT INTO m_invoicing.mod_billing_runs
            (id, scope_type, scope_id, billing_item_id, billing_period, title, invoice_count,
             total_minor, automatic)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (billing_item_id, billing_period) DO UPDATE
         SET invoice_count = mod_billing_runs.invoice_count + EXCLUDED.invoice_count,
             total_minor = mod_billing_runs.total_minor + EXCLUDED.total_minor,
             last_error = NULL, updated_at = NOW()",
    )
    .bind(Uuid::now_v7())
    .bind(&item.scope_type)
    .bind(item.scope_id)
    .bind(item.id)
    .bind(&period)
    .bind(&title)
    .bind(i32::try_from(created).unwrap_or(i32::MAX))
    .bind(total_minor)
    .bind(matches!(trigger, Trigger::Schedule))
    .execute(&mut *conn)
    .await?;

    let foundation = item.scope() == ScopeType::Foundation;
    AuditRecorder::record(
        &mut *conn,
        AuditEntry {
            actor_user_id: match trigger {
                Trigger::User(id) => Some(id),
                Trigger::Schedule => None,
            },
            foundation_id: foundation.then_some(item.scope_id),
            institution_id: (!foundation).then_some(item.scope_id),
            entity_table: "mod_billing_items",
            entity_id: item.id,
            action: "BILLING_ISSUED",
            before_state: None,
            after_state: Some(serde_json::json!({
                "period": period,
                "created": created,
                "already_billed": already_billed,
                "total_minor": total_minor,
            })),
            ip_address: None,
        },
    )
    .await?;
    Ok(Issued {
        title,
        created,
        already_billed,
        total_minor,
        skipped_institutions,
    })
}

/// Issues every scheduled item whose date has come. One item and period per transaction: a
/// failure is recorded on that item, retried in the next run, and does not hold up the others.
/// Periods missed while the server was off are issued one by one.
pub async fn run_due(state: &AppState, now: DateTime<Utc>) -> Result<usize, AppError> {
    let today = local_date(now);
    let mut failed: Vec<Uuid> = Vec::new();
    let mut created = 0;
    for _ in 0..MAX_ISSUES_PER_RUN {
        let mut tx = begin_system_tx(&state.pool).await?;
        let item: Option<BillingItem> = sqlx::query_as(&format!(
            "SELECT {ITEM_COLUMNS} FROM m_invoicing.mod_billing_items b
             WHERE b.status = 'ACTIVE' AND b.next_run_on <= $1 AND b.id <> ALL ($2)
               AND EXISTS (SELECT 1 FROM core_workspace_modules w
                           WHERE w.scope_type = b.scope_type AND w.scope_id = b.scope_id
                             AND w.module_code = 'invoicing' AND w.is_enabled)
             ORDER BY b.next_run_on, b.id LIMIT 1 FOR UPDATE SKIP LOCKED"
        ))
        .bind(today)
        .bind(&failed)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(item) = item else { break };
        let Some(period) = item.next_run_on else {
            break;
        };
        match issue_scheduled(&mut tx, &item, period, today).await {
            Ok(issued) => {
                tx.commit().await?;
                created += issued.created;
            }
            Err(error) => {
                tx.rollback().await?;
                tracing::warn!(item = %item.id, %period, %error, "tagihan otomatis gagal terbit");
                record_failure(state, &item, period, &error).await?;
                failed.push(item.id);
            }
        }
    }
    Ok(created)
}

async fn issue_scheduled(
    conn: &mut PgConnection,
    item: &BillingItem,
    period: NaiveDate,
    today: NaiveDate,
) -> Result<Issued, AppError> {
    let issued = issue(&mut *conn, item, period, today, Trigger::Schedule).await?;
    let next = item
        .schedule()?
        .next_on_or_after(period + chrono::Duration::days(1));
    sqlx::query(
        "UPDATE m_invoicing.mod_billing_items
         SET last_run_on = $4, next_run_on = $5,
             status = CASE WHEN $5::date IS NULL THEN 'ENDED' ELSE status END, updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(item.id)
    .bind(&item.scope_type)
    .bind(item.scope_id)
    .bind(period)
    .bind(next)
    .execute(&mut *conn)
    .await?;
    notify(
        conn,
        item,
        "INFO",
        &format!("{} terbit otomatis", issued.title),
        &format!(
            "{} tagihan dibuat, total {}.",
            issued.created,
            edutren_shared::money::rupiah(issued.total_minor)
        ),
        &format!("billing-issued:{}:{period}", item.id),
    )
    .await?;
    Ok(issued)
}

async fn record_failure(
    state: &AppState,
    item: &BillingItem,
    period: NaiveDate,
    error: &AppError,
) -> Result<(), AppError> {
    let title = bill_title(
        &item.name,
        ScheduleKind::parse(&item.schedule_kind)?,
        period,
    );
    let mut tx = begin_system_tx(&state.pool).await?;
    sqlx::query(
        "INSERT INTO m_invoicing.mod_billing_runs
            (id, scope_type, scope_id, billing_item_id, billing_period, title, automatic, last_error)
         VALUES ($1, $2, $3, $4, $5, $6, TRUE, $7)
         ON CONFLICT (billing_item_id, billing_period) DO UPDATE
         SET last_error = EXCLUDED.last_error, updated_at = NOW()",
    )
    .bind(Uuid::now_v7())
    .bind(&item.scope_type)
    .bind(item.scope_id)
    .bind(item.id)
    .bind(period.to_string())
    .bind(&title)
    .bind(error.to_string())
    .execute(&mut *tx)
    .await?;
    notify(
        &mut tx,
        item,
        "WARNING",
        &format!("{title} belum terbit"),
        "Penerbitan otomatis gagal dan akan dicoba lagi tiap jam. Buka item tagihan untuk memeriksanya.",
        &format!("billing-failed:{}:{period}", item.id),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn notify(
    conn: &mut PgConnection,
    item: &BillingItem,
    kind: &str,
    title: &str,
    body: &str,
    dedupe_key: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO core_notifications
            (id, scope_type, scope_id, audience, role_code, kind, title, body, link, event_code,
             dedupe_key, payload)
         VALUES ($1, $2, $3, 'admin', 'TREASURER', $4, $5, $6, '/modules/invoicing/bulk-invoices',
                 'invoicing.billing_item', $7, $8)
         ON CONFLICT DO NOTHING",
    )
    .bind(Uuid::now_v7())
    .bind(&item.scope_type)
    .bind(item.scope_id)
    .bind(kind)
    .bind(title)
    .bind(body)
    .bind(dedupe_key)
    .bind(serde_json::json!({ "billing_item_id": item.id }))
    .execute(conn)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> NaiveDate {
        text.parse().expect("tanggal uji")
    }

    fn schedule(kind: ScheduleKind, start: &str) -> Schedule {
        Schedule {
            kind,
            starts_on: Some(day(start)),
            ends_on: None,
            weekdays: vec![],
            run_dates: vec![],
        }
    }

    /// The issue dates after one another, as the scheduler walks them.
    fn walk(schedule: &Schedule, from: &str, count: usize) -> Vec<String> {
        let mut from = day(from);
        let mut dates = Vec::new();
        while dates.len() < count
            && let Some(next) = schedule.next_on_or_after(from)
        {
            dates.push(next.to_string());
            from = next + chrono::Duration::days(1);
        }
        dates
    }

    #[test]
    fn monthly_keeps_the_day_after_a_short_month() {
        let monthly = schedule(ScheduleKind::Monthly, "2027-01-31");
        assert_eq!(
            walk(&monthly, "2026-12-01", 4),
            ["2027-01-31", "2027-02-28", "2027-03-31", "2027-04-30"]
        );
        assert_eq!(walk(&monthly, "2027-04-10", 1), ["2027-04-30"]);
        assert_eq!(
            walk(&monthly, "2028-02-29", 2),
            ["2028-02-29", "2028-03-31"]
        );
    }

    #[test]
    fn semester_and_year_step_from_the_first_date() {
        assert_eq!(
            walk(
                &schedule(ScheduleKind::Semester, "2026-07-10"),
                "2026-07-11",
                3
            ),
            ["2027-01-10", "2027-07-10", "2028-01-10"]
        );
        assert_eq!(
            walk(
                &schedule(ScheduleKind::Yearly, "2024-02-29"),
                "2024-03-01",
                2
            ),
            ["2025-02-28", "2026-02-28"]
        );
    }

    #[test]
    fn weekly_and_daily() {
        // 2026-12-23 is a Wednesday.
        assert_eq!(
            walk(
                &schedule(ScheduleKind::Weekly, "2026-12-23"),
                "2026-12-24",
                2
            ),
            ["2026-12-30", "2027-01-06"]
        );
        let mut daily = schedule(ScheduleKind::Daily, "2026-12-23");
        daily.weekdays = vec![1, 5];
        assert_eq!(
            walk(&daily, "2026-12-01", 3),
            ["2026-12-25", "2026-12-28", "2027-01-01"]
        );
        daily.weekdays.clear();
        daily.ends_on = Some(day("2026-12-24"));
        assert_eq!(walk(&daily, "2026-12-01", 5), ["2026-12-23", "2026-12-24"]);
    }

    #[test]
    fn dates_are_sorted_and_end() {
        let dates = Schedule {
            kind: ScheduleKind::Dates,
            starts_on: Some(day("2030-01-01")),
            ends_on: None,
            weekdays: vec![],
            run_dates: vec![day("2027-06-01"), day("2027-01-05"), day("2027-06-01")],
        }
        .normalized()
        .unwrap();
        assert_eq!(dates.starts_on, None);
        assert_eq!(walk(&dates, "2027-01-01", 5), ["2027-01-05", "2027-06-01"]);
        assert_eq!(
            schedule(ScheduleKind::Manual, "2027-01-01").next_on_or_after(day("2027-01-01")),
            None
        );
    }

    #[test]
    fn incomplete_schedules_are_refused() {
        let mut monthly = schedule(ScheduleKind::Monthly, "2027-01-10");
        monthly.ends_on = Some(day("2027-01-09"));
        assert!(monthly.clone().normalized().is_err());
        monthly.starts_on = None;
        assert!(monthly.normalized().is_err());
        let mut daily = schedule(ScheduleKind::Daily, "2027-01-10");
        daily.weekdays = vec![8];
        assert!(daily.normalized().is_err());
        assert!(
            schedule(ScheduleKind::Dates, "2027-01-10")
                .normalized()
                .is_err()
        );
    }

    #[test]
    fn titles_name_the_period() {
        let title = |kind, on: &str| bill_title("SPP", kind, day(on));
        assert_eq!(title(ScheduleKind::Manual, "2027-01-10"), "SPP");
        assert_eq!(
            title(ScheduleKind::Monthly, "2027-01-10"),
            "SPP Januari 2027"
        );
        assert_eq!(
            title(ScheduleKind::Weekly, "2027-01-10"),
            "SPP pekan 10 Januari 2027"
        );
        assert_eq!(
            title(ScheduleKind::Semester, "2027-01-10"),
            "SPP Semester Genap 2026/2027"
        );
        assert_eq!(
            title(ScheduleKind::Semester, "2027-07-10"),
            "SPP Semester Ganjil 2027/2028"
        );
        assert_eq!(title(ScheduleKind::Yearly, "2027-07-10"), "SPP 2027");
    }

    #[test]
    fn an_empty_audience_is_refused() {
        assert!(Audience::default().validate().is_err());
        let excluded_only = Audience {
            excluded_student_ids: vec![Uuid::now_v7()],
            ..Audience::default()
        };
        assert!(excluded_only.validate().is_err());
        let everyone = Audience {
            everyone: true,
            ..Audience::default()
        };
        assert!(everyone.validate().is_ok());
        let wrong_gender = Audience {
            genders: vec!["X".into()],
            ..Audience::default()
        };
        assert!(wrong_gender.validate().is_err());
    }
}
