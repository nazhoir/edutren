//! ACT-12: PPDB online (`ppdb_waves`, `ppdb_applications`).

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post},
};
use chrono::{Datelike, NaiveDate};
use edutren_core::{
    change_log::{Change, record_change},
    db::begin_tenant_tx,
    input::optional_text,
    middleware::AuthContext,
    notifications,
    permissions::{Permission, require_permission},
    refs::{academic_year, academic_year_names, ensure_reference, reference_in_scope},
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

use crate::{StudentInput, form_fee, some_or_null};

#[derive(Debug, Serialize, FromRow)]
pub struct PpdbWaveRow {
    pub id: Uuid,
    pub name: String,
    pub track: String,
    /// The academic year the applicants enter.
    pub academic_year_id: Option<Uuid>,
    pub opens_on: NaiveDate,
    pub closes_on: NaiveDate,
    pub quota: i32,
    pub form_fee_minor: i64,
    pub status: String,
}

const WAVE_COLUMNS: &str =
    "id, name, track, academic_year_id, opens_on, closes_on, quota, form_fee_minor, status";

#[derive(Debug, Deserialize)]
pub struct CreateWaveRequest {
    pub name: String,
    pub track: String,
    /// Empty: the first academic year that starts after the wave opens.
    pub academic_year_id: Option<Uuid>,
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
    /// `FREE` when the wave asks no fee.
    pub fee_status: String,
    /// What the wave asks for the form.
    pub form_fee_minor: i64,
    pub fee_channel: Option<String>,
    pub fee_paid_on: Option<NaiveDate>,
    pub fee_account_label: Option<String>,
    pub fee_sender_name: Option<String>,
    pub fee_reason: Option<String>,
}

pub(crate) const APPLICATION_STATUSES: &[&str] = &[
    "SUBMITTED",
    "VERIFIED",
    "TESTED",
    "ACCEPTED",
    "REJECTED",
    "ENROLLED",
];

pub(crate) const APPLICATION_COLUMNS: &str = "id, wave_id, registration_number, nik, full_name, birth_date, \
     gender, origin_school, guardian_name, guardian_phone, study_program_id, \
     test_score::float8 AS test_score, note, status, enrolled_student_id, \
     fee_channel, fee_paid_on, fee_account_label, fee_sender_name, fee_reason, \
     (SELECT w.form_fee_minor FROM m_students.ppdb_waves w WHERE w.id = wave_id) AS form_fee_minor, \
     CASE WHEN fee_status = 'UNPAID' AND (SELECT w.form_fee_minor FROM m_students.ppdb_waves w \
     WHERE w.id = wave_id) = 0 THEN 'FREE' ELSE fee_status END AS fee_status";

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

#[derive(Debug, Deserialize)]
pub struct UpdateStatusRequest {
    pub status: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/ppdb-waves", get(list_waves).post(create_wave))
        .route("/ppdb-waves/public-page", get(show_public_page))
        .route("/ppdb-waves/{id}/status", post(set_wave_status))
        .route("/ppdb-applications", get(list_apps).post(create_app))
        .route("/ppdb-applications/{id}", patch(update_app))
        .route("/ppdb-applications/{id}/enroll", post(enroll_app))
        .route("/ppdb-applications/{id}/fee", post(form_fee::settle))
        .route("/ppdb-applications/{id}/fee-proof", get(form_fee::proof))
}

async fn list_waves(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PpdbWaveRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, PpdbWaveRow>(&format!(
        "SELECT {WAVE_COLUMNS} FROM m_students.ppdb_waves
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY opens_on DESC"
    ))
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
    ensure_reference(
        &mut *tx,
        "academic-years",
        "academic_year_id",
        &auth,
        req.academic_year_id,
    )
    .await?;
    let row = sqlx::query_as::<_, PpdbWaveRow>(&format!(
        "INSERT INTO m_students.ppdb_waves
            (id, scope_type, scope_id, name, track, opens_on, closes_on, quota, form_fee_minor,
             academic_year_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9,
                 COALESCE($10, edutren_admission_year($2, $3, $6)))
         RETURNING {WAVE_COLUMNS}"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(req.track.trim().to_ascii_uppercase())
    .bind(req.opens_on)
    .bind(req.closes_on)
    .bind(req.quota)
    .bind(req.form_fee_minor.unwrap_or(0))
    .bind(req.academic_year_id)
    .fetch_one(&mut *tx)
    .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "WAVE_CREATED",
            table: "ppdb_waves",
            id,
            before: None,
            after: Some(serde_json::json!(row)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// How the online admission of this institution looks from the outside.
#[derive(Debug, Serialize)]
pub struct AdmissionPage {
    /// Path on every address of this installation; `null` in the Foundation's own workspace,
    /// where nobody can apply.
    path: Option<String>,
    waves: Vec<WaveProgress>,
}

#[derive(Debug, Serialize, FromRow)]
struct WaveProgress {
    id: Uuid,
    name: String,
    #[sqlx(default)]
    academic_year: Option<String>,
    #[serde(skip)]
    academic_year_id: Option<Uuid>,
    opens_on: NaiveDate,
    closes_on: NaiveDate,
    status: String,
    /// Applicants can choose it today.
    open_now: bool,
    quota: i32,
    applicants: i64,
    accepted: i64,
}

/// `GET /ppdb-waves/public-page`: the address to hand out, and what applicants find there.
async fn show_public_page(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<AdmissionPage>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let code: Option<String> = sqlx::query_scalar(
        "SELECT code FROM core_institutions WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(auth.institution_id)
    .fetch_optional(&mut *tx)
    .await?;
    let mut waves: Vec<WaveProgress> = sqlx::query_as(
        "SELECT w.id, w.name, w.academic_year_id, w.opens_on, w.closes_on, w.status,
                (w.status = 'OPEN' AND $3 BETWEEN w.opens_on AND w.closes_on) AS open_now,
                w.quota, COUNT(a.id) AS applicants,
                COUNT(a.id) FILTER (WHERE a.status IN ('ACCEPTED', 'ENROLLED')) AS accepted
         FROM m_students.ppdb_waves w
         LEFT JOIN m_students.ppdb_applications a ON a.wave_id = w.id
         WHERE w.scope_type = $1 AND w.scope_id = $2
         GROUP BY w.id
         ORDER BY open_now DESC, w.opens_on DESC, w.id LIMIT 20",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(edutren_core::input::today())
    .fetch_all(&mut *tx)
    .await?;
    let years =
        academic_year_names(&mut tx, waves.iter().map(|wave| wave.academic_year_id)).await?;
    for wave in &mut waves {
        wave.academic_year = wave.academic_year_id.and_then(|id| years.get(&id).cloned());
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(AdmissionPage {
        path: code.map(|code| format!("/admission?institution={code}")),
        waves,
    })))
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
    let (closes_on, academic_year_id): (NaiveDate, Option<Uuid>) = sqlx::query_as(
        "UPDATE m_students.ppdb_waves SET status = $4, updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
         RETURNING closes_on, academic_year_id",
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
    if status == "OPEN" && academic_year_id.is_none() {
        return Err(AppError::conflict(
            "WAVE_YEAR_REQUIRED",
            None,
            "Pilih tahun ajaran masuk di gelombang ini dulu, supaya pendaftar tahu untuk tahun ajaran mana mereka mendaftar.",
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
    // Applicants enter in the academic year of their wave, not on the day the committee clicks.
    let year_starts_on: Option<NaiveDate> = match sqlx::query_scalar::<_, Option<Uuid>>(
        "SELECT academic_year_id FROM m_students.ppdb_waves
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(old.wave_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?
    {
        Some(year) => academic_year(&mut tx, &auth, year)
            .await?
            .map(|(_, starts_on)| starts_on),
        None => None,
    };
    let today = edutren_core::input::today();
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
        enrolled_on: Some(
            year_starts_on
                .map_or(today, |day| day.max(today))
                .to_string(),
        ),
        boarding_status: None,
        study_program_id: old.study_program_id,
        entry_year: year_starts_on.map(|day| day.year()),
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
