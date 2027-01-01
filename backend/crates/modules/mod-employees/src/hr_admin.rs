//! K-66 Stage 3: domain API for appointment letters (SK), assignments, and staffing history.
//!
//! All routes in this file live under `/api/v1/employees/{id}` and use the
//! module pattern: `HrRead`/`HrWrite` permissions, scope from the token (not the body), a tenant
//! transaction, and a domain audit. Issued SKs are not changed; corrections are made with a new
//! SK (`supersede`) or a revocation (`revoke`).
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::NaiveDate;
use edutren_core::refs::ensure_reference;
use edutren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission, require_read_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError, KeysetQuery};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

const EMPLOYEE_CLASSES: &[&str] = &[
    "YAYASAN",
    "SATUAN_PENDIDIKAN",
    "PERGURUAN_TINGGI",
    "LAINNYA",
];
const WORKFORCE_CATEGORIES: &[&str] = &["PENDIDIK", "TENAGA_KEPENDIDIKAN"];

/// Initial list of employment statuses (K-C). The `hr_employment_statuses` master can
/// add other codes per workspace; this list keeps new workspaces able to
/// use common values without a separate seed.
pub const EMPLOYMENT_STATUS_CODES: &[&str] = &[
    "GTY",
    "PTY",
    "GTT",
    "PTT",
    "DPK",
    "DIPERKERJAKAN",
    "PNS",
    "PPPK",
    "HONORER",
    "KONTRAK",
    "MAGANG",
    "LAINNYA",
];

const SK_PURPOSES: &[&str] = &[
    "APPOINTMENT",
    "ASSIGNMENT",
    "TRANSFER",
    "PROMOTION",
    "TERMINATION",
    "OTHER",
];
const DECREE_KINDS: &[&str] = &[
    "SK_YAYASAN",
    "SK_LEMBAGA",
    "SK_PNS",
    "SK_KEMENAG",
    "SK_DINAS",
    "SK_PT",
    "LAINNYA",
];
const ISSUER_TYPES: &[&str] = &["FOUNDATION", "INSTITUTION", "EXTERNAL"];
const ASSIGNMENT_KINDS: &[&str] = &["UTAMA", "TAMBAHAN", "RANGKAP", "SEMENTARA"];
const ASSIGNMENT_UNIT_TYPES: &[&str] = &["FOUNDATION", "INSTITUTION", "UNIT"];
const ASSIGNMENT_STATUSES: &[&str] = &["PLANNED", "ACTIVE", "ENDED"];
const MAX_FILE_BYTES: i64 = 2 * 1024 * 1024;

const SK_COLUMNS: &str = "id, employee_id, purpose, decree_kind, issuer_type, issuer_id,
     issuer_name, number, issued_on, effective_on, ends_on, title, notes,
     letter_id, sign_document_id, file_name, mime_type, size_bytes,
     (file_key IS NOT NULL) AS has_file, status, approval_request_id,
     supersedes_id, revoked_at, revocation_reason, created_at, updated_at";

const ASSIGNMENT_COLUMNS: &str = "a.id, a.employee_id, a.position_id, p.name AS position_name,
     a.sk_number, a.sk_id, a.assignment_kind, a.unit_type, a.unit_id, a.unit_label,
     a.workforce_category, a.employment_status, a.starts_on, a.ends_on, a.tmt,
     a.decided_on, a.status, a.notes, a.created_at, a.updated_at";

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct SkDocumentRow {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub purpose: String,
    pub decree_kind: String,
    pub issuer_type: String,
    pub issuer_id: Option<Uuid>,
    pub issuer_name: Option<String>,
    pub number: Option<String>,
    pub issued_on: Option<NaiveDate>,
    pub effective_on: Option<NaiveDate>,
    pub ends_on: Option<NaiveDate>,
    pub title: String,
    pub notes: Option<String>,
    pub letter_id: Option<Uuid>,
    pub sign_document_id: Option<Uuid>,
    pub file_name: Option<String>,
    pub mime_type: Option<String>,
    pub size_bytes: Option<i64>,
    pub has_file: bool,
    pub status: String,
    pub approval_request_id: Option<Uuid>,
    pub supersedes_id: Option<Uuid>,
    pub revoked_at: Option<chrono::DateTime<chrono::Utc>>,
    pub revocation_reason: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AssignmentRow {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub position_id: Uuid,
    pub position_name: String,
    pub sk_number: Option<String>,
    pub sk_id: Option<Uuid>,
    pub assignment_kind: Option<String>,
    pub unit_type: Option<String>,
    pub unit_id: Option<Uuid>,
    pub unit_label: Option<String>,
    pub workforce_category: Option<String>,
    pub employment_status: Option<String>,
    pub starts_on: NaiveDate,
    pub ends_on: Option<NaiveDate>,
    pub tmt: Option<NaiveDate>,
    pub decided_on: Option<NaiveDate>,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct StatusHistoryRow {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub status: String,
    pub effective_on: NaiveDate,
    pub ends_on: Option<NaiveDate>,
    pub reason: Option<String>,
    pub sk_id: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AuditRow {
    pub id: Uuid,
    pub action: String,
    pub actor_user_id: Option<Uuid>,
    pub before_state: Option<serde_json::Value>,
    pub after_state: Option<serde_json::Value>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize)]
pub struct HistoryResponse {
    pub employee_id: Uuid,
    pub status_history: Vec<StatusHistoryRow>,
    pub sk_documents: Vec<SkDocumentRow>,
    pub assignments: Vec<AssignmentRow>,
    pub audit: Vec<AuditRow>,
    /// Next page cursor for `audit`; `null` when there are no more.
    pub audit_next_cursor: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct SkCreateRequest {
    #[serde(default)]
    pub purpose: String,
    #[serde(default)]
    pub decree_kind: String,
    #[serde(default)]
    pub issuer_type: String,
    #[serde(default)]
    pub issuer_id: Option<Uuid>,
    #[serde(default)]
    pub issuer_name: Option<String>,
    #[serde(default)]
    pub number: Option<String>,
    #[serde(default)]
    pub issued_on: Option<String>,
    #[serde(default)]
    pub effective_on: Option<String>,
    #[serde(default)]
    pub ends_on: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub notes: Option<String>,
    /// Data URL (`data:application/pdf;base64,...`) for the upload path.
    #[serde(default)]
    pub file_key: Option<String>,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub mime_type: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<i64>,
    #[serde(default)]
    pub supersedes_id: Option<Uuid>,
    /// Send straight to approval (MANAGED) after creation.
    #[serde(default)]
    pub submit_for_approval: bool,
}

#[derive(Debug, Default, Deserialize)]
pub struct SkUpdateRequest {
    #[serde(default)]
    pub purpose: Option<String>,
    #[serde(default)]
    pub decree_kind: Option<String>,
    #[serde(default)]
    pub issuer_type: Option<String>,
    #[serde(default)]
    pub issuer_id: Option<Option<Uuid>>,
    #[serde(default)]
    pub issuer_name: Option<Option<String>>,
    #[serde(default)]
    pub number: Option<Option<String>>,
    #[serde(default)]
    pub issued_on: Option<Option<String>>,
    #[serde(default)]
    pub effective_on: Option<Option<String>>,
    #[serde(default)]
    pub ends_on: Option<Option<String>>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub notes: Option<Option<String>>,
    #[serde(default)]
    pub file_key: Option<Option<String>>,
    #[serde(default)]
    pub file_name: Option<Option<String>>,
    #[serde(default)]
    pub mime_type: Option<Option<String>>,
    #[serde(default)]
    pub size_bytes: Option<Option<i64>>,
    #[serde(default)]
    pub supersedes_id: Option<Option<Uuid>>,
}

#[derive(Debug, Deserialize)]
pub struct RevokeRequest {
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AssignmentCreateRequest {
    pub position_id: Uuid,
    #[serde(default)]
    pub assignment_kind: Option<String>,
    #[serde(default)]
    pub unit_type: Option<String>,
    #[serde(default)]
    pub unit_id: Option<Uuid>,
    #[serde(default)]
    pub unit_label: Option<String>,
    #[serde(default)]
    pub workforce_category: Option<String>,
    #[serde(default)]
    pub employment_status: Option<String>,
    #[serde(default)]
    pub sk_id: Option<Uuid>,
    #[serde(default)]
    pub sk_number: Option<String>,
    pub starts_on: String,
    #[serde(default)]
    pub ends_on: Option<String>,
    #[serde(default)]
    pub tmt: Option<String>,
    #[serde(default)]
    pub decided_on: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct AssignmentUpdateRequest {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub ends_on: Option<Option<String>>,
    #[serde(default)]
    pub assignment_kind: Option<String>,
    #[serde(default)]
    pub unit_type: Option<Option<String>>,
    #[serde(default)]
    pub unit_id: Option<Option<Uuid>>,
    #[serde(default)]
    pub unit_label: Option<Option<String>>,
    #[serde(default)]
    pub workforce_category: Option<Option<String>>,
    #[serde(default)]
    pub employment_status: Option<Option<String>>,
    #[serde(default)]
    pub sk_id: Option<Option<Uuid>>,
    #[serde(default)]
    pub sk_number: Option<Option<String>>,
    #[serde(default)]
    pub tmt: Option<Option<String>>,
    #[serde(default)]
    pub decided_on: Option<Option<String>>,
    #[serde(default)]
    pub notes: Option<Option<String>>,
}

#[derive(Debug, Serialize)]
pub struct SkFileResponse {
    pub file_name: Option<String>,
    pub mime_type: Option<String>,
    /// Only for old SKs whose content is still in the database.
    pub data_url: Option<String>,
    /// F1.06: download link for a private file (valid ≤ 10 minutes).
    pub download_url: Option<String>,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Serialize)]
pub struct PendingApprovalResponse {
    pub pending: bool,
    pub message: String,
    pub request: serde_json::Value,
}

#[derive(Debug, Clone, FromRow)]
struct EmployeeRef {
    workforce_category: Option<String>,
    employment_status: Option<String>,
}

fn clean(value: &str) -> String {
    value.trim().to_string()
}

fn cleaned(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn upper(value: &str) -> String {
    value.trim().to_ascii_uppercase()
}

fn parse_date(value: &str, field: &str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").map_err(|_| {
        AppError::validation(
            "INVALID_DATE",
            None,
            format!("{field} harus berformat YYYY-MM-DD."),
            vec![FieldError {
                field: field.to_string(),
                issue: "Gunakan format tanggal YYYY-MM-DD.".to_string(),
            }],
        )
    })
}

pub(crate) fn optional_date(
    value: &Option<String>,
    field: &str,
) -> Result<Option<NaiveDate>, AppError> {
    match value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        Some(value) => parse_date(value, field).map(Some),
        None => Ok(None),
    }
}

fn format_sk_enum_options(allowed: &[(&str, &str)]) -> String {
    allowed
        .iter()
        .map(|(code, label)| format!("{label} ({code})"))
        .collect::<Vec<_>>()
        .join(", ")
}

const SK_PURPOSE_LABELS: &[(&str, &str)] = &[
    ("APPOINTMENT", "Pengangkatan"),
    ("ASSIGNMENT", "Penugasan"),
    ("TRANSFER", "Mutasi"),
    ("PROMOTION", "Promosi"),
    ("TERMINATION", "Pemberhentian"),
    ("OTHER", "Lainnya"),
];

const DECREE_KIND_LABELS: &[(&str, &str)] = &[
    ("SK_YAYASAN", "SK Yayasan"),
    ("SK_LEMBAGA", "SK Lembaga"),
    ("SK_PNS", "SK PNS"),
    ("SK_KEMENAG", "SK Kemenag"),
    ("SK_DINAS", "SK Dinas"),
    ("SK_PT", "SK Perguruan Tinggi"),
    ("LAINNYA", "Lainnya"),
];

const ISSUER_TYPE_LABELS: &[(&str, &str)] = &[
    ("FOUNDATION", "Yayasan"),
    ("INSTITUTION", "Lembaga"),
    ("EXTERNAL", "Instansi eksternal"),
];

fn check_sk_enum(
    value: &str,
    allowed: &[&str],
    labels: &[(&str, &str)],
    code: &'static str,
    field: &str,
    field_label: &str,
) -> Result<String, AppError> {
    let normalized = upper(value);
    if allowed.contains(&normalized.as_str()) {
        return Ok(normalized);
    }
    let options = format_sk_enum_options(labels);
    let message = if normalized.is_empty() {
        format!(
            "{field_label} wajib dipilih pada tahap pencatatan draf SK. Pilih salah satu: {options}."
        )
    } else {
        format!(
            "{field_label} \"{}\" tidak dikenali. Pilih salah satu: {options}.",
            value.trim()
        )
    };
    let issue = if normalized.is_empty() {
        format!("Wajib dipilih. Pilihan: {options}.")
    } else {
        format!("Nilai tidak valid. Pilihan: {options}.")
    };
    Err(AppError::validation(
        code,
        None,
        message,
        vec![FieldError {
            field: field.to_string(),
            issue,
        }],
    ))
}

pub fn validate_sk_purpose(value: &str) -> Result<String, AppError> {
    check_sk_enum(
        value,
        SK_PURPOSES,
        SK_PURPOSE_LABELS,
        "INVALID_SK_PURPOSE",
        "purpose",
        "Tujuan SK",
    )
}

pub fn validate_decree_kind(value: &str) -> Result<String, AppError> {
    check_sk_enum(
        value,
        DECREE_KINDS,
        DECREE_KIND_LABELS,
        "INVALID_DECREE_KIND",
        "decree_kind",
        "Jenis SK",
    )
}

pub fn validate_issuer_type(value: &str) -> Result<String, AppError> {
    check_sk_enum(
        value,
        ISSUER_TYPES,
        ISSUER_TYPE_LABELS,
        "INVALID_ISSUER_TYPE",
        "issuer_type",
        "Jenis penerbit SK",
    )
}

fn check_enum(
    value: &str,
    allowed: &[&str],
    code: &'static str,
    field: &str,
    message: &str,
) -> Result<String, AppError> {
    let value = upper(value);
    if allowed.contains(&value.as_str()) {
        Ok(value)
    } else {
        Err(AppError::validation(
            code,
            None,
            message,
            vec![FieldError {
                field: field.to_string(),
                issue: format!("Pilih salah satu: {}.", allowed.join(", ")),
            }],
        ))
    }
}

pub fn validate_employee_class(value: &str) -> Result<String, AppError> {
    check_enum(
        value,
        EMPLOYEE_CLASSES,
        "INVALID_EMPLOYEE_CLASS",
        "employee_class",
        "Jenis pegawai tidak dikenali.",
    )
}

pub fn validate_workforce_category(value: &str) -> Result<String, AppError> {
    check_enum(
        value,
        WORKFORCE_CATEGORIES,
        "INVALID_WORKFORCE_CATEGORY",
        "workforce_category",
        "Kategori tenaga kerja tidak dikenali.",
    )
}

/// The employment status must be in the initial list or the active workspace's master.
pub(crate) async fn validate_employment_status(
    conn: &mut PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    value: &str,
) -> Result<String, AppError> {
    let value = upper(value);
    if EMPLOYMENT_STATUS_CODES.contains(&value.as_str()) {
        return Ok(value);
    }
    let found: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_employees.hr_employment_statuses
         WHERE scope_type = $1 AND scope_id = $2 AND code = $3 AND status = 'ACTIVE'",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(&value)
    .fetch_optional(&mut *conn)
    .await?;
    if found.is_some() {
        Ok(value)
    } else {
        Err(AppError::validation(
            "INVALID_EMPLOYMENT_STATUS",
            None,
            "Status kepegawaian tidak dikenali.",
            vec![FieldError {
                field: "employment_status".to_string(),
                issue: "Pilih status dari master status kepegawaian.".to_string(),
            }],
        ))
    }
}

/// F1.06: SK file content is no longer stored in the database. Data URLs from the form
/// are moved to private storage (`EMPLOYEE_DOCUMENT`) and the `file_key` column holds
/// `file:<uuid>`; references already in `file:` form must belong to this workspace.
async fn privatize_file(
    state: &AppState,
    auth: &AuthContext,
    file_key: Option<&str>,
    file_name: Option<&str>,
    mime_type: Option<&str>,
) -> Result<Option<String>, AppError> {
    let Some(file_key) = cleaned(file_key) else {
        return Ok(None);
    };
    let purpose = edutren_core::files::FilePurpose::EmployeeDocument;
    if file_key.starts_with("data:") {
        let stored = edutren_core::files::store_private(
            state,
            auth,
            purpose,
            file_name.unwrap_or("sk"),
            mime_type.unwrap_or_default(),
            &file_key,
        )
        .await?;
        return Ok(Some(edutren_core::files::file_ref(stored.id)));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    edutren_core::files::ensure_private_ref(
        &state.pool,
        scope_type.as_str(),
        scope_id,
        &file_key,
        purpose,
    )
    .await?;
    Ok(Some(file_key))
}

fn validate_file(
    file_key: Option<&str>,
    file_name: Option<&str>,
    mime_type: Option<&str>,
    size_bytes: Option<i64>,
) -> Result<(), AppError> {
    let Some(file_key) = file_key.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(());
    };
    // F1.06: private file references (`file:<uuid>`) are validated on save.
    if edutren_core::files::parse_file_ref(file_key).is_some() {
        return Ok(());
    }
    if !file_key.starts_with("data:") {
        return Err(AppError::validation(
            "INVALID_FILE_PAYLOAD",
            None,
            "Berkas harus dikirim sebagai data URL.",
            vec![FieldError {
                field: "file_key".to_string(),
                issue: "Unggah ulang berkas dari formulir.".to_string(),
            }],
        ));
    }
    if cleaned(file_name).is_none() || cleaned(mime_type).is_none() {
        return Err(AppError::validation(
            "FILE_METADATA_REQUIRED",
            None,
            "Nama dan tipe berkas wajib diisi.",
            vec![FieldError {
                field: "file_name".to_string(),
                issue: "Sertakan nama dan tipe berkas.".to_string(),
            }],
        ));
    }
    let declared = size_bytes.unwrap_or((file_key.len() as i64 * 3) / 4);
    if declared <= 0 || declared > MAX_FILE_BYTES {
        return Err(AppError::validation(
            "FILE_TOO_LARGE",
            None,
            "Ukuran berkas maksimum 2 MB.",
            vec![FieldError {
                field: "size_bytes".to_string(),
                issue: "Kompres atau pilih berkas lain (maks. 2 MB).".to_string(),
            }],
        ));
    }
    // Do not trust `size_bytes` from the client: a base64 data URL is ±4/3 of the binary size.
    if file_key.len() as i64 > MAX_FILE_BYTES * 4 / 3 + 512 {
        return Err(AppError::validation(
            "FILE_TOO_LARGE",
            None,
            "Ukuran berkas maksimum 2 MB.",
            vec![FieldError {
                field: "file_key".to_string(),
                issue: "Kompres atau pilih berkas lain (maks. 2 MB).".to_string(),
            }],
        ));
    }
    Ok(())
}

async fn employee_ref(
    conn: &mut PgConnection,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<EmployeeRef, AppError> {
    sqlx::query_as::<_, EmployeeRef>(
        "SELECT workforce_category, employment_status
         FROM m_employees.mod_employees
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| AppError::not_found("EMPLOYEE_NOT_FOUND", "Pegawai tidak ditemukan."))
}

async fn active_governance_mode(
    state: &AppState,
    auth: &AuthContext,
) -> Result<Option<String>, AppError> {
    let Some(institution_id) = auth.institution_id else {
        return Ok(None);
    };
    Ok(sqlx::query_scalar::<_, String>(
        "SELECT governance_mode FROM core_institutions WHERE id = $1",
    )
    .bind(institution_id)
    .fetch_optional(&state.pool)
    .await?)
}

fn requires_sk_approval(mode: Option<&str>) -> bool {
    mode.is_some_and(|mode| mode.trim().eq_ignore_ascii_case("MANAGED"))
}

fn management_decision_purpose(purpose: &str) -> bool {
    matches!(purpose, "APPOINTMENT" | "TERMINATION" | "PROMOTION")
}

/// `GET /employees/{id}/sk`: list of an employee's SKs (decrees).
pub async fn list_sk(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(employee_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<SkDocumentRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let exists: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_employees.mod_employees
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    if exists.is_none() {
        return Err(AppError::not_found(
            "EMPLOYEE_NOT_FOUND",
            "Pegawai tidak ditemukan.",
        ));
    }
    let rows = sqlx::query_as::<_, SkDocumentRow>(&format!(
        "SELECT {SK_COLUMNS} FROM m_employees.hr_sk_documents
         WHERE employee_id = $1 AND scope_type = $2 AND scope_id = $3
         ORDER BY COALESCE(issued_on, created_at::date) DESC, created_at DESC"
    ))
    .bind(employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn load_sk(
    conn: &mut PgConnection,
    employee_id: Uuid,
    sk_id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<SkDocumentRow, AppError> {
    sqlx::query_as::<_, SkDocumentRow>(&format!(
        "SELECT {SK_COLUMNS} FROM m_employees.hr_sk_documents
         WHERE id = $1 AND employee_id = $2 AND scope_type = $3 AND scope_id = $4
         FOR UPDATE"
    ))
    .bind(sk_id)
    .bind(employee_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| AppError::not_found("DECREE_NOT_FOUND", "SK tidak ditemukan."))
}

/// `POST /employees/{id}/sk`: record an SK (draft or issued immediately).
pub async fn create_sk_document(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(employee_id): Path<Uuid>,
    Json(req): Json<SkCreateRequest>,
) -> Result<Response, AppError> {
    create_sk_impl(state, auth, employee_id, req).await
}

/// The replaced decree belongs to the same employee, and the issuer is the workspace's own
/// school or its Foundation.
async fn check_decree_links(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    employee_id: Uuid,
    decree_id: Option<Uuid>,
    supersedes_id: Option<Uuid>,
    issuer_id: Option<Uuid>,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if let Some(supersedes_id) = supersedes_id {
        let found: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM m_employees.hr_sk_documents
             WHERE id = $1 AND employee_id = $2 AND scope_type = $3 AND scope_id = $4)",
        )
        .bind(supersedes_id)
        .bind(employee_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut **tx)
        .await?;
        if !found || decree_id == Some(supersedes_id) {
            return Err(AppError::not_found(
                "DECREE_SUPERSEDES_NOT_FOUND",
                "SK yang digantikan tidak ditemukan pada pegawai ini.",
            ));
        }
    }
    if issuer_id.is_some() && issuer_id != auth.foundation_id {
        ensure_reference(&mut **tx, "institutions", "issuer_id", auth, issuer_id).await?;
    }
    Ok(())
}

async fn create_sk_impl(
    state: AppState,
    auth: AuthContext,
    employee_id: Uuid,
    req: SkCreateRequest,
) -> Result<Response, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let purpose = validate_sk_purpose(&req.purpose)?;
    let decree_kind = validate_decree_kind(&req.decree_kind)?;
    let issuer_type = validate_issuer_type(&req.issuer_type)?;
    let title = clean(&req.title);
    if title.is_empty() || title.chars().count() > 200 {
        return Err(AppError::validation(
            "DECREE_TITLE_REQUIRED",
            None,
            "Judul SK wajib diisi (1-200 karakter) pada tahap pencatatan draf SK, misalnya \"SK Pengangkatan Guru Tetap 2026\".",
            vec![FieldError {
                field: "title".to_string(),
                issue: "Isi judul SK (1-200 karakter).".to_string(),
            }],
        ));
    }
    if issuer_type == "EXTERNAL" && cleaned(req.issuer_name.as_deref()).is_none() {
        return Err(AppError::validation(
            "DECREE_ISSUER_NAME_REQUIRED",
            None,
            "SK dari instansi eksternal wajib mencantumkan nama instansi penerbit sebelum dapat disimpan atau diterbitkan.",
            vec![FieldError {
                field: "issuer_name".to_string(),
                issue: "Isi nama instansi penerbit eksternal.".to_string(),
            }],
        ));
    }
    validate_file(
        req.file_key.as_deref(),
        req.file_name.as_deref(),
        req.mime_type.as_deref(),
        req.size_bytes,
    )?;
    let issued_on = optional_date(&req.issued_on, "issued_on")?;
    let effective_on = optional_date(&req.effective_on, "effective_on")?;
    let ends_on = optional_date(&req.ends_on, "ends_on")?;
    if let (Some(start), Some(end)) = (effective_on, ends_on)
        && end < start
    {
        return Err(AppError::validation(
            "DECREE_DATE_ORDER",
            None,
            "Tanggal berakhir tidak boleh sebelum tanggal berlaku.",
            vec![FieldError {
                field: "ends_on".to_string(),
                issue: "Perbaiki urutan tanggal.".to_string(),
            }],
        ));
    }

    let file_key = privatize_file(
        &state,
        &auth,
        req.file_key.as_deref(),
        req.file_name.as_deref(),
        req.mime_type.as_deref(),
    )
    .await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    employee_ref(&mut tx, employee_id, scope_type.as_str(), scope_id).await?;
    check_decree_links(
        &mut tx,
        &auth,
        employee_id,
        None,
        req.supersedes_id,
        req.issuer_id,
    )
    .await?;
    let id = Uuid::now_v7();
    let status = if req.submit_for_approval {
        "SUBMITTED"
    } else {
        "DRAFT"
    };
    sqlx::query(
        "INSERT INTO m_employees.hr_sk_documents
            (id, scope_type, scope_id, employee_id, purpose, decree_kind, issuer_type,
             issuer_id, issuer_name, number, issued_on, effective_on, ends_on, title,
             notes, file_key, file_name, mime_type, size_bytes, status, supersedes_id,
             created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(employee_id)
    .bind(&purpose)
    .bind(&decree_kind)
    .bind(&issuer_type)
    .bind(req.issuer_id)
    .bind(cleaned(req.issuer_name.as_deref()))
    .bind(cleaned(req.number.as_deref()))
    .bind(issued_on)
    .bind(effective_on)
    .bind(ends_on)
    .bind(&title)
    .bind(cleaned(req.notes.as_deref()))
    .bind(file_key.as_deref())
    .bind(cleaned(req.file_name.as_deref()))
    .bind(cleaned(req.mime_type.as_deref()))
    .bind(req.size_bytes)
    .bind(status)
    .bind(req.supersedes_id)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;

    let row = sqlx::query_as::<_, SkDocumentRow>(&format!(
        "SELECT {SK_COLUMNS} FROM m_employees.hr_sk_documents
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "hr_sk_documents",
            entity_id: id,
            action: "SK_CREATED",
            before_state: None,
            after_state: serde_json::to_value(&row).ok(),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    if req.submit_for_approval {
        let outcome = submit_for_approval(&state, &auth, &row).await?;
        if let Some(pending) = outcome {
            return Ok((StatusCode::ACCEPTED, Json(ApiResponse::new(pending))).into_response());
        }
    }
    Ok(Json(ApiResponse::new(row)).into_response())
}

/// `PATCH /employees/{id}/sk/{sk_id}`: change an SK while it is not issued yet.
pub async fn update_sk_document(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((employee_id, sk_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SkUpdateRequest>,
) -> Result<Json<ApiResponse<SkDocumentRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing = load_sk(&mut tx, employee_id, sk_id, scope_type.as_str(), scope_id).await?;
    check_decree_links(
        &mut tx,
        &auth,
        employee_id,
        Some(sk_id),
        req.supersedes_id.flatten(),
        req.issuer_id.flatten(),
    )
    .await?;
    if !matches!(existing.status.as_str(), "DRAFT" | "SUBMITTED") {
        return Err(AppError::validation(
            "DECREE_NOT_EDITABLE",
            None,
            "SK yang sudah terbit, digantikan, atau dicabut tidak dapat diubah langsung. Gunakan aksi Ganti untuk membuat SK pengganti atau Cabut untuk membatalkan SK terbit.",
            vec![FieldError {
                field: "status".to_string(),
                issue: "Gunakan aksi Ganti atau Cabut pada baris SK.".to_string(),
            }],
        ));
    }

    let purpose = match req.purpose.as_deref() {
        Some(value) => Some(validate_sk_purpose(value)?),
        None => None,
    };
    let decree_kind = match req.decree_kind.as_deref() {
        Some(value) => Some(validate_decree_kind(value)?),
        None => None,
    };
    let issuer_type = match req.issuer_type.as_deref() {
        Some(value) => Some(validate_issuer_type(value)?),
        None => None,
    };
    let issuer_name: Option<String> = match &req.issuer_name {
        Some(value) => value.as_deref().and_then(|item| cleaned(Some(item))),
        None => existing.issuer_name.clone(),
    };
    if issuer_type.as_deref().unwrap_or(&existing.issuer_type) == "EXTERNAL"
        && issuer_name.is_none()
    {
        return Err(AppError::validation(
            "DECREE_ISSUER_NAME_REQUIRED",
            None,
            "SK dari instansi eksternal wajib mencantumkan nama instansi penerbit sebelum dapat disimpan atau diterbitkan.",
            vec![FieldError {
                field: "issuer_name".to_string(),
                issue: "Isi nama instansi penerbit eksternal.".to_string(),
            }],
        ));
    }
    let title = match req.title.as_deref() {
        Some(value) => {
            let value = clean(value);
            if value.is_empty() || value.chars().count() > 200 {
                return Err(AppError::validation(
                    "DECREE_TITLE_REQUIRED",
                    None,
                    "Judul SK wajib diisi (1-200 karakter), misalnya \"SK Pengangkatan Guru Tetap 2026\".",
                    vec![FieldError {
                        field: "title".to_string(),
                        issue: "Isi judul SK (1-200 karakter).".to_string(),
                    }],
                ));
            }
            Some(value)
        }
        None => None,
    };
    validate_file(
        req.file_key.as_ref().and_then(|value| value.as_deref()),
        req.file_name.as_ref().and_then(|value| value.as_deref()),
        req.mime_type.as_ref().and_then(|value| value.as_deref()),
        req.size_bytes.and_then(|value| value),
    )?;
    let file_key = match req.file_key.as_ref() {
        Some(inner) => Some(
            privatize_file(
                &state,
                &auth,
                inner.as_deref(),
                req.file_name.as_ref().and_then(|value| value.as_deref()),
                req.mime_type.as_ref().and_then(|value| value.as_deref()),
            )
            .await?,
        ),
        None => None,
    };
    let issued_on = match &req.issued_on {
        Some(value) => optional_date(value, "issued_on")?,
        None => existing.issued_on,
    };
    let effective_on = match &req.effective_on {
        Some(value) => optional_date(value, "effective_on")?,
        None => existing.effective_on,
    };
    let ends_on = match &req.ends_on {
        Some(value) => optional_date(value, "ends_on")?,
        None => existing.ends_on,
    };
    if let (Some(start), Some(end)) = (effective_on, ends_on)
        && end < start
    {
        return Err(AppError::validation(
            "DECREE_DATE_ORDER",
            None,
            "Tanggal berakhir tidak boleh sebelum tanggal berlaku.",
            vec![FieldError {
                field: "ends_on".to_string(),
                issue: "Perbaiki urutan tanggal.".to_string(),
            }],
        ));
    }

    let row = sqlx::query_as::<_, SkDocumentRow>(&format!(
        "UPDATE m_employees.hr_sk_documents SET
             purpose = COALESCE($3, purpose),
             decree_kind = COALESCE($4, decree_kind),
             issuer_type = COALESCE($5, issuer_type),
             issuer_id = CASE WHEN $6::boolean THEN $7 ELSE issuer_id END,
             issuer_name = CASE WHEN $8::boolean THEN $9 ELSE issuer_name END,
             number = CASE WHEN $10::boolean THEN $11 ELSE number END,
             issued_on = $12,
             effective_on = $13,
             ends_on = $14,
             title = COALESCE($15, title),
             notes = CASE WHEN $16::boolean THEN $17 ELSE notes END,
             file_key = CASE WHEN $18::boolean THEN $19 ELSE file_key END,
             file_name = CASE WHEN $20::boolean THEN $21 ELSE file_name END,
             mime_type = CASE WHEN $22::boolean THEN $23 ELSE mime_type END,
             size_bytes = CASE WHEN $24::boolean THEN $25 ELSE size_bytes END,
             supersedes_id = CASE WHEN $26::boolean THEN $27 ELSE supersedes_id END,
             updated_at = NOW()
         WHERE id = $1 AND employee_id = $2 AND scope_type = $28 AND scope_id = $29
         RETURNING {}",
        SK_COLUMNS
    ))
    .bind(sk_id)
    .bind(employee_id)
    .bind(purpose.as_deref())
    .bind(decree_kind.as_deref())
    .bind(issuer_type.as_deref())
    .bind(req.issuer_id.is_some())
    .bind(req.issuer_id.flatten())
    .bind(req.issuer_name.is_some())
    .bind(issuer_name.as_deref())
    .bind(req.number.is_some())
    .bind(req.number.clone().flatten())
    .bind(issued_on)
    .bind(effective_on)
    .bind(ends_on)
    .bind(title.as_deref())
    .bind(req.notes.is_some())
    .bind(req.notes.clone().flatten())
    .bind(file_key.is_some())
    .bind(file_key.flatten())
    .bind(req.file_name.is_some())
    .bind(req.file_name.clone().flatten())
    .bind(req.mime_type.is_some())
    .bind(req.mime_type.clone().flatten())
    .bind(req.size_bytes.is_some())
    .bind(req.size_bytes.flatten())
    .bind(req.supersedes_id.is_some())
    .bind(req.supersedes_id.flatten())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "hr_sk_documents",
            entity_id: sk_id,
            action: "SK_UPDATED",
            before_state: serde_json::to_value(&existing).ok(),
            after_state: serde_json::to_value(&row).ok(),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn submit_for_approval(
    state: &AppState,
    auth: &AuthContext,
    row: &SkDocumentRow,
) -> Result<Option<PendingApprovalResponse>, AppError> {
    let mode = active_governance_mode(state, auth).await?;
    if !requires_sk_approval(mode.as_deref())
        || !management_decision_purpose(&row.purpose)
        || row.approval_request_id.is_some()
    {
        return Ok(None);
    }
    let approval_id =
        mod_approvals::issue_request(state, auth, "employees", row.id, "SK_REVIEW").await?;
    let roles = mod_approvals::approver_roles(state, auth, approval_id).await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "UPDATE m_employees.hr_sk_documents
         SET status = 'SUBMITTED', approval_request_id = $1, updated_at = NOW()
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(approval_id)
    .bind(row.id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "hr_sk_documents",
            entity_id: row.id,
            action: "SK_SUBMITTED",
            before_state: None,
            after_state: Some(serde_json::json!({ "approval_request_id": approval_id })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Some(PendingApprovalResponse {
        pending: true,
        message: "SK diajukan dan menunggu persetujuan.".to_string(),
        request: serde_json::json!({
            "id": approval_id,
            "module_code": "employees",
            "entity_id": row.id,
            "action": "sk",
            "stage": "SK_REVIEW",
            "status": "PENDING",
            "approver_roles": roles,
        }),
    }))
}

/// Issues an SK inside the transaction; idempotent for already issued SKs.
async fn issue_sk_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    row: &SkDocumentRow,
) -> Result<SkDocumentRow, AppError> {
    if row.status == "ISSUED" {
        return Ok(row.clone());
    }
    if !matches!(row.status.as_str(), "DRAFT" | "SUBMITTED" | "APPROVED") {
        return Err(AppError::validation(
            "DECREE_NOT_ISSUABLE",
            None,
            format!(
                "SK berstatus {} tidak dapat diterbitkan. Hanya SK berstatus Draf, Diajukan, atau Disetujui yang bisa diterbitkan; gunakan aksi Ganti untuk membuat draf SK baru.",
                row.status
            ),
            vec![FieldError {
                field: "status".to_string(),
                issue: "Buat draf SK baru atau gunakan aksi Ganti bila SK sudah terbit."
                    .to_string(),
            }],
        ));
    }
    if row
        .number
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        return Err(AppError::validation(
            "DECREE_NUMBER_REQUIRED",
            None,
            "SK belum dapat diterbitkan karena nomor SK belum diisi. Klik Ubah draf untuk melengkapi nomor SK dan tanggal penetapan, lalu klik Terbitkan.",
            vec![FieldError {
                field: "number".to_string(),
                issue: "Isi nomor SK pada draf terlebih dahulu.".to_string(),
            }],
        ));
    }
    if row.issued_on.is_none() {
        return Err(AppError::validation(
            "DECREE_ISSUED_ON_REQUIRED",
            None,
            "SK belum dapat diterbitkan karena tanggal penetapan SK belum diisi. Klik Ubah draf untuk melengkapi tanggal penetapan SK, lalu klik Terbitkan.",
            vec![FieldError {
                field: "issued_on".to_string(),
                issue: "Isi tanggal penetapan SK pada draf terlebih dahulu.".to_string(),
            }],
        ));
    }
    if row.issuer_type == "EXTERNAL"
        && row
            .issuer_name
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
    {
        return Err(AppError::validation(
            "DECREE_ISSUER_NAME_REQUIRED",
            None,
            "SK dari instansi eksternal belum dapat diterbitkan karena nama instansi penerbit belum diisi. Klik Ubah draf untuk melengkapinya, lalu klik Terbitkan.",
            vec![FieldError {
                field: "issuer_name".to_string(),
                issue: "Isi nama instansi penerbit eksternal pada draf.".to_string(),
            }],
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let row = sqlx::query_as::<_, SkDocumentRow>(&format!(
        "UPDATE m_employees.hr_sk_documents
         SET status = 'ISSUED', updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
         RETURNING {}",
        SK_COLUMNS
    ))
    .bind(row.id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut **tx)
    .await?;
    if let Some(old_id) = row.supersedes_id {
        sqlx::query(
            "UPDATE m_employees.hr_sk_documents
             SET status = 'SUPERSEDED', updated_at = NOW()
             WHERE id = $1 AND employee_id = $2 AND scope_type = $3 AND scope_id = $4
               AND status = 'ISSUED'",
        )
        .bind(old_id)
        .bind(row.employee_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut **tx)
        .await?;
    }
    if row.purpose == "APPOINTMENT" {
        let updated = sqlx::query(
            "UPDATE m_employees.mod_employees
             SET status = 'ACTIVE', sk_issued_at = COALESCE(sk_issued_at, NOW())
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'PENDING_SK'",
        )
        .bind(row.employee_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut **tx)
        .await?;
        if updated.rows_affected() > 0 {
            sqlx::query(
                "INSERT INTO m_employees.hr_employment_status_history
                    (id, scope_type, scope_id, employee_id, status, effective_on, reason,
                     sk_id, created_by)
                 SELECT $1, scope_type, scope_id, id, 'ACTIVE',
                        COALESCE($2::date, CURRENT_DATE), 'SK pengangkatan terbit', $3, $4
                 FROM m_employees.mod_employees
                 WHERE id = $5 AND scope_type = $6 AND scope_id = $7",
            )
            .bind(Uuid::now_v7())
            .bind(row.effective_on)
            .bind(row.id)
            .bind(auth.user_id)
            .bind(row.employee_id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(row)
}

/// `POST /employees/{id}/sk/{sk_id}/issue`: issue an SK or submit it for approval.
pub async fn issue_sk_document(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((employee_id, sk_id)): Path<(Uuid, Uuid)>,
) -> Result<Response, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing = load_sk(&mut tx, employee_id, sk_id, scope_type.as_str(), scope_id).await?;
    tx.commit().await?;

    if let Some(pending) = submit_for_approval(&state, &auth, &existing).await? {
        return Ok((StatusCode::ACCEPTED, Json(ApiResponse::new(pending))).into_response());
    }

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing = load_sk(&mut tx, employee_id, sk_id, scope_type.as_str(), scope_id).await?;
    let row = issue_sk_tx(&mut tx, &auth, &existing).await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "hr_sk_documents",
            entity_id: sk_id,
            action: "SK_ISSUED",
            before_state: Some(serde_json::json!({ "status": existing.status })),
            after_state: serde_json::to_value(&row).ok(),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)).into_response())
}

/// `POST /employees/{id}/sk/{sk_id}/revoke`: revoke an issued SK.
pub async fn revoke_sk_document(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((employee_id, sk_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<RevokeRequest>,
) -> Result<Json<ApiResponse<SkDocumentRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let reason = cleaned(req.reason.as_deref()).ok_or_else(|| {
        AppError::validation(
            "DECREE_REVOCATION_REASON_REQUIRED",
            None,
            "Alasan pencabutan wajib diisi.",
            vec![FieldError {
                field: "reason".to_string(),
                issue: "Jelaskan alasan pencabutan SK.".to_string(),
            }],
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing = load_sk(&mut tx, employee_id, sk_id, scope_type.as_str(), scope_id).await?;
    if existing.status != "ISSUED" {
        return Err(AppError::validation(
            "DECREE_NOT_REVOCABLE",
            None,
            "Hanya SK terbit yang dapat dicabut.",
            vec![FieldError {
                field: "status".to_string(),
                issue: "SK berstatus draf tidak perlu dicabut.".to_string(),
            }],
        ));
    }
    let row = sqlx::query_as::<_, SkDocumentRow>(&format!(
        "UPDATE m_employees.hr_sk_documents
         SET status = 'REVOKED', revoked_at = NOW(), revocation_reason = $2, updated_at = NOW()
         WHERE id = $1 AND scope_type = $3 AND scope_id = $4
         RETURNING {}",
        SK_COLUMNS
    ))
    .bind(sk_id)
    .bind(&reason)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "hr_sk_documents",
            entity_id: sk_id,
            action: "SK_REVOKED",
            before_state: serde_json::to_value(&existing).ok(),
            after_state: serde_json::to_value(&row).ok(),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// `POST /employees/{id}/sk/{sk_id}/supersede`: buat SK pengganti (draf).
pub async fn supersede_sk_document(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((employee_id, sk_id)): Path<(Uuid, Uuid)>,
    Json(mut req): Json<SkCreateRequest>,
) -> Result<Response, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    req.supersedes_id = Some(sk_id);
    req.submit_for_approval = false;
    // The replacement SK is created as a draft; the next issuance marks the old SK
    // SUPERSEDED. Content that is not sent is inherited from the old SK.
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing = load_sk(&mut tx, employee_id, sk_id, scope_type.as_str(), scope_id).await?;
    tx.commit().await?;
    if existing.status != "ISSUED" {
        return Err(AppError::validation(
            "DECREE_NOT_SUPERSEDABLE",
            None,
            "Hanya SK terbit yang dapat digantikan.",
            vec![FieldError {
                field: "status".to_string(),
                issue: "SK draf cukup diubah langsung.".to_string(),
            }],
        ));
    }
    if req.title.trim().is_empty() {
        req.title = existing.title.clone();
    }
    if req.purpose.trim().is_empty() {
        req.purpose = existing.purpose.clone();
    }
    if req.decree_kind.trim().is_empty() {
        req.decree_kind = existing.decree_kind.clone();
    }
    if req.issuer_type.trim().is_empty() {
        req.issuer_type = existing.issuer_type.clone();
    }
    if req.issuer_name.is_none() {
        req.issuer_name = existing.issuer_name.clone();
    }
    if req.issuer_id.is_none() {
        req.issuer_id = existing.issuer_id;
    }
    if req.effective_on.is_none() {
        req.effective_on = existing.effective_on.map(|date| date.to_string());
    }
    create_sk_impl(state, auth, employee_id, req).await
}

/// `GET /employees/{id}/sk/{sk_id}/file`: download link for the SK file (or an old data URL).
pub async fn get_sk_file(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((employee_id, sk_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<SkFileResponse>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let row: Option<(Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT file_name, mime_type, file_key FROM m_employees.hr_sk_documents
         WHERE id = $1 AND employee_id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(sk_id)
    .bind(employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((file_name, mime_type, file_key)) = row else {
        return Err(AppError::not_found(
            "DECREE_NOT_FOUND",
            "SK tidak ditemukan.",
        ));
    };
    let file_key = file_key.ok_or_else(|| {
        AppError::not_found(
            "DECREE_FILE_NOT_FOUND",
            "SK ini tidak memiliki berkas unggahan.",
        )
    })?;
    // F1.06: private files are downloaded through a ≤ 10-minute link; data URLs are only for
    // old rows uploaded before private storage existed.
    let (data_url, download_url, expires_at) = match edutren_core::files::parse_file_ref(&file_key)
    {
        Some(file_id) => {
            let link = edutren_core::files::issue_link_for(&state, &auth, file_id).await?;
            (None, Some(link.url), Some(link.expires_at))
        }
        None => (Some(file_key), None, None),
    };
    Ok(Json(ApiResponse::new(SkFileResponse {
        file_name,
        mime_type,
        data_url,
        download_url,
        expires_at,
    })))
}

/// `GET /employees/{id}/assignments`: list of position/unit assignments.
pub async fn list_assignments(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(employee_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<AssignmentRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    employee_ref_pool(&state, employee_id, scope_type.as_str(), scope_id).await?;
    let rows = sqlx::query_as::<_, AssignmentRow>(&format!(
        "SELECT {ASSIGNMENT_COLUMNS}
         FROM m_employees.hr_position_assignments a
         JOIN m_employees.hr_positions p ON p.id = a.position_id
         WHERE a.employee_id = $1 AND a.scope_type = $2 AND a.scope_id = $3
         ORDER BY a.starts_on DESC, a.created_at DESC"
    ))
    .bind(employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn employee_ref_pool(
    state: &AppState,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<EmployeeRef, AppError> {
    sqlx::query_as::<_, EmployeeRef>(
        "SELECT workforce_category, employment_status
         FROM m_employees.mod_employees
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("EMPLOYEE_NOT_FOUND", "Pegawai tidak ditemukan."))
}

async fn validate_sk_for_employee(
    conn: &mut PgConnection,
    employee_id: Uuid,
    sk_id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<(), AppError> {
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_employees.hr_sk_documents
         WHERE id = $1 AND employee_id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(sk_id)
    .bind(employee_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&mut *conn)
    .await?;
    match status.as_deref() {
        Some("ISSUED") => Ok(()),
        Some(_) => Err(AppError::validation(
            "DECREE_NOT_ISSUED",
            None,
            "Penugasan hanya dapat merujuk SK yang sudah terbit.",
            vec![FieldError {
                field: "sk_id".to_string(),
                issue: "Terbitkan SK lebih dulu.".to_string(),
            }],
        )),
        None => Err(AppError::not_found(
            "DECREE_NOT_FOUND",
            "SK tidak ditemukan pada pegawai ini.",
        )),
    }
}

async fn validate_unit(
    conn: &mut PgConnection,
    auth: &AuthContext,
    unit_type: &str,
    unit_id: Option<Uuid>,
) -> Result<(), AppError> {
    match unit_type {
        "UNIT" => {
            let unit_id = unit_id.ok_or_else(|| {
                AppError::validation(
                    "UNIT_REQUIRED",
                    None,
                    "Unit internal wajib dipilih.",
                    vec![FieldError {
                        field: "unit_id".to_string(),
                        issue: "Pilih unit kerja.".to_string(),
                    }],
                )
            })?;
            let found: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM core_org_units
                 WHERE id = $1 AND foundation_id = $2 AND status = 'ACTIVE'",
            )
            .bind(unit_id)
            .bind(auth.foundation_id)
            .fetch_optional(&mut *conn)
            .await?;
            if found.is_none() {
                return Err(AppError::not_found(
                    "ORG_UNIT_NOT_FOUND",
                    "Unit kerja tidak ditemukan pada yayasan ini.",
                ));
            }
        }
        "INSTITUTION" => {
            if let Some(unit_id) = unit_id {
                let found: Option<Option<Uuid>> = sqlx::query_scalar(
                    "SELECT foundation_id FROM core_institutions
                     WHERE id = $1 AND deleted_at IS NULL",
                )
                .bind(unit_id)
                .fetch_optional(&mut *conn)
                .await?;
                match found {
                    Some(fid) if fid == auth.foundation_id => {}
                    Some(_) => {
                        return Err(AppError::forbidden(
                            "UNIT_OUT_OF_SCOPE",
                            None,
                            "Lembaga tujuan berada di luar yayasan Anda.",
                        ));
                    }
                    None => {
                        return Err(AppError::not_found(
                            "INSTITUTION_NOT_FOUND",
                            "Lembaga tidak ditemukan.",
                        ));
                    }
                }
            }
        }
        "FOUNDATION" => {
            if let Some(unit_id) = unit_id
                && Some(unit_id) != auth.foundation_id
            {
                return Err(AppError::forbidden(
                    "UNIT_OUT_OF_SCOPE",
                    None,
                    "Unit yayasan tidak sesuai ruang kerja Anda.",
                ));
            }
        }
        _ => unreachable!("unit_type sudah divalidasi"),
    }
    Ok(())
}

/// `POST /employees/{id}/assignments`: assign a position/unit with a status snapshot.
pub async fn create_assignment(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(employee_id): Path<Uuid>,
    Json(req): Json<AssignmentCreateRequest>,
) -> Result<Json<ApiResponse<AssignmentRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let starts_on = parse_date(&req.starts_on, "starts_on")?;
    let ends_on = optional_date(&req.ends_on, "ends_on")?;
    if let Some(end) = ends_on
        && end < starts_on
    {
        return Err(AppError::validation(
            "ASSIGNMENT_DATE_ORDER",
            None,
            "Tanggal selesai tidak boleh sebelum tanggal mulai.",
            vec![FieldError {
                field: "ends_on".to_string(),
                issue: "Perbaiki urutan tanggal.".to_string(),
            }],
        ));
    }
    let assignment_kind = match req.assignment_kind.as_deref() {
        Some(value) => Some(check_enum(
            value,
            ASSIGNMENT_KINDS,
            "INVALID_ASSIGNMENT_KIND",
            "assignment_kind",
            "Jenis penugasan tidak dikenali.",
        )?),
        None => None,
    };
    let unit_type = match req.unit_type.as_deref() {
        Some(value) => Some(check_enum(
            value,
            ASSIGNMENT_UNIT_TYPES,
            "INVALID_UNIT_TYPE",
            "unit_type",
            "Jenis unit tidak dikenali.",
        )?),
        None => None,
    };
    let status = match req.status.as_deref() {
        Some(value) => check_enum(
            value,
            ASSIGNMENT_STATUSES,
            "INVALID_ASSIGNMENT_STATUS",
            "status",
            "Status penugasan tidak dikenali.",
        )?,
        None => "ACTIVE".to_string(),
    };
    if status == "ENDED" && ends_on.is_none() {
        return Err(AppError::validation(
            "ASSIGNMENT_END_DATE_REQUIRED",
            None,
            "Penugasan yang diakhiri wajib memiliki tanggal selesai.",
            vec![FieldError {
                field: "ends_on".to_string(),
                issue: "Isi tanggal selesai.".to_string(),
            }],
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let employee = employee_ref(&mut tx, employee_id, scope_type.as_str(), scope_id).await?;
    let position_exists: Option<String> = sqlx::query_scalar(
        "SELECT name FROM m_employees.hr_positions
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.position_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    if position_exists.is_none() {
        return Err(AppError::not_found(
            "POSITION_NOT_FOUND",
            "Jabatan tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let workforce_category = match req.workforce_category.as_deref() {
        Some(value) => Some(validate_workforce_category(value)?),
        None => employee.workforce_category.clone(),
    };
    let employment_status = match req.employment_status.as_deref() {
        Some(value) => {
            Some(validate_employment_status(&mut tx, scope_type.as_str(), scope_id, value).await?)
        }
        None => employee.employment_status.clone(),
    };
    if let Some(unit_type) = unit_type.as_deref() {
        validate_unit(&mut tx, &auth, unit_type, req.unit_id).await?;
    }
    if let Some(sk_id) = req.sk_id {
        validate_sk_for_employee(&mut tx, employee_id, sk_id, scope_type.as_str(), scope_id)
            .await?;
    }
    if status == "ACTIVE" {
        let overlap: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM m_employees.hr_position_assignments
             WHERE employee_id = $1 AND position_id = $2 AND status = 'ACTIVE'
               AND (ends_on IS NULL OR ends_on >= $3)
             LIMIT 1",
        )
        .bind(employee_id)
        .bind(req.position_id)
        .bind(starts_on)
        .fetch_optional(&mut *tx)
        .await?;
        if overlap.is_some() {
            return Err(AppError::conflict(
                "ASSIGNMENT_OVERLAP",
                None,
                "Pegawai sudah memegang jabatan ini secara aktif pada rentang tersebut.",
            ));
        }
    }

    let id = Uuid::now_v7();
    let row = sqlx::query_as::<_, AssignmentRow>(&format!(
        "WITH inserted AS (
             INSERT INTO m_employees.hr_position_assignments
                 (id, scope_type, scope_id, employee_id, position_id, sk_number, sk_id,
                  assignment_kind, unit_type, unit_id, unit_label, workforce_category,
                  employment_status, starts_on, ends_on, tmt, decided_on, status, notes)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19)
             RETURNING *
         )
         SELECT {ASSIGNMENT_COLUMNS}
         FROM inserted a JOIN m_employees.hr_positions p ON p.id = a.position_id"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(employee_id)
    .bind(req.position_id)
    .bind(cleaned(req.sk_number.as_deref()))
    .bind(req.sk_id)
    .bind(assignment_kind.as_deref())
    .bind(unit_type.as_deref())
    .bind(req.unit_id)
    .bind(cleaned(req.unit_label.as_deref()))
    .bind(workforce_category.as_deref())
    .bind(employment_status.as_deref())
    .bind(starts_on)
    .bind(ends_on)
    .bind(optional_date(&req.tmt, "tmt")?)
    .bind(optional_date(&req.decided_on, "decided_on")?)
    .bind(&status)
    .bind(cleaned(req.notes.as_deref()))
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "hr_position_assignments",
            entity_id: id,
            action: if status == "ENDED" {
                "ASSIGNMENT_ENDED"
            } else {
                "ASSIGNMENT_CREATED"
            },
            before_state: None,
            after_state: serde_json::to_value(&row).ok(),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// `PATCH /employees/{id}/assignments/{aid}`: change or end an assignment.
pub async fn update_assignment(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((employee_id, assignment_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AssignmentUpdateRequest>,
) -> Result<Json<ApiResponse<AssignmentRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing = sqlx::query_as::<_, AssignmentRow>(&format!(
        "SELECT {ASSIGNMENT_COLUMNS}
         FROM m_employees.hr_position_assignments a
         JOIN m_employees.hr_positions p ON p.id = a.position_id
         WHERE a.id = $1 AND a.employee_id = $2 AND a.scope_type = $3 AND a.scope_id = $4
         FOR UPDATE OF a"
    ))
    .bind(assignment_id)
    .bind(employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("ASSIGNMENT_NOT_FOUND", "Penugasan tidak ditemukan."))?;
    if existing.status == "ENDED" && req.status.as_deref().unwrap_or("ENDED") != "ENDED" {
        return Err(AppError::validation(
            "ASSIGNMENT_ALREADY_ENDED",
            None,
            "Penugasan yang sudah berakhir tidak dapat diaktifkan kembali.",
            vec![FieldError {
                field: "status".to_string(),
                issue: "Buat penugasan baru.".to_string(),
            }],
        ));
    }
    let status = match req.status.as_deref() {
        Some(value) => Some(check_enum(
            value,
            ASSIGNMENT_STATUSES,
            "INVALID_ASSIGNMENT_STATUS",
            "status",
            "Status penugasan tidak dikenali.",
        )?),
        None => None,
    };
    let ends_on = match &req.ends_on {
        Some(value) => optional_date(value, "ends_on")?,
        None => existing.ends_on,
    };
    let effective_status = status.as_deref().unwrap_or(&existing.status);
    if effective_status == "ENDED" && ends_on.is_none() {
        return Err(AppError::validation(
            "ASSIGNMENT_END_DATE_REQUIRED",
            None,
            "Penugasan yang diakhiri wajib memiliki tanggal selesai.",
            vec![FieldError {
                field: "ends_on".to_string(),
                issue: "Isi tanggal selesai.".to_string(),
            }],
        ));
    }
    if let Some(end) = ends_on
        && end < existing.starts_on
    {
        return Err(AppError::validation(
            "ASSIGNMENT_DATE_ORDER",
            None,
            "Tanggal selesai tidak boleh sebelum tanggal mulai.",
            vec![FieldError {
                field: "ends_on".to_string(),
                issue: "Perbaiki urutan tanggal.".to_string(),
            }],
        ));
    }
    let assignment_kind = match req.assignment_kind.as_deref() {
        Some(value) => Some(check_enum(
            value,
            ASSIGNMENT_KINDS,
            "INVALID_ASSIGNMENT_KIND",
            "assignment_kind",
            "Jenis penugasan tidak dikenali.",
        )?),
        None => None,
    };
    let unit_type = match &req.unit_type {
        Some(value) => match value.as_deref() {
            Some(value) => Some(check_enum(
                value,
                ASSIGNMENT_UNIT_TYPES,
                "INVALID_UNIT_TYPE",
                "unit_type",
                "Jenis unit tidak dikenali.",
            )?),
            None => None,
        },
        None => existing.unit_type.clone(),
    };
    let effective_unit_type = unit_type.as_deref().or(existing.unit_type.as_deref());
    let effective_unit_id = req.unit_id.unwrap_or(existing.unit_id);
    if let Some(unit_type) = effective_unit_type {
        validate_unit(&mut tx, &auth, unit_type, effective_unit_id).await?;
    }
    let workforce_category = match &req.workforce_category {
        Some(value) => match value.as_deref() {
            Some(value) => Some(validate_workforce_category(value)?),
            None => None,
        },
        None => existing.workforce_category.clone(),
    };
    let employment_status = match &req.employment_status {
        Some(value) => match value.as_deref() {
            Some(value) => Some(
                validate_employment_status(&mut tx, scope_type.as_str(), scope_id, value).await?,
            ),
            None => None,
        },
        None => existing.employment_status.clone(),
    };
    if let Some(Some(sk_id)) = req.sk_id {
        validate_sk_for_employee(&mut tx, employee_id, sk_id, scope_type.as_str(), scope_id)
            .await?;
    }

    let row = sqlx::query_as::<_, AssignmentRow>(&format!(
        "WITH updated AS (
             UPDATE m_employees.hr_position_assignments a SET
                 status = COALESCE($3, a.status),
                 ends_on = $4,
                 assignment_kind = COALESCE($5, a.assignment_kind),
                 unit_type = $6,
                 unit_id = $7,
                 unit_label = CASE WHEN $8::boolean THEN $9 ELSE a.unit_label END,
                 workforce_category = $10,
                 employment_status = $11,
                 sk_id = CASE WHEN $12::boolean THEN $13 ELSE a.sk_id END,
                 sk_number = CASE WHEN $14::boolean THEN $15 ELSE a.sk_number END,
                 tmt = $16,
                 decided_on = $17,
                 notes = CASE WHEN $18::boolean THEN $19 ELSE a.notes END,
                 updated_at = NOW()
             WHERE a.id = $1 AND a.employee_id = $2
               AND a.scope_type = $20 AND a.scope_id = $21
             RETURNING a.*
         )
         SELECT {}
         FROM updated a JOIN m_employees.hr_positions p ON p.id = a.position_id",
        ASSIGNMENT_COLUMNS
    ))
    .bind(assignment_id)
    .bind(employee_id)
    .bind(status.as_deref())
    .bind(ends_on)
    .bind(assignment_kind.as_deref())
    .bind(unit_type.as_deref())
    .bind(effective_unit_id)
    .bind(req.unit_label.is_some())
    .bind(req.unit_label.clone().flatten())
    .bind(workforce_category.as_deref())
    .bind(employment_status.as_deref())
    .bind(req.sk_id.is_some())
    .bind(req.sk_id.flatten())
    .bind(req.sk_number.is_some())
    .bind(req.sk_number.clone().flatten())
    .bind(match &req.tmt {
        Some(value) => optional_date(value, "tmt")?,
        None => existing.tmt,
    })
    .bind(match &req.decided_on {
        Some(value) => optional_date(value, "decided_on")?,
        None => existing.decided_on,
    })
    .bind(req.notes.is_some())
    .bind(req.notes.clone().flatten())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "hr_position_assignments",
            entity_id: assignment_id,
            action: if row.status == "ENDED" && existing.status != "ENDED" {
                "ASSIGNMENT_ENDED"
            } else {
                "ASSIGNMENT_UPDATED"
            },
            before_state: serde_json::to_value(&existing).ok(),
            after_state: serde_json::to_value(&row).ok(),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// `GET /employees/{id}/history`: the employee's status, SKs, assignments, and audit.
pub async fn history(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(employee_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<ApiResponse<HistoryResponse>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    employee_ref_pool(&state, employee_id, scope_type.as_str(), scope_id).await?;

    let status_history = sqlx::query_as::<_, StatusHistoryRow>(
        "SELECT id, employee_id, status, effective_on, ends_on, reason, sk_id, created_at
         FROM m_employees.hr_employment_status_history
         WHERE employee_id = $1 AND scope_type = $2 AND scope_id = $3
         ORDER BY effective_on DESC, created_at DESC",
    )
    .bind(employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    let sk_documents = sqlx::query_as::<_, SkDocumentRow>(&format!(
        "SELECT {SK_COLUMNS} FROM m_employees.hr_sk_documents
         WHERE employee_id = $1 AND scope_type = $2 AND scope_id = $3
         ORDER BY COALESCE(issued_on, created_at::date) DESC, created_at DESC"
    ))
    .bind(employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    let assignments = sqlx::query_as::<_, AssignmentRow>(&format!(
        "SELECT {ASSIGNMENT_COLUMNS}
         FROM m_employees.hr_position_assignments a
         JOIN m_employees.hr_positions p ON p.id = a.position_id
         WHERE a.employee_id = $1 AND a.scope_type = $2 AND a.scope_id = $3
         ORDER BY a.starts_on DESC, a.created_at DESC"
    ))
    .bind(employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    let limit = page.clamped_limit();
    let mut audit = sqlx::query_as::<_, AuditRow>(
        "SELECT id, action, actor_user_id, before_state, after_state, created_at
         FROM core_audit_logs
         WHERE (
                 (entity_table = 'mod_employees' AND entity_id = $1)
                 OR (entity_table = 'hr_sk_documents' AND entity_id IN (
                     SELECT id FROM m_employees.hr_sk_documents
                     WHERE employee_id = $1 AND scope_type = $3 AND scope_id = $4))
                 OR (entity_table = 'hr_position_assignments' AND entity_id IN (
                     SELECT id FROM m_employees.hr_position_assignments
                     WHERE employee_id = $1 AND scope_type = $3 AND scope_id = $4))
               )
           AND ($2::uuid IS NULL OR foundation_id = $2)
           AND ($5::uuid IS NULL OR (created_at, id) < (
                SELECT created_at, id FROM core_audit_logs WHERE id = $5))
         ORDER BY created_at DESC, id DESC LIMIT $6",
    )
    .bind(employee_id)
    .bind(auth.foundation_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    let audit_has_more = audit.len() as i64 > limit;
    audit.truncate(limit as usize);
    let audit_next_cursor = if audit_has_more {
        audit.last().map(|row| row.id)
    } else {
        None
    };
    Ok(Json(ApiResponse::new(HistoryResponse {
        employee_id,
        status_history,
        sk_documents,
        assignments,
        audit,
        audit_next_cursor,
    })))
}

/// Called by the outbox worker when an SK approval is decided. `entity_id` is the SK id;
/// the legacy path (employee id `PENDING_SK`) is still supported by the main module.
pub async fn apply_sk_decision(
    state: &AppState,
    auth: &AuthContext,
    sk_id: Uuid,
    decision: &str,
) -> Result<bool, AppError> {
    if !matches!(decision, "APPROVED" | "REJECTED" | "CANCELLED") {
        return Ok(false);
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row: Option<SkDocumentRow> = sqlx::query_as(&format!(
        "SELECT {SK_COLUMNS} FROM m_employees.hr_sk_documents
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
           AND status IN ('SUBMITTED', 'APPROVED')
         FOR UPDATE"
    ))
    .bind(sk_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        return Ok(false);
    };
    if decision != "APPROVED" {
        let after = sqlx::query_as::<_, SkDocumentRow>(&format!(
            "UPDATE m_employees.hr_sk_documents
             SET status = 'DRAFT', updated_at = NOW()
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3
             RETURNING {}",
            SK_COLUMNS
        ))
        .bind(sk_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
        AuditRecorder::record(
            &mut tx,
            AuditEntry {
                actor_user_id: None,
                foundation_id: auth.foundation_id,
                institution_id: auth.institution_id,
                entity_table: "hr_sk_documents",
                entity_id: sk_id,
                action: if decision == "CANCELLED" {
                    "SK_WITHDRAWN"
                } else {
                    "SK_REJECTED"
                },
                before_state: serde_json::to_value(&row).ok(),
                after_state: serde_json::to_value(&after).ok(),
                ip_address: None,
            },
        )
        .await?;
        tx.commit().await?;
        return Ok(true);
    }
    sqlx::query(
        "UPDATE m_employees.hr_sk_documents
         SET status = 'APPROVED'
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(sk_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let issued = issue_sk_tx(
        &mut tx,
        auth,
        &SkDocumentRow {
            status: "APPROVED".to_string(),
            ..row.clone()
        },
    )
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: None,
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "hr_sk_documents",
            entity_id: sk_id,
            action: "SK_ISSUED",
            before_state: Some(serde_json::json!({ "status": "APPROVED" })),
            after_state: serde_json::to_value(&issued).ok(),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classification_values_are_checked() {
        assert_eq!(validate_employee_class(" yayasan ").unwrap(), "YAYASAN");
        assert!(validate_employee_class("PNS").is_err());
        assert!(validate_workforce_category("PENDIDIK").is_ok());
        assert!(validate_workforce_category("GURU").is_err());
        assert!(EMPLOYMENT_STATUS_CODES.contains(&"GTY"));
    }

    #[test]
    fn dates_are_strict() {
        assert_eq!(
            parse_date("2026-07-01", "issued_on").unwrap(),
            NaiveDate::from_ymd_opt(2026, 7, 1).unwrap()
        );
        assert!(parse_date("01-07-2026", "issued_on").is_err());
        assert!(
            optional_date(&Some(" ".to_string()), "ends_on")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn only_management_decisions_require_approval() {
        assert!(management_decision_purpose("APPOINTMENT"));
        assert!(management_decision_purpose("PROMOTION"));
        assert!(!management_decision_purpose("ASSIGNMENT"));
        assert!(requires_sk_approval(Some("managED")));
        assert!(!requires_sk_approval(Some("STANDALONE")));
    }

    #[test]
    fn sk_enum_errors_explain_missing_and_invalid_values() {
        let unpack = |err: AppError| match err {
            AppError::Unprocessable { code, message, .. } => (code, message),
            other => panic!("expected unprocessable error, got {other:?}"),
        };

        let (code, msg) = unpack(validate_sk_purpose(" ").unwrap_err());
        assert_eq!(code, "INVALID_SK_PURPOSE");
        assert!(msg.contains("wajib dipilih"));
        assert!(msg.contains("Pengangkatan (APPOINTMENT)"));

        let (code, msg) = unpack(validate_sk_purpose("UNKNOWN").unwrap_err());
        assert_eq!(code, "INVALID_SK_PURPOSE");
        assert!(msg.contains("UNKNOWN"));
        assert!(msg.contains("tidak dikenali"));

        assert_eq!(validate_decree_kind("sk_yayasan").unwrap(), "SK_YAYASAN");
        let (_, kind_msg) = unpack(validate_decree_kind("").unwrap_err());
        assert!(kind_msg.contains("Jenis SK wajib dipilih"));
        let (_, issuer_msg) = unpack(validate_issuer_type("").unwrap_err());
        assert!(issuer_msg.contains("Instansi eksternal (EXTERNAL)"));
    }

    #[test]
    fn file_payload_is_bounded() {
        assert!(validate_file(None, None, None, None).is_ok());
        let data = "data:application/pdf;base64,AAAA";
        assert!(
            validate_file(Some(data), Some("sk.pdf"), Some("application/pdf"), Some(3)).is_ok()
        );
        assert!(
            validate_file(
                Some("http://x"),
                Some("sk.pdf"),
                Some("application/pdf"),
                Some(3)
            )
            .is_err()
        );
        assert!(validate_file(Some(data), None, Some("application/pdf"), Some(3)).is_err());
        assert!(
            validate_file(
                Some(data),
                Some("sk.pdf"),
                Some("application/pdf"),
                Some(MAX_FILE_BYTES + 1)
            )
            .is_err()
        );
    }
}
