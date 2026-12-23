//! Timetable board: one read with everything the weekly board needs, plus the writes behind
//! it: bell times, teaching hours per class, single entries, automatic filling, and copying
//! last semester.
//!
//! Every lesson hour is one `edu_schedules` row, so payroll keeps counting one hour per row.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    time::Duration,
};

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post, put},
};
use chrono::{Datelike, NaiveDate};
use edutren_core::{
    change_log::{Change, record_change},
    db::begin_tenant_tx,
    foundation_basic::VISIBLE_SUBJECT_FILTER,
    middleware::AuthContext,
    people,
    permissions::{Permission, auth_grants, require_permission, require_read_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use sqlx::{Acquire, FromRow, Postgres, Transaction, types::Json as SqlJson};
use uuid::Uuid;

use crate::{
    basic_exists, clean_text,
    setup::{INHERITED_SCOPE_FILTER, basic_read_scopes},
    timetable_solver::{Load, Problem, solve},
};

const DEFAULT_DAYS: &str = "REGULER";
/// `day_group` of each ISO weekday.
const DAY_GROUPS: [&str; 7] = [
    "SENIN", "SELASA", "RABU", "KAMIS", "JUMAT", "SABTU", "MINGGU",
];
const DAY_NAMES: [&str; 7] = [
    "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu",
];
const SLOT_KINDS: [&str; 5] = ["PELAJARAN", "ISTIRAHAT", "UPACARA", "SHOLAT", "NGAJI"];
/// The solver stores a day as a 64-bit mask.
const MAX_SLOTS_PER_DAY: usize = 40;
const MAX_WEEKLY_HOURS: i32 = 60;
const SOLVE_BUDGET: Duration = Duration::from_millis(1500);

type Tx<'a> = Transaction<'a, Postgres>;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/timetable", get(board))
        .route("/timetable/hours", put(set_hours))
        .route("/timetable/teachers/{id}/days", put(set_teacher_days))
        .route("/timetable/teachers/{id}/code", put(set_teacher_code))
        .route("/timetable/groups/{id}/assignments", put(set_assignments))
        .route("/timetable/entries", post(create_entry))
        .route(
            "/timetable/entries/{id}",
            patch(update_entry).delete(delete_entry),
        )
        .route("/timetable/generate", post(generate))
        .route("/timetable/clear", post(clear))
        .route("/timetable/copy", post(copy_period))
}

// ---------------------------------------------------------------- rows

#[derive(Debug, Clone, Serialize, FromRow)]
struct PeriodRow {
    id: Uuid,
    name: String,
    starts_on: NaiveDate,
    ends_on: NaiveDate,
    is_active: bool,
}

#[derive(Debug, Clone, Serialize, FromRow)]
struct SlotRow {
    day_group: String,
    label: String,
    starts_minute: i32,
    ends_minute: i32,
    kind: String,
}

#[derive(Debug, Serialize, FromRow)]
struct GroupRow {
    id: Uuid,
    name: String,
    grade: String,
}

#[derive(Debug, Serialize, FromRow)]
struct SubjectRow {
    id: Uuid,
    code: String,
    name: String,
    weekly_hours: i32,
}

#[derive(Debug, Serialize)]
struct TeacherRow {
    id: Uuid,
    name: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
struct AssignmentRow {
    id: Uuid,
    group_id: Uuid,
    subject_id: Uuid,
    subject: String,
    employee_id: Uuid,
    #[sqlx(default)]
    teacher: Option<String>,
    weekly_hours: i32,
    group_label: Option<String>,
    /// Students were listed, so split groups may be taught at the same time.
    has_members: bool,
    member_count: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
struct EntryRow {
    id: Uuid,
    period_id: Uuid,
    group_id: Uuid,
    group_name: String,
    assignment_id: Option<Uuid>,
    subject: String,
    employee_id: Option<Uuid>,
    /// Filled by `name_teachers`; the employees module owns the names.
    #[sqlx(default)]
    teacher: Option<String>,
    group_label: Option<String>,
    day_of_week: i16,
    starts_minute: i16,
    ends_minute: i16,
    room: Option<String>,
    /// More than one class uses the room at this hour, on purpose.
    room_shared: bool,
    schedule_mode: String,
    cycle_length: i16,
    active_weeks: SqlJson<Vec<i16>>,
    cycle_anchor_date: Option<NaiveDate>,
    specific_dates: SqlJson<Vec<NaiveDate>>,
    week_label: Option<String>,
}

const ENTRY_SQL: &str = "
    SELECT s.id, s.period_id, s.study_group_id AS group_id, g.name AS group_name,
           s.assignment_id, s.subject, s.employee_id, a.group_label,
           s.day_of_week, s.starts_minute, s.ends_minute, s.room, s.room_shared, s.schedule_mode,
           s.cycle_length, s.active_weeks, s.cycle_anchor_date, s.specific_dates, s.week_label
    FROM m_academic.edu_schedules s
    JOIN m_academic.edu_study_groups g ON g.id = s.study_group_id
    LEFT JOIN m_academic.edu_teaching_assignments a ON a.id = s.assignment_id
    WHERE s.scope_type = $1 AND s.scope_id = $2";

/// What the audit log keeps of entries: enough to put each one back by hand.
fn traced(entries: &[EntryRow]) -> Value {
    entries
        .iter()
        .map(|e| {
            json!({
                "id": e.id, "group": e.group_name, "assignment_id": e.assignment_id,
                "subject": e.subject, "employee_id": e.employee_id, "day_of_week": e.day_of_week,
                "starts_minute": e.starts_minute, "ends_minute": e.ends_minute, "room": e.room,
                "room_shared": e.room_shared, "schedule_mode": e.schedule_mode,
                "cycle_length": e.cycle_length, "active_weeks": e.active_weeks,
                "cycle_anchor_date": e.cycle_anchor_date, "specific_dates": e.specific_dates,
            })
        })
        .collect()
}

const ASSIGNMENT_SQL: &str = "
    SELECT a.id, a.study_group_id AS group_id, a.subject_id, sb.name AS subject, a.employee_id,
           a.weekly_hours, a.group_label,
           EXISTS (SELECT 1 FROM m_academic.edu_teaching_group_members m
                   WHERE m.assignment_id = a.id) AS has_members,
           (SELECT COUNT(*) FROM m_academic.edu_teaching_group_members m
            WHERE m.assignment_id = a.id) AS member_count
    FROM m_academic.edu_teaching_assignments a
    JOIN m_academic.edu_subjects sb ON sb.id = a.subject_id
    WHERE a.scope_type = $1 AND a.scope_id = $2 AND a.status = 'ACTIVE'";

impl EntryRow {
    /// Share of the weeks this entry runs: 1 for weekly, 0.5 for every other week.
    fn weight(&self) -> f64 {
        match self.schedule_mode.as_str() {
            "CYCLE" => self.active_weeks.len() as f64 / f64::from(self.cycle_length.max(1)),
            "CUSTOM_DATES" => 0.0,
            _ => 1.0,
        }
    }

    /// Weekdays (0 = Monday) this entry can fall on.
    fn weekdays(&self) -> Vec<usize> {
        if self.schedule_mode == "CUSTOM_DATES" {
            let mut days: Vec<usize> = self
                .specific_dates
                .iter()
                .map(|d| d.weekday().num_days_from_monday() as usize)
                .collect();
            days.sort_unstable();
            days.dedup();
            return days;
        }
        vec![(self.day_of_week - 1) as usize]
    }

    /// Entries typed or imported without an assignment still count when they match one.
    fn belongs_to(&self, a: &AssignmentRow) -> bool {
        match self.assignment_id {
            Some(id) => id == a.id,
            None => {
                self.group_id == a.group_id
                    && self.subject.trim().eq_ignore_ascii_case(a.subject.trim())
                    && self.employee_id.is_none_or(|e| e == a.employee_id)
            }
        }
    }
}

/// Weekdays each teacher is present; a teacher not listed is present every school day.
type TeacherDays = HashMap<Uuid, Vec<i16>>;

/// Short code per teacher for printed timetables, unique within the workspace.
type TeacherCodes = HashMap<Uuid, String>;

struct Settings {
    school_days: Vec<i16>,
    teacher_days: TeacherDays,
    teacher_codes: TeacherCodes,
}

async fn load_settings(
    tx: &mut Tx<'_>,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<Settings, AppError> {
    let row: Option<(Vec<i16>, SqlJson<TeacherDays>, SqlJson<TeacherCodes>)> = sqlx::query_as(
        "SELECT school_days, teacher_days, teacher_codes FROM m_academic.edu_timetable_settings
         WHERE scope_type = $1 AND scope_id = $2",
    )
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(match row {
        Some((school_days, SqlJson(teacher_days), SqlJson(teacher_codes))) => Settings {
            school_days,
            teacher_days,
            teacher_codes,
        },
        None => Settings {
            school_days: (1..=6).collect(),
            teacher_days: HashMap::new(),
            teacher_codes: HashMap::new(),
        },
    })
}

/// The lowest number nobody uses as a code yet.
fn free_code(codes: &TeacherCodes) -> String {
    let taken: HashSet<&str> = codes.values().map(String::as_str).collect();
    (1..)
        .map(|n: u32| n.to_string())
        .find(|code| !taken.contains(code.as_str()))
        .unwrap_or_default()
}

/// Gives every teacher on the timetable a code, by name. Returns only the new ones.
fn missing_codes(
    codes: &TeacherCodes,
    assignments: &[AssignmentRow],
    entries: &[EntryRow],
) -> TeacherCodes {
    let mut teachers: Vec<(&str, Uuid)> = assignments
        .iter()
        .map(|a| (a.teacher.as_deref().unwrap_or(""), a.employee_id))
        .chain(
            entries
                .iter()
                .filter_map(|e| Some((e.teacher.as_deref().unwrap_or(""), e.employee_id?))),
        )
        .filter(|(_, id)| !codes.contains_key(id))
        .collect();
    teachers.sort_unstable();
    teachers.dedup();
    let mut all = codes.clone();
    let mut added = TeacherCodes::new();
    for (_, id) in teachers {
        let code = free_code(&all);
        all.insert(id, code.clone());
        added.insert(id, code);
    }
    added
}

async fn save_codes(
    tx: &mut Tx<'_>,
    scope_type: &str,
    scope_id: Uuid,
    codes: &TeacherCodes,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO m_academic.edu_timetable_settings (id, scope_type, scope_id, teacher_codes)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (scope_type, scope_id) DO UPDATE
         SET teacher_codes = edu_timetable_settings.teacher_codes || EXCLUDED.teacher_codes,
             updated_at = NOW()",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type)
    .bind(scope_id)
    .bind(SqlJson(codes))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn load_slots(
    tx: &mut Tx<'_>,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<Vec<SlotRow>, AppError> {
    Ok(sqlx::query_as(
        "SELECT day_group, label, starts_minute, ends_minute, kind
         FROM m_academic.edu_time_slots WHERE scope_type = $1 AND scope_id = $2
         ORDER BY day_group, starts_minute, id",
    )
    .bind(scope_type)
    .bind(scope_id)
    .fetch_all(&mut **tx)
    .await?)
}

/// Lesson times (start, end) of a weekday (1 = Monday): its own rows, or the default ones.
fn lessons_of(slots: &[SlotRow], day: i16) -> Vec<(i32, i32)> {
    let own = DAY_GROUPS[(day - 1) as usize];
    let group = if slots.iter().any(|s| s.day_group == own) {
        own
    } else {
        DEFAULT_DAYS
    };
    slots
        .iter()
        .filter(|s| s.day_group == group && s.kind == "PELAJARAN")
        .map(|s| (s.starts_minute, s.ends_minute))
        .collect()
}

async fn name_teachers(
    tx: &mut Tx<'_>,
    scope: &str,
    scope_id: Uuid,
    assignments: &mut [AssignmentRow],
    entries: &mut [EntryRow],
) -> Result<(), AppError> {
    let ids: Vec<Uuid> = assignments
        .iter()
        .map(|a| a.employee_id)
        .chain(entries.iter().filter_map(|e| e.employee_id))
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let names: HashMap<Uuid, String> = people::employee_labels(&mut **tx, scope, scope_id, &ids)
        .await?
        .into_iter()
        .collect();
    for a in assignments {
        a.teacher = names.get(&a.employee_id).cloned();
    }
    for e in entries {
        e.teacher = e.employee_id.and_then(|id| names.get(&id).cloned());
    }
    Ok(())
}

async fn load_period(tx: &mut Tx<'_>, auth: &AuthContext, id: Uuid) -> Result<PeriodRow, AppError> {
    let (scope_type, scope_id, foundation_id) = basic_read_scopes(auth)?;
    // scope-lint: allow — INHERITED_SCOPE_FILTER holds the scope predicate.
    sqlx::query_as(&format!(
        "SELECT id, name, starts_on, ends_on, is_active FROM m_academic.edu_academic_periods
         WHERE {INHERITED_SCOPE_FILTER} AND id = $4"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ACADEMIC_PERIOD_NOT_FOUND",
            "Semester tidak ditemukan pada ruang kerja ini.",
        )
    })
}

fn clock(minute: i32) -> String {
    format!("{:02}.{:02}", minute / 60, minute % 60)
}

// ---------------------------------------------------------------- board

#[derive(Debug, Serialize, FromRow)]
struct RoomOption {
    name: String,
    /// Holds several classes at once, so it never clashes (see `edu_enforce_room_free`).
    shared: bool,
}

#[derive(Debug, Deserialize)]
struct BoardQuery {
    period_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
struct Board {
    period_id: Option<Uuid>,
    periods: Vec<PeriodRow>,
    school_days: Vec<i16>,
    slots: Vec<SlotRow>,
    groups: Vec<GroupRow>,
    subjects: Vec<SubjectRow>,
    teachers: Vec<TeacherRow>,
    teacher_days: TeacherDays,
    teacher_codes: TeacherCodes,
    rooms: Vec<RoomOption>,
    assignments: Vec<AssignmentRow>,
    entries: Vec<EntryRow>,
    /// This role may change the timetable.
    can_manage: bool,
}

/// Roles that hold `ACADEMIC_WRITE` for grades, attendance, or their own service, not for
/// the timetable of the whole school. One wrong click here empties every class.
const NOT_SCHEDULERS: [&str; 5] = ["TEACHER", "GURU", "MUSYRIF", "LIBRARIAN", "HEALTH_OFFICER"];

fn is_scheduler(auth: &AuthContext) -> bool {
    auth.is_superadmin
        || (auth_grants(auth, Permission::AcademicWrite)
            && !auth
                .role_code
                .as_deref()
                .is_some_and(|role| NOT_SCHEDULERS.contains(&role.to_ascii_uppercase().as_str())))
}

pub(crate) fn require_scheduler(auth: &AuthContext) -> Result<(), AppError> {
    if is_scheduler(auth) {
        return Ok(());
    }
    Err(AppError::forbidden(
        "TIMETABLE_VIEW_ONLY",
        Some("FR-EDU-05"),
        "Peran Anda hanya dapat melihat jadwal. Perubahan dilakukan admin lembaga, kepala, atau tata usaha.",
    ))
}

async fn board(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<BoardQuery>,
) -> Result<Json<ApiResponse<Board>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id, foundation_id) = basic_read_scopes(&auth)?;
    let scope = scope_type.as_str();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let periods: Vec<PeriodRow> = sqlx::query_as(&format!(
        "SELECT id, name, starts_on, ends_on, is_active FROM m_academic.edu_academic_periods
         WHERE {INHERITED_SCOPE_FILTER} ORDER BY starts_on DESC, id"
    ))
    .bind(scope)
    .bind(scope_id)
    .bind(foundation_id)
    .fetch_all(&mut *tx)
    .await?;
    let period_id = match query.period_id {
        Some(id) => Some(load_period(&mut tx, &auth, id).await?.id),
        None => periods
            .iter()
            .find(|p| p.is_active)
            .or(periods.first())
            .map(|p| p.id),
    };
    let groups = sqlx::query_as(
        "SELECT g.id, g.name, l.name AS grade
         FROM m_academic.edu_study_groups g
         JOIN m_academic.edu_grade_levels l ON l.id = g.grade_level_id
         WHERE g.scope_type = $1 AND g.scope_id = $2 AND g.period_id = $3
         ORDER BY l.sequence, g.name, g.id",
    )
    .bind(scope)
    .bind(scope_id)
    .bind(period_id)
    .fetch_all(&mut *tx)
    .await?;
    let subjects = sqlx::query_as(&format!(
        "SELECT id, code, name, weekly_hours FROM m_academic.edu_subjects
         WHERE {VISIBLE_SUBJECT_FILTER} AND status = 'ACTIVE' ORDER BY name, code"
    ))
    .bind(scope)
    .bind(scope_id)
    .bind(foundation_id)
    .fetch_all(&mut *tx)
    .await?;
    let teachers = people::active_employee_labels(&mut *tx, scope, scope_id)
        .await?
        .into_iter()
        .map(|(id, name)| TeacherRow { id, name })
        .collect();
    let rooms = sqlx::query_as(
        "SELECT left(name, 60) AS name, kind IN ('LAPANGAN', 'MASJID') AS shared
         FROM m_academic.edu_rooms
         WHERE scope_type = $1 AND scope_id = $2 AND status = 'ACTIVE' ORDER BY name, id",
    )
    .bind(scope)
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    let mut assignments: Vec<AssignmentRow> = sqlx::query_as(&format!(
        "{ASSIGNMENT_SQL} AND a.period_id = $3 ORDER BY sb.name, a.group_label NULLS FIRST, a.id"
    ))
    .bind(scope)
    .bind(scope_id)
    .bind(period_id)
    .fetch_all(&mut *tx)
    .await?;
    let mut entries: Vec<EntryRow> = sqlx::query_as(&format!(
        "{ENTRY_SQL} AND s.period_id = $3 ORDER BY s.day_of_week, s.starts_minute, s.id"
    ))
    .bind(scope)
    .bind(scope_id)
    .bind(period_id)
    .fetch_all(&mut *tx)
    .await?;
    name_teachers(&mut tx, scope, scope_id, &mut assignments, &mut entries).await?;
    let mut settings = load_settings(&mut tx, scope, scope_id).await?;
    let mut new_codes = missing_codes(&settings.teacher_codes, &assignments, &entries);
    // Codes stay the same from one print to the next once a scheduler has seen them.
    if !new_codes.is_empty() && is_scheduler(&auth) {
        lock_scope(&mut tx, scope_id).await?;
        settings = load_settings(&mut tx, scope, scope_id).await?;
        new_codes = missing_codes(&settings.teacher_codes, &assignments, &entries);
        save_codes(&mut tx, scope, scope_id, &new_codes).await?;
    }
    settings.teacher_codes.extend(new_codes);
    let slots = load_slots(&mut tx, scope, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(Board {
        can_manage: is_scheduler(&auth),
        period_id,
        periods,
        school_days: settings.school_days,
        slots,
        groups,
        subjects,
        teachers,
        teacher_days: settings.teacher_days,
        teacher_codes: settings.teacher_codes,
        rooms,
        assignments,
        entries,
    })))
}

// ---------------------------------------------------------------- bell times

#[derive(Debug, Deserialize)]
struct HoursRequest {
    school_days: Vec<i16>,
    slots: Vec<SlotInput>,
}

#[derive(Debug, Deserialize)]
struct SlotInput {
    day_group: String,
    label: String,
    starts_minute: i32,
    ends_minute: i32,
    kind: String,
}

fn hours_error(message: impl Into<String>) -> AppError {
    AppError::bad_request("TIMETABLE_HOURS_INVALID", message)
}

fn check_days(days: &[i16]) -> Result<Vec<i16>, AppError> {
    let mut days = days.to_vec();
    days.sort_unstable();
    days.dedup();
    if days.iter().any(|d| !(1..=7).contains(d)) {
        return Err(hours_error("Hari harus Senin sampai Minggu."));
    }
    Ok(days)
}

fn check_slots(input: Vec<SlotInput>) -> Result<Vec<SlotRow>, AppError> {
    let mut slots = Vec::with_capacity(input.len());
    for slot in input {
        if slot.day_group != DEFAULT_DAYS && !DAY_GROUPS.contains(&slot.day_group.as_str()) {
            return Err(hours_error("Kelompok hari tidak dikenal."));
        }
        if !SLOT_KINDS.contains(&slot.kind.as_str()) {
            return Err(hours_error("Jenis jam tidak dikenal."));
        }
        let label = clean_text(&slot.label, 60)
            .ok_or_else(|| hours_error("Nama jam wajib diisi, maksimal 60 karakter."))?;
        if slot.starts_minute < 0
            || slot.ends_minute > 1440
            || slot.ends_minute <= slot.starts_minute
        {
            return Err(hours_error(format!(
                "Jam selesai {label} harus setelah jam mulainya."
            )));
        }
        slots.push(SlotRow {
            day_group: slot.day_group,
            label,
            starts_minute: slot.starts_minute,
            ends_minute: slot.ends_minute,
            kind: slot.kind,
        });
    }
    slots.sort_by(|a, b| (&a.day_group, a.starts_minute).cmp(&(&b.day_group, b.starts_minute)));
    for pair in slots.windows(2) {
        if pair[0].day_group == pair[1].day_group && pair[1].starts_minute < pair[0].ends_minute {
            return Err(hours_error(format!(
                "{} dan {} waktunya tumpang tindih.",
                pair[0].label, pair[1].label
            )));
        }
    }
    let mut groups: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for slot in &slots {
        let count = groups.entry(&slot.day_group).or_default();
        count.0 += 1;
        count.1 += usize::from(slot.kind == "PELAJARAN");
    }
    if groups
        .get(DEFAULT_DAYS)
        .is_none_or(|(_, lessons)| *lessons == 0)
    {
        return Err(hours_error(
            "Isi minimal satu jam pelajaran untuk hari biasa.",
        ));
    }
    if groups.values().any(|(all, _)| *all > MAX_SLOTS_PER_DAY) {
        return Err(hours_error(format!(
            "Satu hari maksimal {MAX_SLOTS_PER_DAY} baris jam."
        )));
    }
    Ok(slots)
}

#[derive(Debug, Serialize)]
struct HoursResult {
    /// Entries whose time followed the new bell times.
    moved: usize,
}

/// Replaces the bell times. Entries of the running and coming semesters keep their lesson
/// number and get the new time.
async fn set_hours(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<HoursRequest>,
) -> Result<Json<ApiResponse<HoursResult>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_scheduler(&auth)?;
    let school_days = check_days(&req.school_days)?;
    if school_days.is_empty() {
        return Err(hours_error("Pilih minimal satu hari sekolah."));
    }
    let slots = check_slots(req.slots)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope = scope_type.as_str();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    lock_scope(&mut tx, scope_id).await?;

    let old = load_slots(&mut tx, scope, scope_id).await?;
    let old_days = load_settings(&mut tx, scope, scope_id).await?.school_days;
    let entries: Vec<EntryRow> = sqlx::query_as(&format!(
        "{ENTRY_SQL} AND s.period_id IN (SELECT id FROM m_academic.edu_academic_periods
                                         WHERE ends_on >= CURRENT_DATE)
         ORDER BY s.day_of_week, s.starts_minute, s.id FOR UPDATE OF s"
    ))
    .bind(scope)
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    let mut ids = Vec::new();
    let (mut parked_start, mut parked_end) = (Vec::new(), Vec::new());
    let (mut new_start, mut new_end) = (Vec::new(), Vec::new());
    for entry in &entries {
        let day = entry.day_of_week;
        let before = lessons_of(&old, day);
        let first = before
            .iter()
            .position(|(s, _)| *s == i32::from(entry.starts_minute));
        let last = before
            .iter()
            .position(|(_, e)| *e == i32::from(entry.ends_minute));
        let (Some(first), Some(last)) = (first, last) else {
            continue;
        };
        let after = lessons_of(&slots, day);
        let name = DAY_NAMES[(day - 1) as usize];
        if entry.schedule_mode != "CUSTOM_DATES" && !school_days.contains(&day) {
            return Err(AppError::conflict(
                "TIMETABLE_HOURS_IN_USE",
                None,
                format!(
                    "Hari {name} masih punya jadwal, misalnya {} di {}. Pindahkan atau hapus dulu.",
                    entry.subject, entry.group_name
                ),
            ));
        }
        if last >= after.len() {
            return Err(AppError::conflict(
                "TIMETABLE_HOURS_IN_USE",
                None,
                format!(
                    "Jam ke-{} hari {name} masih dipakai {} di {}. Pindahkan atau hapus dulu.",
                    last + 1,
                    entry.subject,
                    entry.group_name
                ),
            ));
        }
        let target = (after[first].0, after[last].1);
        if target == (i32::from(entry.starts_minute), i32::from(entry.ends_minute)) {
            continue;
        }
        ids.push(entry.id);
        parked_start.push(first as i16);
        parked_end.push(last as i16 + 1);
        new_start.push(target.0 as i16);
        new_end.push(target.1 as i16);
    }
    // The clash trigger checks each row as it moves. Parking every entry at midnight, in lesson
    // order, keeps old and new times from meeting halfway.
    for (starts, ends) in [(&parked_start, &parked_end), (&new_start, &new_end)] {
        sqlx::query(
            "UPDATE m_academic.edu_schedules s
             SET starts_minute = n.starts, ends_minute = n.ends
             FROM unnest($3::uuid[], $4::smallint[], $5::smallint[]) AS n(id, starts, ends)
             WHERE s.id = n.id AND s.scope_type = $1 AND s.scope_id = $2",
        )
        .bind(scope)
        .bind(scope_id)
        .bind(&ids)
        .bind(starts)
        .bind(ends)
        .execute(&mut *tx)
        .await
        .map_err(clash_error)?;
    }

    sqlx::query("DELETE FROM m_academic.edu_time_slots WHERE scope_type = $1 AND scope_id = $2")
        .bind(scope)
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    let mut sequence: HashMap<&str, i32> = HashMap::new();
    for slot in &slots {
        let sequence = sequence.entry(&slot.day_group).or_default();
        *sequence += 1;
        sqlx::query(
            "INSERT INTO m_academic.edu_time_slots
                (id, scope_type, scope_id, sequence, label, day_group, starts_minute, ends_minute, kind)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .bind(scope_id)
        .bind(*sequence)
        .bind(&slot.label)
        .bind(&slot.day_group)
        .bind(slot.starts_minute)
        .bind(slot.ends_minute)
        .bind(&slot.kind)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "INSERT INTO m_academic.edu_timetable_settings (id, scope_type, scope_id, school_days)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (scope_type, scope_id)
         DO UPDATE SET school_days = EXCLUDED.school_days, updated_at = NOW()",
    )
    .bind(Uuid::now_v7())
    .bind(scope)
    .bind(scope_id)
    .bind(&school_days)
    .execute(&mut *tx)
    .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "TIMETABLE_HOURS_SET",
            table: "edu_time_slots",
            id: scope_id,
            before: Some(json!({ "school_days": old_days, "slots": old })),
            after: Some(json!({ "school_days": school_days, "slots": slots, "moved": ids })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(HoursResult { moved: ids.len() })))
}

/// One timetable-wide change at a time per workspace.
async fn lock_scope(tx: &mut Tx<'_>, scope_id: Uuid) -> Result<(), AppError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('edu_timetable:' || $1::text))")
        .bind(scope_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Raised by the trigger `edu_enforce_room_free`; its message names the class in the room.
pub(crate) const ROOM_CLASH: &str = "ex_edu_schedule_room";

pub(crate) fn clash_error(err: sqlx::Error) -> AppError {
    match &err {
        sqlx::Error::Database(db) if db.constraint() == Some(ROOM_CLASH) => {
            AppError::conflict("ACADEMIC_ROOM_BUSY", Some("FR-EDU-05"), db.message())
        }
        sqlx::Error::Database(db) if db.code().as_deref() == Some("23P01") => AppError::conflict(
            "ACADEMIC_SCHEDULE_CONFLICT",
            Some("FR-EDU-05"),
            "Ada guru atau rombel yang mendapat dua jadwal pada jam yang sama. Tidak ada yang diubah.",
        ),
        _ => err.into(),
    }
}

// ---------------------------------------------------------------- teachers and teaching hours

#[derive(Debug, Deserialize)]
struct TeacherDaysRequest {
    /// Empty = present every school day.
    days: Vec<i16>,
}

async fn set_teacher_days(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(employee_id): Path<Uuid>,
    Json(req): Json<TeacherDaysRequest>,
) -> Result<Json<ApiResponse<Vec<i16>>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_scheduler(&auth)?;
    let days = check_days(&req.days)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope = scope_type.as_str();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if !people::employee_in_scope(&mut *tx, scope_type, scope_id, employee_id).await? {
        return Err(teacher_missing());
    }
    lock_scope(&mut tx, scope_id).await?;
    let before = load_settings(&mut tx, scope, scope_id)
        .await?
        .teacher_days
        .remove(&employee_id)
        .unwrap_or_default();
    let key = employee_id.to_string();
    sqlx::query(
        "INSERT INTO m_academic.edu_timetable_settings (id, scope_type, scope_id, teacher_days)
         VALUES ($1, $2, $3, jsonb_strip_nulls(jsonb_build_object($4::text, $5::jsonb)))
         ON CONFLICT (scope_type, scope_id) DO UPDATE
         SET teacher_days = (edu_timetable_settings.teacher_days - $4::text) || EXCLUDED.teacher_days,
             updated_at = NOW()",
    )
    .bind(Uuid::now_v7())
    .bind(scope)
    .bind(scope_id)
    .bind(key)
    .bind(if days.is_empty() {
        Value::Null
    } else {
        json!(days)
    })
    .execute(&mut *tx)
    .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "TEACHER_DAYS_SET",
            table: "edu_timetable_settings",
            id: employee_id,
            before: Some(json!({ "days": before })),
            after: Some(json!({ "days": days })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(days)))
}

#[derive(Debug, Deserialize)]
struct TeacherCodeRequest {
    /// An empty code asks for the next free number.
    code: String,
}

/// Uppercase letters, digits, dots, and dashes: short enough for a cell of the printed table.
fn check_code(raw: &str) -> Result<Option<String>, AppError> {
    let code = raw.trim().to_uppercase();
    if code.is_empty() {
        return Ok(None);
    }
    if code.chars().count() > 8
        || !code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
    {
        return Err(AppError::bad_request(
            "TEACHER_CODE_INVALID",
            "Kode guru maksimal 8 karakter: huruf, angka, titik, atau tanda hubung.",
        ));
    }
    Ok(Some(code))
}

async fn set_teacher_code(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(employee_id): Path<Uuid>,
    Json(req): Json<TeacherCodeRequest>,
) -> Result<Json<ApiResponse<String>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_scheduler(&auth)?;
    let wanted = check_code(&req.code)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope = scope_type.as_str();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if !people::employee_in_scope(&mut *tx, scope_type, scope_id, employee_id).await? {
        return Err(teacher_missing());
    }
    lock_scope(&mut tx, scope_id).await?;
    let mut codes = load_settings(&mut tx, scope, scope_id).await?.teacher_codes;
    let before = codes.remove(&employee_id);
    let code = wanted.unwrap_or_else(|| free_code(&codes));
    if let Some((holder, _)) = codes.iter().find(|(_, other)| **other == code) {
        let name = people::employee_labels(&mut *tx, scope, scope_id, &[*holder])
            .await?
            .pop()
            .map_or_else(|| "guru lain".to_string(), |(_, name)| name);
        return Err(AppError::conflict(
            "TEACHER_CODE_TAKEN",
            None,
            format!("Kode {code} sudah dipakai {}.", name.trim_end_matches('.')),
        ));
    }
    save_codes(
        &mut tx,
        scope,
        scope_id,
        &TeacherCodes::from([(employee_id, code.clone())]),
    )
    .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "TEACHER_CODE_SET",
            table: "edu_timetable_settings",
            id: employee_id,
            before: Some(json!({ "code": before })),
            after: Some(json!({ "code": code })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(code)))
}

fn teacher_missing() -> AppError {
    AppError::not_found(
        "ACADEMIC_HOMEROOM_NOT_FOUND",
        "Guru tidak ditemukan pada ruang kerja ini.",
    )
}

#[derive(Debug, Deserialize)]
struct AssignmentsRequest {
    /// Every subject taught in the class. Ones left out are ended and lose their entries.
    items: Vec<AssignmentInput>,
}

#[derive(Debug, Deserialize)]
struct AssignmentInput {
    id: Option<Uuid>,
    subject_id: Uuid,
    employee_id: Uuid,
    weekly_hours: i32,
    group_label: Option<String>,
}

async fn load_group(
    tx: &mut Tx<'_>,
    scope: &str,
    scope_id: Uuid,
    id: Uuid,
) -> Result<Uuid, AppError> {
    sqlx::query_scalar(
        "SELECT period_id FROM m_academic.edu_study_groups
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope)
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ACADEMIC_GROUP_NOT_FOUND",
            "Rombel tidak ditemukan pada ruang kerja ini.",
        )
    })
}

#[derive(Debug, Serialize)]
struct AssignmentsResult {
    /// Entries removed together with subjects that are no longer taught.
    removed_entries: u64,
}

async fn set_assignments(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(group_id): Path<Uuid>,
    Json(req): Json<AssignmentsRequest>,
) -> Result<Json<ApiResponse<AssignmentsResult>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_scheduler(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope = scope_type.as_str();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    lock_scope(&mut tx, scope_id).await?;
    let period_id = load_group(&mut tx, scope, scope_id, group_id).await?;
    let current: Vec<AssignmentRow> = sqlx::query_as(&format!(
        "{ASSIGNMENT_SQL} AND a.study_group_id = $3 FOR UPDATE OF a"
    ))
    .bind(scope)
    .bind(scope_id)
    .bind(group_id)
    .fetch_all(&mut *tx)
    .await?;
    let entries: Vec<EntryRow> = sqlx::query_as(&format!(
        "{ENTRY_SQL} AND s.study_group_id = $3 FOR UPDATE OF s"
    ))
    .bind(scope)
    .bind(scope_id)
    .bind(group_id)
    .fetch_all(&mut *tx)
    .await?;

    let mut seen = HashSet::new();
    let mut kept = HashSet::new();
    for item in &req.items {
        if !(0..=MAX_WEEKLY_HOURS).contains(&item.weekly_hours) {
            return Err(AppError::bad_request(
                "ACADEMIC_WEEKLY_HOURS_INVALID",
                format!("Jam per pekan harus 0 sampai {MAX_WEEKLY_HOURS}."),
            ));
        }
        let existing = match item.id {
            Some(id) => Some(current.iter().find(|a| a.id == id).ok_or_else(|| {
                AppError::not_found(
                    "ACADEMIC_ASSIGNMENT_NOT_FOUND",
                    "Daftar mapel kelas ini sudah berubah. Muat ulang lalu coba lagi.",
                )
            })?),
            None => None,
        };
        let subject_id = existing.map_or(item.subject_id, |a| a.subject_id);
        let label = match item.group_label.as_deref().map(str::trim) {
            Some(raw) if !raw.is_empty() => Some(clean_text(raw, 40).ok_or_else(|| {
                AppError::bad_request(
                    "ACADEMIC_GROUP_LABEL_INVALID",
                    "Label kelompok maksimal 40 karakter.",
                )
            })?),
            _ => None,
        };
        if !seen.insert((subject_id, label.clone())) {
            return Err(AppError::bad_request(
                "TIMETABLE_SUBJECT_REPEATED",
                "Ada mapel yang diisi dua kali untuk kelas ini. Hapus salah satunya, atau beri label kelompok bila siswanya dibagi.",
            ));
        }
        if existing.is_none_or(|a| a.employee_id != item.employee_id)
            && !people::employee_in_scope(&mut *tx, scope_type, scope_id, item.employee_id).await?
        {
            return Err(teacher_missing());
        }
        if let Some(a) = existing {
            kept.insert(a.id);
            sqlx::query(
                "UPDATE m_academic.edu_teaching_assignments
                 SET employee_id = $4, weekly_hours = $5, group_label = $6, updated_at = NOW()
                 WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
            )
            .bind(a.id)
            .bind(scope)
            .bind(scope_id)
            .bind(item.employee_id)
            .bind(item.weekly_hours)
            .bind(&label)
            .execute(&mut *tx)
            .await?;
            if a.employee_id != item.employee_id {
                for entry in entries.iter().filter(|e| e.assignment_id == Some(a.id)) {
                    let mut moved = entry.clone();
                    moved.employee_id = Some(item.employee_id);
                    ensure_free(&mut tx, scope, scope_id, &moved, &[entry.id]).await?;
                    sqlx::query(
                        "UPDATE m_academic.edu_schedules SET employee_id = $4
                         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
                    )
                    .bind(entry.id)
                    .bind(scope)
                    .bind(scope_id)
                    .bind(item.employee_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(clash_error)?;
                }
            }
            continue;
        }
        if !basic_exists(&mut tx, "m_academic.edu_subjects", subject_id, &auth).await? {
            return Err(AppError::not_found(
                "ACADEMIC_REFERENCE_NOT_FOUND",
                "Mata pelajaran tidak ditemukan pada ruang kerja ini.",
            ));
        }
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO m_academic.edu_teaching_assignments
                (id, scope_type, scope_id, period_id, employee_id, subject_id, study_group_id,
                 weekly_hours, group_label)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(id)
        .bind(scope)
        .bind(scope_id)
        .bind(period_id)
        .bind(item.employee_id)
        .bind(subject_id)
        .bind(group_id)
        .bind(item.weekly_hours)
        .bind(&label)
        .execute(&mut *tx)
        .await?;
        // Entries typed or imported earlier for the same subject and teacher join this one.
        sqlx::query(
            "UPDATE m_academic.edu_schedules s SET assignment_id = $4, subject_id = $5
             FROM m_academic.edu_subjects sb
             WHERE sb.id = $5 AND s.study_group_id = $3 AND s.scope_type = $1 AND s.scope_id = $2
               AND s.assignment_id IS NULL AND s.employee_id = $6
               AND lower(trim(s.subject)) = lower(trim(sb.name))",
        )
        .bind(scope)
        .bind(scope_id)
        .bind(group_id)
        .bind(id)
        .bind(subject_id)
        .bind(item.employee_id)
        .execute(&mut *tx)
        .await
        .map_err(clash_error)?;
    }

    let ended: Vec<Uuid> = current
        .iter()
        .map(|a| a.id)
        .filter(|id| !kept.contains(id))
        .collect();
    let removed_entries = sqlx::query(
        "DELETE FROM m_academic.edu_schedules
         WHERE assignment_id = ANY($3) AND scope_type = $1 AND scope_id = $2",
    )
    .bind(scope)
    .bind(scope_id)
    .bind(&ended)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    sqlx::query(
        "UPDATE m_academic.edu_teaching_assignments SET status = 'ENDED', updated_at = NOW()
         WHERE id = ANY($3) AND scope_type = $1 AND scope_id = $2",
    )
    .bind(scope)
    .bind(scope_id)
    .bind(&ended)
    .execute(&mut *tx)
    .await?;
    let removed: Vec<EntryRow> = entries
        .into_iter()
        .filter(|e| e.assignment_id.is_some_and(|id| ended.contains(&id)))
        .collect();
    let now: Vec<AssignmentRow> = sqlx::query_as(&format!(
        "{ASSIGNMENT_SQL} AND a.study_group_id = $3 ORDER BY a.id"
    ))
    .bind(scope)
    .bind(scope_id)
    .bind(group_id)
    .fetch_all(&mut *tx)
    .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "TEACHING_HOURS_SET",
            table: "edu_teaching_assignments",
            id: group_id,
            before: Some(json!({ "assignments": current, "removed_entries": traced(&removed) })),
            after: Some(json!({ "assignments": now })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(AssignmentsResult {
        removed_entries,
    })))
}

// ---------------------------------------------------------------- entries

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Weeks {
    All,
    Odd,
    Even,
}

impl Weeks {
    /// Odd and even weeks are counted from the first day of the semester.
    fn apply(self, entry: &mut EntryRow) {
        let (mode, length, weeks, label) = match self {
            Self::All => ("EVERY_WEEK", 1, vec![1], None),
            Self::Odd => ("CYCLE", 2, vec![1], Some("Pekan ganjil")),
            Self::Even => ("CYCLE", 2, vec![2], Some("Pekan genap")),
        };
        entry.schedule_mode = mode.to_string();
        entry.cycle_length = length;
        entry.active_weeks = SqlJson(weeks);
        entry.cycle_anchor_date = None;
        entry.specific_dates = SqlJson(Vec::new());
        entry.week_label = label.map(str::to_string);
    }
}

#[derive(Debug, Deserialize)]
struct EntryRequest {
    assignment_id: Uuid,
    day_of_week: i16,
    starts_minute: i16,
    ends_minute: i16,
    room: Option<String>,
    weeks: Option<Weeks>,
    /// Use the room together with the class that is already there.
    #[serde(default)]
    share_room: bool,
}

/// Tells a field that was left out from one that was sent as `null`.
fn sent<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Debug, Deserialize)]
struct EntryUpdate {
    day_of_week: Option<i16>,
    starts_minute: Option<i16>,
    ends_minute: Option<i16>,
    #[serde(default, deserialize_with = "sent")]
    room: Option<Option<String>>,
    weeks: Option<Weeks>,
    /// Use the room together with the class that is already there.
    #[serde(default)]
    share_room: bool,
    /// Trade places with this entry instead of moving to a free lesson.
    swap_with: Option<Uuid>,
}

fn check_time(entry: &EntryRow) -> Result<(), AppError> {
    if !(1..=7).contains(&entry.day_of_week)
        || !(0..1440).contains(&entry.starts_minute)
        || entry.ends_minute > 1440
        || entry.ends_minute <= entry.starts_minute
    {
        return Err(AppError::bad_request(
            "ACADEMIC_TIME_RANGE_INVALID",
            "Hari atau jam jadwal tidak valid.",
        ));
    }
    Ok(())
}

fn check_room(room: Option<String>) -> Result<Option<String>, AppError> {
    match room.as_deref().map(str::trim) {
        Some(raw) if !raw.is_empty() => clean_text(raw, 60).map(Some).ok_or_else(|| {
            AppError::bad_request("TIMETABLE_ROOM_INVALID", "Nama ruang maksimal 60 karakter.")
        }),
        _ => Ok(None),
    }
}

/// Fails with the name of whoever is already busy at that time.
async fn ensure_free(
    tx: &mut Tx<'_>,
    scope: &str,
    scope_id: Uuid,
    entry: &EntryRow,
    ignore: &[Uuid],
) -> Result<(), AppError> {
    #[derive(FromRow)]
    struct Clash {
        teacher_busy: bool,
        employee_id: Option<Uuid>,
        group_name: String,
        subject: String,
        starts_minute: i16,
    }
    let clash: Option<Clash> = sqlx::query_as(
        "SELECT COALESCE(s.employee_id = $4, FALSE) AS teacher_busy, s.employee_id,
                g.name AS group_name, s.subject, s.starts_minute
         FROM m_academic.edu_schedules s
         JOIN m_academic.edu_academic_periods p ON p.id = s.period_id
         JOIN m_academic.edu_academic_periods own ON own.id = $3
         JOIN m_academic.edu_study_groups g ON g.id = s.study_group_id
         WHERE s.scope_type = $1 AND s.scope_id = $2 AND s.id <> ALL($5)
           AND (s.study_group_id = $6 OR (s.employee_id = $4 AND (s.period_id = own.id
                OR daterange(p.starts_on, p.ends_on, '[]') && daterange(own.starts_on, own.ends_on, '[]'))))
           AND s.starts_minute < $9 AND s.ends_minute > $8
           AND edu_schedule_periods_overlap(
                 $7, $10, $11, $12, $13, $14, own.starts_on,
                 s.day_of_week, s.schedule_mode, s.cycle_length, s.active_weeks,
                 s.cycle_anchor_date, s.specific_dates, p.starts_on)
           AND (s.employee_id = $4 OR edu_schedule_students_overlap($15, s.assignment_id))
         ORDER BY teacher_busy DESC, s.id LIMIT 1",
    )
    .bind(scope)
    .bind(scope_id)
    .bind(entry.period_id)
    .bind(entry.employee_id)
    .bind(ignore)
    .bind(entry.group_id)
    .bind(entry.day_of_week)
    .bind(entry.starts_minute)
    .bind(entry.ends_minute)
    .bind(&entry.schedule_mode)
    .bind(entry.cycle_length)
    .bind(&entry.active_weeks)
    .bind(entry.cycle_anchor_date)
    .bind(&entry.specific_dates)
    .bind(entry.assignment_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(clash) = clash else { return Ok(()) };
    let when = format!(
        "{} pukul {}",
        DAY_NAMES[(entry.day_of_week - 1) as usize],
        clock(clash.starts_minute.into())
    );
    let teacher = match clash.employee_id.filter(|_| clash.teacher_busy) {
        Some(id) => people::employee_labels(&mut **tx, scope, scope_id, &[id])
            .await?
            .pop()
            .map(|(_, name)| name),
        None => None,
    };
    Err(AppError::conflict(
        "ACADEMIC_SCHEDULE_CONFLICT",
        Some("FR-EDU-05"),
        if clash.teacher_busy {
            format!(
                "{} sudah mengajar {} di {} pada {when}.",
                teacher.as_deref().unwrap_or("Guru ini"),
                clash.subject,
                clash.group_name
            )
        } else {
            format!(
                "{} sudah belajar {} pada {when}.",
                clash.group_name, clash.subject
            )
        },
    ))
}

async fn insert_entry(
    tx: &mut Tx<'_>,
    scope: &str,
    scope_id: Uuid,
    entry: &EntryRow,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO m_academic.edu_schedules
            (id, scope_type, scope_id, period_id, study_group_id, subject, subject_id, employee_id,
             assignment_id, day_of_week, starts_minute, ends_minute, room, schedule_mode,
             cycle_length, active_weeks, cycle_anchor_date, specific_dates, week_label, room_shared)
         VALUES ($1, $2, $3, $4, $5, $6,
                 (SELECT subject_id FROM m_academic.edu_teaching_assignments WHERE id = $8),
                 $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)",
    )
    .bind(entry.id)
    .bind(scope)
    .bind(scope_id)
    .bind(entry.period_id)
    .bind(entry.group_id)
    .bind(entry.subject.chars().take(80).collect::<String>())
    .bind(entry.employee_id)
    .bind(entry.assignment_id)
    .bind(entry.day_of_week)
    .bind(entry.starts_minute)
    .bind(entry.ends_minute)
    .bind(&entry.room)
    .bind(&entry.schedule_mode)
    .bind(entry.cycle_length)
    .bind(&entry.active_weeks)
    .bind(entry.cycle_anchor_date)
    .bind(&entry.specific_dates)
    .bind(&entry.week_label)
    .bind(entry.room_shared)
    .execute(&mut **tx)
    .await
    .map_err(clash_error)?;
    Ok(())
}

fn entry_for(a: &AssignmentRow, period_id: Uuid, day: i16, starts: i16, ends: i16) -> EntryRow {
    EntryRow {
        id: Uuid::now_v7(),
        period_id,
        group_id: a.group_id,
        group_name: String::new(),
        assignment_id: Some(a.id),
        subject: a.subject.clone(),
        employee_id: Some(a.employee_id),
        teacher: a.teacher.clone(),
        group_label: a.group_label.clone(),
        day_of_week: day,
        starts_minute: starts,
        ends_minute: ends,
        room: None,
        room_shared: false,
        schedule_mode: "EVERY_WEEK".to_string(),
        cycle_length: 1,
        active_weeks: SqlJson(vec![1]),
        cycle_anchor_date: None,
        specific_dates: SqlJson(Vec::new()),
        week_label: None,
    }
}

async fn load_entries(
    tx: &mut Tx<'_>,
    scope: &str,
    scope_id: Uuid,
    ids: &[Uuid],
) -> Result<Vec<EntryRow>, AppError> {
    let mut rows: Vec<EntryRow> =
        sqlx::query_as(&format!("{ENTRY_SQL} AND s.id = ANY($3) ORDER BY s.id"))
            .bind(scope)
            .bind(scope_id)
            .bind(ids)
            .fetch_all(&mut **tx)
            .await?;
    name_teachers(tx, scope, scope_id, &mut [], &mut rows).await?;
    Ok(rows)
}

fn entry_missing() -> AppError {
    AppError::not_found(
        "ACADEMIC_SCHEDULE_NOT_FOUND",
        "Jadwal ini sudah tidak ada. Muat ulang papan jadwal.",
    )
}

async fn create_entry(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<EntryRequest>,
) -> Result<Json<ApiResponse<Vec<EntryRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_scheduler(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope = scope_type.as_str();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let assignment: AssignmentRow = sqlx::query_as(&format!("{ASSIGNMENT_SQL} AND a.id = $3"))
        .bind(scope)
        .bind(scope_id)
        .bind(req.assignment_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| {
            AppError::not_found(
                "ACADEMIC_ASSIGNMENT_NOT_FOUND",
                "Mapel ini sudah tidak diajarkan di kelas tersebut. Muat ulang papan jadwal.",
            )
        })?;
    let period_id = load_group(&mut tx, scope, scope_id, assignment.group_id).await?;
    let mut entry = entry_for(
        &assignment,
        period_id,
        req.day_of_week,
        req.starts_minute,
        req.ends_minute,
    );
    entry.room = check_room(req.room)?;
    entry.room_shared = req.share_room;
    req.weeks.unwrap_or(Weeks::All).apply(&mut entry);
    check_time(&entry)?;
    ensure_free(&mut tx, scope, scope_id, &entry, &[]).await?;
    insert_entry(&mut tx, scope, scope_id, &entry).await?;
    let rows = load_entries(&mut tx, scope, scope_id, &[entry.id]).await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "SCHEDULE_CREATED",
            table: "edu_schedules",
            id: entry.id,
            before: None,
            after: Some(traced(&rows)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn save_entry(
    tx: &mut Tx<'_>,
    scope: &str,
    scope_id: Uuid,
    entry: &EntryRow,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE m_academic.edu_schedules
         SET day_of_week = $4, starts_minute = $5, ends_minute = $6, room = $7,
             schedule_mode = $8, cycle_length = $9, active_weeks = $10, cycle_anchor_date = $11,
             specific_dates = $12, week_label = $13, room_shared = $14
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(entry.id)
    .bind(scope)
    .bind(scope_id)
    .bind(entry.day_of_week)
    .bind(entry.starts_minute)
    .bind(entry.ends_minute)
    .bind(&entry.room)
    .bind(&entry.schedule_mode)
    .bind(entry.cycle_length)
    .bind(&entry.active_weeks)
    .bind(entry.cycle_anchor_date)
    .bind(&entry.specific_dates)
    .bind(&entry.week_label)
    .bind(entry.room_shared)
    .execute(&mut **tx)
    .await
    .map_err(clash_error)?;
    Ok(())
}

/// Moves an entry, changes its room or weeks, or trades places with another entry.
async fn update_entry(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<EntryUpdate>,
) -> Result<Json<ApiResponse<Vec<EntryRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_scheduler(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope = scope_type.as_str();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let mut ids = vec![id];
    ids.extend(req.swap_with.filter(|other| *other != id));
    let before = load_entries(&mut tx, scope, scope_id, &ids).await?;
    let find = |wanted: Uuid| before.iter().find(|r| r.id == wanted).cloned();
    let mut entry = find(id).ok_or_else(entry_missing)?;
    if ids.len() == 2 {
        let mut other = find(ids[1]).ok_or_else(entry_missing)?;
        std::mem::swap(&mut entry.day_of_week, &mut other.day_of_week);
        std::mem::swap(&mut entry.starts_minute, &mut other.starts_minute);
        std::mem::swap(&mut entry.ends_minute, &mut other.ends_minute);
        entry.room_shared = req.share_room;
        other.room_shared = req.share_room;
        ensure_free(&mut tx, scope, scope_id, &entry, &ids).await?;
        ensure_free(&mut tx, scope, scope_id, &other, &ids).await?;
        // Out of the way first: the clash trigger checks each update on its own.
        sqlx::query(
            "UPDATE m_academic.edu_schedules SET starts_minute = 0, ends_minute = 1
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(other.id)
        .bind(scope)
        .bind(scope_id)
        .execute(&mut *tx)
        .await
        .map_err(clash_error)?;
        save_entry(&mut tx, scope, scope_id, &entry).await?;
        save_entry(&mut tx, scope, scope_id, &other).await?;
    } else {
        let old = entry.clone();
        entry.day_of_week = req.day_of_week.unwrap_or(entry.day_of_week);
        entry.starts_minute = req.starts_minute.unwrap_or(entry.starts_minute);
        entry.ends_minute = req.ends_minute.unwrap_or(entry.ends_minute);
        if let Some(room) = req.room {
            entry.room = check_room(room)?;
        }
        if let Some(weeks) = req.weeks {
            weeks.apply(&mut entry);
        }
        // Sharing was agreed for one room and hour; anywhere else the room is checked again.
        let unmoved = entry.day_of_week == old.day_of_week
            && entry.starts_minute == old.starts_minute
            && entry.ends_minute == old.ends_minute
            && entry.active_weeks.0 == old.active_weeks.0
            && entry.room == old.room;
        entry.room_shared = req.share_room || (entry.room_shared && unmoved);
        check_time(&entry)?;
        ensure_free(&mut tx, scope, scope_id, &entry, &ids).await?;
        save_entry(&mut tx, scope, scope_id, &entry).await?;
    }
    let rows = load_entries(&mut tx, scope, scope_id, &ids).await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "SCHEDULE_UPDATED",
            table: "edu_schedules",
            id,
            before: Some(traced(&before)),
            after: Some(traced(&rows)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

#[derive(Debug, Serialize)]
struct Removed {
    removed: u64,
}

async fn delete_entry(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Removed>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_scheduler(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope = scope_type.as_str();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = load_entries(&mut tx, scope, scope_id, &[id]).await?;
    let removed = sqlx::query(
        "DELETE FROM m_academic.edu_schedules
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope)
    .bind(scope_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if removed == 0 {
        return Err(entry_missing());
    }
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "SCHEDULE_DELETED",
            table: "edu_schedules",
            id,
            before: Some(traced(&before)),
            after: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(Removed { removed })))
}

// ---------------------------------------------------------------- whole-timetable actions

#[derive(Debug, Deserialize)]
struct PeriodRequest {
    period_id: Uuid,
    /// Only this class; every class when left out.
    study_group_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
struct Unplaced {
    assignment_id: Uuid,
    hours: usize,
    /// `CLASS_FULL`, `TEACHER_FULL`, or `CLASH`.
    reason: &'static str,
}

#[derive(Debug, Serialize)]
struct GenerateResult {
    /// New entries, so the action can be undone.
    entry_ids: Vec<Uuid>,
    unplaced: Vec<Unplaced>,
}

/// Fills the empty lessons from the teaching hours. Existing entries stay where they are.
async fn generate(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<PeriodRequest>,
) -> Result<Json<ApiResponse<GenerateResult>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_scheduler(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope = scope_type.as_str();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    lock_scope(&mut tx, scope_id).await?;
    let period = load_period(&mut tx, &auth, req.period_id).await?;
    let settings = load_settings(&mut tx, scope, scope_id).await?;
    let slots = load_slots(&mut tx, scope, scope_id).await?;
    let days: Vec<(i16, Vec<(i32, i32)>)> = settings
        .school_days
        .iter()
        .map(|day| (*day, lessons_of(&slots, *day)))
        .collect();
    if days.iter().all(|(_, lessons)| lessons.is_empty()) {
        return Err(AppError::bad_request(
            "TIMETABLE_HOURS_EMPTY",
            "Atur jam pelajaran dulu sebelum mengisi jadwal otomatis.",
        ));
    }
    let assignments: Vec<AssignmentRow> = sqlx::query_as(&format!(
        "{ASSIGNMENT_SQL} AND a.period_id = $3 AND ($4::uuid IS NULL OR a.study_group_id = $4)
         ORDER BY a.id"
    ))
    .bind(scope)
    .bind(scope_id)
    .bind(period.id)
    .bind(req.study_group_id)
    .fetch_all(&mut *tx)
    .await?;
    // Teachers may also be booked in another period that runs at the same time.
    // scope-lint: allow — ENTRY_SQL holds the scope predicate.
    let entries: Vec<EntryRow> = sqlx::query_as(&format!(
        "{ENTRY_SQL} AND s.period_id IN (SELECT id FROM m_academic.edu_academic_periods p
            WHERE p.id = $3 OR daterange(p.starts_on, p.ends_on, '[]') && daterange($4, $5, '[]'))
         ORDER BY s.id"
    ))
    .bind(scope)
    .bind(scope_id)
    .bind(period.id)
    .bind(period.starts_on)
    .bind(period.ends_on)
    .fetch_all(&mut *tx)
    .await?;

    let (problem, members) = build_problem(&days, &settings, &assignments, &entries);
    let solved = problem.clone();
    let solution = tokio::task::spawn_blocking(move || solve(&solved, SOLVE_BUDGET))
        .await
        .map_err(|_| {
            AppError::conflict(
                "TIMETABLE_GENERATE_FAILED",
                None,
                "Pengisian otomatis gagal diproses. Coba lagi.",
            )
        })?;

    let mut added = Vec::new();
    for placement in &solution.placements {
        let (day, lessons) = &days[placement.day];
        let (starts, ends) = lessons[placement.lesson];
        for &index in &members[placement.load] {
            let entry = entry_for(
                &assignments[index],
                period.id,
                *day,
                starts as i16,
                ends as i16,
            );
            insert_entry(&mut tx, scope, scope_id, &entry).await?;
            added.push(entry);
        }
    }
    let entry_ids: Vec<Uuid> = added.iter().map(|e| e.id).collect();
    if !added.is_empty() {
        record_change(
            &mut tx,
            &auth,
            Change {
                action: "TIMETABLE_FILLED",
                table: "edu_schedules",
                id: period.id,
                before: None,
                after: Some(
                    json!({ "study_group_id": req.study_group_id, "entries": traced(&added) }),
                ),
            },
        )
        .await?;
    }
    tx.commit().await?;

    let unplaced = solution
        .unplaced
        .iter()
        .enumerate()
        .filter(|(_, hours)| **hours > 0)
        .flat_map(|(load, hours)| {
            let reason = why_unplaced(&problem, load);
            members[load].iter().map({
                let assignments = &assignments;
                move |&index| Unplaced {
                    assignment_id: assignments[index].id,
                    hours: *hours,
                    reason,
                }
            })
        })
        .collect();
    Ok(Json(ApiResponse::new(GenerateResult {
        entry_ids,
        unplaced,
    })))
}

/// The solver input, and for each load the assignments (by index) it stands for.
fn build_problem(
    days: &[(i16, Vec<(i32, i32)>)],
    settings: &Settings,
    assignments: &[AssignmentRow],
    entries: &[EntryRow],
) -> (Problem, Vec<Vec<usize>>) {
    fn index_of(map: &mut HashMap<Uuid, usize>, id: Uuid) -> usize {
        let next = map.len();
        *map.entry(id).or_insert(next)
    }
    let mut classes = HashMap::new();
    let mut teachers = HashMap::new();

    let mut loads: Vec<Load> = Vec::new();
    let mut members: Vec<Vec<usize>> = Vec::new();
    let mut parallel: HashMap<(Uuid, Uuid, usize), usize> = HashMap::new();
    for (index, a) in assignments.iter().enumerate() {
        let own: Vec<&EntryRow> = entries.iter().filter(|e| e.belongs_to(a)).collect();
        let used: f64 = own.iter().map(|e| e.weight()).sum();
        let hours = (f64::from(a.weekly_hours) - used).ceil().max(0.0) as usize;
        if hours == 0 {
            continue;
        }
        let teacher = index_of(&mut teachers, a.employee_id);
        // Split groups with listed students are taught side by side.
        let key = (a.group_id, a.subject_id, hours);
        if a.has_members
            && let Some(&load) = parallel.get(&key)
            && !loads[load].teachers.contains(&teacher)
        {
            loads[load].teachers.push(teacher);
            members[load].push(index);
            continue;
        }
        if a.has_members {
            parallel.insert(key, loads.len());
        }
        let placed = days
            .iter()
            .map(|(day, _)| own.iter().filter(|e| e.day_of_week == *day).count() as u8)
            .collect();
        loads.push(Load {
            class: index_of(&mut classes, a.group_id),
            teachers: vec![teacher],
            hours,
            placed,
        });
        members.push(vec![index]);
    }

    let mut class_busy = vec![vec![0u64; days.len()]; classes.len()];
    let mut teacher_busy = vec![vec![0u64; days.len()]; teachers.len()];
    for (id, &teacher) in &teachers {
        if let Some(present) = settings.teacher_days.get(id) {
            for (d, (day, _)) in days.iter().enumerate() {
                if !present.contains(day) {
                    teacher_busy[teacher][d] = u64::MAX;
                }
            }
        }
    }
    for entry in entries {
        for weekday in entry.weekdays() {
            let Some(d) = days
                .iter()
                .position(|(day, _)| (*day - 1) as usize == weekday)
            else {
                continue;
            };
            let mask = days[d]
                .1
                .iter()
                .enumerate()
                .filter(|(_, (starts, ends))| {
                    i32::from(entry.starts_minute) < *ends && i32::from(entry.ends_minute) > *starts
                })
                .fold(0u64, |mask, (lesson, _)| mask | 1 << lesson);
            if let Some(&class) = classes.get(&entry.group_id) {
                class_busy[class][d] |= mask;
            }
            if let Some(&teacher) = entry.employee_id.and_then(|id| teachers.get(&id)) {
                teacher_busy[teacher][d] |= mask;
            }
        }
    }
    let problem = Problem {
        days: days
            .iter()
            .map(|(_, lessons)| {
                (0..lessons.len())
                    .map(|i| {
                        lessons
                            .get(i + 1)
                            .is_some_and(|next| next.0 == lessons[i].1)
                    })
                    .collect()
            })
            .collect(),
        class_busy,
        teacher_busy,
        loads,
    };
    (problem, members)
}

fn why_unplaced(problem: &Problem, load: usize) -> &'static str {
    let free = |busy: &[u64]| -> usize {
        problem
            .days
            .iter()
            .zip(busy)
            .map(|(lessons, mask)| (0..lessons.len()).filter(|i| mask & (1 << i) == 0).count())
            .sum()
    };
    let target = &problem.loads[load];
    let class_needs: usize = problem
        .loads
        .iter()
        .filter(|l| l.class == target.class)
        .map(|l| l.hours)
        .sum();
    if class_needs > free(&problem.class_busy[target.class]) {
        return "CLASS_FULL";
    }
    let teacher_full = target.teachers.iter().any(|teacher| {
        let needs: usize = problem
            .loads
            .iter()
            .filter(|l| l.teachers.contains(teacher))
            .map(|l| l.hours)
            .sum();
        needs > free(&problem.teacher_busy[*teacher])
    });
    if teacher_full {
        "TEACHER_FULL"
    } else {
        "CLASH"
    }
}

#[derive(Debug, Deserialize)]
struct ClearRequest {
    period_id: Uuid,
    study_group_id: Option<Uuid>,
    /// Only these entries, to undo an automatic fill.
    entry_ids: Option<Vec<Uuid>>,
}

async fn clear(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ClearRequest>,
) -> Result<Json<ApiResponse<Removed>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_scheduler(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope = scope_type.as_str();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    lock_scope(&mut tx, scope_id).await?;
    let entries: Vec<EntryRow> = sqlx::query_as(&format!(
        "{ENTRY_SQL} AND s.period_id = $3
           AND ($4::uuid IS NULL OR s.study_group_id = $4)
           AND ($5::uuid[] IS NULL OR s.id = ANY($5))
         ORDER BY s.id FOR UPDATE OF s"
    ))
    .bind(scope)
    .bind(scope_id)
    .bind(req.period_id)
    .bind(req.study_group_id)
    .bind(req.entry_ids)
    .fetch_all(&mut *tx)
    .await?;
    let ids: Vec<Uuid> = entries.iter().map(|e| e.id).collect();
    let removed = sqlx::query(
        "DELETE FROM m_academic.edu_schedules
         WHERE id = ANY($3) AND scope_type = $1 AND scope_id = $2",
    )
    .bind(scope)
    .bind(scope_id)
    .bind(&ids)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if removed > 0 {
        record_change(
            &mut tx,
            &auth,
            Change {
                action: "TIMETABLE_CLEARED",
                table: "edu_schedules",
                id: req.period_id,
                before: Some(
                    json!({ "study_group_id": req.study_group_id, "entries": traced(&entries) }),
                ),
                after: None,
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(Removed { removed })))
}

#[derive(Debug, Deserialize)]
struct CopyRequest {
    from_period_id: Uuid,
    to_period_id: Uuid,
}

#[derive(Debug, Serialize)]
struct CopyResult {
    /// Classes matched by name.
    groups: usize,
    assignments: usize,
    entries: usize,
    /// Entries copied without their room, because another class has it.
    rooms_cleared: usize,
    /// Classes of the source semester without a class of the same name in the target.
    missing_groups: Vec<String>,
}

/// Copies teaching hours and entries to classes with the same name in another semester.
/// Classes that already have subjects or entries there keep their own.
async fn copy_period(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CopyRequest>,
) -> Result<Json<ApiResponse<CopyResult>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_scheduler(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope = scope_type.as_str();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    lock_scope(&mut tx, scope_id).await?;
    let from = load_period(&mut tx, &auth, req.from_period_id).await?;
    let to = load_period(&mut tx, &auth, req.to_period_id).await?;
    let pairs: Vec<(Uuid, String, Option<Uuid>, bool)> = sqlx::query_as(
        "SELECT g.id, g.name, t.id,
                EXISTS (SELECT 1 FROM m_academic.edu_teaching_assignments a
                        WHERE a.study_group_id = t.id AND a.status = 'ACTIVE')
                OR EXISTS (SELECT 1 FROM m_academic.edu_schedules s WHERE s.study_group_id = t.id)
         FROM m_academic.edu_study_groups g
         LEFT JOIN m_academic.edu_study_groups t
                ON t.period_id = $4 AND t.scope_type = $1 AND t.scope_id = $2
               AND lower(trim(t.name)) = lower(trim(g.name))
         WHERE g.scope_type = $1 AND g.scope_id = $2 AND g.period_id = $3
         ORDER BY g.name, g.id",
    )
    .bind(scope)
    .bind(scope_id)
    .bind(from.id)
    .bind(to.id)
    .fetch_all(&mut *tx)
    .await?;
    let mut result = CopyResult {
        groups: 0,
        assignments: 0,
        entries: 0,
        rooms_cleared: 0,
        missing_groups: Vec::new(),
    };
    for (source, name, target, filled) in pairs {
        let Some(target) = target else {
            result.missing_groups.push(name);
            continue;
        };
        if filled {
            continue;
        }
        result.groups += 1;
        let assignments: Vec<AssignmentRow> = sqlx::query_as(&format!(
            "{ASSIGNMENT_SQL} AND a.study_group_id = $3 ORDER BY a.id"
        ))
        .bind(scope)
        .bind(scope_id)
        .bind(source)
        .fetch_all(&mut *tx)
        .await?;
        let mut copied: HashMap<Uuid, Uuid> = HashMap::new();
        for a in &assignments {
            let id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO m_academic.edu_teaching_assignments
                    (id, scope_type, scope_id, period_id, employee_id, subject_id, study_group_id,
                     weekly_hours, group_label)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            )
            .bind(id)
            .bind(scope)
            .bind(scope_id)
            .bind(to.id)
            .bind(a.employee_id)
            .bind(a.subject_id)
            .bind(target)
            .bind(a.weekly_hours)
            .bind(&a.group_label)
            .execute(&mut *tx)
            .await?;
            // Split groups need their student lists before parallel entries are allowed.
            let students: Vec<Uuid> = sqlx::query_scalar(
                "SELECT m.student_id FROM m_academic.edu_teaching_group_members m
                 JOIN m_academic.edu_study_group_memberships s
                   ON s.student_id = m.student_id AND s.study_group_id = $2
                 WHERE m.assignment_id = $1 ORDER BY m.student_id",
            )
            .bind(a.id)
            .bind(target)
            .fetch_all(&mut *tx)
            .await?;
            for student in students {
                sqlx::query(
                    "INSERT INTO m_academic.edu_teaching_group_members
                        (id, scope_type, scope_id, assignment_id, student_id)
                     VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(Uuid::now_v7())
                .bind(scope)
                .bind(scope_id)
                .bind(id)
                .bind(student)
                .execute(&mut *tx)
                .await?;
            }
            copied.insert(a.id, id);
            result.assignments += 1;
        }
        // Entries on fixed dates belong to the old semester only.
        let entries: Vec<EntryRow> = sqlx::query_as(&format!(
            "{ENTRY_SQL} AND s.study_group_id = $3 AND s.schedule_mode <> 'CUSTOM_DATES'
             ORDER BY s.id"
        ))
        .bind(scope)
        .bind(scope_id)
        .bind(source)
        .fetch_all(&mut *tx)
        .await?;
        for mut entry in entries {
            entry.id = Uuid::now_v7();
            entry.period_id = to.id;
            entry.group_id = target;
            entry.assignment_id = entry.assignment_id.and_then(|a| copied.get(&a).copied());
            entry.cycle_anchor_date = None;
            match ensure_free(&mut tx, scope, scope_id, &entry, &[]).await {
                Ok(()) => {
                    // A refused insert would end the whole copy, so it runs in a savepoint.
                    let mut attempt = tx.begin().await?;
                    match insert_entry(&mut attempt, scope, scope_id, &entry).await {
                        Ok(()) => attempt.commit().await?,
                        Err(AppError::Conflict { .. }) if entry.room.is_some() => {
                            attempt.rollback().await?;
                            entry.room = None;
                            insert_entry(&mut tx, scope, scope_id, &entry).await?;
                            result.rooms_cleared += 1;
                        }
                        Err(err) => return Err(err),
                    }
                    result.entries += 1;
                }
                Err(AppError::Conflict { .. }) => {}
                Err(err) => return Err(err),
            }
        }
    }
    if result.groups > 0 {
        record_change(
            &mut tx,
            &auth,
            Change {
                action: "TIMETABLE_COPIED",
                table: "edu_schedules",
                id: to.id,
                before: None,
                after: Some(json!({ "from_period_id": from.id, "result": result })),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(result)))
}
