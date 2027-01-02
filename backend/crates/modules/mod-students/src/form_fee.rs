//! Fee of the admission form: the applicant transfers it and sends the proof, or pays at the
//! school; the committee decides whether it counts as paid.
use axum::{
    Json,
    extract::{Path, State},
};
use chrono::NaiveDate;
use edutren_core::{
    db::{begin_system_tx, begin_tenant_tx},
    files::{self, FilePurpose, MediaLinkDto, PrivateFileDto},
    input::{self, field_error, not_in_future, one_of, optional_text, required_text},
    middleware::AuthContext,
    notifications::{self, NotifyEvent},
    permissions::{Permission, require_permission, require_read_permission},
    ports::{PayToAccount, bill_port},
    registry::ScopeType,
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder,
    journal::{JournalEntryLine, post_journal_in_tx},
    money::rupiah,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::{FromRow, PgConnection, Postgres, Transaction};
use uuid::Uuid;

use crate::admission::{OwnApplication, applicant_institution, own_with_accounts};
use crate::ppdb::{APPLICATION_COLUMNS, PpdbApplicationRow};

#[derive(FromRow)]
struct Fee {
    id: Uuid,
    registration_number: String,
    full_name: String,
    applicant_user_id: Option<Uuid>,
    form_fee_minor: i64,
    fee_status: String,
    fee_channel: Option<String>,
    fee_proof_key: Option<String>,
}

const FEE: &str = "SELECT a.id, a.registration_number, a.full_name, a.applicant_user_id,
        w.form_fee_minor, a.fee_status, a.fee_channel, a.fee_proof_key
     FROM m_students.ppdb_applications a JOIN m_students.ppdb_waves w ON w.id = a.wave_id
     WHERE a.scope_type = $1 AND a.scope_id = $2";

/// Accounts for the applicants of an institution; none while the payments module is off.
pub(crate) async fn accounts(
    state: &AppState,
    conn: &mut PgConnection,
    institution_id: Uuid,
) -> Result<Vec<PayToAccount>, AppError> {
    let enabled = state
        .modules
        .enabled_ids(ScopeType::Institution, institution_id)
        .await?;
    if !enabled.contains("payments") {
        return Ok(Vec::new());
    }
    let foundation: Option<Uuid> =
        sqlx::query_scalar("SELECT foundation_id FROM core_institutions WHERE id = $1")
            .bind(institution_id)
            .fetch_one(&mut *conn)
            .await?;
    bill_port()?
        .pay_to_accounts(conn, "INSTITUTION", institution_id, foundation)
        .await
}

fn not_found() -> AppError {
    AppError::not_found("NOT_FOUND", "Pendaftaran PPDB tidak ditemukan.")
}

/// There is a fee and it was not settled yet.
fn ensure_due(fee: &Fee) -> Result<(), AppError> {
    let message = if fee.form_fee_minor == 0 {
        "Gelombang ini tanpa biaya formulir."
    } else if fee.fee_status == "PAID" {
        "Biaya formulir ini sudah lunas."
    } else {
        return Ok(());
    };
    Err(AppError::conflict("FORM_FEE_SETTLED", None, message))
}

async fn own_fee(
    conn: &mut PgConnection,
    institution_id: Uuid,
    user_id: Uuid,
) -> Result<Fee, AppError> {
    let fee: Fee = sqlx::query_as(&format!(
        "{FEE} AND a.applicant_user_id = $3 FOR UPDATE OF a"
    ))
    .bind("INSTITUTION")
    .bind(institution_id)
    .bind(user_id)
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "APPLICATION_NOT_SENT",
            "Kirim formulir pendaftaran dulu, baru bukti pembayarannya.",
        )
    })?;
    ensure_due(&fee)?;
    if fee.fee_status == "PENDING" {
        return Err(AppError::conflict(
            "TRANSFER_PENDING",
            None,
            "Bukti transfer sebelumnya masih diperiksa. Tunggu kabar dari panitia.",
        ));
    }
    Ok(fee)
}

#[derive(Debug, Deserialize)]
pub struct UploadProof {
    pub file_name: String,
    pub mime_type: String,
    pub content_base64: String,
}

/// `POST /public/ppdb/application/fee-proof`: applicants hold no permission for the file route.
pub async fn upload_proof(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UploadProof>,
) -> Result<Json<ApiResponse<PrivateFileDto>>, AppError> {
    let institution_id = applicant_institution(&auth)?;
    let mut tx = begin_system_tx(&state.pool).await?;
    own_fee(&mut tx, institution_id, auth.user_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        files::store_private(
            &state,
            &auth,
            FilePurpose::PaymentProof,
            &req.file_name,
            &req.mime_type,
            &req.content_base64,
        )
        .await?,
    )))
}

#[derive(Debug, Deserialize)]
pub struct FeeTransferRequest {
    pub account_id: Uuid,
    pub paid_on: NaiveDate,
    pub sender_name: String,
    pub proof_file_key: String,
}

/// `POST /public/ppdb/application/fee`: reports the transfer of the whole fee.
pub async fn send_proof(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<FeeTransferRequest>,
) -> Result<Json<ApiResponse<OwnApplication>>, AppError> {
    let institution_id = applicant_institution(&auth)?;
    let sender = required_text(&req.sender_name, "sender_name", 120)?;
    let paid_on = not_in_future(req.paid_on, "paid_on")?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let fee = own_fee(&mut tx, institution_id, auth.user_id).await?;
    let account = accounts(&state, &mut tx, institution_id)
        .await?
        .into_iter()
        .find(|account| account.id == req.account_id)
        .ok_or_else(|| {
            field_error(
                "account_id",
                "ACCOUNT_NOT_FOUND",
                "Rekening ini sudah tidak dipakai. Pilih rekening lain.",
            )
        })?;
    let proof: Option<String> = match files::parse_file_ref(&req.proof_file_key) {
        Some(file) => {
            sqlx::query_scalar(
                "SELECT 'file:' || id::text FROM core_private_files
                 WHERE id = $1 AND created_by = $2 AND purpose = $3 AND scope_id = $4",
            )
            .bind(file)
            .bind(auth.user_id)
            .bind(FilePurpose::PaymentProof.as_str())
            .bind(institution_id)
            .fetch_optional(&mut *tx)
            .await?
        }
        None => None,
    };
    let proof = proof.ok_or_else(proof_required)?;
    sqlx::query(
        "UPDATE m_students.ppdb_applications
         SET fee_status = 'PENDING', fee_channel = 'TRANSFER', fee_minor = $2, fee_paid_on = $3,
             fee_account_label = $4, fee_sender_name = $5, fee_proof_key = $6, fee_reason = NULL,
             updated_at = NOW()
         WHERE id = $1 AND scope_type = 'INSTITUTION' AND scope_id = $7",
    )
    .bind(fee.id)
    .bind(fee.form_fee_minor)
    .bind(paid_on)
    .bind(account.label())
    .bind(&sender)
    .bind(&proof)
    .bind(institution_id)
    .execute(&mut *tx)
    .await?;
    audit(&mut tx, &auth, &fee, "FORM_FEE_SUBMITTED", None).await?;
    notifications::tell_role(
        &state,
        &mut tx,
        ScopeType::Institution,
        institution_id,
        "INSTITUTION_ADMIN",
        "admission.fee.submitted",
        "/modules/admissions/admission-applicants",
        vars(&fee, None),
    )
    .await?;
    let own = own_with_accounts(&state, &mut tx, institution_id, auth.user_id)
        .await?
        .ok_or_else(not_found)?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(own)))
}

fn proof_required() -> AppError {
    field_error(
        "proof_file_key",
        "TRANSFER_PROOF_REQUIRED",
        "Unggah bukti transfernya dulu.",
    )
}

fn vars(fee: &Fee, reason: Option<&str>) -> Map<String, Value> {
    let reason = reason.unwrap_or_default();
    let stop = if reason.is_empty() || reason.ends_with(['.', '!', '?']) {
        ""
    } else {
        "."
    };
    Map::from_iter([
        ("name".to_string(), json!(fee.full_name)),
        ("number".to_string(), json!(fee.registration_number)),
        ("amount".to_string(), json!(rupiah(fee.form_fee_minor))),
        ("reason".to_string(), json!(format!("{reason}{stop}"))),
    ])
}

async fn audit(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    fee: &Fee,
    action: &'static str,
    reason: Option<&str>,
) -> Result<(), AppError> {
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ppdb_applications",
            entity_id: fee.id,
            action,
            before_state: Some(json!({ "fee_status": fee.fee_status })),
            after_state: Some(json!({ "fee_minor": fee.form_fee_minor, "reason": reason })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    Ok(())
}

#[derive(Debug, Deserialize)]
pub struct SettleRequest {
    /// `PAID` or `REJECTED`.
    pub decision: String,
    /// For money taken in at the school: `CASH` or `TRANSFER`.
    pub channel: Option<String>,
    /// Required for a transfer the committee writes down itself.
    pub proof_file_key: Option<String>,
    /// Told to the applicant; required for a rejection.
    pub reason: Option<String>,
}

/// `POST /students/ppdb-applications/{id}/fee`: accept or reject the proof that came in, or record
/// a fee paid at the school.
pub async fn settle(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<SettleRequest>,
) -> Result<Json<ApiResponse<PpdbApplicationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let decision = one_of(&req.decision, "decision", &["PAID", "REJECTED"])?;
    let reason = optional_text(req.reason.as_deref(), "reason", 300)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let fee: Fee = sqlx::query_as(&format!("{FEE} AND a.id = $3 FOR UPDATE OF a"))
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(not_found)?;
    ensure_due(&fee)?;
    let reported = fee.fee_status == "PENDING";
    if decision == "REJECTED" && !reported {
        return Err(AppError::conflict(
            "TRANSFER_NOT_FOUND",
            None,
            "Tidak ada bukti transfer yang menunggu diperiksa.",
        ));
    }
    if decision == "REJECTED" && reason.is_none() {
        return Err(field_error(
            "reason",
            "REASON_REQUIRED",
            "Tulis alasannya agar pendaftar tahu apa yang harus diperbaiki.",
        ));
    }
    let (channel, proof) = if reported {
        (fee.fee_channel.clone(), fee.fee_proof_key.clone())
    } else {
        let channel = one_of(
            req.channel.as_deref().unwrap_or("CASH"),
            "channel",
            &["CASH", "TRANSFER"],
        )?;
        let proof = bill_port()?
            .check_way(&state, &auth, channel, req.proof_file_key.as_deref())
            .await?;
        (Some(channel.to_string()), proof)
    };
    let row: PpdbApplicationRow = sqlx::query_as(&format!(
        "UPDATE m_students.ppdb_applications
         SET fee_status = $4, fee_minor = $5, fee_channel = $6, fee_proof_key = $7,
             fee_paid_on = COALESCE(fee_paid_on, $8), fee_reason = $9, updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
         RETURNING {APPLICATION_COLUMNS}"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(decision)
    .bind(fee.form_fee_minor)
    .bind(channel)
    .bind(proof)
    .bind(input::today())
    .bind(&reason)
    .fetch_one(&mut *tx)
    .await?;
    let paid = decision == "PAID";
    if paid {
        post_journal_in_tx(
            &mut tx,
            scope_type.as_str(),
            scope_id,
            "admission_fee",
            id,
            &format!("Biaya formulir {}", fee.registration_number),
            &JournalEntryLine::pair("CASH", "REVENUE", fee.form_fee_minor),
        )
        .await?;
    }
    audit(
        &mut tx,
        &auth,
        &fee,
        if paid {
            "FORM_FEE_PAID"
        } else {
            "FORM_FEE_REJECTED"
        },
        reason.as_deref(),
    )
    .await?;
    if let Some(user_id) = fee.applicant_user_id {
        notifications::publish(
            &state,
            &mut tx,
            NotifyEvent {
                scope_type,
                scope_id,
                user_id: Some(user_id),
                role_code: None,
                audience: "siswa",
                kind: if paid { "INFO" } else { "WARNING" },
                event_code: if paid {
                    "admission.fee.paid"
                } else {
                    "admission.fee.rejected"
                },
                link: Some("/admission/status"),
                dedupe_key: None,
                vars: vars(&fee, reason.as_deref()),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// `GET /students/ppdb-applications/{id}/fee-proof`: a link of a few minutes to the picture.
pub async fn proof(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<MediaLinkDto>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicWrite, Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let key: Option<String> = sqlx::query_scalar(
        "SELECT fee_proof_key FROM m_students.ppdb_applications
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(not_found)?;
    let file = key
        .as_deref()
        .and_then(files::parse_file_ref)
        .ok_or_else(|| {
            AppError::not_found("FILE_NOT_FOUND", "Belum ada bukti transfer yang dikirim.")
        })?;
    Ok(Json(ApiResponse::new(
        files::link_checked(&state, &auth, file, FilePurpose::PaymentProof).await?,
    )))
}
