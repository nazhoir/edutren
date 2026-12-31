//! The parts of a report card that no subject teacher grades: co-curricular profile (P5) and
//! extracurricular activities. The coordinator of a class grades the first, the coach of an
//! activity grades its members; both can fill one student or everyone at once.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::get,
};
use edutren_core::{
    activities,
    change_log::{Change, record_change},
    classes,
    input::{field_error, one_of, optional_text, required_text},
    middleware::AuthContext,
    people,
    permissions::{Permission, require_permission, require_read_permission},
    rbac::FeatureAction,
    records::{Mark, MarkChanges, Marks, Records, Sheet, checked_marks, deleted, sheet_actions},
    refs::ensure_reference,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, ListQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

const COCURRICULAR: Records = Records {
    module: "academic",
    table: "rpt_cocurricular",
    stamped: true,
    duplicate: "Siswa ini sudah dinilai untuk tema dan dimensi tersebut pada semester yang sama.",
};
const EXTRACURRICULAR_GRADES: Records = Records {
    module: "academic",
    table: "rpt_extracurricular_grades",
    stamped: true,
    duplicate: "Siswa ini sudah punya nilai untuk ekskul tersebut pada semester yang sama.",
};

/// Longest note; it is printed on the report card.
const NOTE: usize = 500;

const DIMENSIONS: &[&str] = &[
    "KEIMANAN",
    "KEWARGAAN",
    "PENALARAN_KRITIS",
    "KREATIVITAS",
    "KOLABORASI",
    "KEMANDIRIAN",
    "KESEHATAN",
    "KOMUNIKASI",
];
const LEVELS: &[&str] = &["BB", "MB", "BSH", "SB"];
const PREDICATES: &[&str] = &["SANGAT_BAIK", "BAIK", "CUKUP", "KURANG"];

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/cocurricular",
            get(list_cocurriculars).post(create_cocurricular),
        )
        .route(
            "/cocurricular/{id}",
            get(show_cocurricular)
                .patch(update_cocurricular)
                .delete(delete_cocurricular),
        )
        .route("/cocurricular/classes", get(list_coordinated_classes))
        .route("/cocurricular/themes", get(list_cocurricular_themes))
        .route(
            "/cocurricular/sheet",
            get(show_cocurricular_sheet).post(save_cocurricular_sheet),
        )
        .route(
            "/extracurricular-grades",
            get(list_extracurricular_grades).post(create_extracurricular_grade),
        )
        .route(
            "/extracurricular-grades/{id}",
            get(show_extracurricular_grade)
                .patch(update_extracurricular_grade)
                .delete(delete_extracurricular_grade),
        )
        .route(
            "/extracurricular-grades/sheet",
            get(show_extracurricular_sheet).post(save_extracurricular_sheet),
        )
}

/// An id column of a stored row.
fn id_in(row: &Value, column: &str) -> Uuid {
    row.get(column)
        .and_then(Value::as_str)
        .and_then(|id| id.parse().ok())
        .unwrap_or_default()
}

/// Everyone in the class, and the semester the class belongs to.
async fn class_list(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    class_id: Uuid,
) -> Result<(classes::Class, Vec<(Uuid, String, Option<String>)>), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let class = classes::find(tx, scope_type, scope_id, class_id).await?;
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT student_id FROM m_academic.edu_study_group_memberships WHERE study_group_id = $1",
    )
    .bind(class.id)
    .fetch_all(&mut **tx)
    .await?;
    let students = people::student_labels(&mut **tx, scope_type, scope_id, &ids).await?;
    Ok((class, students))
}

// Co-curricular profile

/// Only the coordinator of the class fills in its grades; an admin appoints the coordinator and
/// reads the result.
fn ensure_coordinator(
    class_name: &str,
    coordinator: Option<Uuid>,
    employee_id: Option<Uuid>,
) -> Result<(), AppError> {
    match coordinator {
        None => Err(AppError::conflict(
            "COCURRICULAR_COORDINATOR_MISSING",
            Some("FR-EDU-09"),
            format!(
                "Rombel {class_name} belum punya koordinator kokurikuler. Pilih koordinatornya di Akademik > Rombel."
            ),
        )),
        Some(id) if employee_id == Some(id) => Ok(()),
        Some(_) => Err(AppError::forbidden(
            "NOT_COCURRICULAR_COORDINATOR",
            Some("FR-EDU-09"),
            format!("Nilai kokurikuler rombel {class_name} hanya diisi oleh koordinatornya."),
        )),
    }
}

/// The caller must coordinate the class itself.
async fn coordinate_class(
    tx: &mut Transaction<'_, Postgres>,
    employee_id: Option<Uuid>,
    auth: &AuthContext,
    class_id: Uuid,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (name, coordinator): (String, Option<Uuid>) = sqlx::query_as(
        "SELECT name, cocurricular_coordinator_id FROM m_academic.edu_study_groups
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(class_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| AppError::not_found("ACADEMIC_GROUP_NOT_FOUND", "Rombel tidak ditemukan."))?;
    ensure_coordinator(&name, coordinator, employee_id)
}

/// The caller must coordinate a class the student is in that semester.
async fn coordinate_student(
    tx: &mut Transaction<'_, Postgres>,
    employee_id: Option<Uuid>,
    student_id: Uuid,
    period_id: Uuid,
) -> Result<(), AppError> {
    let class: Option<(String, Option<Uuid>)> = sqlx::query_as(
        "SELECT g.name, g.cocurricular_coordinator_id
         FROM m_academic.edu_study_group_memberships m
         JOIN m_academic.edu_study_groups g ON g.id = m.study_group_id
         WHERE m.student_id = $1 AND g.period_id = $2
         ORDER BY (g.cocurricular_coordinator_id = $3) DESC NULLS LAST,
                  (m.primary_period_id IS NOT NULL) DESC
         LIMIT 1",
    )
    .bind(student_id)
    .bind(period_id)
    .bind(employee_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((name, coordinator)) = class else {
        return Err(field_error(
            "student_id",
            "COCURRICULAR_CLASS_MISSING",
            "Siswa ini belum masuk rombel pada semester tersebut.",
        ));
    };
    ensure_coordinator(&name, coordinator, employee_id)
}

/// A class whose co-curricular grades the caller fills in.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct CoordinatedClass {
    pub id: Uuid,
    pub name: String,
    pub period_name: String,
    pub current_period: bool,
}

/// `GET /cocurricular/classes`: classes the caller coordinates, this semester's first.
async fn list_coordinated_classes(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<CoordinatedClass>>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let Some(employee_id) = auth.linked_employee(&state.pool).await? else {
        return Ok(Json(ApiResponse::new(Vec::new())));
    };
    let mut tx = COCURRICULAR
        .begin(&state, &auth, FeatureAction::View)
        .await?;
    let rows = sqlx::query_as(
        "SELECT g.id, g.name, p.name AS period_name,
                COALESCE(g.period_id = edutren_period_at($1, $2, CURRENT_DATE), FALSE)
                    AS current_period
         FROM m_academic.edu_study_groups g
         JOIN m_academic.edu_academic_periods p ON p.id = g.period_id
         WHERE g.scope_type = $1 AND g.scope_id = $2 AND g.cocurricular_coordinator_id = $3
         ORDER BY current_period DESC, p.starts_on DESC, g.name, g.id
         LIMIT 200",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(employee_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

#[derive(Debug, Deserialize)]
pub struct CocurricularRequest {
    pub student_id: Uuid,
    pub period_id: Uuid,
    pub theme: String,
    pub dimension: String,
    pub level: String,
    pub note: Option<String>,
}

#[derive(Serialize)]
struct CocurricularValues {
    student_id: Uuid,
    period_id: Uuid,
    theme: String,
    dimension: &'static str,
    level: &'static str,
    note: Option<String>,
}

impl CocurricularRequest {
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
    ) -> Result<CocurricularValues, AppError> {
        for (source, field, id) in [
            ("students", "student_id", self.student_id),
            ("periods", "period_id", self.period_id),
        ] {
            ensure_reference(&mut **tx, source, field, auth, Some(id)).await?;
        }
        Ok(CocurricularValues {
            student_id: self.student_id,
            period_id: self.period_id,
            theme: required_text(&self.theme, "theme", 200)?,
            dimension: one_of(&self.dimension, "dimension", DIMENSIONS)?,
            level: one_of(&self.level, "level", LEVELS)?,
            note: optional_text(self.note.as_deref(), "note", NOTE)?,
        })
    }
}

/// Narrows the list to one parent record.
#[derive(Debug, Deserialize)]
pub struct CocurricularFilter {
    student_id: Option<Uuid>,
    period_id: Option<Uuid>,
}

async fn list_cocurriculars(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<CocurricularFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;
    COCURRICULAR
        .list(
            &state,
            &auth,
            &query,
            &[
                ("student_id", only.student_id),
                ("period_id", only.period_id),
            ],
        )
        .await
}

async fn show_cocurricular(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;
    COCURRICULAR.show(&state, &auth, id).await
}

async fn create_cocurricular(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CocurricularRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let employee_id = auth.linked_employee(&state.pool).await?;
    let mut tx = COCURRICULAR
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.checked(&mut tx, &auth).await?;
    coordinate_student(&mut tx, employee_id, values.student_id, values.period_id).await?;
    let row = COCURRICULAR.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_cocurricular(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<CocurricularRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let employee_id = auth.linked_employee(&state.pool).await?;
    let mut tx = COCURRICULAR
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = COCURRICULAR.lock(&mut tx, &auth, id).await?;
    coordinate_student(
        &mut tx,
        employee_id,
        id_in(&before, "student_id"),
        id_in(&before, "period_id"),
    )
    .await?;

    let values = req.checked(&mut tx, &auth).await?;
    coordinate_student(&mut tx, employee_id, values.student_id, values.period_id).await?;
    let row = COCURRICULAR
        .update(&mut tx, &auth, &before, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_cocurricular(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let employee_id = auth.linked_employee(&state.pool).await?;
    let mut tx = COCURRICULAR
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = COCURRICULAR.lock(&mut tx, &auth, id).await?;
    coordinate_student(
        &mut tx,
        employee_id,
        id_in(&before, "student_id"),
        id_in(&before, "period_id"),
    )
    .await?;

    COCURRICULAR.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

/// Themes used before, newest first, so the next class gets the same spelling.
async fn list_cocurricular_themes(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<String>>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = COCURRICULAR
        .begin(&state, &auth, FeatureAction::View)
        .await?;
    let themes = sqlx::query_scalar(
        "SELECT MIN(theme) FROM m_academic.rpt_cocurricular
         WHERE scope_type = $1 AND scope_id = $2
         GROUP BY LOWER(theme) ORDER BY MAX(created_at) DESC LIMIT 50",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(themes)))
}

/// One dimension of one theme for a whole class.
#[derive(Debug, Deserialize)]
pub struct CocurricularSheetQuery {
    study_group_id: Uuid,
    theme: String,
    dimension: String,
}

/// Only changed students are sent; a line without `mark` removes the grade.
#[derive(Debug, Deserialize)]
pub struct CocurricularSheetRequest {
    pub study_group_id: Uuid,
    pub theme: String,
    pub dimension: String,
    pub marks: Vec<Mark>,
}

async fn cocurricular_sheet(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    class_id: Uuid,
    theme: &str,
    dimension: &str,
) -> Result<(Uuid, Sheet), AppError> {
    let (class, students) = class_list(tx, auth, class_id).await?;
    let rows: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
        "SELECT student_id, level, note FROM m_academic.rpt_cocurricular
         WHERE period_id = $1 AND dimension = $2 AND LOWER(theme) = LOWER($3)
           AND student_id = ANY($4)",
    )
    .bind(class.period_id)
    .bind(dimension)
    .bind(theme)
    .bind(students.iter().map(|(id, ..)| *id).collect::<Vec<_>>())
    .fetch_all(&mut **tx)
    .await?;
    let marks: Marks = rows
        .into_iter()
        .map(|(student, level, note)| (student, (level, note)))
        .collect();
    Ok((class.period_id, Sheet::new(class.name, students, marks)))
}

async fn show_cocurricular_sheet(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<CocurricularSheetQuery>,
) -> Result<Json<ApiResponse<Sheet>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;
    let theme = required_text(&query.theme, "theme", 200)?;
    let dimension = one_of(&query.dimension, "dimension", DIMENSIONS)?;
    let mut tx = COCURRICULAR
        .begin(&state, &auth, FeatureAction::View)
        .await?;
    let (_, sheet) =
        cocurricular_sheet(&mut tx, &auth, query.study_group_id, &theme, dimension).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(sheet)))
}

async fn save_cocurricular_sheet(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CocurricularSheetRequest>,
) -> Result<Json<ApiResponse<Sheet>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let theme = required_text(&req.theme, "theme", 200)?;
    let dimension = one_of(&req.dimension, "dimension", DIMENSIONS)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (sets, removes) = sheet_actions(&req.marks);
    let employee_id = auth.linked_employee(&state.pool).await?;
    let mut tx = COCURRICULAR
        .begin_sheet(&state, &auth, sets, removes)
        .await?;
    coordinate_class(&mut tx, employee_id, &auth, req.study_group_id).await?;
    let (period_id, sheet) =
        cocurricular_sheet(&mut tx, &auth, req.study_group_id, &theme, dimension).await?;
    let MarkChanges {
        ids,
        student_ids,
        marks,
        notes,
        removed,
    } = checked_marks(&sheet, &req.marks, LEVELS, NOTE)?;
    sqlx::query(
        "INSERT INTO m_academic.rpt_cocurricular
            (id, scope_type, scope_id, student_id, period_id, theme, dimension, level, note)
         SELECT new.id, $5, $6, new.student_id, $7, $8, $9, new.level, new.note
         FROM UNNEST($1::uuid[], $2::uuid[], $3::text[], $4::text[])
              AS new(id, student_id, level, note)
         ON CONFLICT (student_id, period_id, dimension, LOWER(theme)) DO UPDATE
         SET level = EXCLUDED.level, note = EXCLUDED.note, updated_at = NOW()",
    )
    .bind(&ids)
    .bind(&student_ids)
    .bind(&marks)
    .bind(&notes)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(period_id)
    .bind(&theme)
    .bind(dimension)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM m_academic.rpt_cocurricular
         WHERE student_id = ANY($1) AND period_id = $2 AND dimension = $3
           AND LOWER(theme) = LOWER($4) AND scope_type = $5 AND scope_id = $6",
    )
    .bind(&removed)
    .bind(period_id)
    .bind(dimension)
    .bind(&theme)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let (_, saved) =
        cocurricular_sheet(&mut tx, &auth, req.study_group_id, &theme, dimension).await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "COCURRICULAR_SHEET_SAVED",
            table: "rpt_cocurricular",
            id: req.study_group_id,
            before: Some(json!(sheet)),
            after: Some(json!(saved)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(saved)))
}

// Extracurricular activities

#[derive(Debug, Deserialize)]
pub struct ExtracurricularGradeRequest {
    pub student_id: Uuid,
    pub period_id: Uuid,
    pub extracurricular_id: Uuid,
    pub predicate: String,
    pub note: Option<String>,
}

#[derive(Serialize)]
struct ExtracurricularGradeValues {
    student_id: Uuid,
    period_id: Uuid,
    extracurricular_id: Uuid,
    predicate: &'static str,
    note: Option<String>,
}

/// The caller must coach the activity, and the student must take part in it that semester.
async fn coach_student(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    employee_id: Option<Uuid>,
    activity_id: Uuid,
    student_id: Uuid,
    period_id: Uuid,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let activity = activities::find(tx, scope_type, scope_id, activity_id, false).await?;
    activity.ensure_coach(employee_id)?;
    if activities::member_ids(tx, activity_id, period_id)
        .await?
        .contains(&student_id)
    {
        return Ok(());
    }
    Err(field_error(
        "student_id",
        "EXTRACURRICULAR_NOT_MEMBER",
        "Siswa ini belum terdaftar sebagai peserta ekskul pada semester tersebut.",
    ))
}

impl ExtracurricularGradeValues {
    async fn ensure_coached(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
        employee_id: Option<Uuid>,
    ) -> Result<(), AppError> {
        coach_student(
            tx,
            auth,
            employee_id,
            self.extracurricular_id,
            self.student_id,
            self.period_id,
        )
        .await
    }
}

impl ExtracurricularGradeRequest {
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
    ) -> Result<ExtracurricularGradeValues, AppError> {
        for (source, field, id) in [
            ("students", "student_id", self.student_id),
            ("periods", "period_id", self.period_id),
        ] {
            ensure_reference(&mut **tx, source, field, auth, Some(id)).await?;
        }
        Ok(ExtracurricularGradeValues {
            student_id: self.student_id,
            period_id: self.period_id,
            extracurricular_id: self.extracurricular_id,
            predicate: one_of(&self.predicate, "predicate", PREDICATES)?,
            note: optional_text(self.note.as_deref(), "note", NOTE)?,
        })
    }
}

/// Narrows the list to one parent record.
#[derive(Debug, Deserialize)]
pub struct ExtracurricularGradeFilter {
    extracurricular_id: Option<Uuid>,
    student_id: Option<Uuid>,
    period_id: Option<Uuid>,
}

async fn list_extracurricular_grades(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<ExtracurricularGradeFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;
    EXTRACURRICULAR_GRADES
        .list(
            &state,
            &auth,
            &query,
            &[
                ("extracurricular_id", only.extracurricular_id),
                ("student_id", only.student_id),
                ("period_id", only.period_id),
            ],
        )
        .await
}

async fn show_extracurricular_grade(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;
    EXTRACURRICULAR_GRADES.show(&state, &auth, id).await
}

async fn create_extracurricular_grade(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ExtracurricularGradeRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let employee_id = auth.linked_employee(&state.pool).await?;
    let mut tx = EXTRACURRICULAR_GRADES
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.checked(&mut tx, &auth).await?;
    values.ensure_coached(&mut tx, &auth, employee_id).await?;
    let row = EXTRACURRICULAR_GRADES
        .insert(&mut tx, &auth, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_extracurricular_grade(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ExtracurricularGradeRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let employee_id = auth.linked_employee(&state.pool).await?;
    let mut tx = EXTRACURRICULAR_GRADES
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = EXTRACURRICULAR_GRADES.lock(&mut tx, &auth, id).await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    activities::find(
        &mut tx,
        scope_type,
        scope_id,
        id_in(&before, "extracurricular_id"),
        false,
    )
    .await?
    .ensure_coach(employee_id)?;

    let values = req.checked(&mut tx, &auth).await?;
    values.ensure_coached(&mut tx, &auth, employee_id).await?;
    let row = EXTRACURRICULAR_GRADES
        .update(&mut tx, &auth, &before, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_extracurricular_grade(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let employee_id = auth.linked_employee(&state.pool).await?;
    let mut tx = EXTRACURRICULAR_GRADES
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = EXTRACURRICULAR_GRADES.lock(&mut tx, &auth, id).await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    activities::find(
        &mut tx,
        scope_type,
        scope_id,
        id_in(&before, "extracurricular_id"),
        false,
    )
    .await?
    .ensure_coach(employee_id)?;

    EXTRACURRICULAR_GRADES
        .delete(&mut tx, &auth, &before)
        .await?;
    tx.commit().await?;
    Ok(deleted())
}

/// One activity in one semester; without a semester, the one that holds today.
#[derive(Debug, Deserialize)]
pub struct ExtracurricularSheetQuery {
    extracurricular_id: Uuid,
    period_id: Option<Uuid>,
}

/// Only changed students are sent; a line without `mark` removes the grade.
#[derive(Debug, Deserialize)]
pub struct ExtracurricularSheetRequest {
    pub extracurricular_id: Uuid,
    #[serde(default)]
    pub period_id: Option<Uuid>,
    pub marks: Vec<Mark>,
}

/// Everyone who takes part in the activity that semester, with the grade so far.
async fn extracurricular_sheet(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    activity: &activities::Activity,
    (period_id, period_name): (Uuid, &str),
) -> Result<Sheet, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let members = activities::member_ids(tx, activity.id, period_id).await?;
    let students = people::student_labels(&mut **tx, scope_type, scope_id, &members).await?;
    let rows: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
        "SELECT student_id, predicate, note FROM m_academic.rpt_extracurricular_grades
         WHERE period_id = $1 AND extracurricular_id = $2 AND student_id = ANY($3)",
    )
    .bind(period_id)
    .bind(activity.id)
    .bind(&members)
    .fetch_all(&mut **tx)
    .await?;
    let marks: Marks = rows
        .into_iter()
        .map(|(student, predicate, note)| (student, (predicate, note)))
        .collect();
    let title = format!("{} · {period_name}", activity.name);
    Ok(Sheet::new(title, students, marks))
}

async fn show_extracurricular_sheet(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ExtracurricularSheetQuery>,
) -> Result<Json<ApiResponse<Sheet>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;
    let mut tx = EXTRACURRICULAR_GRADES
        .begin(&state, &auth, FeatureAction::View)
        .await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let activity = activities::find(
        &mut tx,
        scope_type,
        scope_id,
        query.extracurricular_id,
        false,
    )
    .await?;
    let (period_id, period_name) = activities::semester(&mut tx, &auth, query.period_id).await?;
    let sheet = extracurricular_sheet(&mut tx, &auth, &activity, (period_id, &period_name)).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(sheet)))
}

async fn save_extracurricular_sheet(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ExtracurricularSheetRequest>,
) -> Result<Json<ApiResponse<Sheet>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (sets, removes) = sheet_actions(&req.marks);
    let employee_id = auth.linked_employee(&state.pool).await?;
    let mut tx = EXTRACURRICULAR_GRADES
        .begin_sheet(&state, &auth, sets, removes)
        .await?;
    // Held, so nobody leaves the activity between this check and the grades.
    let activity =
        activities::find(&mut tx, scope_type, scope_id, req.extracurricular_id, true).await?;
    activity.ensure_coach(employee_id)?;
    let (period_id, period_name) = activities::semester(&mut tx, &auth, req.period_id).await?;
    let sheet = extracurricular_sheet(&mut tx, &auth, &activity, (period_id, &period_name)).await?;
    let MarkChanges {
        ids,
        student_ids,
        marks,
        notes,
        removed,
    } = checked_marks(&sheet, &req.marks, PREDICATES, NOTE)?;
    sqlx::query(
        "INSERT INTO m_academic.rpt_extracurricular_grades
            (id, scope_type, scope_id, student_id, period_id, extracurricular_id, predicate, note)
         SELECT new.id, $5, $6, new.student_id, $7, $8, new.predicate, new.note
         FROM UNNEST($1::uuid[], $2::uuid[], $3::text[], $4::text[])
              AS new(id, student_id, predicate, note)
         ON CONFLICT (student_id, period_id, extracurricular_id) DO UPDATE
         SET predicate = EXCLUDED.predicate, note = EXCLUDED.note, updated_at = NOW()",
    )
    .bind(&ids)
    .bind(&student_ids)
    .bind(&marks)
    .bind(&notes)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(period_id)
    .bind(req.extracurricular_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM m_academic.rpt_extracurricular_grades
         WHERE student_id = ANY($1) AND period_id = $2 AND extracurricular_id = $3
           AND scope_type = $4 AND scope_id = $5",
    )
    .bind(&removed)
    .bind(period_id)
    .bind(req.extracurricular_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let saved = extracurricular_sheet(&mut tx, &auth, &activity, (period_id, &period_name)).await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "EXTRACURRICULAR_SHEET_SAVED",
            table: "rpt_extracurricular_grades",
            id: activity.id,
            before: Some(json!(sheet)),
            after: Some(json!(saved)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(saved)))
}
