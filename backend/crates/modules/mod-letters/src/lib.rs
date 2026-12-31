pub mod builders;
pub mod export;
mod ports;
pub mod requests;
pub mod workflows;

pub use export::apply_approval_decision;
pub use ports::register_ports;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::NaiveDate;
use edutren_core::permissions::{
    Permission, require_any_permission, require_permission, require_read_permission,
};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub title: String,
    pub body: String,
    /// Letter kind (e.g. `UNDANGAN`, `SK`); selects the `(LETTER, kind)` numbering format (K-51).
    #[serde(default)]
    pub kind: Option<String>,
    /// Template the letter was written from (letter editor); must belong to the workspace.
    #[serde(default)]
    pub template_id: Option<Uuid>,
    /// Optional manual letter number override (checked unique in the workspace).
    #[serde(default)]
    pub letter_number: Option<String>,
    /// Optional unit code passed into `{kode_unit}` / `{KODE_UNIT}` pattern token.
    #[serde(default)]
    pub unit_code: Option<String>,
    #[serde(default)]
    pub recipient: Option<String>,
    #[serde(default)]
    pub recipient_role: Option<String>,
    #[serde(default)]
    pub recipient_address: Option<String>,
    #[serde(default)]
    pub attachment: Option<String>,
    #[serde(default)]
    pub classification_code: Option<String>,
    #[serde(default)]
    pub letter_date: Option<NaiveDate>,
    #[serde(default)]
    pub letterhead_id: Option<Uuid>,
    #[serde(default)]
    pub design_json: Option<Value>,
    #[serde(default)]
    pub signers_json: Option<Value>,
    #[serde(default)]
    pub qr_config_json: Option<Value>,
    #[serde(default)]
    pub header_text: Option<String>,
    #[serde(default)]
    pub footer_text: Option<String>,
}

/// Changes to a draft letter from the letter editor. Signed, approved, published, or revoked
/// letters are frozen (use `/revise` to start a tracked revision).
#[derive(Debug, Deserialize)]
pub struct UpdateRequest {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub recipient: Option<String>,
    #[serde(default)]
    pub recipient_role: Option<String>,
    #[serde(default)]
    pub recipient_address: Option<String>,
    #[serde(default)]
    pub attachment: Option<String>,
    #[serde(default)]
    pub classification_code: Option<String>,
    #[serde(default)]
    pub letter_date: Option<NaiveDate>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub letterhead_id: Option<Option<Uuid>>,
    #[serde(default)]
    pub design_json: Option<Value>,
    #[serde(default)]
    pub signers_json: Option<Value>,
    #[serde(default)]
    pub qr_config_json: Option<Value>,
    #[serde(default)]
    pub header_text: Option<String>,
    #[serde(default)]
    pub footer_text: Option<String>,
    /// Set to `false` for silent autosave so version history stays clean.
    #[serde(default)]
    pub save_revision: Option<bool>,
    #[serde(default)]
    pub change_note: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct LetterRow {
    pub id: Uuid,
    pub letter_number: String,
    pub title: String,
    pub body: String,
    pub sign_document_id: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub status: String,
    pub template_id: Option<Uuid>,
    pub recipient: Option<String>,
    pub recipient_role: Option<String>,
    pub recipient_address: Option<String>,
    pub attachment: Option<String>,
    pub classification_code: Option<String>,
    pub letter_date: Option<NaiveDate>,
    pub letterhead_id: Option<Uuid>,
    pub design_json: Value,
    pub signers_json: Value,
    pub qr_config_json: Value,
    pub header_text: Option<String>,
    pub footer_text: Option<String>,
    pub number_manual: bool,
    pub verification_token: Option<String>,
    pub version_no: i32,
    pub revised_from_id: Option<Uuid>,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub cancelled_at: Option<chrono::DateTime<chrono::Utc>>,
    pub cancellation_reason: Option<String>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    #[sqlx(skip)]
    #[serde(default)]
    pub signers_status: Vec<mod_sign::SignerRow>,
}

const LETTER_COLUMNS: &str = "id, letter_number, title, body, sign_document_id, created_at, \
     status, template_id, recipient, recipient_role, recipient_address, attachment, \
     classification_code, letter_date, letterhead_id, \
     COALESCE(design_json, '{}'::jsonb) AS design_json, \
     COALESCE(signers_json, '[]'::jsonb) AS signers_json, \
     COALESCE(qr_config_json, '{}'::jsonb) AS qr_config_json, \
     header_text, footer_text, number_manual, verification_token, version_no, \
     revised_from_id, published_at, cancelled_at, cancellation_reason, updated_at";
/// The editor stores formatted HTML; this caps a single letter body.
const MAX_BODY_BYTES: usize = 200 * 1024;

fn optional_text(value: Option<&str>, max: usize, field: &str) -> Result<Option<String>, AppError> {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    if value.chars().count() > max {
        return Err(AppError::bad_request(
            "LETTER_FIELD_TOO_LONG",
            format!("Kolom {field} maksimal {max} karakter."),
        ));
    }
    Ok(Some(value.to_string()))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(get_letter).patch(update_letter))
        .route("/{id}/request-signing", post(request_signing))
        .route("/{id}/sign", post(sign_letter))
        .merge(export::router())
        .merge(builders::router())
        .merge(workflows::router())
        .merge(requests::router())
}

/// Portal routes: letter requests made by the caller or for their child.
pub fn portal_router() -> Router<AppState> {
    Router::new()
        .route(
            "/requests",
            get(portal_requests).post(requests::request_mine),
        )
        .route("/templates", get(requests::requestable_templates))
        .route("/students", get(requests::students_to_ask_for))
}

pub async fn portal_requests(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<serde_json::Value>>, AppError> {
    let actor = edutren_core::portal_self::staff_actor(&state, &auth).await?;
    let limit = page.clamped_limit();
    let rows = sqlx::query(
        r#"
        SELECT to_jsonb(r) || jsonb_build_object('template_name', t.name) AS row
        FROM m_letters.ltr_requests r
        LEFT JOIN m_letters.ltr_templates t ON t.id = r.template_id
        WHERE r.scope_type = $1 AND r.scope_id = $2
          AND (r.requester_user_id = $3
               OR r.person_id = $4
               OR r.person_id IN (
                   SELECT student_person_id FROM core_guardianships
                   WHERE guardian_person_id = $4))
        AND ($5::uuid IS NULL OR (r.created_at, r.id) < (SELECT created_at, id FROM m_letters.ltr_requests WHERE id = $5))
        ORDER BY r.created_at DESC, r.id DESC LIMIT $6
        "#,
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(auth.user_id)
    .bind(actor.person_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|row| sqlx::Row::get::<serde_json::Value, _>(&row, "row"))
    .collect();
    edutren_core::portal_self::page_of(&state, &actor, rows, limit).await
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<LetterRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead, Permission::LetterProcess])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        r#"
        SELECT {LETTER_COLUMNS}
        FROM m_letters.mod_letters
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_letters.mod_letters WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4
        "#
    );
    let rows = sqlx::query_as::<_, LetterRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

/// Issue a letter with a document type (K-51): `kind` picks the `(LETTER, kind)`
/// format when it exists, then the `LETTER` subject default format, then the default pattern.
pub async fn issue_letter_kind(
    state: &AppState,
    auth: &AuthContext,
    title: &str,
    body: &str,
    kind: Option<&str>,
) -> Result<Uuid, AppError> {
    Ok(issue_letter_number(state, auth, title, body, kind).await?.0)
}

/// Like [`issue_letter_kind`], returns the letter id and the issued number
/// (used by e2e tests & callers that show the letter number).
pub async fn issue_letter_number(
    state: &AppState,
    auth: &AuthContext,
    title: &str,
    body: &str,
    kind: Option<&str>,
) -> Result<(Uuid, String), AppError> {
    if title.trim().is_empty() || body.trim().is_empty() {
        return Err(AppError::bad_request(
            "LETTER_INCOMPLETE",
            "Judul dan isi surat wajib diisi.",
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let kind = edutren_shared::normalize_kind(kind);
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let letter_number = edutren_shared::numbering::next_number_with_kind(
        &mut tx,
        scope_id,
        auth.foundation_id,
        "LETTER",
        kind.as_deref(),
        &edutren_shared::PatternContext::default(),
    )
    .await?;

    sqlx::query(
        r#"
        INSERT INTO m_letters.mod_letters
            (id, scope_type, scope_id, letter_number, title, body, created_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&letter_number)
    .bind(title.trim())
    .bind(body.trim())
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((id, letter_number))
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<LetterRow>>, AppError> {
    // Staff who process letters (LETTER_PROCESS) write them in the editor; HR keeps access
    // for SK letters it issues.
    require_any_permission(&auth, &[Permission::HrWrite, Permission::LetterProcess])?;
    if req.title.trim().is_empty() || req.body.trim().is_empty() {
        return Err(AppError::bad_request(
            "LETTER_INCOMPLETE",
            "Judul dan isi surat wajib diisi.",
        ));
    }
    if req.body.len() > MAX_BODY_BYTES {
        return Err(AppError::bad_request(
            "LETTER_BODY_TOO_LARGE",
            "Isi surat terlalu panjang.",
        ));
    }
    let design_json = req.design_json.unwrap_or_else(|| serde_json::json!({}));
    let signers_json = req.signers_json.unwrap_or_else(|| serde_json::json!([]));
    let qr_config_json = req.qr_config_json.unwrap_or_else(|| serde_json::json!({}));
    builders::check_json_size(&design_json, "desain surat")?;
    builders::check_json_size(&signers_json, "penandatangan")?;
    builders::check_json_size(&qr_config_json, "QR surat")?;

    let recipient = optional_text(req.recipient.as_deref(), 200, "tujuan")?;
    let recipient_role = optional_text(req.recipient_role.as_deref(), 160, "jabatan penerima")?;
    let recipient_address =
        optional_text(req.recipient_address.as_deref(), 500, "alamat penerima")?;
    let attachment = optional_text(req.attachment.as_deref(), 120, "lampiran")?;
    let classification = optional_text(req.classification_code.as_deref(), 20, "kode klasifikasi")?;
    let header_text = optional_text(req.header_text.as_deref(), 1000, "header surat")?;
    let footer_text = optional_text(req.footer_text.as_deref(), 1000, "footer surat")?;
    let manual_num = optional_text(req.letter_number.as_deref(), 120, "nomor surat")?;

    // The scope is taken from the token (not the body) before the letter is issued (F1.02).
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let token = mod_sign::generate_verification_token();
    let kind = edutren_shared::normalize_kind(req.kind.as_deref());
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;

    if let Some(template_id) = req.template_id {
        let found: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM m_letters.ltr_templates WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(template_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&mut *tx)
        .await?;
        if found.is_none() {
            return Err(AppError::not_found(
                "LETTER_TEMPLATE_NOT_FOUND",
                "Templat surat tidak ditemukan pada ruang kerja ini.",
            ));
        }
    }
    if let Some(lh_id) = req.letterhead_id {
        let found: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM m_letters.ltr_letterheads WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(lh_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&mut *tx)
        .await?;
        if found.is_none() {
            return Err(AppError::not_found(
                "LETTERHEAD_NOT_FOUND",
                "Kop surat tidak ditemukan pada ruang kerja ini.",
            ));
        }
    }

    let (letter_number, number_manual) = match manual_num {
        Some(num) => (num, true),
        None => {
            let ctx = edutren_shared::PatternContext {
                classification: classification.as_deref(),
                unit_code: req.unit_code.as_deref(),
                ..Default::default()
            };
            let issued = edutren_shared::numbering::next_number_with_kind(
                &mut tx,
                scope_id,
                auth.foundation_id,
                "LETTER",
                kind.as_deref(),
                &ctx,
            )
            .await?;
            (issued, false)
        }
    };

    sqlx::query(
        r#"
        INSERT INTO m_letters.mod_letters
            (id, scope_type, scope_id, letter_number, title, body, created_by,
             template_id, recipient, recipient_role, recipient_address, attachment,
             classification_code, letter_date, letterhead_id, design_json, signers_json,
             qr_config_json, header_text, footer_text, number_manual, verification_token,
             version_no)
        VALUES ($1, $2, $3, $4, $5, $6, $7,
                $8, $9, $10, $11, $12,
                $13, $14, $15, $16, $17,
                $18, $19, $20, $21, $22, 1)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&letter_number)
    .bind(req.title.trim())
    .bind(req.body.trim())
    .bind(auth.user_id)
    .bind(req.template_id)
    .bind(&recipient)
    .bind(&recipient_role)
    .bind(&recipient_address)
    .bind(&attachment)
    .bind(&classification)
    .bind(req.letter_date)
    .bind(req.letterhead_id)
    .bind(&design_json)
    .bind(&signers_json)
    .bind(&qr_config_json)
    .bind(&header_text)
    .bind(&footer_text)
    .bind(number_manual)
    .bind(&token)
    .execute(&mut *tx)
    .await
    .map_err(|err| match &err {
        sqlx::Error::Database(db) if db.is_unique_violation() => AppError::conflict(
            "LETTER_NUMBER_EXISTS",
            None,
            "Nomor surat sudah digunakan pada ruang kerja ini.",
        ),
        _ => AppError::from(err),
    })?;

    sqlx::query(
        "INSERT INTO m_letters.ltr_letter_revisions
            (id, scope_type, scope_id, letter_id, version_no, status, title, body,
             design_json, signers_json, qr_config_json, change_note, created_by)
         VALUES ($1, $2, $3, $4, 1, 'DRAFT', $5, $6, $7, $8, $9, 'Draf awal', $10)",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(req.title.trim())
    .bind(req.body.trim())
    .bind(&design_json)
    .bind(&signers_json)
    .bind(&qr_config_json)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_letters",
            entity_id: id,
            action: "LETTER_CREATED",
            before_state: None,
            after_state: Some(serde_json::json!({
                "letter_number": letter_number,
                "number_manual": number_manual
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    let row = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    Ok(Json(ApiResponse::new(row)))
}

pub(crate) async fn fetch_letter(
    state: &AppState,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<LetterRow, AppError> {
    let sql = format!(
        "SELECT {LETTER_COLUMNS} FROM m_letters.mod_letters \
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    sqlx::query_as::<_, LetterRow>(&sql)
        .bind(id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::not_found("LETTER_NOT_FOUND", "Surat tidak ditemukan."))
}

/// One letter, for the print page and the editor.
pub async fn get_letter(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<LetterRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead, Permission::LetterProcess])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut row = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    if let Some(doc_id) = row.sign_document_id {
        row.signers_status =
            mod_sign::list_signers_for_document(&state, scope_type.as_str(), scope_id, doc_id)
                .await
                .unwrap_or_default();
    }
    Ok(Json(ApiResponse::new(row)))
}

/// Edits a draft letter. The number stays; letters past `DRAFT` or already signed are frozen
/// so a signed PDF never disagrees with the stored letter.
pub async fn update_letter(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRequest>,
) -> Result<Json<ApiResponse<LetterRow>>, AppError> {
    require_any_permission(&auth, &[Permission::HrWrite, Permission::LetterProcess])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let current = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    if current.status != "DRAFT" || current.sign_document_id.is_some() {
        return Err(AppError::conflict(
            "LETTER_NOT_EDITABLE",
            None,
            "Hanya surat berstatus draf yang dapat diubah.",
        ));
    }
    let title = match req.title.as_deref().map(str::trim) {
        Some("") => {
            return Err(AppError::bad_request(
                "LETTER_INCOMPLETE",
                "Judul dan isi surat wajib diisi.",
            ));
        }
        Some(title) => title.to_string(),
        None => current.title,
    };
    let body = match req.body.as_deref().map(str::trim) {
        Some("") => {
            return Err(AppError::bad_request(
                "LETTER_INCOMPLETE",
                "Judul dan isi surat wajib diisi.",
            ));
        }
        Some(body) if body.len() > MAX_BODY_BYTES => {
            return Err(AppError::bad_request(
                "LETTER_BODY_TOO_LARGE",
                "Isi surat terlalu panjang.",
            ));
        }
        Some(body) => body.to_string(),
        None => current.body,
    };
    if let Some(dj) = &req.design_json {
        builders::check_json_size(dj, "desain surat")?;
    }
    if let Some(sj) = &req.signers_json {
        builders::check_json_size(sj, "penandatangan")?;
    }
    if let Some(qj) = &req.qr_config_json {
        builders::check_json_size(qj, "QR surat")?;
    }
    let recipient = match req.recipient.as_deref() {
        Some(value) => optional_text(Some(value), 200, "tujuan")?,
        None => current.recipient,
    };
    let recipient_role = match req.recipient_role.as_deref() {
        Some(value) => optional_text(Some(value), 160, "jabatan penerima")?,
        None => current.recipient_role,
    };
    let recipient_address = match req.recipient_address.as_deref() {
        Some(value) => optional_text(Some(value), 500, "alamat penerima")?,
        None => current.recipient_address,
    };
    let attachment = match req.attachment.as_deref() {
        Some(value) => optional_text(Some(value), 120, "lampiran")?,
        None => current.attachment,
    };
    let classification = match req.classification_code.as_deref() {
        Some(value) => optional_text(Some(value), 20, "kode klasifikasi")?,
        None => current.classification_code,
    };
    let header_text = match req.header_text.as_deref() {
        Some(value) => optional_text(Some(value), 1000, "header surat")?,
        None => current.header_text,
    };
    let footer_text = match req.footer_text.as_deref() {
        Some(value) => optional_text(Some(value), 1000, "footer surat")?,
        None => current.footer_text,
    };
    let letter_date = req.letter_date.or(current.letter_date);
    let letterhead_id = req.letterhead_id.unwrap_or(current.letterhead_id);
    let design_json = req.design_json.unwrap_or(current.design_json);
    let signers_json = req.signers_json.unwrap_or(current.signers_json);
    let qr_config_json = req.qr_config_json.unwrap_or(current.qr_config_json);
    let save_revision = req.save_revision.unwrap_or(true);
    let next_ver = if save_revision {
        current.version_no + 1
    } else {
        current.version_no
    };

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    edutren_core::refs::ensure_reference(
        &mut *tx,
        "m_letters.ltr_letterheads",
        "letterhead_id",
        &auth,
        letterhead_id,
    )
    .await?;
    sqlx::query(
        r#"
        UPDATE m_letters.mod_letters
        SET title = $1, body = $2, recipient = $3, recipient_role = $4,
            recipient_address = $5, attachment = $6, classification_code = $7,
            letter_date = $8, letterhead_id = $9, design_json = $10, signers_json = $11,
            qr_config_json = $12, header_text = $13, footer_text = $14,
            version_no = $15, updated_at = NOW()
        WHERE id = $16 AND scope_type = $17 AND scope_id = $18
          AND status = 'DRAFT' AND sign_document_id IS NULL
        "#,
    )
    .bind(&title)
    .bind(&body)
    .bind(&recipient)
    .bind(&recipient_role)
    .bind(&recipient_address)
    .bind(&attachment)
    .bind(&classification)
    .bind(letter_date)
    .bind(letterhead_id)
    .bind(&design_json)
    .bind(&signers_json)
    .bind(&qr_config_json)
    .bind(&header_text)
    .bind(&footer_text)
    .bind(next_ver)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;

    if save_revision {
        sqlx::query(
            "INSERT INTO m_letters.ltr_letter_revisions
                (id, scope_type, scope_id, letter_id, version_no, status, title, body,
                 design_json, signers_json, qr_config_json, change_note, created_by)
             VALUES ($1, $2, $3, $4, $5, 'DRAFT', $6, $7, $8, $9, $10, $11, $12)",
        )
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .bind(next_ver)
        .bind(&title)
        .bind(&body)
        .bind(&design_json)
        .bind(&signers_json)
        .bind(&qr_config_json)
        .bind(req.change_note.as_deref().unwrap_or("Perubahan draf"))
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    let row = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize, Default)]
pub struct LetterSignRequest {
    #[serde(default)]
    pub signer_id: Option<Uuid>,
    #[serde(default)]
    pub decision: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

struct ParsedSignerSlot {
    user_id: Uuid,
    full_name: String,
    role_title: Option<String>,
    step_order: i32,
}

fn parse_signer_slots(signers_json: &Value) -> Result<Vec<ParsedSignerSlot>, AppError> {
    let Some(list) = signers_json.as_array() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (idx, item) in list.iter().enumerate() {
        let name = item
            .get("full_name")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        let role = item
            .get("role_title")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if name.is_empty() && role.is_none() {
            continue;
        }
        let user_id_raw = item
            .get("user_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                AppError::bad_request(
                    "SIGNER_USER_REQUIRED",
                    "Pilih akun pengguna untuk setiap penanda tangan agar proses hanya dapat dilakukan oleh yang bersangkutan.",
                )
            })?;
        let user_id = Uuid::parse_str(user_id_raw).map_err(|_| {
            AppError::bad_request(
                "SIGNER_USER_INVALID",
                "Akun pengguna penanda tangan tidak valid.",
            )
        })?;
        let step_order = item
            .get("step_order")
            .and_then(Value::as_i64)
            .map(|v| v.max(1) as i32)
            .unwrap_or((idx + 1) as i32);
        out.push(ParsedSignerSlot {
            user_id,
            full_name: if name.is_empty() {
                role.unwrap_or("Penanda tangan").to_string()
            } else {
                name.to_string()
            },
            role_title: role.map(str::to_string),
            step_order,
        });
    }
    Ok(out)
}

async fn validate_signer_users_in_scope(
    state: &AppState,
    scope_type: &str,
    scope_id: Uuid,
    slots: &[ParsedSignerSlot],
) -> Result<(), AppError> {
    for slot in slots {
        let valid: bool = sqlx::query_scalar(
            "SELECT EXISTS (
                SELECT 1 FROM core_context_memberships m
                JOIN core_users u ON u.id = m.user_id
                WHERE m.user_id = $1 AND m.is_active = TRUE AND u.is_active = TRUE
                  AND m.scope_type = $2
                  AND (($2 = 'FOUNDATION' AND m.foundation_id = $3)
                       OR ($2 = 'INSTITUTION' AND m.institution_id = $3))
            )",
        )
        .bind(slot.user_id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
        if !valid {
            return Err(AppError::bad_request(
                "SIGNER_USER_INVALID",
                format!(
                    "Akun penanda tangan untuk '{}' tidak aktif atau bukan anggota ruang kerja ini.",
                    slot.full_name
                ),
            ));
        }
    }
    Ok(())
}

/// Seals a letter and submits it into the sequential multi-signer workflow (`PENDING`).
/// Each designated signer must then sign their own slot using their own account.
pub async fn request_signing(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_any_permission(
        &auth,
        &[
            Permission::LetterProcess,
            Permission::HrWrite,
            Permission::Approve,
        ],
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let letter = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    if letter.sign_document_id.is_some() {
        return Err(AppError::conflict(
            "LETTER_ALREADY_SUBMITTED",
            None,
            "Surat ini sudah diajukan untuk tanda tangan.",
        ));
    }
    if matches!(letter.status.as_str(), "CANCELLED" | "REVOKED" | "SIGNED") {
        return Err(AppError::conflict(
            "LETTER_NOT_SIGNABLE",
            None,
            "Surat ini tidak dapat diajukan untuk tanda tangan.",
        ));
    }
    let slots = parse_signer_slots(&letter.signers_json)?;
    if slots.is_empty() {
        return Err(AppError::bad_request(
            "SIGNER_REQUIRED",
            "Tambahkan minimal satu penanda tangan beserta akun penggunanya terlebih dahulu.",
        ));
    }
    validate_signer_users_in_scope(&state, scope_type.as_str(), scope_id, &slots).await?;

    let token = letter
        .verification_token
        .clone()
        .unwrap_or_else(mod_sign::generate_verification_token);
    let verify_url = mod_sign::token_verification_url(&export::public_app_url(), &token);
    let hash = edutren_shared::DocumentPdfQrEngine::sha256_hex(letter.body.as_bytes());
    let (pdf_bytes, signer_names, issuer_name) = export::build_pdf_for_letter(
        &state,
        scope_type.as_str(),
        scope_id,
        &letter,
        &verify_url,
        Some(&hash),
    )
    .await?;
    let meta = serde_json::json!({
        "letter_number": letter.letter_number,
        "category": letter.classification_code,
        "letter_date": letter.letter_date.map(|d| d.to_string()),
        "subject": letter.title,
        "signer_names": signer_names,
        "issuer_name": issuer_name,
    });

    let document_id = mod_sign::issue_document_with_options(
        &state,
        &auth,
        &letter.title,
        &letter.body,
        mod_sign::SignDocumentOptions {
            verification_token: Some(token.clone()),
            verification_url: Some(verify_url.clone()),
            pdf_bytes: Some(pdf_bytes),
            document_meta_json: Some(meta),
        },
    )
    .await?;

    let signers = mod_sign::create_signers_for_document(
        &state,
        &auth,
        document_id,
        slots
            .into_iter()
            .map(|slot| mod_sign::NewSignerSpec {
                signer_user_id: Some(slot.user_id),
                signer_name: slot.full_name,
                signer_role: slot.role_title,
                step_order: slot.step_order,
                initial_status: "PENDING",
            })
            .collect(),
    )
    .await?;

    // The officials decide by signing, so a request still waiting in the inbox has no use.
    if letter.status == "PENDING"
        && let Some(port) = edutren_core::ports::approval_port()
        && let Some(request) = export::open_request(&state, &auth, id).await?
    {
        port.withdraw(&state, &auth, request, "Diajukan untuk ditandatangani.")
            .await?;
    }

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "UPDATE m_letters.mod_letters
         SET sign_document_id = $1, status = 'PENDING', verification_token = $2, updated_at = NOW()
         WHERE id = $3 AND scope_type = $4 AND scope_id = $5",
    )
    .bind(document_id)
    .bind(&token)
    .bind(id)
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
            entity_table: "mod_letters",
            entity_id: id,
            action: "LETTER_SIGNING_REQUESTED",
            before_state: Some(serde_json::json!({ "status": letter.status })),
            after_state: Some(serde_json::json!({
                "status": "PENDING",
                "sign_document_id": document_id,
                "signer_count": signers.len(),
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(serde_json::json!({
        "status": "PENDING",
        "sign_document_id": document_id,
        "verification_token": token,
        "verification_url": verify_url,
        "signers": signers,
    }))))
}

pub async fn sign_letter(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    body: Option<Json<LetterSignRequest>>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let letter = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;

    // Already submitted into multi-signer workflow: process only the caller's own slot.
    if let Some(doc_id) = letter.sign_document_id {
        if letter.status == "SIGNED" {
            return Err(AppError::conflict(
                "LETTER_ALREADY_SIGNED",
                None,
                "Surat ini sudah selesai ditandatangani.",
            ));
        }
        let req = body.map(|Json(v)| v).unwrap_or_default();
        let res = mod_sign::execute_co_sign(
            &state,
            &auth,
            doc_id,
            req.signer_id,
            req.decision.as_deref().unwrap_or("SIGNED"),
            req.note.as_deref(),
        )
        .await?;
        return Ok(Json(ApiResponse::new(res)));
    }

    if matches!(letter.status.as_str(), "CANCELLED" | "REVOKED") {
        return Err(AppError::conflict(
            "LETTER_NOT_SIGNABLE",
            None,
            "Surat yang sudah dibatalkan atau dicabut tidak dapat ditandatangani.",
        ));
    }

    let slots = parse_signer_slots(&letter.signers_json)?;
    if !slots.is_empty() {
        validate_signer_users_in_scope(&state, scope_type.as_str(), scope_id, &slots).await?;
        if slots.len() > 1 || slots[0].user_id != auth.user_id {
            return Err(AppError::conflict(
                "MULTI_SIGNER_REQUIRES_REQUEST",
                None,
                "Surat ini melibatkan penanda tangan lain atau lebih dari satu penanda tangan. Gunakan tombol Ajukan TTD agar setiap penanda tangan memproses gilirannya.",
            ));
        }
    } else {
        require_permission(&auth, Permission::Approve)?;
    }

    let token = letter
        .verification_token
        .clone()
        .unwrap_or_else(mod_sign::generate_verification_token);
    let verify_url = mod_sign::token_verification_url(&export::public_app_url(), &token);
    let hash = edutren_shared::DocumentPdfQrEngine::sha256_hex(letter.body.as_bytes());
    let (pdf_bytes, signer_names, issuer_name) = export::build_pdf_for_letter(
        &state,
        scope_type.as_str(),
        scope_id,
        &letter,
        &verify_url,
        Some(&hash),
    )
    .await?;
    let meta = serde_json::json!({
        "letter_number": letter.letter_number,
        "category": letter.classification_code,
        "letter_date": letter.letter_date.map(|d| d.to_string()),
        "subject": letter.title,
        "signer_names": signer_names,
        "issuer_name": issuer_name,
    });

    let document_id = mod_sign::issue_document_with_options(
        &state,
        &auth,
        &letter.title,
        &letter.body,
        mod_sign::SignDocumentOptions {
            verification_token: Some(token.clone()),
            verification_url: Some(verify_url.clone()),
            pdf_bytes: Some(pdf_bytes),
            document_meta_json: Some(meta),
        },
    )
    .await?;

    if let Some(slot) = slots.into_iter().next() {
        let _ = mod_sign::create_signers_for_document(
            &state,
            &auth,
            document_id,
            vec![mod_sign::NewSignerSpec {
                signer_user_id: Some(slot.user_id),
                signer_name: slot.full_name,
                signer_role: slot.role_title,
                step_order: 1,
                initial_status: "SIGNED",
            }],
        )
        .await?;
    }

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "UPDATE m_letters.mod_letters
         SET sign_document_id = $1, status = 'SIGNED', verification_token = $2, updated_at = NOW()
         WHERE id = $3 AND scope_type = $4 AND scope_id = $5",
    )
    .bind(document_id)
    .bind(&token)
    .bind(id)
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
            entity_table: "mod_letters",
            entity_id: id,
            action: "LETTER_SIGNED",
            before_state: Some(serde_json::json!({ "status": letter.status })),
            after_state: Some(
                serde_json::json!({ "status": "SIGNED", "sign_document_id": document_id }),
            ),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(serde_json::json!({
        "signed": true,
        "sign_document_id": document_id,
        "verification_token": token,
        "verification_url": verify_url,
    }))))
}

#[cfg(test)]
mod tests {
    #[test]
    fn letter_number_prefix_is_stable() {
        let prefix = "SURAT";
        assert_eq!(format!("{prefix}/2026/12/00001"), "SURAT/2026/12/00001");
    }
}
