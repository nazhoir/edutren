//! Pupils moving in, out, or to another institution of the Foundation (`stu_transfers`).
//!
//! The own side is always the active institution. A move inside the Foundation only goes to an
//! institution of the same education level, so institutions without a level (pesantren, diniyah,
//! courses) take no part. The transfer letter of a pupil who leaves is made from the record; a
//! pupil who comes in brings a letter of the previous school, which is uploaded.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post},
};
use chrono::NaiveDate;
use edutren_core::{
    db::{begin_system_tx, begin_tenant_tx},
    input::optional_text,
    middleware::AuthContext,
    oversight,
    permissions::{Permission, require_permission, require_read_permission},
    refs::ensure_reference,
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError, PaginatedResponse,
    numbering::next_unused_number,
};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, Postgres, Transaction};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/transfers", get(list).post(create))
        .route("/transfers/targets", get(targets))
        .route("/transfers/{id}", patch(update))
        .route("/transfers/{id}/status", post(update_status))
        .route("/transfers/{id}/letter", get(letter))
}

#[derive(Debug, Serialize, FromRow)]
pub struct TransferRow {
    pub id: Uuid,
    pub scope_id: Uuid,
    pub transfer_number: Option<String>,
    pub student_id: Uuid,
    pub student_name: String,
    pub kind: String,
    pub from_unit_id: Option<Uuid>,
    pub from_unit_name: Option<String>,
    pub to_unit_id: Option<Uuid>,
    pub to_unit_name: Option<String>,
    pub school_name: Option<String>,
    pub reason: String,
    pub effective_on: Option<NaiveDate>,
    pub status: String,
    pub to_group_id: Option<Uuid>,
    pub document_key: Option<String>,
    pub period_id: Option<Uuid>,
}

const SELECT: &str = "SELECT t.id, t.scope_id, t.transfer_number, t.student_id, \
     s.full_name AS student_name, t.kind, t.from_unit_id, \
     (SELECT i.name FROM core_institutions i WHERE i.id = t.from_unit_id) AS from_unit_name, \
     t.to_unit_id, \
     (SELECT i.name FROM core_institutions i WHERE i.id = t.to_unit_id) AS to_unit_name, \
     t.school_name, t.reason, t.effective_on, t.status, t.to_group_id, t.document_key, t.period_id \
     FROM m_students.stu_transfers t JOIN m_students.mod_students s ON s.id = t.student_id";

#[derive(Debug, Clone, Deserialize)]
pub struct TransferRequest {
    pub student_id: Uuid,
    /// `INTERNAL`, `OUT`, or `IN`.
    pub kind: String,
    /// Other institution of the Foundation; only for `INTERNAL`.
    pub to_unit_id: Option<Uuid>,
    /// Destination (`OUT`) or previous school (`IN`) outside the Foundation.
    pub school_name: Option<String>,
    pub reason: String,
    pub effective_on: Option<NaiveDate>,
    /// Class the pupil joins; only for `IN`.
    pub to_group_id: Option<Uuid>,
    /// Letter of the previous school; required for `IN`.
    pub document_key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct StatusRequest {
    pub status: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct TransferListQuery {
    pub cursor: Option<Uuid>,
    pub limit: Option<i64>,
    pub student_id: Option<Uuid>,
    pub institution_id: Option<Uuid>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct TargetRow {
    pub id: Uuid,
    pub label: String,
    pub hint: Option<String>,
}

fn invalid(code: &'static str, field: &str, message: &str) -> AppError {
    AppError::validation(
        code,
        Some("BR-STU-01"),
        message,
        vec![FieldError {
            field: field.to_string(),
            issue: message.to_string(),
        }],
    )
}

/// Institutions of the same Foundation and level as `$1`, without `$1` itself.
const TARGETS: &str = "SELECT i.id, i.name AS label, t.label AS hint
     FROM core_institutions own
     JOIN core_institution_types own_type ON own_type.code = own.sub_type
     JOIN core_institution_types t ON t.education_level = own_type.education_level
     JOIN core_institutions i ON i.sub_type = t.code AND i.foundation_id = own.foundation_id
     WHERE own.id = $1 AND i.id <> own.id AND i.deleted_at IS NULL
     ORDER BY i.name, i.id";

/// `GET /students/transfers/targets`: where a pupil of this institution may move to.
pub async fn targets(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<TargetRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let rows = sqlx::query_as::<_, TargetRow>(TARGETS)
        .bind(auth.institution_id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// The checked columns of a transfer; everything that follows from the kind is filled here.
struct Checked {
    kind: &'static str,
    from: Option<Uuid>,
    to: Option<Uuid>,
    school: Option<String>,
    reason: String,
    group: Option<Uuid>,
    document: Option<String>,
}

async fn check(
    conn: &mut PgConnection,
    auth: &AuthContext,
    req: &TransferRequest,
) -> Result<Checked, AppError> {
    let Some(own) = auth.institution_id else {
        return Err(AppError::bad_request(
            "INSTITUTION_CONTEXT_REQUIRED",
            "Mutasi dicatat dari ruang kerja lembaga asal atau penerima siswa.",
        ));
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_students.mod_students
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(status) = status else {
        return Err(invalid(
            "STUDENT_NOT_FOUND",
            "student_id",
            "Siswa tidak ditemukan pada lembaga ini.",
        ));
    };
    if !matches!(status.as_str(), "ACTIVE" | "ON_LEAVE") {
        return Err(invalid(
            "STUDENT_NOT_ACTIVE",
            "student_id",
            "Mutasi hanya untuk siswa yang masih aktif atau cuti.",
        ));
    }
    let reason = optional_text(Some(&req.reason), "reason", 1000)?
        .ok_or_else(|| invalid("REASON_REQUIRED", "reason", "Alasan mutasi wajib diisi."))?;
    let school = optional_text(req.school_name.as_deref(), "school_name", 200)?;
    let mut checked = Checked {
        kind: "OUT",
        from: Some(own),
        to: None,
        school: None,
        reason,
        group: None,
        document: None,
    };
    match req.kind.trim().to_ascii_uppercase().as_str() {
        "INTERNAL" => {
            let allowed: Vec<TargetRow> = sqlx::query_as(TARGETS)
                .bind(own)
                .fetch_all(&mut *conn)
                .await?;
            let target = req
                .to_unit_id
                .ok_or_else(|| invalid("TARGET_REQUIRED", "to_unit_id", "Pilih lembaga tujuan."))?;
            if !allowed.iter().any(|row| row.id == target) {
                return Err(invalid(
                    "TRANSFER_TARGET_INVALID",
                    "to_unit_id",
                    "Tujuan harus lembaga lain di Yayasan ini dengan jenjang yang sama.",
                ));
            }
            checked.kind = "INTERNAL";
            checked.to = Some(target);
        }
        "OUT" => {
            checked.school = Some(school.ok_or_else(|| {
                invalid(
                    "SCHOOL_REQUIRED",
                    "school_name",
                    "Nama sekolah tujuan wajib diisi.",
                )
            })?);
        }
        "IN" => {
            checked.kind = "IN";
            checked.from = None;
            checked.to = Some(own);
            checked.school = Some(school.ok_or_else(|| {
                invalid(
                    "SCHOOL_REQUIRED",
                    "school_name",
                    "Nama sekolah asal wajib diisi.",
                )
            })?);
            checked.document = Some(
                optional_text(req.document_key.as_deref(), "document_key", 300)?.ok_or_else(
                    || {
                        invalid(
                            "TRANSFER_LETTER_REQUIRED",
                            "document_key",
                            "Unggah surat pindah dari sekolah asal.",
                        )
                    },
                )?,
            );
            ensure_reference(
                &mut *conn,
                "study-groups",
                "to_group_id",
                auth,
                req.to_group_id,
            )
            .await?;
            checked.group = req.to_group_id;
        }
        _ => {
            return Err(invalid(
                "INVALID_TRANSFER_KIND",
                "kind",
                "Jenis mutasi adalah antar lembaga, keluar, atau masuk.",
            ));
        }
    }
    Ok(checked)
}

/// Number of the letter this institution issues, from the "Surat pindah" format.
async fn letter_number(conn: &mut PgConnection, auth: &AuthContext) -> Result<String, AppError> {
    let (_, scope_id) = auth.active_module_scope()?;
    next_unused_number(
        conn,
        scope_id,
        auth.foundation_id,
        "TRANSFER",
        "SELECT EXISTS (SELECT 1 FROM m_students.stu_transfers WHERE scope_id = $1 AND transfer_number = $2)",
    )
    .await
}

async fn find(
    conn: &mut PgConnection,
    id: Uuid,
    scope_type: &str,
    scopes: &[Uuid],
) -> Result<TransferRow, AppError> {
    sqlx::query_as::<_, TransferRow>(&format!(
        "{SELECT} WHERE t.id = $1 AND t.scope_type = $2 AND t.scope_id = ANY($3) FOR UPDATE OF t"
    ))
    .bind(id)
    .bind(scope_type)
    .bind(scopes)
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Data mutasi tidak ditemukan."))
}

async fn audit(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    (table, entity_id): (&'static str, Uuid),
    institution_id: Option<Uuid>,
    action: &'static str,
    (before, after): (Option<serde_json::Value>, Option<serde_json::Value>),
) -> Result<(), AppError> {
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id,
            entity_table: table,
            entity_id,
            action,
            before_state: before,
            after_state: after,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<TransferListQuery>,
) -> Result<Json<PaginatedResponse<TransferRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let scope = oversight::read_scope(&state.pool, &auth, page.institution_id).await?;
    let limit = page.limit.unwrap_or(25).clamp(1, 100);
    let mut tx = scope.begin(&state.pool, &auth).await?;
    // scope-lint: allow — oversight::scope_filter holds the scope predicate.
    let rows = sqlx::query_as::<_, TransferRow>(&format!(
        "{SELECT} WHERE {}
           AND ($4::uuid IS NULL OR t.student_id = $4)
           AND ($5::uuid IS NULL OR (t.created_at, t.id) <
                (SELECT c.created_at, c.id FROM m_students.stu_transfers c WHERE c.id = $5))
         ORDER BY t.created_at DESC, t.id DESC LIMIT $6",
        oversight::scope_filter("t", 3)
    ))
    .bind(scope.scope_type.as_str())
    .bind(scope.own_id)
    .bind(&scope.institutions)
    .bind(page.student_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<TransferRequest>,
) -> Result<Json<ApiResponse<TransferRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let checked = check(&mut tx, &auth, &req).await?;
    let open: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_students.stu_transfers
         WHERE student_id = $1 AND scope_type = $2 AND scope_id = $3
           AND status IN ('DRAFT', 'SUBMITTED', 'APPROVED', 'RECEIVED'))",
    )
    .bind(req.student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    if open {
        return Err(AppError::conflict(
            "TRANSFER_ALREADY_OPEN",
            Some("BR-STU-01"),
            "Siswa ini masih punya mutasi yang belum selesai.",
        ));
    }
    let number = match checked.kind {
        "IN" => None,
        _ => Some(letter_number(&mut tx, &auth).await?),
    };
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_students.stu_transfers
            (id, scope_type, scope_id, student_id, kind, from_unit_id, to_unit_id, school_name,
             reason, effective_on, to_group_id, document_key, transfer_number)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, COALESCE($10, CURRENT_DATE), $11, $12, $13)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(checked.kind)
    .bind(checked.from)
    .bind(checked.to)
    .bind(&checked.school)
    .bind(&checked.reason)
    .bind(req.effective_on)
    .bind(checked.group)
    .bind(&checked.document)
    .bind(&number)
    .execute(&mut *tx)
    .await?;
    let row = find(&mut tx, id, scope_type.as_str(), &[scope_id]).await?;
    audit(
        &mut tx,
        &auth,
        ("stu_transfers", id),
        auth.institution_id,
        "CREATED",
        (None, serde_json::to_value(&row).ok()),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// `PATCH /students/transfers/{id}`: correct a transfer that nobody decided on yet.
pub async fn update(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(patch): Json<serde_json::Value>,
) -> Result<Json<ApiResponse<TransferRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = find(&mut tx, id, scope_type.as_str(), &[scope_id]).await?;
    if !matches!(before.status.as_str(), "DRAFT" | "SUBMITTED") {
        return Err(AppError::conflict(
            "TRANSFER_DECIDED",
            Some("BR-STU-01"),
            "Mutasi yang sudah diputuskan tidak dapat diubah.",
        ));
    }
    let mut merged = serde_json::to_value(&before)
        .map_err(|_| AppError::bad_request("INVALID_PAYLOAD", "Data mutasi tidak dapat dibaca."))?;
    if let (Some(target), Some(changes)) = (merged.as_object_mut(), patch.as_object()) {
        for (key, value) in changes {
            target.insert(key.clone(), value.clone());
        }
    }
    let req: TransferRequest = serde_json::from_value(merged)
        .map_err(|_| AppError::bad_request("INVALID_PAYLOAD", "Isian mutasi tidak lengkap."))?;
    let checked = check(&mut tx, &auth, &req).await?;
    let number = match (checked.kind, before.transfer_number.clone()) {
        ("IN", _) => None,
        (_, Some(number)) => Some(number),
        (_, None) => Some(letter_number(&mut tx, &auth).await?),
    };
    sqlx::query(
        "UPDATE m_students.stu_transfers SET student_id = $4, kind = $5, from_unit_id = $6,
            to_unit_id = $7, school_name = $8, reason = $9,
            effective_on = COALESCE($10, CURRENT_DATE), to_group_id = $11, document_key = $12,
            transfer_number = $13, updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(checked.kind)
    .bind(checked.from)
    .bind(checked.to)
    .bind(&checked.school)
    .bind(&checked.reason)
    .bind(req.effective_on)
    .bind(checked.group)
    .bind(&checked.document)
    .bind(&number)
    .execute(&mut *tx)
    .await?;
    let row = find(&mut tx, id, scope_type.as_str(), &[scope_id]).await?;
    audit(
        &mut tx,
        &auth,
        ("stu_transfers", id),
        auth.institution_id,
        "UPDATED",
        (
            serde_json::to_value(&before).ok(),
            serde_json::to_value(&row).ok(),
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

fn transition_allowed(current: &str, target: &str) -> bool {
    matches!(
        (current, target),
        (
            "DRAFT" | "SUBMITTED",
            "SUBMITTED" | "APPROVED" | "REJECTED" | "CANCELLED"
        ) | ("APPROVED", "RECEIVED" | "DONE" | "CANCELLED")
            | ("RECEIVED", "DONE")
    ) && current != target
}

/// The Foundation admin decides from the Foundation workspace too (K-73).
pub async fn update_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<TransferRow>>, AppError> {
    require_permission(&auth, Permission::Approve)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let target = req.status.trim().to_ascii_uppercase();
    let supervised = oversight::institutions(&state.pool, &auth, None).await?;
    let (mut tx, scope_type, scopes) = if supervised.is_empty() {
        (
            begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?,
            scope_type.as_str(),
            vec![scope_id],
        )
    } else {
        (
            begin_system_tx(&state.pool).await?,
            "INSTITUTION",
            supervised,
        )
    };
    let before = find(&mut tx, id, scope_type, &scopes).await?;
    if !transition_allowed(&before.status, &target) {
        return Err(invalid(
            "INVALID_STATUS_TRANSITION",
            "status",
            "Status mutasi tidak dapat diubah ke pilihan itu.",
        ));
    }
    sqlx::query(
        "UPDATE m_students.stu_transfers SET status = $1, updated_at = NOW()
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(&target)
    .bind(id)
    .bind(scope_type)
    .bind(before.scope_id)
    .execute(&mut *tx)
    .await?;
    let institution = (scope_type == "INSTITUTION").then_some(before.scope_id);
    // A finished move takes the pupil off the active list of the institution they left.
    if target == "DONE" && before.kind != "IN" {
        let left: Option<String> = sqlx::query_scalar(
            "UPDATE m_students.mod_students s SET status = 'TRANSFERRED_OUT'
             FROM (SELECT id, status FROM m_students.mod_students
                   WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE) old
             WHERE s.id = old.id AND old.status IN ('ACTIVE', 'ON_LEAVE')
             RETURNING old.status",
        )
        .bind(before.student_id)
        .bind(scope_type)
        .bind(before.scope_id)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(status) = left {
            audit(
                &mut tx,
                &auth,
                ("mod_students", before.student_id),
                institution,
                "STATUS_CHANGED",
                (
                    Some(serde_json::json!({ "status": status })),
                    Some(serde_json::json!({ "status": "TRANSFERRED_OUT", "transfer_id": id })),
                ),
            )
            .await?;
        }
    }
    audit(
        &mut tx,
        &auth,
        ("stu_transfers", id),
        institution,
        "STATUS_CHANGED",
        (
            Some(serde_json::json!({ "status": before.status })),
            Some(serde_json::json!({ "status": target })),
        ),
    )
    .await?;
    let row = find(&mut tx, id, scope_type, &scopes).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Everything the printed transfer letter needs.
#[derive(Debug, Serialize, FromRow)]
pub struct TransferLetter {
    pub number: Option<String>,
    pub status: String,
    pub effective_on: Option<NaiveDate>,
    pub reason: String,
    pub destination: Option<String>,
    pub institution_name: String,
    pub institution_npsn: Option<String>,
    pub institution_nsm: Option<String>,
    pub student_name: String,
    pub nis: Option<String>,
    pub nisn: Option<String>,
    pub birth_place: Option<String>,
    pub birth_date: NaiveDate,
    pub gender: Option<String>,
    pub grade: Option<String>,
    pub guardian_name: Option<String>,
}

/// `GET /students/transfers/{id}/letter`: the letter of a pupil who leaves this institution.
pub async fn letter(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<TransferLetter>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let scope = oversight::read_scope(&state.pool, &auth, None).await?;
    let mut tx = scope.begin(&state.pool, &auth).await?;
    let row = sqlx::query_as::<_, TransferLetter>(&format!(
        "SELECT t.transfer_number AS number, t.status, t.effective_on, t.reason,
                COALESCE((SELECT i.name FROM core_institutions i WHERE i.id = t.to_unit_id),
                         t.school_name) AS destination,
                own.name AS institution_name, own.npsn AS institution_npsn,
                own.nsm AS institution_nsm,
                s.full_name AS student_name, s.nis, s.nisn, s.birth_place, s.birth_date,
                s.gender::text AS gender, s.grade,
                (SELECT p.full_name FROM core_guardianships g
                 JOIN core_persons p ON p.id = g.guardian_person_id
                 WHERE g.student_person_id = s.person_id
                 ORDER BY g.is_primary DESC, g.created_at LIMIT 1) AS guardian_name
         FROM m_students.stu_transfers t
         JOIN m_students.mod_students s ON s.id = t.student_id
         JOIN core_institutions own ON own.id = t.scope_id
         WHERE {} AND t.id = $4 AND t.kind <> 'IN'",
        oversight::scope_filter("t", 3)
    ))
    .bind(scope.scope_type.as_str())
    .bind(scope.own_id)
    .bind(&scope.institutions)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "TRANSFER_LETTER_NOT_FOUND",
            "Surat pindah hanya diterbitkan untuk siswa yang pindah dari lembaga ini.",
        )
    })?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::transition_allowed;

    #[test]
    fn a_decided_transfer_does_not_go_back() {
        assert!(transition_allowed("DRAFT", "APPROVED"));
        assert!(transition_allowed("APPROVED", "DONE"));
        assert!(!transition_allowed("DRAFT", "DONE"));
        assert!(!transition_allowed("DONE", "DRAFT"));
        assert!(!transition_allowed("REJECTED", "APPROVED"));
        assert!(!transition_allowed("DRAFT", "ANYTHING"));
    }
}
