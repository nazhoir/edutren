//! Online admission for applicants: open waves, their own application, and its status.
//!
//! Applicants (`PPDB_APPLICANT`) hold no module permission, so these routes are public ones that
//! only ever read and write the row of the account in the token.
use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::{
    db::begin_system_tx, files, input, middleware::AuthContext, ports::PayToAccount, public_site,
    refs::academic_year_names, registry::ScopeType, state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, ModuleCode, SequenceNumberEngine,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{form_fee, ppdb::invalid_application};

const APPLICANT_ROLE: &str = "PPDB_APPLICANT";

pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/ppdb/institutions", get(list_open_institutions))
        .route("/ppdb/waves", get(open_waves))
        .route(
            "/ppdb/application",
            get(own_application).put(send_application),
        )
        .route(
            "/ppdb/application/fee-proof",
            post(form_fee::upload_proof).layer(DefaultBodyLimit::max(files::UPLOAD_BODY_LIMIT)),
        )
        .route("/ppdb/application/fee", post(form_fee::send_proof))
}

#[derive(Debug, Deserialize)]
pub struct WaveQuery {
    pub institution_id: Uuid,
}

#[derive(Debug, Serialize, FromRow)]
pub struct OpenWave {
    pub id: Uuid,
    pub name: String,
    pub track: String,
    #[sqlx(default)]
    pub academic_year: Option<String>,
    #[serde(skip)]
    academic_year_id: Option<Uuid>,
    pub closes_on: NaiveDate,
    pub form_fee_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct HostQuery {
    #[serde(default)]
    pub host: String,
}

/// An institution that takes applications online, with the waves that are open today.
#[derive(Debug, Serialize)]
pub struct AdmissionInstitution {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub waves: Vec<OpenWave>,
}

#[derive(Debug, Serialize)]
pub struct OpenAdmission {
    pub institution_name: String,
    pub waves: Vec<OpenWave>,
}

/// What applicants see of their application. The committee's own note stays inside.
#[derive(Debug, Serialize, FromRow)]
pub struct OwnApplication {
    pub id: Uuid,
    pub registration_number: String,
    pub wave_id: Uuid,
    pub wave_name: String,
    #[sqlx(default)]
    pub academic_year: Option<String>,
    #[serde(skip)]
    academic_year_id: Option<Uuid>,
    pub full_name: String,
    pub birth_date: NaiveDate,
    pub gender: Option<String>,
    pub origin_school: Option<String>,
    pub guardian_name: Option<String>,
    pub guardian_phone: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub form_fee_minor: i64,
    pub fee_status: String,
    /// Why the proof was refused.
    pub fee_reason: Option<String>,
    /// Where to transfer the fee while it is due.
    #[sqlx(skip)]
    pub pay_to: Vec<PayToAccount>,
}

#[derive(Debug, Deserialize)]
pub struct ApplicationInput {
    pub wave_id: Uuid,
    pub birth_date: NaiveDate,
    pub gender: Option<String>,
    pub origin_school: Option<String>,
    pub guardian_name: String,
    pub guardian_phone: String,
}

/// Admission only exists where the student module is on.
async fn ensure_open(state: &AppState, institution_id: Uuid) -> Result<(), AppError> {
    let enabled = state
        .modules
        .get_enabled_modules(ScopeType::Institution, institution_id)
        .await?;
    if enabled.contains(&ModuleCode::Students) {
        Ok(())
    } else {
        Err(AppError::not_found(
            "PPDB_NOT_OPEN",
            "Lembaga ini tidak membuka pendaftaran daring.",
        ))
    }
}

fn named(years: &HashMap<Uuid, String>, id: Option<Uuid>) -> Option<String> {
    id.and_then(|id| years.get(&id).cloned())
}

async fn waves_of(
    conn: &mut sqlx::PgConnection,
    institution_id: Uuid,
) -> Result<Vec<OpenWave>, AppError> {
    Ok(open_waves_of(conn, &[institution_id])
        .await?
        .remove(&institution_id)
        .unwrap_or_default())
}

async fn open_waves_of(
    conn: &mut sqlx::PgConnection,
    institution_ids: &[Uuid],
) -> Result<HashMap<Uuid, Vec<OpenWave>>, AppError> {
    #[derive(FromRow)]
    struct Row {
        institution_id: Uuid,
        #[sqlx(flatten)]
        wave: OpenWave,
    }
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT w.scope_id AS institution_id, w.id, w.name, w.track, w.academic_year_id,
                w.closes_on, w.form_fee_minor
         FROM m_students.ppdb_waves w
         WHERE w.scope_type = 'INSTITUTION' AND w.scope_id = ANY($1) AND w.status = 'OPEN'
           AND $2 BETWEEN w.opens_on AND w.closes_on
         ORDER BY w.closes_on, w.name",
    )
    .bind(institution_ids)
    .bind(input::today())
    .fetch_all(&mut *conn)
    .await?;
    let years = academic_year_names(conn, rows.iter().map(|row| row.wave.academic_year_id)).await?;
    let mut waves: HashMap<Uuid, Vec<OpenWave>> = HashMap::new();
    for mut row in rows {
        row.wave.academic_year = named(&years, row.wave.academic_year_id);
        waves.entry(row.institution_id).or_default().push(row.wave);
    }
    Ok(waves)
}

/// `GET /public/ppdb/institutions?host=`: where people can apply at this address. A Foundation's
/// address lists all of its institutions, an institution's address only itself.
pub async fn list_open_institutions(
    State(state): State<AppState>,
    Query(query): Query<HostQuery>,
) -> Result<Json<ApiResponse<Vec<AdmissionInstitution>>>, AppError> {
    let mut found: Vec<AdmissionInstitution> =
        public_site::admission_institutions(&state, &query.host)
            .await?
            .into_iter()
            .map(|(id, code, name)| AdmissionInstitution {
                id,
                code,
                name,
                waves: Vec::new(),
            })
            .collect();
    let ids: Vec<Uuid> = found.iter().map(|institution| institution.id).collect();
    let mut tx = begin_system_tx(&state.pool).await?;
    let mut waves = open_waves_of(&mut tx, &ids).await?;
    tx.commit().await?;
    for institution in &mut found {
        institution.waves = waves.remove(&institution.id).unwrap_or_default();
    }
    Ok(Json(ApiResponse::new(found)))
}

pub async fn open_waves(
    State(state): State<AppState>,
    Query(query): Query<WaveQuery>,
) -> Result<Json<ApiResponse<OpenAdmission>>, AppError> {
    ensure_open(&state, query.institution_id).await?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let institution_name: String = sqlx::query_scalar(
        "SELECT name FROM core_institutions WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(query.institution_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("INSTITUTION_NOT_FOUND", "Lembaga tidak ditemukan."))?;
    let waves = waves_of(&mut tx, query.institution_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(OpenAdmission {
        institution_name,
        waves,
    })))
}

/// The institution an applicant account applies to; every other role is refused.
pub(crate) fn applicant_institution(auth: &AuthContext) -> Result<Uuid, AppError> {
    let applicant = auth.role_code.as_deref() == Some(APPLICANT_ROLE);
    auth.institution_id.filter(|_| applicant).ok_or_else(|| {
        AppError::forbidden(
            "APPLICANT_ONLY",
            None,
            "Halaman ini hanya untuk akun pendaftar.",
        )
    })
}

async fn find_own(
    conn: &mut sqlx::PgConnection,
    institution_id: Uuid,
    user_id: Uuid,
) -> Result<Option<OwnApplication>, AppError> {
    let mut own: Option<OwnApplication> = sqlx::query_as(
        "SELECT a.id, a.registration_number, a.wave_id, w.name AS wave_name, w.academic_year_id,
                a.full_name,
                a.birth_date, a.gender, a.origin_school, a.guardian_name, a.guardian_phone,
                a.status, a.created_at, w.form_fee_minor, a.fee_status, a.fee_reason
         FROM m_students.ppdb_applications a
         JOIN m_students.ppdb_waves w ON w.id = a.wave_id
         WHERE a.scope_type = 'INSTITUTION' AND a.scope_id = $1 AND a.applicant_user_id = $2",
    )
    .bind(institution_id)
    .bind(user_id)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(own) = &mut own {
        let years = academic_year_names(conn, [own.academic_year_id]).await?;
        own.academic_year = named(&years, own.academic_year_id);
    }
    Ok(own)
}

/// The caller's application, with the accounts to pay its fee to while that is still due.
pub(crate) async fn own_with_accounts(
    state: &AppState,
    conn: &mut sqlx::PgConnection,
    institution_id: Uuid,
    user_id: Uuid,
) -> Result<Option<OwnApplication>, AppError> {
    let mut own = find_own(conn, institution_id, user_id).await?;
    if let Some(own) = &mut own
        && own.form_fee_minor > 0
        && matches!(own.fee_status.as_str(), "UNPAID" | "REJECTED")
    {
        own.pay_to = form_fee::accounts(state, conn, institution_id).await?;
    }
    Ok(own)
}

pub async fn own_application(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Option<OwnApplication>>>, AppError> {
    let institution_id = applicant_institution(&auth)?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let own = own_with_accounts(&state, &mut tx, institution_id, auth.user_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(own)))
}

/// Send the form, or correct it while the committee has not looked at it yet. The name and NIK
/// come from the account, so an application cannot be sent in somebody else's name.
pub async fn send_application(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ApplicationInput>,
) -> Result<Json<ApiResponse<OwnApplication>>, AppError> {
    let institution_id = applicant_institution(&auth)?;
    ensure_open(&state, institution_id).await?;
    let gender = req
        .gender
        .as_deref()
        .map(str::trim)
        .filter(|g| !g.is_empty());
    if gender.is_some_and(|g| g != "L" && g != "P") {
        return Err(invalid_application(
            "gender",
            "Pilih laki-laki atau perempuan.",
        ));
    }
    input::not_in_future(req.birth_date, "birth_date")?;
    let required = |value: &str, field: &'static str, max: usize, missing: &str| {
        input::optional_text(Some(value), field, max)?
            .ok_or_else(|| invalid_application(field, missing))
    };
    let guardian_name = required(
        &req.guardian_name,
        "guardian_name",
        200,
        "Nama orang tua atau wali wajib diisi.",
    )?;
    let guardian_phone = required(
        &req.guardian_phone,
        "guardian_phone",
        30,
        "Nomor HP orang tua atau wali wajib diisi.",
    )?;
    let origin_school = input::optional_text(req.origin_school.as_deref(), "origin_school", 200)?;

    let mut tx = begin_system_tx(&state.pool).await?;
    let own = find_own(&mut tx, institution_id, auth.user_id).await?;
    if own.as_ref().is_some_and(|own| own.status != "SUBMITTED") {
        return Err(AppError::conflict(
            "APPLICATION_LOCKED",
            None,
            "Panitia sudah memeriksa pendaftaran ini. Hubungi panitia untuk memperbaiki data.",
        ));
    }
    let keeps_wave = own.as_ref().is_some_and(|own| own.wave_id == req.wave_id);
    if !keeps_wave
        && !waves_of(&mut tx, institution_id)
            .await?
            .iter()
            .any(|wave| wave.id == req.wave_id)
    {
        return Err(invalid_application(
            "wave_id",
            "Gelombang ini sudah ditutup. Pilih gelombang lain.",
        ));
    }
    let (full_name, nik): (String, Option<String>) =
        sqlx::query_as("SELECT full_name, nik FROM core_users WHERE id = $1")
            .bind(auth.user_id)
            .fetch_one(&mut *tx)
            .await?;
    let nik = nik.ok_or_else(|| invalid_application("nik", "Akun ini belum punya NIK."))?;
    let id = match &own {
        Some(own) => own.id,
        None => Uuid::now_v7(),
    };
    if own.is_some() {
        sqlx::query(
            "UPDATE m_students.ppdb_applications
             SET wave_id = $2, birth_date = $3, gender = $4, origin_school = $5,
                 guardian_name = $6, guardian_phone = $7, updated_at = NOW()
             WHERE id = $1 AND scope_type = 'INSTITUTION' AND scope_id = $8",
        )
        .bind(id)
        .bind(req.wave_id)
        .bind(req.birth_date)
        .bind(gender)
        .bind(&origin_school)
        .bind(&guardian_name)
        .bind(&guardian_phone)
        .bind(institution_id)
        .execute(&mut *tx)
        .await?;
    } else {
        let number =
            SequenceNumberEngine::next_formatted(&mut tx, institution_id, "registration", "REG")
                .await?;
        sqlx::query(
            "INSERT INTO m_students.ppdb_applications
                (id, scope_type, scope_id, wave_id, registration_number, nik, full_name,
                 birth_date, gender, origin_school, guardian_name, guardian_phone,
                 applicant_user_id)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
        )
        .bind(id)
        .bind(institution_id)
        .bind(req.wave_id)
        .bind(number)
        .bind(nik)
        .bind(full_name)
        .bind(req.birth_date)
        .bind(gender)
        .bind(&origin_school)
        .bind(&guardian_name)
        .bind(&guardian_phone)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: Some(institution_id),
            entity_table: "ppdb_applications",
            entity_id: id,
            action: if own.is_some() {
                "APPLICATION_CORRECTED"
            } else {
                "APPLICATION_SENT"
            },
            before_state: None,
            after_state: Some(serde_json::json!({ "wave_id": req.wave_id })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    let saved = own_with_accounts(&state, &mut tx, institution_id, auth.user_id)
        .await?
        .ok_or_else(|| AppError::Internal("pendaftaran tidak tersimpan".to_string()))?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(saved)))
}

/// Status name and what the applicant can expect, for the message sent on every change.
pub(crate) fn status_text(status: &str) -> (&'static str, &'static str) {
    match status {
        "SUBMITTED" => ("terkirim", "Panitia akan memeriksa data Anda."),
        "VERIFIED" => (
            "data sudah diperiksa",
            "Tunggu kabar tahap berikutnya dari panitia.",
        ),
        "TESTED" => (
            "sudah mengikuti tes",
            "Tunggu pengumuman hasil dari panitia.",
        ),
        "ACCEPTED" => ("diterima", "Ikuti petunjuk daftar ulang dari panitia."),
        "REJECTED" => ("belum diterima", "Hubungi panitia bila ada pertanyaan."),
        "ENROLLED" => (
            "terdaftar sebagai peserta didik",
            "Akun ini sekarang membuka portal peserta didik.",
        ),
        _ => ("diperbarui", ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_status_has_its_own_message() {
        let texts: std::collections::BTreeSet<_> = crate::ppdb::APPLICATION_STATUSES
            .iter()
            .map(|status| status_text(status).0)
            .collect();
        assert_eq!(texts.len(), crate::ppdb::APPLICATION_STATUSES.len());
        assert!(!texts.contains("diperbarui"));
    }
}
