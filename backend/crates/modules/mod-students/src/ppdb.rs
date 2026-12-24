//! ACT-12: PPDB online (`ppdb_waves`, `ppdb_applications`) dan mutasi peserta didik (`stu_transfers`).

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post},
};
use chrono::NaiveDate;
use edutren_core::{
    db::begin_tenant_tx,
    input::optional_text,
    middleware::AuthContext,
    notifications,
    permissions::{Permission, require_permission},
    refs::{ensure_reference, reference_in_scope},
    registry::ScopeType,
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError, SequenceNumberEngine,
};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{StudentInput, some_or_null};

#[derive(Debug, Serialize, FromRow)]
pub struct PpdbWaveRow {
    pub id: Uuid,
    pub name: String,
    pub track: String,
    pub opens_on: NaiveDate,
    pub closes_on: NaiveDate,
    pub quota: i32,
    pub form_fee_minor: i64,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateWaveRequest {
    pub name: String,
    pub track: String,
    pub opens_on: NaiveDate,
    pub closes_on: NaiveDate,
    pub quota: i32,
    pub form_fee_minor: Option<i64>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PpdbApplicationRow {
    pub id: Uuid,
    pub wave_id: Uuid,
    pub registration_number: String,
    pub nik: String,
    pub full_name: String,
    pub birth_date: NaiveDate,
    pub gender: Option<String>,
    pub origin_school: Option<String>,
    pub guardian_name: Option<String>,
    pub guardian_phone: Option<String>,
    pub study_program_id: Option<Uuid>,
    pub test_score: Option<f64>,
    pub note: Option<String>,
    pub status: String,
    /// Set once the applicant was turned into a student.
    pub enrolled_student_id: Option<Uuid>,
}

pub(crate) const APPLICATION_STATUSES: &[&str] = &[
    "SUBMITTED",
    "VERIFIED",
    "TESTED",
    "ACCEPTED",
    "REJECTED",
    "ENROLLED",
];

const APPLICATION_COLUMNS: &str = "id, wave_id, registration_number, nik, full_name, birth_date, \
     gender, origin_school, guardian_name, guardian_phone, study_program_id, \
     test_score::float8 AS test_score, note, status, enrolled_student_id";

#[derive(Debug, Deserialize)]
pub struct CreateApplicationRequest {
    pub wave_id: Uuid,
    /// Numbered automatically when empty.
    pub registration_number: Option<String>,
    pub nik: String,
    pub full_name: String,
    pub birth_date: NaiveDate,
    pub gender: Option<String>,
    pub origin_school: Option<String>,
    pub study_program_id: Option<Uuid>,
    pub guardian_name: Option<String>,
    pub guardian_phone: Option<String>,
    pub test_score: Option<f64>,
    pub note: Option<String>,
}

/// `PATCH /ppdb-applications/{id}`: only the fields sent change; `null` clears an optional one.
#[derive(Debug, Deserialize)]
pub struct UpdateApplicationRequest {
    pub wave_id: Option<Uuid>,
    pub nik: Option<String>,
    pub full_name: Option<String>,
    pub birth_date: Option<NaiveDate>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub gender: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub origin_school: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub guardian_name: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub guardian_phone: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub study_program_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub test_score: Option<Option<f64>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub note: Option<Option<String>>,
    pub status: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct TransferRow {
    pub id: Uuid,
    pub transfer_number: Option<String>,
    pub student_id: Uuid,
    pub kind: String,
    pub from_unit_id: Option<Uuid>,
    pub to_unit_id: Option<Uuid>,
    pub school_name: Option<String>,
    pub reason: String,
    pub effective_on: Option<NaiveDate>,
    pub status: String,
    pub to_group_id: Option<Uuid>,
    pub document_key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTransferRequest {
    pub student_id: Uuid,
    pub kind: String,
    pub from_unit_id: Option<Uuid>,
    pub to_unit_id: Option<Uuid>,
    pub school_name: Option<String>,
    pub reason: String,
    pub effective_on: Option<NaiveDate>,
    pub to_group_id: Option<Uuid>,
    pub document_key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateStatusRequest {
    pub status: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/ppdb-waves", get(list_waves).post(create_wave))
        .route("/ppdb-waves/{id}/status", post(set_wave_status))
        .route("/ppdb-applications", get(list_apps).post(create_app))
        .route("/ppdb-applications/{id}", patch(update_app))
        .route("/ppdb-applications/{id}/enroll", post(enroll_app))
        .route("/transfers", get(list_transfers).post(create_transfer))
        .route("/transfers/{id}/status", post(update_transfer_status))
}

async fn list_waves(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PpdbWaveRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, PpdbWaveRow>(
        "SELECT id, name, track, opens_on, closes_on, quota, form_fee_minor, status
         FROM m_students.ppdb_waves
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY opens_on DESC",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_wave(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateWaveRequest>,
) -> Result<Json<ApiResponse<PpdbWaveRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if req.closes_on < req.opens_on {
        return Err(AppError::bad_request(
            "INVALID_DATE_RANGE",
            "Tanggal tutup harus setelah atau sama dengan tanggal buka.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, PpdbWaveRow>(
        "INSERT INTO m_students.ppdb_waves
            (id, scope_type, scope_id, name, track, opens_on, closes_on, quota, form_fee_minor)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         RETURNING id, name, track, opens_on, closes_on, quota, form_fee_minor, status",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(req.track.trim().to_ascii_uppercase())
    .bind(req.opens_on)
    .bind(req.closes_on)
    .bind(req.quota)
    .bind(req.form_fee_minor.unwrap_or(0))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct WaveStatusRequest {
    pub status: String,
}

/// `POST /ppdb-waves/{id}/status`: applicants only see waves that are `OPEN`.
async fn set_wave_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<WaveStatusRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = edutren_core::input::one_of(&req.status, "status", &["OPEN", "CLOSED"])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let closes_on: NaiveDate = sqlx::query_scalar(
        "UPDATE m_students.ppdb_waves SET status = $4, updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
         RETURNING closes_on",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(status)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Gelombang tidak ditemukan."))?;
    if status == "OPEN" && closes_on < edutren_core::input::today() {
        return Err(AppError::conflict(
            "WAVE_ENDED",
            None,
            "Tanggal tutup gelombang ini sudah lewat. Ubah tanggalnya dulu, lalu buka lagi.",
        ));
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ppdb_waves",
            entity_id: id,
            action: "WAVE_STATUS_CHANGED",
            before_state: None,
            after_state: Some(serde_json::json!({ "status": status })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "id": id, "status": status }),
    )))
}

async fn list_apps(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PpdbApplicationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, PpdbApplicationRow>(
        &format!("SELECT {APPLICATION_COLUMNS}
         FROM m_students.ppdb_applications
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_students.ppdb_applications WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4"),
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

async fn create_app(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateApplicationRequest>,
) -> Result<Json<ApiResponse<PpdbApplicationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let wave: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_students.ppdb_waves WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.wave_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let program_known = match req.study_program_id {
        Some(program) => {
            reference_in_scope(
                &mut *tx,
                "study-programs",
                scope_type,
                scope_id,
                auth.foundation_id,
                program,
            )
            .await?
        }
        None => true,
    };
    let unknown = if wave.is_none() {
        Some(("wave_id", "Gelombang tidak ditemukan pada ruang kerja ini."))
    } else if !program_known {
        Some((
            "study_program_id",
            "Program studi tidak ditemukan pada ruang kerja ini.",
        ))
    } else {
        None
    };
    if let Some((field, message)) = unknown {
        return Err(AppError::validation(
            "STUDENT_REFERENCE_UNKNOWN",
            None,
            message,
            vec![FieldError {
                field: field.to_string(),
                issue: message.to_string(),
            }],
        ));
    }
    let registration_number = match req.registration_number.as_deref().map(str::trim) {
        Some(number) if !number.is_empty() => number.to_string(),
        _ => SequenceNumberEngine::next_formatted(&mut tx, scope_id, "registration", "REG").await?,
    };
    let row = sqlx::query_as::<_, PpdbApplicationRow>(&format!(
        "INSERT INTO m_students.ppdb_applications
            (id, scope_type, scope_id, wave_id, registration_number, nik, full_name,
             birth_date, gender, origin_school, guardian_name, guardian_phone, study_program_id,
             test_score, note)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14::float8::numeric, $15)
         RETURNING {APPLICATION_COLUMNS}"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.wave_id)
    .bind(registration_number)
    .bind(req.nik.trim())
    .bind(req.full_name.trim())
    .bind(req.birth_date)
    .bind(req.gender.as_deref())
    .bind(req.origin_school.as_deref())
    .bind(req.guardian_name.as_deref())
    .bind(req.guardian_phone.as_deref())
    .bind(req.study_program_id)
    .bind(test_score(req.test_score)?)
    .bind(optional_text(req.note.as_deref(), "note", 2000)?)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub(crate) fn invalid_application(field: &str, message: &str) -> AppError {
    AppError::validation(
        "APPLICATION_INVALID",
        None,
        message,
        vec![FieldError {
            field: field.to_string(),
            issue: message.to_string(),
        }],
    )
}

fn test_score(score: Option<f64>) -> Result<Option<f64>, AppError> {
    match score {
        Some(value) if !(0.0..=9999.0).contains(&value) => Err(invalid_application(
            "test_score",
            "Nilai tes harus angka dari 0 sampai 9999.",
        )),
        other => Ok(other),
    }
}

async fn update_app(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateApplicationRequest>,
) -> Result<Json<ApiResponse<PpdbApplicationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let old = sqlx::query_as::<_, PpdbApplicationRow>(&format!(
        "SELECT {APPLICATION_COLUMNS} FROM m_students.ppdb_applications
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Pendaftaran PPDB tidak ditemukan."))?;

    let nik = req.nik.map_or(old.nik, |nik| nik.trim().to_string());
    if nik.is_empty() || nik.len() > 20 {
        return Err(invalid_application(
            "nik",
            "NIK wajib diisi, paling banyak 20 angka.",
        ));
    }
    let full_name = req
        .full_name
        .map_or(old.full_name, |name| name.trim().to_string());
    if full_name.is_empty() || full_name.chars().count() > 200 {
        return Err(invalid_application(
            "full_name",
            "Nama wajib diisi, paling banyak 200 karakter.",
        ));
    }
    let gender = req.gender.unwrap_or(old.gender).filter(|g| !g.is_empty());
    if gender.as_deref().is_some_and(|g| g != "L" && g != "P") {
        return Err(invalid_application(
            "gender",
            "Pilih laki-laki atau perempuan.",
        ));
    }
    let status = req.status.map_or(old.status.clone(), |status| {
        status.trim().to_ascii_uppercase()
    });
    if !APPLICATION_STATUSES.contains(&status.as_str()) {
        return Err(invalid_application(
            "status",
            "Status pendaftaran tidak dikenal.",
        ));
    }
    if status != old.status && (status == "ENROLLED" || old.enrolled_student_id.is_some()) {
        return Err(invalid_application(
            "status",
            if old.enrolled_student_id.is_some() {
                "Pendaftar ini sudah menjadi peserta didik."
            } else {
                "Pakai tombol Jadikan peserta didik, supaya datanya ikut tercatat di buku induk."
            },
        ));
    }
    let status_changed = status != old.status;
    // Only a changed relation is checked, so old rows stay editable.
    let wave_id = req.wave_id.unwrap_or(old.wave_id);
    if wave_id != old.wave_id {
        ensure_reference(
            &mut *tx,
            "m_students.ppdb_waves",
            "wave_id",
            &auth,
            Some(wave_id),
        )
        .await?;
    }
    let study_program_id = req.study_program_id.unwrap_or(old.study_program_id);
    if study_program_id != old.study_program_id {
        ensure_reference(
            &mut *tx,
            "study-programs",
            "study_program_id",
            &auth,
            study_program_id,
        )
        .await?;
    }
    let origin_school = req.origin_school.unwrap_or(old.origin_school);
    let guardian_name = req.guardian_name.unwrap_or(old.guardian_name);
    let guardian_phone = req.guardian_phone.unwrap_or(old.guardian_phone);
    let note = req.note.unwrap_or(old.note);
    let row = sqlx::query_as::<_, PpdbApplicationRow>(&format!(
        "UPDATE m_students.ppdb_applications
         SET wave_id = $4, nik = $5, full_name = $6, birth_date = $7, gender = $8,
             origin_school = $9, guardian_name = $10, guardian_phone = $11,
             study_program_id = $12, test_score = $13::float8::numeric, note = $14,
             status = $15, updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
         RETURNING {APPLICATION_COLUMNS}"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(wave_id)
    .bind(nik)
    .bind(full_name)
    .bind(req.birth_date.unwrap_or(old.birth_date))
    .bind(gender)
    .bind(optional_text(
        origin_school.as_deref(),
        "origin_school",
        200,
    )?)
    .bind(optional_text(
        guardian_name.as_deref(),
        "guardian_name",
        200,
    )?)
    .bind(optional_text(
        guardian_phone.as_deref(),
        "guardian_phone",
        30,
    )?)
    .bind(study_program_id)
    .bind(test_score(req.test_score.unwrap_or(old.test_score))?)
    .bind(optional_text(note.as_deref(), "note", 2000)?)
    .bind(status)
    .fetch_one(&mut *tx)
    .await?;
    if status_changed {
        tell_applicant(&state, &mut tx, scope_type, scope_id, &row).await?;
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Applications the committee typed in have no account, so there is nobody to tell.
async fn tell_applicant(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: ScopeType,
    scope_id: Uuid,
    row: &PpdbApplicationRow,
) -> Result<(), AppError> {
    let applicant: Option<Uuid> = sqlx::query_scalar(
        "SELECT applicant_user_id FROM m_students.ppdb_applications
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(row.id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut **tx)
    .await?;
    let Some(user_id) = applicant else {
        return Ok(());
    };
    let (status, next) = crate::admission::status_text(&row.status);
    let mut vars = serde_json::Map::new();
    for (key, value) in [
        ("status", status),
        ("next", next),
        ("number", row.registration_number.as_str()),
        ("name", row.full_name.as_str()),
    ] {
        vars.insert(key.to_string(), serde_json::json!(value));
    }
    notifications::publish(
        state,
        tx,
        notifications::NotifyEvent {
            scope_type,
            scope_id,
            user_id: Some(user_id),
            role_code: None,
            audience: "siswa",
            kind: "INFO",
            event_code: "admission.status.changed",
            link: Some("/admission/status"),
            dedupe_key: None,
            vars,
        },
    )
    .await?;
    Ok(())
}

#[derive(Debug, Default, Deserialize)]
pub struct EnrollRequest {
    pub grade: Option<String>,
    pub study_group_id: Option<Uuid>,
    pub nis: Option<String>,
    pub nisn: Option<String>,
}

/// `POST /ppdb-applications/{id}/enroll`: enter an accepted applicant in the student register.
/// The applicant's account, when there is one, becomes the student's account.
async fn enroll_app(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<EnrollRequest>,
) -> Result<Json<ApiResponse<PpdbApplicationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let old = sqlx::query_as::<_, PpdbApplicationRow>(&format!(
        "SELECT {APPLICATION_COLUMNS} FROM m_students.ppdb_applications
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Pendaftaran PPDB tidak ditemukan."))?;
    // An application marked ENROLLED before this button existed has no student yet.
    let ready = old.status == "ACCEPTED" || old.status == "ENROLLED";
    if !ready || old.enrolled_student_id.is_some() {
        return Err(AppError::conflict(
            "APPLICATION_NOT_ACCEPTED",
            None,
            if old.enrolled_student_id.is_some() {
                "Pendaftar ini sudah menjadi peserta didik."
            } else {
                "Ubah statusnya menjadi diterima dulu, baru jadikan peserta didik."
            },
        ));
    }
    let student = StudentInput {
        nik: old.nik.clone(),
        full_name: old.full_name.clone(),
        birth_date: old.birth_date.to_string(),
        grade: req.grade,
        nis: req.nis,
        nisn: req.nisn,
        gender: old.gender.clone(),
        birth_place: None,
        religion: None,
        address: None,
        study_group_id: req.study_group_id,
        enrolled_on: Some(edutren_core::input::today().to_string()),
        boarding_status: None,
        study_program_id: old.study_program_id,
        entry_year: None,
        advisor_employee_id: None,
    };
    let birth_date = crate::validate(&student)?;
    let student_id = crate::insert_student(
        &mut tx,
        &auth,
        Uuid::now_v7(),
        &student,
        &old.full_name,
        birth_date,
    )
    .await?
    .ok_or_else(crate::nik_already_used)?;
    let row = sqlx::query_as::<_, PpdbApplicationRow>(&format!(
        "UPDATE m_students.ppdb_applications
         SET status = 'ENROLLED', enrolled_student_id = $4, updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
         RETURNING {APPLICATION_COLUMNS}"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(student_id)
    .fetch_one(&mut *tx)
    .await?;
    open_student_account(&mut tx, &auth, id, student_id).await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ppdb_applications",
            entity_id: id,
            action: "APPLICANT_ENROLLED",
            before_state: Some(serde_json::json!({ "status": old.status })),
            after_state: Some(
                serde_json::json!({ "status": "ENROLLED", "student_id": student_id }),
            ),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tell_applicant(&state, &mut tx, scope_type, scope_id, &row).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// The account that applied gets the student's identity and role. An account that already
/// belongs to someone keeps its identity, and the admin links it by hand.
async fn open_student_account(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    application_id: Uuid,
    student_id: Uuid,
) -> Result<(), AppError> {
    let (Some(institution_id), Some((user_id, person_id))) = (
        auth.institution_id,
        sqlx::query_as::<_, (Uuid, Uuid)>(
            "SELECT a.applicant_user_id, s.person_id
             FROM m_students.ppdb_applications a
             JOIN m_students.mod_students s ON s.id = $2
             WHERE a.id = $1 AND a.applicant_user_id IS NOT NULL AND s.person_id IS NOT NULL
               AND a.scope_type = 'INSTITUTION' AND a.scope_id = $3 AND s.scope_id = $3",
        )
        .bind(application_id)
        .bind(student_id)
        .bind(auth.institution_id)
        .fetch_optional(&mut **tx)
        .await?,
    ) else {
        return Ok(());
    };
    let linked = sqlx::query(
        "UPDATE core_users SET person_id = $2
         WHERE id = $1 AND (person_id IS NULL OR person_id = $2)",
    )
    .bind(user_id)
    .bind(person_id)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if linked == 1 {
        sqlx::query(
            "UPDATE core_context_memberships SET role_code = 'STUDENT', updated_at = NOW()
             WHERE user_id = $1 AND institution_id = $2 AND role_code = 'PPDB_APPLICANT'",
        )
        .bind(user_id)
        .bind(institution_id)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn list_transfers(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<TransferRow>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, TransferRow>(
        "SELECT id, transfer_number, student_id, kind, from_unit_id, to_unit_id,
                school_name, reason, effective_on, status, to_group_id, document_key
         FROM m_students.stu_transfers
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_students.stu_transfers WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

async fn create_transfer(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateTransferRequest>,
) -> Result<Json<ApiResponse<TransferRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "study-groups",
        "to_group_id",
        &auth,
        req.to_group_id,
    )
    .await?;
    let row = sqlx::query_as::<_, TransferRow>(
        "INSERT INTO m_students.stu_transfers
            (id, scope_type, scope_id, student_id, kind, from_unit_id, to_unit_id,
             school_name, reason, effective_on, to_group_id, document_key)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         RETURNING id, transfer_number, student_id, kind, from_unit_id, to_unit_id,
                   school_name, reason, effective_on, status, to_group_id, document_key",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(req.kind.trim().to_ascii_uppercase())
    .bind(req.from_unit_id)
    .bind(req.to_unit_id)
    .bind(req.school_name.as_deref())
    .bind(req.reason.trim())
    .bind(req.effective_on)
    .bind(req.to_group_id)
    .bind(optional_text(
        req.document_key.as_deref(),
        "document_key",
        300,
    )?)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_transfer_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateStatusRequest>,
) -> Result<Json<ApiResponse<TransferRow>>, AppError> {
    require_permission(&auth, Permission::Approve)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, TransferRow>(
        "UPDATE m_students.stu_transfers SET status = $1, updated_at = NOW()
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4
         RETURNING id, transfer_number, student_id, kind, from_unit_id, to_unit_id,
                   school_name, reason, effective_on, status, to_group_id, document_key",
    )
    .bind(req.status.trim().to_ascii_uppercase())
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Data mutasi tidak ditemukan."))?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}
