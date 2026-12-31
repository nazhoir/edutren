//! Course grades: the lecturer fills in one class at a time, and only students whose study plan
//! (KRS) is approved are on the list. Final grades update the semester results (IPS, IPK).
use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use edutren_core::{
    change_log::{Change, record_change},
    db::begin_tenant_tx,
    input::{field_error, required_text},
    middleware::AuthContext,
    people,
    permissions::{Permission, require_permission, require_read_permission},
    refs,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

/// Lowest score, letter, and grade point, best first.
const SCALE: [GradeStep; 5] = [
    GradeStep::new(85.0, "A", 4.0),
    GradeStep::new(75.0, "B", 3.0),
    GradeStep::new(65.0, "C", 2.0),
    GradeStep::new(50.0, "D", 1.0),
    GradeStep::new(0.0, "E", 0.0),
];

/// Longest reason for changing a final grade.
const REASON: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct GradeStep {
    pub min: f64,
    pub letter: &'static str,
    pub point: f64,
}

/// What a letter that passes a course is worth; `None` for any other text.
pub(crate) fn passing(letter: &str) -> Option<GradeStep> {
    let letter = letter.trim().to_ascii_uppercase();
    SCALE
        .into_iter()
        .find(|step| step.letter == letter && step.point >= 1.0)
}

impl GradeStep {
    const fn new(min: f64, letter: &'static str, point: f64) -> Self {
        Self { min, letter, point }
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/grades", get(list_grades))
        .route("/grades/{id}/revise", post(revise_grade))
        .route(
            "/class-offerings/{id}/grades",
            get(show_class_grades).post(save_class_grades),
        )
}

#[derive(Debug, Serialize, FromRow)]
pub struct GradeRow {
    pub id: Uuid,
    pub krs_item_id: Uuid,
    pub student_id: Uuid,
    pub course_id: Uuid,
    pub numeric_score: Option<f64>,
    pub letter_grade: Option<String>,
    pub grade_point: Option<f64>,
    pub status: String,
    /// The caller teaches the class, so may revise the grade.
    pub taught_by_me: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct ClassGrades {
    pub title: String,
    pub scale: [GradeStep; 5],
    pub students: Vec<ClassGrade>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClassGrade {
    pub krs_item_id: Uuid,
    pub student_id: Uuid,
    pub full_name: String,
    pub nis: Option<String>,
    pub numeric_score: Option<f64>,
    pub letter_grade: Option<String>,
    /// `DRAFT` or `FINAL`; empty while there is no score.
    pub status: Option<String>,
}

/// Without a score the draft grade is removed.
#[derive(Debug, Clone, Deserialize)]
pub struct ScoreEntry {
    pub krs_item_id: Uuid,
    pub numeric_score: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct ClassGradesRequest {
    #[serde(default)]
    pub scores: Vec<ScoreEntry>,
    /// Lock every grade of the class; all students need a score by then.
    #[serde(default)]
    pub finalize: bool,
}

#[derive(Debug, Deserialize)]
pub struct ReviseGradeRequest {
    pub numeric_score: f64,
    pub reason: String,
}

/// The score with two decimals, as it is stored, and its place on the scale.
fn graded(score: f64) -> Result<(f64, GradeStep), AppError> {
    let step = SCALE.iter().find(|step| score >= step.min);
    match step {
        Some(_) if score <= 100.0 => {
            let score = (score * 100.0).round() / 100.0;
            let step = SCALE.iter().find(|step| score >= step.min);
            Ok((score, *step.unwrap_or(&SCALE[4])))
        }
        _ => Err(field_error(
            "numeric_score",
            "PT_SCORE_INVALID",
            "Nilai angka harus antara 0 dan 100.",
        )),
    }
}

/// Course grades in the active workspace.
async fn list_grades(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<GradeRow>>, AppError> {
    require_permission(&auth, Permission::TeachingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let me = auth.linked_employee(&state.pool).await?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, GradeRow>(
        r#"
        SELECT g.id, g.krs_item_id, g.student_id, g.course_id,
               g.numeric_score::float8 AS numeric_score, g.letter_grade,
               g.grade_point::float8 AS grade_point, g.status,
               COALESCE(o.lecturer_employee_id = $5, FALSE) AS taught_by_me, g.created_at
        FROM m_academic.pt_grades g
        JOIN m_academic.pt_krs_items i ON i.id = g.krs_item_id
        JOIN m_academic.pt_class_offerings o ON o.id = i.offering_id
        WHERE g.scope_type = $1 AND g.scope_id = $2
        AND ($3::uuid IS NULL OR (g.created_at, g.id) < (SELECT created_at, id FROM m_academic.pt_grades WHERE id = $3))
        ORDER BY g.created_at DESC, g.id DESC LIMIT $4
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .bind(me)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

#[derive(Debug, FromRow)]
struct TaughtClass {
    course_id: Uuid,
    course_name: String,
    class_code: String,
    period_id: Uuid,
    lecturer_employee_id: Option<Uuid>,
}

impl TaughtClass {
    /// Grades are the lecturer's work, whatever the role allows (as in `mod-academic`).
    fn ensure_lecturer(&self, employee_id: Option<Uuid>) -> Result<(), AppError> {
        match self.lecturer_employee_id {
            None => Err(AppError::conflict(
                "PT_LECTURER_MISSING",
                Some("FR-EDU-06"),
                format!(
                    "Kelas {} {} belum punya dosen pengampu. Isi dosennya di Kelas kuliah.",
                    self.course_name, self.class_code
                ),
            )),
            Some(lecturer) if employee_id == Some(lecturer) => Ok(()),
            Some(_) => Err(AppError::forbidden(
                "NOT_CLASS_LECTURER",
                Some("FR-EDU-06"),
                format!(
                    "Nilai kelas {} {} hanya diisi oleh dosen pengampunya.",
                    self.course_name, self.class_code
                ),
            )),
        }
    }
}

async fn find_class(
    conn: &mut PgConnection,
    auth: &AuthContext,
    id: Uuid,
) -> Result<TaughtClass, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query_as(
        "SELECT o.course_id, c.name AS course_name, o.class_code, o.period_id,
                o.lecturer_employee_id
         FROM m_academic.pt_class_offerings o
         JOIN m_academic.pt_courses c ON c.id = o.course_id
         WHERE o.id = $1 AND o.scope_type = $2 AND o.scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "PT_CLASS_NOT_FOUND",
            "Kelas kuliah tidak ditemukan pada ruang kerja ini.",
        )
    })
}

/// Students of the class with an approved plan, by name.
async fn sheet(
    conn: &mut PgConnection,
    auth: &AuthContext,
    offering_id: Uuid,
    class: &TaughtClass,
) -> Result<ClassGrades, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    type Line = (Uuid, Uuid, Option<f64>, Option<String>, Option<String>);
    let lines: Vec<Line> = sqlx::query_as(
        "SELECT i.id, i.student_id, g.numeric_score::float8, g.letter_grade, g.status
         FROM m_academic.pt_krs_items i
         LEFT JOIN m_academic.pt_grades g ON g.krs_item_id = i.id
         WHERE i.offering_id = $1 AND i.scope_type = $2 AND i.scope_id = $3
           AND i.status = 'APPROVED'",
    )
    .bind(offering_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *conn)
    .await?;
    let ids: Vec<Uuid> = lines
        .iter()
        .map(|(_, student_id, ..)| *student_id)
        .collect();
    let mut names: HashMap<Uuid, (String, Option<String>)> =
        people::student_labels(&mut *conn, scope_type, scope_id, &ids)
            .await?
            .into_iter()
            .map(|(id, name, nis)| (id, (name, nis)))
            .collect();
    let mut students: Vec<ClassGrade> = lines
        .into_iter()
        .map(
            |(krs_item_id, student_id, numeric_score, letter_grade, status)| {
                let (full_name, nis) = names.remove(&student_id).unwrap_or_default();
                ClassGrade {
                    krs_item_id,
                    student_id,
                    full_name,
                    nis,
                    numeric_score,
                    letter_grade,
                    status,
                }
            },
        )
        .collect();
    students.sort_by_cached_key(|student| (student.full_name.to_lowercase(), student.krs_item_id));
    let period = refs::labels(
        conn,
        "periods",
        scope_type.as_str(),
        scope_id,
        auth.foundation_id,
        &[class.period_id],
    )
    .await?
    .remove(&class.period_id);
    let name = format!("{} {}", class.course_name, class.class_code);
    Ok(ClassGrades {
        title: match period {
            Some(period) => format!("{name} · {period}"),
            None => name,
        },
        scale: SCALE,
        students,
    })
}

/// `GET /class-offerings/{id}/grades`
async fn show_class_grades(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ClassGrades>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let class = find_class(&mut tx, &auth, id).await?;
    let answer = sheet(&mut tx, &auth, id, &class).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(answer)))
}

/// Hold the plans of these students. Two classes graded at once then see each other's results,
/// and no plan is opened again meanwhile.
pub(crate) async fn hold_plans(
    conn: &mut PgConnection,
    auth: &AuthContext,
    student_ids: &[Uuid],
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query(
        "SELECT id FROM m_academic.pt_krs_entries
         WHERE student_id = ANY($1) AND scope_type = $2 AND scope_id = $3
         ORDER BY id FOR UPDATE",
    )
    .bind(student_ids)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Semester results from the final grades. A course taken again counts once in the IPK, with its
/// best grade; courses passed before Edutren count from the start.
pub(crate) async fn refresh_semesters(
    conn: &mut PgConnection,
    auth: &AuthContext,
    student_ids: &[Uuid],
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query(
        "WITH finals AS (
             SELECT k.student_id, k.period_id, k.semester, g.course_id, c.credits, g.grade_point
             FROM m_academic.pt_grades g
             JOIN m_academic.pt_krs_items i ON i.id = g.krs_item_id
             JOIN m_academic.pt_krs_entries k ON k.id = i.krs_id
             JOIN m_academic.pt_courses c ON c.id = g.course_id
             WHERE g.scope_type = $1 AND g.scope_id = $2 AND g.student_id = ANY($3)
               AND g.status = 'FINAL' AND g.grade_point IS NOT NULL
         ), terms AS (
             SELECT student_id, period_id, semester, SUM(credits) AS credits,
                    SUM(credits * grade_point) / SUM(credits) AS gpa
             FROM finals GROUP BY student_id, period_id, semester
         )
         INSERT INTO m_academic.pt_student_semesters
             (id, scope_type, scope_id, student_id, period_id, semester_no, ips, ipk,
              credits_taken, credits_total)
         SELECT gen_random_uuid(), $1, $2, t.student_id, t.period_id, t.semester,
                ROUND(t.gpa, 2), ROUND(best.gpa, 2), t.credits, best.credits
         FROM terms t
         CROSS JOIN LATERAL (
             SELECT SUM(b.credits) AS credits,
                    SUM(b.credits * b.grade_point) / SUM(b.credits) AS gpa
             FROM (SELECT DISTINCT ON (f.course_id) f.credits, f.grade_point
                   FROM (SELECT course_id, credits, grade_point FROM finals
                         WHERE student_id = t.student_id AND semester <= t.semester
                         UNION ALL
                         SELECT p.course_id, c.credits, p.grade_point
                         FROM m_academic.pt_prior_courses p
                         JOIN m_academic.pt_courses c ON c.id = p.course_id
                         WHERE p.scope_type = $1 AND p.scope_id = $2
                           AND p.student_id = t.student_id) f
                   ORDER BY f.course_id, f.grade_point DESC) b
         ) best
         ON CONFLICT (student_id, period_id) DO UPDATE
         SET semester_no = EXCLUDED.semester_no, ips = EXCLUDED.ips, ipk = EXCLUDED.ipk,
             credits_taken = EXCLUDED.credits_taken, credits_total = EXCLUDED.credits_total,
             updated_at = NOW()",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(student_ids)
    .execute(conn)
    .await?;
    Ok(())
}

/// What a save does to the draft grades of a class.
#[derive(Debug, Default, PartialEq)]
struct ScoreChanges {
    item_ids: Vec<Uuid>,
    student_ids: Vec<Uuid>,
    scores: Vec<f64>,
    letters: Vec<&'static str>,
    points: Vec<f64>,
    removed: Vec<Uuid>,
}

fn score_changes(
    students: &[ClassGrade],
    entries: &[ScoreEntry],
) -> Result<ScoreChanges, AppError> {
    let on_list: HashMap<Uuid, &ClassGrade> =
        students.iter().map(|one| (one.krs_item_id, one)).collect();
    let mut changes = ScoreChanges::default();
    // The last entry of a student counts.
    let entries: HashMap<Uuid, Option<f64>> = entries
        .iter()
        .map(|entry| (entry.krs_item_id, entry.numeric_score))
        .collect();
    for (item_id, score) in entries {
        let student = on_list.get(&item_id).ok_or_else(|| {
            field_error(
                "scores",
                "PT_NOT_IN_CLASS",
                "Ada mahasiswa yang KRS-nya tidak lagi disetujui untuk kelas ini. Muat ulang daftarnya.",
            )
        })?;
        let score = score.map(graded).transpose()?;
        if student.numeric_score == score.map(|(score, _)| score) {
            continue;
        }
        if student.status.as_deref() == Some("FINAL") {
            return Err(AppError::conflict(
                "STATUS_FINAL",
                Some("FR-EDU-06"),
                format!(
                    "Nilai {} sudah final. Ubah lewat Revisi nilai di Nilai mata kuliah.",
                    student.full_name
                ),
            ));
        }
        match score {
            Some((score, step)) => {
                changes.item_ids.push(item_id);
                changes.student_ids.push(student.student_id);
                changes.scores.push(score);
                changes.letters.push(step.letter);
                changes.points.push(step.point);
            }
            None => changes.removed.push(item_id),
        }
    }
    Ok(changes)
}

/// `POST /class-offerings/{id}/grades`: save the changed scores, and lock the class if asked.
async fn save_class_grades(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ClassGradesRequest>,
) -> Result<Json<ApiResponse<ClassGrades>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let me = auth.linked_employee(&state.pool).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let class = find_class(&mut tx, &auth, id).await?;
    class.ensure_lecturer(me)?;
    let student_ids: Vec<Uuid> = sheet(&mut tx, &auth, id, &class)
        .await?
        .students
        .iter()
        .map(|student| student.student_id)
        .collect();
    hold_plans(&mut tx, &auth, &student_ids).await?;
    // Read again: a plan may have been opened before the lock was granted.
    let before = sheet(&mut tx, &auth, id, &class).await?.students;
    let changes = score_changes(&before, &req.scores)?;
    sqlx::query(
        "DELETE FROM m_academic.pt_grades
         WHERE krs_item_id = ANY($1) AND scope_type = $2 AND scope_id = $3 AND status = 'DRAFT'",
    )
    .bind(&changes.removed)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let grade_ids: Vec<Uuid> = changes.item_ids.iter().map(|_| Uuid::now_v7()).collect();
    sqlx::query(
        "INSERT INTO m_academic.pt_grades
             (id, scope_type, scope_id, krs_item_id, student_id, course_id, numeric_score,
              letter_grade, grade_point)
         SELECT n.id, $1, $2, n.item_id, n.student_id, $3, n.score, n.letter, n.point
         FROM UNNEST($4::uuid[], $5::uuid[], $6::uuid[], $7::float8[], $8::text[], $9::float8[])
              AS n(id, item_id, student_id, score, letter, point)
         ON CONFLICT (krs_item_id) DO UPDATE
         SET numeric_score = EXCLUDED.numeric_score, letter_grade = EXCLUDED.letter_grade,
             grade_point = EXCLUDED.grade_point, updated_at = NOW()",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(class.course_id)
    .bind(&grade_ids)
    .bind(&changes.item_ids)
    .bind(&changes.student_ids)
    .bind(&changes.scores)
    .bind(&changes.letters)
    .bind(&changes.points)
    .execute(&mut *tx)
    .await?;
    if req.finalize {
        let missing = sheet(&mut tx, &auth, id, &class)
            .await?
            .students
            .iter()
            .filter(|student| student.numeric_score.is_none())
            .count();
        if before.is_empty() || missing > 0 {
            return Err(AppError::conflict(
                "PT_GRADES_INCOMPLETE",
                Some("FR-EDU-06"),
                if before.is_empty() {
                    "Belum ada mahasiswa dengan KRS yang disetujui di kelas ini.".to_string()
                } else {
                    format!(
                        "{missing} mahasiswa belum punya nilai. Lengkapi dulu sebelum mengunci."
                    )
                },
            ));
        }
        let items: Vec<Uuid> = before.iter().map(|student| student.krs_item_id).collect();
        sqlx::query(
            "UPDATE m_academic.pt_grades SET status = 'FINAL', updated_at = NOW()
             WHERE krs_item_id = ANY($1) AND scope_type = $2 AND scope_id = $3
               AND status = 'DRAFT'",
        )
        .bind(&items)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
        refresh_semesters(&mut tx, &auth, &student_ids).await?;
    }
    let after = sheet(&mut tx, &auth, id, &class).await?;
    let state_of = |students: &[ClassGrade]| -> serde_json::Value {
        students
            .iter()
            .map(|one| json!({"student_id": one.student_id, "score": one.numeric_score, "status": one.status}))
            .collect()
    };
    record_change(
        &mut tx,
        &auth,
        Change {
            action: if req.finalize { "FINALIZED" } else { "UPDATED" },
            table: "pt_grades",
            id,
            before: Some(json!({"offering_id": id, "grades": state_of(&before)})),
            after: Some(json!({"offering_id": id, "grades": state_of(&after.students)})),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(after)))
}

/// `POST /grades/{id}/revise`: correct a final grade, with the reason in the audit log.
async fn revise_grade(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ReviseGradeRequest>,
) -> Result<Json<ApiResponse<GradeRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (score, step) = graded(req.numeric_score)?;
    let reason = required_text(&req.reason, "reason", REASON)?;
    let me = auth.linked_employee(&state.pool).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let found: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT i.offering_id, g.student_id
         FROM m_academic.pt_grades g JOIN m_academic.pt_krs_items i ON i.id = g.krs_item_id
         WHERE g.id = $1 AND g.scope_type = $2 AND g.scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (offering_id, student_id) = found.ok_or_else(|| {
        AppError::not_found(
            "PT_GRADE_NOT_FOUND",
            "Nilai tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    find_class(&mut tx, &auth, offering_id)
        .await?
        .ensure_lecturer(me)?;
    hold_plans(&mut tx, &auth, &[student_id]).await?;
    let (status, was): (String, Option<f64>) = sqlx::query_as(
        "SELECT status, numeric_score::float8 FROM m_academic.pt_grades
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    if status != "FINAL" {
        return Err(AppError::conflict(
            "PT_GRADE_NOT_FINAL",
            Some("FR-EDU-06"),
            "Nilai ini belum final. Ubah langsung lewat Isi nilai di Kelas kuliah.",
        ));
    }
    let row = sqlx::query_as::<_, GradeRow>(
        "UPDATE m_academic.pt_grades
         SET numeric_score = $1, letter_grade = $2, grade_point = $3, updated_at = NOW()
         WHERE id = $4 AND scope_type = $5 AND scope_id = $6
         RETURNING id, krs_item_id, student_id, course_id, numeric_score::float8 AS numeric_score,
                   letter_grade, grade_point::float8 AS grade_point, status,
                   TRUE AS taught_by_me, created_at",
    )
    .bind(score)
    .bind(step.letter)
    .bind(step.point)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    refresh_semesters(&mut tx, &auth, &[student_id]).await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "REVISED",
            table: "pt_grades",
            id,
            before: Some(json!({"numeric_score": was})),
            after: Some(json!({"numeric_score": score, "reason": reason})),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_score_has_one_place_on_the_scale() {
        let letter = |score| graded(score).map(|(_, step)| step.letter).ok();
        assert_eq!(letter(100.0), Some("A"));
        assert_eq!(letter(84.5), Some("B"));
        // 84.996 is stored as 85.00, so its letter must match that.
        assert_eq!(letter(84.996), Some("A"));
        assert_eq!(letter(0.0), Some("E"));
        assert_eq!(letter(100.01), None);
        assert_eq!(letter(-0.1), None);
        assert_eq!(letter(f64::NAN), None);
    }

    #[test]
    fn final_grades_only_change_through_a_revision() {
        let item = Uuid::now_v7();
        let student = ClassGrade {
            krs_item_id: item,
            student_id: Uuid::now_v7(),
            full_name: "Nadia".into(),
            nis: None,
            numeric_score: Some(80.0),
            letter_grade: Some("B".into()),
            status: Some("FINAL".into()),
        };
        let entry = |numeric_score| ScoreEntry {
            krs_item_id: item,
            numeric_score,
        };
        let list = [student];
        let same = score_changes(&list, &[entry(Some(80.0))]).expect("tidak berubah");
        assert_eq!(same, ScoreChanges::default());
        assert!(score_changes(&list, &[entry(Some(81.0))]).is_err());
        assert!(score_changes(&list, &[entry(None)]).is_err());
        assert!(score_changes(&[], &[entry(None)]).is_err());
    }
}
