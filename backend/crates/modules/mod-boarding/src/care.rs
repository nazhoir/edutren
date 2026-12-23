//! Records boarding staff keep by hand: room inspections, kitab progress, tahfidz exams, and
//! who belongs to which halaqah.
use std::collections::HashSet;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::get,
};
use chrono::NaiveDate;
use edutren_core::{
    change_log::{Change, record_change},
    input::{field_error, not_in_future, one_of, optional_text, today},
    middleware::AuthContext,
    people,
    permissions::{Permission, require_permission, require_read_permission},
    rbac::FeatureAction,
    records::{Records, deleted},
    refs::ensure_reference,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, ListQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

const ROOM_INSPECTIONS: Records = Records {
    module: "boarding",
    table: "pst_room_inspections",
    stamped: false,
    duplicate: "",
};
const KITAB_PROGRESS: Records = Records {
    module: "boarding",
    table: "pst_kitab_progress",
    stamped: true,
    duplicate: "",
};
const TAHFIDZ_EXAMS: Records = Records {
    module: "boarding",
    table: "pst_tahfidz_exams",
    stamped: true,
    duplicate: "Nomor syahadah ini sudah dipakai ujian lain.",
};
const HALAQAH_MEMBERS: Records = Records {
    module: "boarding",
    table: "pst_halaqah_members",
    stamped: false,
    duplicate: "Santri ini sudah menjadi anggota halaqah tersebut.",
};

/// Longest note these records take.
const NOTE: usize = 2000;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/room-inspections",
            get(list_room_inspections).post(create_room_inspection),
        )
        .route(
            "/room-inspections/{id}",
            get(show_room_inspection)
                .patch(update_room_inspection)
                .delete(delete_room_inspection),
        )
        .route(
            "/kitab-progress",
            get(list_kitab_progresses).post(create_kitab_progress),
        )
        .route(
            "/kitab-progress/{id}",
            get(show_kitab_progress)
                .patch(update_kitab_progress)
                .delete(delete_kitab_progress),
        )
        .route(
            "/tahfidz-exams",
            get(list_tahfidz_exams).post(create_tahfidz_exam),
        )
        .route(
            "/tahfidz-exams/{id}",
            get(show_tahfidz_exam)
                .patch(update_tahfidz_exam)
                .delete(delete_tahfidz_exam),
        )
        .route(
            "/halaqah-members",
            get(list_halaqah_members).post(create_halaqah_member),
        )
        .route(
            "/halaqah-members/{id}",
            get(show_halaqah_member)
                .patch(update_halaqah_member)
                .delete(delete_halaqah_member),
        )
        .route("/halaqahs/{id}/roster", get(show_halaqah_roster))
        .route(
            "/halaqahs/{id}/members",
            axum::routing::patch(save_halaqah_members),
        )
}

// Room inspections

#[derive(Debug, Deserialize)]
pub struct RoomInspectionRequest {
    pub dormitory_id: Uuid,
    pub inspected_on: Option<NaiveDate>,
    pub score: i32,
    pub inspector_name: Option<String>,
    pub note: Option<String>,
}

#[derive(Serialize)]
struct RoomInspectionValues {
    dormitory_id: Uuid,
    inspected_on: NaiveDate,
    score: i32,
    inspector_name: Option<String>,
    note: Option<String>,
}

impl RoomInspectionRequest {
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
    ) -> Result<RoomInspectionValues, AppError> {
        ensure_reference(
            &mut **tx,
            "m_boarding.edu_dormitories",
            "dormitory_id",
            auth,
            Some(self.dormitory_id),
        )
        .await?;
        if !(0..=100).contains(&self.score) {
            return Err(field_error(
                "score",
                "BOARDING_SCORE_INVALID",
                "Nilai kebersihan harus 0 sampai 100.",
            ));
        }
        Ok(RoomInspectionValues {
            dormitory_id: self.dormitory_id,
            inspected_on: not_in_future(self.inspected_on.unwrap_or_else(today), "inspected_on")?,
            score: self.score,
            inspector_name: optional_text(self.inspector_name.as_deref(), "inspector_name", 160)?,
            note: optional_text(self.note.as_deref(), "note", NOTE)?,
        })
    }
}

/// Narrows the list to one parent record.
#[derive(Debug, Deserialize)]
pub struct RoomInspectionFilter {
    dormitory_id: Option<Uuid>,
}

async fn list_room_inspections(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<RoomInspectionFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    ROOM_INSPECTIONS
        .list(
            &state,
            &auth,
            &query,
            &[("dormitory_id", only.dormitory_id)],
        )
        .await
}

async fn show_room_inspection(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    ROOM_INSPECTIONS.show(&state, &auth, id).await
}

async fn create_room_inspection(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<RoomInspectionRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = ROOM_INSPECTIONS
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.checked(&mut tx, &auth).await?;
    let row = ROOM_INSPECTIONS.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_room_inspection(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<RoomInspectionRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = ROOM_INSPECTIONS
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = ROOM_INSPECTIONS.lock(&mut tx, &auth, id).await?;

    let values = req.checked(&mut tx, &auth).await?;
    let row = ROOM_INSPECTIONS
        .update(&mut tx, &auth, &before, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_room_inspection(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = ROOM_INSPECTIONS
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = ROOM_INSPECTIONS.lock(&mut tx, &auth, id).await?;

    ROOM_INSPECTIONS.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

// Kitab progress

#[derive(Debug, Deserialize)]
pub struct KitabProgressRequest {
    pub kitab_id: Uuid,
    pub student_id: Uuid,
    pub current_page: i32,
    pub status: Option<String>,
    pub recorded_on: Option<NaiveDate>,
    pub note: Option<String>,
}

#[derive(Serialize)]
struct KitabProgressValues {
    kitab_id: Uuid,
    student_id: Uuid,
    current_page: i32,
    status: &'static str,
    recorded_on: NaiveDate,
    note: Option<String>,
}

/// The last page finishes the kitab, so nobody has to change the status as well.
fn kitab_status(page: i32, total: Option<i32>, asked: Option<&'static str>) -> &'static str {
    match total {
        Some(total) if total > 0 && page >= total => "COMPLETED",
        _ => asked.unwrap_or("LEARNING"),
    }
}

impl KitabProgressRequest {
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
    ) -> Result<KitabProgressValues, AppError> {
        ensure_reference(
            &mut **tx,
            "m_boarding.pst_kitabs",
            "kitab_id",
            auth,
            Some(self.kitab_id),
        )
        .await?;
        ensure_reference(
            &mut **tx,
            "students",
            "student_id",
            auth,
            Some(self.student_id),
        )
        .await?;
        let (scope_type, scope_id) = auth.active_module_scope()?;
        let total: Option<i32> = sqlx::query_scalar(
            "SELECT total_pages FROM m_boarding.pst_kitabs
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(self.kitab_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut **tx)
        .await?;
        if self.current_page < 0 {
            return Err(field_error(
                "current_page",
                "BOARDING_PAGE_INVALID",
                "Halaman tidak boleh kurang dari 0.",
            ));
        }
        if let Some(total) = total.filter(|total| *total > 0 && self.current_page > *total) {
            return Err(field_error(
                "current_page",
                "BOARDING_PAGE_INVALID",
                format!("Kitab ini hanya {total} halaman."),
            ));
        }
        let asked = self
            .status
            .as_deref()
            .filter(|status| !status.trim().is_empty())
            .map(|status| one_of(status, "status", &["LEARNING", "COMPLETED"]))
            .transpose()?;
        Ok(KitabProgressValues {
            kitab_id: self.kitab_id,
            student_id: self.student_id,
            current_page: self.current_page,
            status: kitab_status(self.current_page, total, asked),
            recorded_on: not_in_future(self.recorded_on.unwrap_or_else(today), "recorded_on")?,
            note: optional_text(self.note.as_deref(), "note", NOTE)?,
        })
    }
}

/// Narrows the list to one parent record.
#[derive(Debug, Deserialize)]
pub struct KitabProgressFilter {
    kitab_id: Option<Uuid>,
    student_id: Option<Uuid>,
}

async fn list_kitab_progresses(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<KitabProgressFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;
    KITAB_PROGRESS
        .list(
            &state,
            &auth,
            &query,
            &[("kitab_id", only.kitab_id), ("student_id", only.student_id)],
        )
        .await
}

async fn show_kitab_progress(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;
    KITAB_PROGRESS.show(&state, &auth, id).await
}

async fn create_kitab_progress(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<KitabProgressRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let mut tx = KITAB_PROGRESS
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.checked(&mut tx, &auth).await?;
    let row = KITAB_PROGRESS.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_kitab_progress(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<KitabProgressRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let mut tx = KITAB_PROGRESS
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = KITAB_PROGRESS.lock(&mut tx, &auth, id).await?;

    let values = req.checked(&mut tx, &auth).await?;
    let row = KITAB_PROGRESS
        .update(&mut tx, &auth, &before, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_kitab_progress(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let mut tx = KITAB_PROGRESS
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = KITAB_PROGRESS.lock(&mut tx, &auth, id).await?;

    KITAB_PROGRESS.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

// Tahfidz exams

#[derive(Debug, Deserialize)]
pub struct TahfidzExamRequest {
    pub student_id: Uuid,
    pub juz: i16,
    pub examined_on: NaiveDate,
    pub examiner_employee_id: Option<Uuid>,
    pub fluency_score: Option<f64>,
    pub tajwid_score: Option<f64>,
    pub fashahah_score: Option<f64>,
    pub result: Option<String>,
    pub certificate_number: Option<String>,
}

#[derive(Serialize)]
struct TahfidzExamValues {
    student_id: Uuid,
    juz: i16,
    examined_on: NaiveDate,
    examiner_employee_id: Option<Uuid>,
    fluency_score: Option<f64>,
    tajwid_score: Option<f64>,
    fashahah_score: Option<f64>,
    total_score: Option<f64>,
    result: &'static str,
    certificate_number: Option<String>,
}

/// Fluency counts for half, tajwid for 30%, and fashahah for 20%.
fn exam_total(fluency: Option<f64>, tajwid: Option<f64>, fashahah: Option<f64>) -> Option<f64> {
    let total = fluency? * 0.5 + tajwid? * 0.3 + fashahah? * 0.2;
    Some((total * 100.0).round() / 100.0)
}

impl TahfidzExamRequest {
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
    ) -> Result<TahfidzExamValues, AppError> {
        ensure_reference(
            &mut **tx,
            "students",
            "student_id",
            auth,
            Some(self.student_id),
        )
        .await?;
        ensure_reference(
            &mut **tx,
            "employees",
            "examiner_employee_id",
            auth,
            self.examiner_employee_id,
        )
        .await?;
        if !(1..=30).contains(&self.juz) {
            return Err(field_error(
                "juz",
                "BOARDING_JUZ_INVALID",
                "Juz harus 1 sampai 30.",
            ));
        }
        for (field, score) in [
            ("fluency_score", self.fluency_score),
            ("tajwid_score", self.tajwid_score),
            ("fashahah_score", self.fashahah_score),
        ] {
            if score.is_some_and(|score| !(0.0..=100.0).contains(&score)) {
                return Err(field_error(
                    field,
                    "BOARDING_SCORE_INVALID",
                    "Nilai harus 0 sampai 100.",
                ));
            }
        }
        let total_score = exam_total(self.fluency_score, self.tajwid_score, self.fashahah_score);
        let result = match self
            .result
            .as_deref()
            .filter(|result| !result.trim().is_empty())
        {
            Some(result) => one_of(result, "result", &["PENDING", "PASSED", "RETRY"])?,
            None => "PENDING",
        };
        if result != "PENDING" {
            if total_score.is_none() {
                return Err(field_error(
                    "result",
                    "BOARDING_EXAM_SCORES_MISSING",
                    "Isi nilai kelancaran, tajwid, dan fashahah sebelum menetapkan hasil.",
                ));
            }
            not_in_future(self.examined_on, "examined_on")?;
        }
        let certificate_number =
            optional_text(self.certificate_number.as_deref(), "certificate_number", 80)?;
        if certificate_number.is_some() && result != "PASSED" {
            return Err(field_error(
                "certificate_number",
                "BOARDING_CERTIFICATE_NOT_PASSED",
                "Nomor syahadah hanya untuk ujian yang lulus.",
            ));
        }
        Ok(TahfidzExamValues {
            student_id: self.student_id,
            juz: self.juz,
            examined_on: self.examined_on,
            examiner_employee_id: self.examiner_employee_id,
            fluency_score: self.fluency_score,
            tajwid_score: self.tajwid_score,
            fashahah_score: self.fashahah_score,
            total_score,
            result,
            certificate_number,
        })
    }
}

/// Narrows the list to one parent record.
#[derive(Debug, Deserialize)]
pub struct TahfidzExamFilter {
    student_id: Option<Uuid>,
}

async fn list_tahfidz_exams(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<TahfidzExamFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    TAHFIDZ_EXAMS
        .list(&state, &auth, &query, &[("student_id", only.student_id)])
        .await
}

async fn show_tahfidz_exam(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    TAHFIDZ_EXAMS.show(&state, &auth, id).await
}

async fn create_tahfidz_exam(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<TahfidzExamRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = TAHFIDZ_EXAMS
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.checked(&mut tx, &auth).await?;
    let row = TAHFIDZ_EXAMS.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_tahfidz_exam(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<TahfidzExamRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = TAHFIDZ_EXAMS
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = TAHFIDZ_EXAMS.lock(&mut tx, &auth, id).await?;

    let values = req.checked(&mut tx, &auth).await?;
    let row = TAHFIDZ_EXAMS
        .update(&mut tx, &auth, &before, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_tahfidz_exam(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = TAHFIDZ_EXAMS
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = TAHFIDZ_EXAMS.lock(&mut tx, &auth, id).await?;

    TAHFIDZ_EXAMS.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

// Halaqah members

#[derive(Debug, Deserialize)]
pub struct HalaqahMemberRequest {
    pub halaqah_id: Uuid,
    pub student_id: Uuid,
    pub joined_on: Option<NaiveDate>,
}

#[derive(Serialize)]
struct HalaqahMemberValues {
    halaqah_id: Uuid,
    student_id: Uuid,
    joined_on: NaiveDate,
}

impl HalaqahMemberRequest {
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
    ) -> Result<HalaqahMemberValues, AppError> {
        ensure_reference(
            &mut **tx,
            "m_boarding.pst_halaqahs",
            "halaqah_id",
            auth,
            Some(self.halaqah_id),
        )
        .await?;
        ensure_reference(
            &mut **tx,
            "students",
            "student_id",
            auth,
            Some(self.student_id),
        )
        .await?;
        Ok(HalaqahMemberValues {
            halaqah_id: self.halaqah_id,
            student_id: self.student_id,
            joined_on: self.joined_on.unwrap_or_else(today),
        })
    }
}

/// Narrows the list to one parent record.
#[derive(Debug, Deserialize)]
pub struct HalaqahMemberFilter {
    halaqah_id: Option<Uuid>,
    student_id: Option<Uuid>,
}

async fn list_halaqah_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<HalaqahMemberFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    HALAQAH_MEMBERS
        .list(
            &state,
            &auth,
            &query,
            &[
                ("halaqah_id", only.halaqah_id),
                ("student_id", only.student_id),
            ],
        )
        .await
}

async fn show_halaqah_member(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    HALAQAH_MEMBERS.show(&state, &auth, id).await
}

async fn create_halaqah_member(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<HalaqahMemberRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = HALAQAH_MEMBERS
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.checked(&mut tx, &auth).await?;
    let row = HALAQAH_MEMBERS.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_halaqah_member(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<HalaqahMemberRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = HALAQAH_MEMBERS
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = HALAQAH_MEMBERS.lock(&mut tx, &auth, id).await?;

    let values = req.checked(&mut tx, &auth).await?;
    let row = HALAQAH_MEMBERS
        .update(&mut tx, &auth, &before, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_halaqah_member(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = HALAQAH_MEMBERS
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = HALAQAH_MEMBERS.lock(&mut tx, &auth, id).await?;

    HALAQAH_MEMBERS.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

/// Who is in a halaqah and who can still join, for filling it from one screen.
#[derive(Debug, Serialize)]
pub struct HalaqahRoster {
    name: String,
    students: Vec<HalaqahStudent>,
}

#[derive(Debug, Serialize)]
struct HalaqahStudent {
    student_id: Uuid,
    full_name: String,
    nis: Option<String>,
    member: bool,
    /// Another active halaqah the student is in.
    other_halaqah: Option<String>,
}

/// Only what changed is sent, so two people can fill one halaqah without undoing each other.
#[derive(Debug, Deserialize)]
pub struct HalaqahMemberChanges {
    #[serde(default)]
    add: Vec<Uuid>,
    #[serde(default)]
    remove: Vec<Uuid>,
}

/// Members one save may add or remove.
const MAX_CHANGES: usize = 500;

async fn halaqah_roster(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    halaqah_id: Uuid,
) -> Result<HalaqahRoster, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let name: Option<String> = sqlx::query_scalar(
        "SELECT name FROM m_boarding.pst_halaqahs
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(halaqah_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?;
    let name = name.ok_or_else(|| {
        AppError::not_found(
            "BOARDING_HALAQAH_NOT_FOUND",
            "Halaqah tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    let placed: Vec<(Uuid, Uuid, String)> = sqlx::query_as(
        "SELECT m.student_id, m.halaqah_id, h.name FROM m_boarding.pst_halaqah_members m
         JOIN m_boarding.pst_halaqahs h ON h.id = m.halaqah_id
         WHERE m.scope_type = $1 AND m.scope_id = $2 AND (h.status = 'ACTIVE' OR h.id = $3)
         ORDER BY h.name",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(halaqah_id)
    .fetch_all(&mut **tx)
    .await?;
    let members: HashSet<Uuid> = placed
        .iter()
        .filter(|(_, halaqah, _)| *halaqah == halaqah_id)
        .map(|(student, ..)| *student)
        .collect();
    let mut students = people::active_students(&mut **tx, scope_type, scope_id).await?;
    // Members who graduated or left stay listed, otherwise nobody could take them out.
    let listed: HashSet<Uuid> = students.iter().map(|(id, ..)| *id).collect();
    let inactive: Vec<Uuid> = members.difference(&listed).copied().collect();
    if !inactive.is_empty() {
        students.extend(people::student_labels(&mut **tx, scope_type, scope_id, &inactive).await?);
    }
    Ok(HalaqahRoster {
        name,
        students: students
            .into_iter()
            .map(|(student_id, full_name, nis)| HalaqahStudent {
                student_id,
                full_name,
                nis,
                member: members.contains(&student_id),
                other_halaqah: placed
                    .iter()
                    .find(|(student, halaqah, _)| *student == student_id && *halaqah != halaqah_id)
                    .map(|(_, _, name)| name.clone()),
            })
            .collect(),
    })
}

async fn show_halaqah_roster(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<HalaqahRoster>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let mut tx = HALAQAH_MEMBERS
        .begin(&state, &auth, FeatureAction::View)
        .await?;
    let roster = halaqah_roster(&mut tx, &auth, id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(roster)))
}

async fn save_halaqah_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<HalaqahMemberChanges>,
) -> Result<Json<ApiResponse<HalaqahRoster>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let total = req.add.len() + req.remove.len();
    if total == 0 || total > MAX_CHANGES {
        return Err(field_error(
            "add",
            "BOARDING_MEMBERS_INVALID",
            format!("Kirim 1 sampai {MAX_CHANGES} perubahan dalam satu kali simpan."),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = HALAQAH_MEMBERS
        .begin_sheet(&state, &auth, !req.add.is_empty(), !req.remove.is_empty())
        .await?;
    let before = halaqah_roster(&mut tx, &auth, id).await?;
    let known: HashSet<Uuid> = before.students.iter().map(|s| s.student_id).collect();
    if !req.add.iter().all(|student| known.contains(student)) {
        return Err(field_error(
            "add",
            "BOARDING_STUDENT_NOT_FOUND",
            "Ada santri yang tidak ditemukan atau tidak aktif. Muat ulang daftar, lalu simpan lagi.",
        ));
    }
    sqlx::query(
        "DELETE FROM m_boarding.pst_halaqah_members
         WHERE halaqah_id = $1 AND student_id = ANY($2) AND scope_type = $3 AND scope_id = $4",
    )
    .bind(id)
    .bind(&req.remove)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let ids: Vec<Uuid> = req.add.iter().map(|_| Uuid::now_v7()).collect();
    sqlx::query(
        "INSERT INTO m_boarding.pst_halaqah_members
            (id, scope_type, scope_id, halaqah_id, student_id, joined_on)
         SELECT new.id, $3, $4, $5, new.student_id, $6
         FROM UNNEST($1::uuid[], $2::uuid[]) AS new(id, student_id)
         ON CONFLICT (halaqah_id, student_id) DO NOTHING",
    )
    .bind(&ids)
    .bind(&req.add)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(today())
    .execute(&mut *tx)
    .await?;
    let roster = halaqah_roster(&mut tx, &auth, id).await?;
    let members = |roster: &HalaqahRoster| -> Value {
        let inside = roster.students.iter().filter(|s| s.member);
        inside.map(|s| json!(s.student_id)).collect()
    };
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "HALAQAH_MEMBERS_CHANGED",
            table: "pst_halaqah_members",
            id,
            before: Some(json!({ "members": members(&before) })),
            after: Some(json!({ "members": members(&roster) })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(roster)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_page_finishes_a_kitab() {
        assert_eq!(kitab_status(120, Some(120), Some("LEARNING")), "COMPLETED");
        assert_eq!(kitab_status(10, Some(120), None), "LEARNING");
        assert_eq!(kitab_status(10, None, Some("COMPLETED")), "COMPLETED");
        assert_eq!(kitab_status(0, Some(0), None), "LEARNING");
    }

    #[test]
    fn the_exam_total_needs_all_three_scores() {
        assert_eq!(exam_total(Some(90.0), Some(80.0), Some(70.0)), Some(83.0));
        assert_eq!(exam_total(Some(90.0), None, Some(70.0)), None);
    }
}
