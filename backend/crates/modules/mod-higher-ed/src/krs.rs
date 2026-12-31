//! Study plans (KRS): a student picks the classes of one semester, the advisor approves them.
//!
//! The credits of a plan are the sum of its classes and are never typed. A plan is open while it is
//! `DRAFT` or `REJECTED`; once approved, its classes take grades (see `marks`).
//! Only the student's advisor (dosen PA) or the head of their study program decides on it.
use std::collections::{HashMap, HashSet};

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use edutren_core::{
    change_log::{Change, record_change},
    db::begin_tenant_tx,
    input::{field_error, one_of},
    middleware::AuthContext,
    people,
    permissions::{Permission, require_permission, require_read_permission},
    refs::{self, ensure_reference},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgConnection, types::Json as Stored};
use uuid::Uuid;

use crate::siakad::Meeting;

/// Credits a student may take: all of them after a good semester, fewer otherwise.
const FULL_LOAD: i64 = 24;
const REDUCED_LOAD: i64 = 21;
const FULL_LOAD_GPA: f64 = 3.0;

const TABLE: &str = "pt_krs_entries";
const COLUMNS: &str =
    "id, student_id, study_program_id, period_id, semester, total_sks, status, created_at";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/krs", get(list_krs).post(create_krs))
        .route("/krs/{id}", get(show_krs))
        .route("/krs/{id}/status", post(set_krs_status))
        .route(
            "/krs/{id}/classes",
            get(list_krs_classes).put(set_krs_classes),
        )
}

#[derive(Debug, Deserialize)]
pub struct CreateKrsRequest {
    pub student_id: Uuid,
    pub study_program_id: Uuid,
    pub period_id: Uuid,
    pub semester: i16,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct KrsRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub study_program_id: Uuid,
    pub period_id: Uuid,
    pub semester: i16,
    pub total_sks: i16,
    pub status: String,
    pub created_at: DateTime<Utc>,
    #[sqlx(default)]
    pub advisor_employee_id: Option<Uuid>,
    /// The caller is the advisor, or heads the study program of the student.
    #[sqlx(default)]
    pub decided_by_me: bool,
    #[serde(skip)]
    #[sqlx(default)]
    pub has_advisor: bool,
}

#[derive(Debug, Deserialize)]
pub struct KrsQuery {
    pub student_id: Option<Uuid>,
    pub period_id: Option<Uuid>,
    /// Only the plans the caller decides on.
    #[serde(default)]
    pub mine: bool,
}

#[derive(Debug, Deserialize)]
pub struct KrsStatusRequest {
    pub status: String,
}

/// The whole choice, so saving twice changes nothing.
#[derive(Debug, Deserialize)]
pub struct KrsClassesRequest {
    pub offering_ids: Vec<Uuid>,
}

/// A class the student may take, or already took, in the semester of the plan.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ClassOption {
    pub id: Uuid,
    pub class_code: String,
    pub course_id: Uuid,
    pub course_code: String,
    pub course_name: String,
    pub credits: i16,
    pub semester_no: Option<i16>,
    #[serde(skip)]
    pub lecturer_employee_id: Option<Uuid>,
    #[sqlx(skip)]
    pub lecturer_name: Option<String>,
    /// Every weekly meeting, each with its room.
    pub meetings: Stored<Vec<Meeting>>,
    pub schedule_label: Option<String>,
    pub room: Option<String>,
    pub capacity: i32,
    /// Seats in use, the student's own included.
    pub taken: i64,
    pub chosen: bool,
    /// Prerequisite the student has not passed yet, which closes the class to them. Courses passed
    /// before Edutren are entered as prior courses.
    pub missing_prerequisite: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct KrsClasses {
    pub id: Uuid,
    pub title: String,
    pub status: String,
    pub editable: bool,
    /// Who approves the plan, next to the head of the study program.
    pub advisor_name: Option<String>,
    pub total_sks: i64,
    pub max_sks: i64,
    /// GPA of the last graded semester, which sets `max_sks`.
    pub last_gpa: Option<f64>,
    pub classes: Vec<ClassOption>,
}

/// Statuses a plan may move to. Reopening an approved plan is refused once it has grades.
fn next_statuses(status: &str) -> &'static [&'static str] {
    match status {
        "DRAFT" | "REJECTED" => &["SUBMITTED"],
        "SUBMITTED" => &["APPROVED", "REJECTED", "DRAFT"],
        "APPROVED" => &["DRAFT"],
        _ => &[],
    }
}

fn is_open(status: &str) -> bool {
    matches!(status, "DRAFT" | "REJECTED")
}

fn max_credits(last_gpa: Option<f64>) -> i64 {
    match last_gpa {
        Some(gpa) if gpa < FULL_LOAD_GPA => REDUCED_LOAD,
        _ => FULL_LOAD,
    }
}

fn credits_of<'a>(classes: impl Iterator<Item = &'a ClassOption>) -> i64 {
    classes.map(|class| i64::from(class.credits)).sum()
}

impl ClassOption {
    fn meets_with(&self, other: &Self) -> bool {
        self.meetings
            .iter()
            .any(|one| other.meetings.iter().any(|two| one.clashes_with(two)))
    }

    fn title(&self) -> String {
        format!("{} {}", self.course_name, self.class_code)
    }
}

/// Whether these classes may be taken together; `wanted` are rows of `options`.
fn check_choice(wanted: &[&ClassOption], max_sks: i64) -> Result<(), AppError> {
    let refuse = |code, message: String| Err(field_error("offering_ids", code, message));
    let mut courses = HashSet::new();
    for (at, class) in wanted.iter().enumerate() {
        if let Some(needed) = &class.missing_prerequisite {
            return refuse(
                "PT_PREREQUISITE_MISSING",
                format!(
                    "{} belum bisa diambil karena prasyaratnya, {needed}, belum lulus. Bila sudah lulus sebelum memakai Edutren, bagian akademik mencatatnya dulu di Mata kuliah yang sudah lulus.",
                    class.course_name
                ),
            );
        }
        if !courses.insert(class.course_id) {
            return refuse(
                "PT_COURSE_TWICE",
                format!(
                    "{} dipilih di dua kelas. Pilih salah satu kelasnya.",
                    class.course_name
                ),
            );
        }
        if let Some(other) = wanted[..at].iter().find(|other| class.meets_with(other)) {
            return refuse(
                "PT_CLASS_CLASH",
                format!(
                    "Jam kelas {} bentrok dengan {}. Pilih salah satu.",
                    class.title(),
                    other.title()
                ),
            );
        }
        if !class.chosen && class.taken >= i64::from(class.capacity) {
            return refuse(
                "PT_CLASS_FULL",
                format!(
                    "Kelas {} {} sudah penuh ({} kursi). Pilih kelas lain.",
                    class.course_name, class.class_code, class.capacity
                ),
            );
        }
    }
    let total = credits_of(wanted.iter().copied());
    if total > max_sks {
        return refuse(
            "PT_SKS_LIMIT",
            format!("Total {total} SKS melebihi batas {max_sks} SKS untuk semester ini."),
        );
    }
    Ok(())
}

async fn list_krs(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<KrsQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<KrsRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let me = auth.linked_employee(&state.pool).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // Everyone's plans, or those of the students the caller decides on.
    let (mine, headed, unplaced) = match me {
        _ if !query.mine => (None, Vec::new(), Vec::new()),
        None => (Some(Vec::new()), Vec::new(), Vec::new()),
        Some(me) => {
            let headed: Vec<Uuid> = sqlx::query_scalar(
                "SELECT id FROM m_academic.pt_study_programs
                 WHERE scope_type = $1 AND scope_id = $2 AND head_employee_id = $3",
            )
            .bind(scope_type.as_str())
            .bind(scope_id)
            .bind(me)
            .fetch_all(&mut *tx)
            .await?;
            let (own, unplaced): (Vec<_>, Vec<_>) =
                people::students_answering_to(&mut *tx, scope_type, scope_id, me, &headed)
                    .await?
                    .into_iter()
                    .partition(|student| {
                        student.advisor_employee_id == Some(me)
                            || student.study_program_id.is_some()
                    });
            let ids = |list: Vec<people::StudentAdvising>| -> Vec<Uuid> {
                list.into_iter().map(|student| student.id).collect()
            };
            (Some(ids(own)), headed, ids(unplaced))
        }
    };
    let mut rows = sqlx::query_as::<_, KrsRow>(&format!(
        "SELECT {COLUMNS} FROM m_academic.pt_krs_entries
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::uuid IS NULL OR student_id = $3)
           AND ($4::uuid IS NULL OR period_id = $4)
           AND ($5::uuid[] IS NULL OR student_id = ANY($5)
                OR (study_program_id = ANY($6) AND student_id = ANY($7)))
           AND ($8::uuid IS NULL OR (created_at, id) <
                (SELECT created_at, id FROM m_academic.pt_krs_entries WHERE id = $8))
         ORDER BY created_at DESC, id DESC LIMIT $9"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(query.student_id)
    .bind(query.period_id)
    .bind(mine)
    .bind(headed)
    .bind(unplaced)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    mark_deciders(&mut tx, &auth, me, &mut rows).await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

async fn show_krs(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<KrsRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let me = auth.linked_employee(&state.pool).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let mut row = find(&mut tx, &auth, Editor::Staff, id, false).await?;
    mark_deciders(&mut tx, &auth, me, std::slice::from_mut(&mut row)).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn create_krs(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateKrsRequest>,
) -> Result<Json<ApiResponse<KrsRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if !(1..=14).contains(&req.semester) {
        return Err(field_error(
            "semester",
            "PT_KRS_INVALID",
            "Semester harus antara 1 dan 14.",
        ));
    }
    Ok(Json(ApiResponse::new(
        open_plan(&state, &auth, &req).await?,
    )))
}

/// Opens an empty plan. The caller checked who may open it.
pub(crate) async fn open_plan(
    state: &AppState,
    auth: &AuthContext,
    req: &CreateKrsRequest,
) -> Result<KrsRow, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    for (source, field, id) in [
        ("students", "student_id", req.student_id),
        ("study-programs", "study_program_id", req.study_program_id),
        // The semester may be the foundation's, shared by its institutions (K-61).
        ("periods", "period_id", req.period_id),
    ] {
        ensure_reference(&mut *tx, source, field, auth, Some(id)).await?;
    }
    let sql = format!(
        "INSERT INTO m_academic.pt_krs_entries
             (id, scope_type, scope_id, student_id, study_program_id, period_id, semester, total_sks)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 0)
         ON CONFLICT (student_id, period_id) DO NOTHING RETURNING {COLUMNS}"
    );
    let row = sqlx::query_as::<_, KrsRow>(&sql)
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(req.student_id)
        .bind(req.study_program_id)
        .bind(req.period_id)
        .bind(req.semester)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| {
            AppError::conflict(
                "PT_KRS_DUPLICATE",
                Some("FR-EDU-01"),
                "KRS mahasiswa untuk semester itu sudah ada.",
            )
        })?;
    record_change(
        &mut tx,
        auth,
        Change {
            action: "CREATED",
            table: TABLE,
            id: row.id,
            before: None,
            after: Some(json!(row)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(row)
}

/// Who works on a plan: the staff of the campus on any of them, a student only on their own.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Editor {
    Staff,
    Student(Uuid),
}

impl Editor {
    fn student(self) -> Option<Uuid> {
        match self {
            Self::Staff => None,
            Self::Student(id) => Some(id),
        }
    }
}

async fn find(
    conn: &mut PgConnection,
    auth: &AuthContext,
    editor: Editor,
    id: Uuid,
    held: bool,
) -> Result<KrsRow, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let lock = if held { "FOR UPDATE" } else { "" };
    sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM m_academic.pt_krs_entries
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
           AND ($4::uuid IS NULL OR student_id = $4) {lock}"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(editor.student())
    .fetch_optional(conn)
    .await?
    .ok_or_else(krs_missing)
}

pub(crate) fn krs_missing() -> AppError {
    AppError::not_found(
        "PT_KRS_NOT_FOUND",
        "KRS tidak ditemukan pada ruang kerja ini.",
    )
}

/// Fill in who decides on each plan: the student's advisor and the head of their study program.
async fn mark_deciders(
    conn: &mut PgConnection,
    auth: &AuthContext,
    me: Option<Uuid>,
    plans: &mut [KrsRow],
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let students: Vec<Uuid> = plans.iter().map(|plan| plan.student_id).collect();
    let students: HashMap<Uuid, people::StudentAdvising> =
        people::student_advising(&mut *conn, scope_type, scope_id, &students)
            .await?
            .into_iter()
            .map(|student| (student.id, student))
            .collect();
    let program_of = |plan: &KrsRow| {
        let student = students.get(&plan.student_id);
        student
            .and_then(|student| student.study_program_id)
            .unwrap_or(plan.study_program_id)
    };
    let programs: Vec<Uuid> = plans.iter().map(program_of).collect();
    let heads: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, head_employee_id FROM m_academic.pt_study_programs
         WHERE scope_type = $1 AND scope_id = $2 AND id = ANY($3)
           AND head_employee_id IS NOT NULL",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&programs)
    .fetch_all(conn)
    .await?;
    let heads: HashMap<Uuid, Uuid> = heads.into_iter().collect();
    for (plan, program) in plans.iter_mut().zip(programs) {
        let advisor = students
            .get(&plan.student_id)
            .and_then(|student| student.advisor_employee_id);
        let head = heads.get(&program).copied();
        plan.advisor_employee_id = advisor;
        plan.has_advisor = advisor.is_some() || head.is_some();
        plan.decided_by_me = me.is_some() && (me == advisor || me == head);
    }
    Ok(())
}

/// Submitting needs someone to decide; approving, rejecting, and opening an approved plan again
/// is theirs alone.
fn check_decider(krs: &KrsRow, status: &str, editor: Editor) -> Result<(), AppError> {
    if status == "SUBMITTED" {
        return if krs.has_advisor {
            Ok(())
        } else {
            Err(AppError::conflict(
                "PT_ADVISOR_MISSING",
                Some("FR-EDU-01"),
                match editor {
                    Editor::Staff => {
                        "Mahasiswa ini belum punya dosen PA. Tetapkan dulu lewat menu Dosen PA, lalu ajukan lagi."
                    }
                    Editor::Student(_) => {
                        "Dosen PA Anda belum ditetapkan. Hubungi bagian akademik, lalu ajukan lagi."
                    }
                },
            ))
        };
    }
    if krs.decided_by_me || (krs.status == "SUBMITTED" && status == "DRAFT") {
        return Ok(());
    }
    Err(AppError::forbidden(
        "NOT_THE_ADVISOR",
        Some("FR-EDU-01"),
        "KRS ini hanya diputuskan dosen PA mahasiswa atau ketua program studinya.",
    ))
}

/// GPA of the last semester before this plan that has final grades.
async fn last_gpa(
    conn: &mut PgConnection,
    auth: &AuthContext,
    krs: &KrsRow,
) -> Result<Option<f64>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    Ok(sqlx::query_scalar(
        "SELECT ips::float8 FROM m_academic.pt_student_semesters
         WHERE scope_type = $1 AND scope_id = $2 AND student_id = $3
           AND semester_no < $4 AND credits_taken > 0
         ORDER BY semester_no DESC, id DESC LIMIT 1",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(krs.student_id)
    .bind(krs.semester)
    .fetch_optional(conn)
    .await?)
}

/// Classes of the plan's semester for its study program, and whatever was already chosen.
async fn class_options(
    conn: &mut PgConnection,
    auth: &AuthContext,
    krs: &KrsRow,
) -> Result<Vec<ClassOption>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    Ok(sqlx::query_as(
        "SELECT o.id, o.class_code, o.course_id, c.code AS course_code, c.name AS course_name,
                c.credits, c.semester_no, o.lecturer_employee_id,
                (SELECT COALESCE(jsonb_agg(to_jsonb(m) ORDER BY m.meeting_no), '[]'::jsonb)
                 FROM m_academic.pt_meetings(o.day_of_week, o.starts_minute, o.ends_minute, o.room, o.more_meetings) m) AS meetings,
                o.schedule_label, o.room, o.capacity, mine.id IS NOT NULL AS chosen,
                (SELECT COUNT(*) FROM m_academic.pt_krs_items i
                 WHERE i.scope_type = $1 AND i.scope_id = $2 AND i.offering_id = o.id AND i.status <> 'DROPPED') AS taken,
                CASE WHEN p.id IS NOT NULL AND NOT EXISTS (
                    SELECT 1 FROM m_academic.pt_grades g
                    WHERE g.student_id = $4 AND g.course_id = p.id AND g.status = 'FINAL'
                      AND g.scope_type = $1 AND g.scope_id = $2 AND g.grade_point >= 1)
                  AND NOT EXISTS (
                    SELECT 1 FROM m_academic.pt_prior_courses d
                    WHERE d.student_id = $4 AND d.course_id = p.id
                      AND d.scope_type = $1 AND d.scope_id = $2)
                THEN p.name END AS missing_prerequisite
         FROM m_academic.pt_class_offerings o
         JOIN m_academic.pt_courses c ON c.id = o.course_id
         LEFT JOIN m_academic.pt_courses p ON p.id = c.prerequisite_course_id
         LEFT JOIN m_academic.pt_krs_items mine ON mine.offering_id = o.id AND mine.krs_id = $3
         WHERE o.scope_type = $1 AND o.scope_id = $2
           AND (mine.id IS NOT NULL
                OR (o.period_id = $5 AND c.is_active
                    AND (c.study_program_id IS NULL OR c.study_program_id = $6)))
         ORDER BY c.semester_no NULLS LAST, c.code, o.class_code, o.id",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(krs.id)
    .bind(krs.student_id)
    .bind(krs.period_id)
    .bind(krs.study_program_id)
    .fetch_all(conn)
    .await?)
}

/// Names by id of a reference list, as this workspace sees them.
pub(crate) async fn names(
    conn: &mut PgConnection,
    auth: &AuthContext,
    list: &str,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, String>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    refs::labels(
        conn,
        list,
        scope_type.as_str(),
        scope_id,
        auth.foundation_id,
        ids,
    )
    .await
}

async fn overview(
    conn: &mut PgConnection,
    auth: &AuthContext,
    krs: KrsRow,
) -> Result<KrsClasses, AppError> {
    let last_gpa = last_gpa(conn, auth, &krs).await?;
    let mut classes = class_options(conn, auth, &krs).await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let advisor = people::student_advising(&mut *conn, scope_type, scope_id, &[krs.student_id])
        .await?
        .first()
        .and_then(|student| student.advisor_employee_id);
    let lecturers: Vec<Uuid> = classes
        .iter()
        .filter_map(|class| class.lecturer_employee_id)
        .chain(advisor)
        .collect();
    let lecturers = names(conn, auth, "employees", &lecturers).await?;
    for class in &mut classes {
        class.lecturer_name = class
            .lecturer_employee_id
            .and_then(|id| lecturers.get(&id).cloned());
    }
    let mut students = names(conn, auth, "students", &[krs.student_id]).await?;
    let mut periods = names(conn, auth, "periods", &[krs.period_id]).await?;
    let title = [
        students.remove(&krs.student_id),
        periods.remove(&krs.period_id),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let chosen = credits_of(classes.iter().filter(|class| class.chosen));
    Ok(KrsClasses {
        id: krs.id,
        title,
        editable: is_open(&krs.status),
        advisor_name: advisor.and_then(|id| lecturers.get(&id).cloned()),
        status: krs.status,
        // Plans written before classes could be picked only have their typed total.
        total_sks: if classes.iter().any(|class| class.chosen) {
            chosen
        } else {
            i64::from(krs.total_sks)
        },
        max_sks: max_credits(last_gpa),
        last_gpa,
        classes,
    })
}

/// `GET /krs/{id}/classes`: what can be picked, and what already is.
async fn list_krs_classes(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<KrsClasses>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    Ok(Json(ApiResponse::new(
        classes_of(&state, &auth, Editor::Staff, id).await?,
    )))
}

pub(crate) async fn classes_of(
    state: &AppState,
    auth: &AuthContext,
    editor: Editor,
    id: Uuid,
) -> Result<KrsClasses, AppError> {
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let krs = find(&mut tx, auth, editor, id, false).await?;
    let answer = overview(&mut tx, auth, krs).await?;
    tx.commit().await?;
    Ok(answer)
}

/// `PUT /krs/{id}/classes`: the classes of the plan become exactly these.
async fn set_krs_classes(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<KrsClassesRequest>,
) -> Result<Json<ApiResponse<KrsClasses>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    Ok(Json(ApiResponse::new(
        choose_classes(&state, &auth, Editor::Staff, id, &req.offering_ids).await?,
    )))
}

pub(crate) async fn choose_classes(
    state: &AppState,
    auth: &AuthContext,
    editor: Editor,
    id: Uuid,
    offering_ids: &[Uuid],
) -> Result<KrsClasses, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let krs = find(&mut tx, auth, editor, id, true).await?;
    if !is_open(&krs.status) {
        return Err(AppError::conflict(
            "STATUS_FINAL",
            Some("FR-EDU-01"),
            "Kelas hanya bisa diubah selama KRS masih draf atau ditolak. Kembalikan KRS ke draf dulu.",
        ));
    }
    // Held in one order, so two students cannot both take the last seat or block each other.
    sqlx::query(
        "SELECT id FROM m_academic.pt_class_offerings
         WHERE id = ANY($1) AND scope_type = $2 AND scope_id = $3 ORDER BY id FOR UPDATE",
    )
    .bind(offering_ids)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let options = class_options(&mut tx, auth, &krs).await?;
    let ids: HashSet<Uuid> = offering_ids.iter().copied().collect();
    let wanted: Vec<&ClassOption> = options.iter().filter(|o| ids.contains(&o.id)).collect();
    if wanted.len() != ids.len() {
        return Err(field_error(
            "offering_ids",
            "PT_CLASS_NOT_OFFERED",
            "Ada kelas yang tidak dibuka untuk program studi dan semester KRS ini. Muat ulang daftarnya.",
        ));
    }
    check_choice(&wanted, max_credits(last_gpa(&mut tx, auth, &krs).await?))?;
    let ids: Vec<Uuid> = wanted.iter().map(|class| class.id).collect();
    let before: Vec<Uuid> = options.iter().filter(|o| o.chosen).map(|o| o.id).collect();
    sqlx::query(
        "DELETE FROM m_academic.pt_krs_items
         WHERE krs_id = $1 AND scope_type = $2 AND scope_id = $3 AND offering_id <> ALL($4)",
    )
    .bind(krs.id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&ids)
    .execute(&mut *tx)
    .await?;
    let added: Vec<Uuid> = wanted.iter().filter(|c| !c.chosen).map(|c| c.id).collect();
    let item_ids: Vec<Uuid> = added.iter().map(|_| Uuid::now_v7()).collect();
    sqlx::query(
        "INSERT INTO m_academic.pt_krs_items
             (id, scope_type, scope_id, krs_id, student_id, offering_id, status)
         SELECT n.id, $3, $4, $5, $6, n.offering_id, $7
         FROM UNNEST($1::uuid[], $2::uuid[]) AS n(id, offering_id)",
    )
    .bind(&item_ids)
    .bind(&added)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(krs.id)
    .bind(krs.student_id)
    .bind(&krs.status)
    .execute(&mut *tx)
    .await?;
    let total = credits_of(wanted.iter().copied());
    let sql = format!(
        "UPDATE m_academic.pt_krs_entries SET total_sks = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4 RETURNING {COLUMNS}"
    );
    let after = sqlx::query_as::<_, KrsRow>(&sql)
        .bind(i16::try_from(total).unwrap_or(i16::MAX))
        .bind(krs.id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
    record_change(
        &mut tx,
        auth,
        Change {
            action: "UPDATED",
            table: TABLE,
            id: krs.id,
            before: Some(json!({"offering_ids": before, "total_sks": krs.total_sks})),
            after: Some(json!({"offering_ids": ids, "total_sks": after.total_sks})),
        },
    )
    .await?;
    let answer = overview(&mut tx, auth, after).await?;
    tx.commit().await?;
    Ok(answer)
}

/// `POST /krs/{id}/status`: submit, approve, reject, or open again. The classes follow.
async fn set_krs_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<KrsStatusRequest>,
) -> Result<Json<ApiResponse<KrsRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = one_of(
        &req.status,
        "status",
        &["DRAFT", "SUBMITTED", "APPROVED", "REJECTED"],
    )?;
    Ok(Json(ApiResponse::new(
        move_plan(&state, &auth, Editor::Staff, id, status).await?,
    )))
}

pub(crate) async fn move_plan(
    state: &AppState,
    auth: &AuthContext,
    editor: Editor,
    id: Uuid,
    status: &str,
) -> Result<KrsRow, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    // A student never decides on their own plan, whatever else they are here.
    let me = match editor {
        Editor::Staff => auth.linked_employee(&state.pool).await?,
        Editor::Student(_) => None,
    };
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let mut krs = find(&mut tx, auth, editor, id, true).await?;
    if !next_statuses(&krs.status).contains(&status) {
        return Err(AppError::conflict(
            "PT_KRS_STATUS_ORDER",
            Some("FR-EDU-01"),
            match krs.status.as_str() {
                "DRAFT" | "REJECTED" => "KRS ini harus diajukan dulu sebelum diputuskan.",
                "SUBMITTED" => "KRS ini sudah diajukan dan menunggu keputusan.",
                _ => "KRS ini sudah disetujui. Kembalikan ke draf dulu untuk mengubahnya.",
            },
        ));
    }
    mark_deciders(&mut tx, auth, me, std::slice::from_mut(&mut krs)).await?;
    check_decider(&krs, status, editor)?;
    // Held before the grades are looked up, so none is entered while the plan is opened again.
    let items: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_academic.pt_krs_items
         WHERE krs_id = $1 AND scope_type = $2 AND scope_id = $3 ORDER BY id FOR UPDATE",
    )
    .bind(krs.id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    if matches!(status, "SUBMITTED" | "APPROVED") {
        if items.is_empty() {
            return Err(AppError::conflict(
                "PT_KRS_EMPTY",
                Some("FR-EDU-01"),
                "KRS ini belum memuat kelas. Tekan Pilih kelas dulu.",
            ));
        }
        let options = class_options(&mut tx, auth, &krs).await?;
        let chosen: Vec<&ClassOption> = options.iter().filter(|class| class.chosen).collect();
        check_choice(&chosen, max_credits(last_gpa(&mut tx, auth, &krs).await?))?;
    }
    if krs.status == "APPROVED" {
        let graded: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM m_academic.pt_grades
             WHERE krs_item_id = ANY($1) AND scope_type = $2 AND scope_id = $3)",
        )
        .bind(&items)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
        if graded {
            return Err(AppError::conflict(
                "PT_KRS_GRADED",
                Some("FR-EDU-01"),
                "KRS ini tidak bisa dibuka lagi karena sudah ada nilai mata kuliahnya.",
            ));
        }
    }
    sqlx::query(
        "UPDATE m_academic.pt_krs_items SET status = $1, updated_at = NOW()
         WHERE id = ANY($2) AND scope_type = $3 AND scope_id = $4 AND status <> 'DROPPED'",
    )
    .bind(status)
    .bind(&items)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let sql = format!(
        "UPDATE m_academic.pt_krs_entries SET status = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4 RETURNING {COLUMNS}"
    );
    let after = KrsRow {
        advisor_employee_id: krs.advisor_employee_id,
        decided_by_me: krs.decided_by_me,
        ..sqlx::query_as::<_, KrsRow>(&sql)
            .bind(status)
            .bind(krs.id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .fetch_one(&mut *tx)
            .await?
    };
    record_change(
        &mut tx,
        auth,
        Change {
            action: "STATUS_CHANGED",
            table: TABLE,
            id: krs.id,
            before: Some(json!({"status": krs.status})),
            after: Some(json!({"status": status})),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(after)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(course: Uuid, credits: i16, taken: i64, chosen: bool) -> ClassOption {
        ClassOption {
            id: Uuid::now_v7(),
            class_code: "A".into(),
            course_id: course,
            course_code: "MK".into(),
            course_name: "Tafsir".into(),
            credits,
            semester_no: None,
            lecturer_employee_id: None,
            lecturer_name: None,
            meetings: Stored(Vec::new()),
            schedule_label: None,
            room: None,
            capacity: 2,
            taken,
            chosen,
            missing_prerequisite: None,
        }
    }

    #[test]
    fn a_weak_semester_lowers_the_credit_limit() {
        assert_eq!(max_credits(None), 24);
        assert_eq!(max_credits(Some(3.0)), 24);
        assert_eq!(max_credits(Some(2.99)), 21);
    }

    #[test]
    fn a_choice_fits_the_seats_and_the_credits() {
        let course = Uuid::now_v7();
        let refused = |classes: &[ClassOption], max| {
            check_choice(&classes.iter().collect::<Vec<_>>(), max).is_err()
        };
        let free = class(course, 3, 1, false);
        assert!(!refused(std::slice::from_ref(&free), 3));
        assert!(refused(std::slice::from_ref(&free), 2));
        assert!(refused(&[free.clone(), class(course, 3, 0, false)], 24));
        // A seat already held stays held in a full class.
        assert!(!refused(&[class(course, 3, 2, true)], 24));
        assert!(refused(&[class(course, 3, 2, false)], 24));
    }

    #[test]
    fn classes_at_the_same_hour_exclude_each_other() {
        let meeting = |(day_of_week, starts_minute, ends_minute)| Meeting {
            day_of_week,
            starts_minute,
            ends_minute,
            room: None,
        };
        let at = |meetings: &[(i16, i16, i16)]| ClassOption {
            meetings: Stored(meetings.iter().copied().map(meeting).collect()),
            ..class(Uuid::now_v7(), 3, 0, false)
        };
        let first = at(&[(1, 480, 580)]);
        assert!(first.meets_with(&at(&[(1, 540, 600)])));
        // The next class may start when this one ends.
        assert!(!first.meets_with(&at(&[(1, 580, 680)])));
        assert!(!first.meets_with(&at(&[(2, 480, 580)])));
        assert!(!first.meets_with(&class(Uuid::now_v7(), 3, 0, false)));
        // Any meeting of the week counts, not only the first.
        let twice = at(&[(3, 480, 580), (1, 500, 520)]);
        assert!(first.meets_with(&twice) && twice.meets_with(&first));
        assert!(check_choice(&[&first, &twice], 24).is_err());
    }

    #[test]
    fn a_plan_is_submitted_before_it_is_approved() {
        assert!(!next_statuses("DRAFT").contains(&"APPROVED"));
        assert!(next_statuses("SUBMITTED").contains(&"APPROVED"));
        assert_eq!(next_statuses("APPROVED"), ["DRAFT"]);
    }
}
