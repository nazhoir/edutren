//! ACT-14: letter templates, letter requests, incoming letters, and dispositions.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{Datelike, NaiveDate};
use edutren_core::refs::ensure_reference;
use edutren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    people,
    permissions::{Permission, auth_grants, require_any_permission},
    state::AppState,
};
use edutren_shared::numbering::ROMAN;
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct TemplateRow {
    pub id: Uuid,
    pub name: String,
    pub category: String,
    pub description: Option<String>,
    pub classification_code: String,
    pub body: String,
    pub signer_role: String,
    pub requestable: bool,
    pub requires_approval: bool,
    pub status: String,
    pub is_favorite: bool,
    pub is_default: bool,
    pub access_role: Option<String>,
    pub letterhead_id: Option<Uuid>,
    pub number_kind: Option<String>,
    pub design_json: serde_json::Value,
    pub signers_json: serde_json::Value,
    pub qr_config_json: serde_json::Value,
    pub header_text: Option<String>,
    pub footer_text: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTemplateRequest {
    pub name: String,
    pub category: String,
    #[serde(default)]
    pub description: Option<String>,
    pub classification_code: String,
    pub body: String,
    pub signer_role: String,
    pub requestable: Option<bool>,
    pub requires_approval: Option<bool>,
    #[serde(default)]
    pub is_favorite: Option<bool>,
    #[serde(default)]
    pub is_default: Option<bool>,
    #[serde(default)]
    pub access_role: Option<String>,
    #[serde(default)]
    pub letterhead_id: Option<Uuid>,
    #[serde(default)]
    pub number_kind: Option<String>,
    #[serde(default)]
    pub design_json: Option<serde_json::Value>,
    #[serde(default)]
    pub signers_json: Option<serde_json::Value>,
    #[serde(default)]
    pub qr_config_json: Option<serde_json::Value>,
    #[serde(default)]
    pub header_text: Option<String>,
    #[serde(default)]
    pub footer_text: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct RequestRow {
    pub id: Uuid,
    pub request_number: Option<String>,
    pub template_id: Uuid,
    pub requester_kind: String,
    pub requester_user_id: Option<Uuid>,
    pub requester_name: String,
    pub purpose: String,
    pub needed_by: Option<NaiveDate>,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    /// The student the letter is about.
    pub student_id: Option<Uuid>,
    pub note: Option<String>,
    /// What the office answered.
    pub reply: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateLetterRequest {
    pub template_id: Uuid,
    pub requester_kind: String,
    #[serde(default)]
    pub requester_user_id: Option<Uuid>,
    #[serde(default)]
    pub requester_name: Option<String>,
    #[serde(default)]
    pub student_id: Option<Uuid>,
    pub purpose: String,
    #[serde(default)]
    pub needed_by: Option<NaiveDate>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct IncomingRow {
    pub id: Uuid,
    pub agenda_number: Option<String>,
    pub received_on: NaiveDate,
    pub letter_number: String,
    pub letter_date: Option<NaiveDate>,
    pub sender: String,
    pub subject: String,
    pub nature: String,
    pub attachment_key: Option<String>,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct InlineDispositionInput {
    pub to_employee_id: Uuid,
    pub instruction: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub due_on: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct CreateIncomingRequest {
    #[serde(default)]
    pub agenda_number: Option<String>,
    pub received_on: NaiveDate,
    pub letter_number: String,
    #[serde(default)]
    pub letter_date: Option<NaiveDate>,
    pub sender: String,
    pub subject: String,
    #[serde(default)]
    pub nature: Option<String>,
    #[serde(default)]
    pub attachment_key: Option<String>,
    #[serde(default)]
    pub needs_disposition: Option<bool>,
    #[serde(default)]
    pub disposition: Option<InlineDispositionInput>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct DispositionRow {
    pub id: Uuid,
    pub incoming_id: Uuid,
    pub to_employee_id: Uuid,
    pub instruction: String,
    pub note: Option<String>,
    pub due_on: Option<NaiveDate>,
    pub status: String,
    pub response: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateDispositionRequest {
    pub incoming_id: Uuid,
    pub to_employee_id: Uuid,
    pub instruction: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub due_on: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct DispositionStatusRequest {
    pub status: String,
    #[serde(default)]
    pub response: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/templates", get(list_templates).post(create_template))
        .route("/requests", get(list_requests).post(create_request))
        .route("/incoming", get(list_incoming).post(create_incoming))
        .route(
            "/dispositions",
            get(list_dispositions).post(create_disposition),
        )
        .route(
            "/dispositions/{id}/status",
            post(transition_disposition_status),
        )
}

async fn list_templates(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<TemplateRow>>>, AppError> {
    // Requesters (self-service) need the template list to request letters; letter processors
    // and HR see it to manage it. Being logged in is not enough.
    require_any_permission(
        &auth,
        &[
            Permission::LetterProcess,
            Permission::HrRead,
            Permission::SelfService,
        ],
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, TemplateRow>(
        "SELECT id, name, category, description, classification_code, body, signer_role,
                requestable, requires_approval, status, is_favorite, is_default, access_role,
                letterhead_id, number_kind,
                COALESCE(design_json, '{}'::jsonb) AS design_json,
                COALESCE(signers_json, '[]'::jsonb) AS signers_json,
                COALESCE(qr_config_json, '{}'::jsonb) AS qr_config_json,
                header_text, footer_text
         FROM m_letters.ltr_templates
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY is_default DESC, is_favorite DESC, name",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateTemplateRequest>,
) -> Result<Json<ApiResponse<TemplateRow>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let category = crate::builders::validate_category(&req.category)?;
    if req.name.trim().is_empty() || req.body.trim().is_empty() {
        return Err(AppError::bad_request(
            "LETTER_TEMPLATE_INCOMPLETE",
            "Nama dan isi templat wajib diisi.",
        ));
    }
    let design_json = req.design_json.unwrap_or_else(|| serde_json::json!({}));
    let signers_json = req.signers_json.unwrap_or_else(|| serde_json::json!([]));
    let qr_config_json = req.qr_config_json.unwrap_or_else(|| serde_json::json!({}));
    crate::builders::check_json_size(&design_json, "desain templat")?;
    crate::builders::check_json_size(&signers_json, "penandatangan templat")?;
    crate::builders::check_json_size(&qr_config_json, "QR templat")?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let is_default = req.is_default.unwrap_or(false);
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "m_letters.ltr_letterheads",
        "letterhead_id",
        &auth,
        req.letterhead_id,
    )
    .await?;
    if is_default {
        sqlx::query(
            "UPDATE m_letters.ltr_templates SET is_default = FALSE
             WHERE scope_type = $1 AND scope_id = $2 AND is_default = TRUE",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    }
    let row = sqlx::query_as::<_, TemplateRow>(
        "INSERT INTO m_letters.ltr_templates
            (id, scope_type, scope_id, name, category, description, classification_code, body,
             signer_role, requestable, requires_approval, is_favorite, is_default, access_role,
             letterhead_id, number_kind, design_json, signers_json, qr_config_json,
             header_text, footer_text)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8,
                 $9, $10, $11, $12, $13, $14,
                 $15, $16, $17, $18, $19,
                 $20, $21)
         RETURNING id, name, category, description, classification_code, body, signer_role,
                   requestable, requires_approval, status, is_favorite, is_default, access_role,
                   letterhead_id, number_kind,
                   COALESCE(design_json, '{}'::jsonb) AS design_json,
                   COALESCE(signers_json, '[]'::jsonb) AS signers_json,
                   COALESCE(qr_config_json, '{}'::jsonb) AS qr_config_json,
                   header_text, footer_text",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(&category)
    .bind(req.description.as_deref())
    .bind(req.classification_code.trim())
    .bind(req.body.trim())
    .bind(req.signer_role.trim())
    .bind(req.requestable.unwrap_or(false))
    .bind(req.requires_approval.unwrap_or(true))
    .bind(req.is_favorite.unwrap_or(false))
    .bind(is_default)
    .bind(req.access_role.as_deref())
    .bind(req.letterhead_id)
    .bind(
        req.number_kind
            .as_deref()
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty()),
    )
    .bind(&design_json)
    .bind(&signers_json)
    .bind(&qr_config_json)
    .bind(req.header_text.as_deref())
    .bind(req.footer_text.as_deref())
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ltr_templates",
            entity_id: id,
            action: "LETTER_TEMPLATE_CREATED",
            before_state: None,
            after_state: Some(serde_json::json!({ "name": row.name, "category": row.category })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_requests(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<RequestRow>>, AppError> {
    // Letter processors and HR see all requests; self-service requesters only see their
    // own. Previously every staff account could read every requester's name and purpose.
    require_any_permission(
        &auth,
        &[
            Permission::LetterProcess,
            Permission::HrRead,
            Permission::SelfService,
        ],
    )?;
    let see_all = auth.is_superadmin
        || edutren_core::permissions::auth_grants(&auth, Permission::LetterProcess)
        || edutren_core::permissions::auth_grants(&auth, Permission::HrRead);
    let own_user: Option<Uuid> = (!see_all).then_some(auth.user_id);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, RequestRow>(
        "SELECT id, request_number, template_id, requester_kind, requester_user_id, requester_name,
                purpose, needed_by, status, created_at, student_id, note, reply
         FROM m_letters.ltr_requests
         WHERE scope_type = $1 AND scope_id = $2
         AND ($5::uuid IS NULL OR requester_user_id = $5)
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_letters.ltr_requests WHERE id = $3 AND scope_type = $1 AND scope_id = $2))
        ORDER BY created_at DESC, id DESC LIMIT $4",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .bind(own_user)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

async fn create_request(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateLetterRequest>,
) -> Result<Json<ApiResponse<RequestRow>>, AppError> {
    require_any_permission(
        &auth,
        &[
            Permission::LetterProcess,
            Permission::HrWrite,
            Permission::SelfService,
        ],
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let can_pick_other = auth.is_superadmin
        || auth_grants(&auth, Permission::LetterProcess)
        || auth_grants(&auth, Permission::HrWrite);
    let requester_user_id = if can_pick_other {
        req.requester_user_id.unwrap_or(auth.user_id)
    } else {
        auth.user_id
    };
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "m_letters.ltr_templates",
        "template_id",
        &auth,
        Some(req.template_id),
    )
    .await?;
    ensure_reference(&mut *tx, "students", "student_id", &auth, req.student_id).await?;
    // Resolve requester_name from the single core_users table when omitted.
    let user_name: Option<String> = sqlx::query_scalar(
        "SELECT u.full_name
         FROM core_context_memberships m
         JOIN core_users u ON u.id = m.user_id
         WHERE u.id = $1 AND m.is_active = TRUE AND u.is_active = TRUE
           AND m.scope_type = $2
           AND (($2 = 'FOUNDATION' AND m.foundation_id = $3)
                OR ($2 = 'INSTITUTION' AND m.institution_id = $3))
         LIMIT 1",
    )
    .bind(requester_user_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(resolved_user_name) = user_name else {
        return Err(AppError::bad_request(
            "REQUESTER_USER_INVALID",
            "Akun pemohon tidak aktif atau bukan anggota ruang kerja ini.",
        ));
    };
    let requester_name = req
        .requester_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or(resolved_user_name);
    let id = Uuid::now_v7();
    let row = sqlx::query_as::<_, RequestRow>(
        "INSERT INTO m_letters.ltr_requests
            (id, scope_type, scope_id, template_id, requester_kind, requester_name,
             requester_user_id, student_id, purpose, needed_by, note, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'SUBMITTED')
         RETURNING id, request_number, template_id, requester_kind, requester_user_id,
                   requester_name, purpose, needed_by, status, created_at, student_id, note, reply",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.template_id)
    .bind(req.requester_kind.trim().to_ascii_uppercase())
    .bind(&requester_name)
    .bind(requester_user_id)
    .bind(req.student_id)
    .bind(req.purpose.trim())
    .bind(req.needed_by)
    .bind(req.note.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_incoming(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<IncomingRow>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, IncomingRow>(
        "SELECT id, agenda_number, received_on, letter_number, letter_date, sender,
                subject, nature, attachment_key, status
         FROM m_letters.ltr_incoming
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (received_on, id) < (SELECT received_on, id FROM m_letters.ltr_incoming WHERE id = $3))
        ORDER BY received_on DESC, id DESC LIMIT $4",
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

const VALID_INSTRUCTIONS: &[&str] = &[
    "TINDAK_LANJUTI",
    "PELAJARI",
    "HADIRI",
    "ARSIPKAN",
    "SIAPKAN_JAWABAN",
];

fn normalize_instruction(raw: &str) -> Result<String, AppError> {
    let val = raw.trim().to_ascii_uppercase();
    if !VALID_INSTRUCTIONS.contains(&val.as_str()) {
        return Err(AppError::bad_request(
            "INVALID_INSTRUCTION",
            "Instruksi disposisi tidak dikenal.",
        ));
    }
    Ok(val)
}

/// The next place in the agenda of incoming letters: `012/SM/XII/2026`, counted per year.
async fn next_agenda_number(
    conn: &mut PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    received_on: NaiveDate,
) -> Result<String, AppError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("agenda:{scope_id}"))
        .execute(&mut *conn)
        .await?;
    let last: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(substring(agenda_number FROM $1)::bigint), 0)
         FROM m_letters.ltr_incoming WHERE scope_type = $2 AND scope_id = $3",
    )
    .bind(format!("^([0-9]{{1,9}})/SM/[IVX]+/{}$", received_on.year()))
    .bind(scope_type)
    .bind(scope_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(format!(
        "{:03}/SM/{}/{}",
        last + 1,
        ROMAN[received_on.month0() as usize],
        received_on.year()
    ))
}

async fn create_incoming(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateIncomingRequest>,
) -> Result<Json<ApiResponse<IncomingRow>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let wants_disp = req.needs_disposition.unwrap_or(false) || req.disposition.is_some();
    let inline_disp = if wants_disp {
        let d = req.disposition.as_ref().ok_or_else(|| {
            AppError::bad_request(
                "DISPOSITION_INCOMPLETE",
                "Lengkapi tujuan pegawai dan instruksi disposisi.",
            )
        })?;
        let instruction = normalize_instruction(&d.instruction)?;
        Some((d.to_employee_id, instruction, d.note.as_deref(), d.due_on))
    } else {
        None
    };

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let initial_status = if inline_disp.is_some() {
        "DISPOSED"
    } else {
        "NEW"
    };
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let agenda_number = match req.agenda_number.as_deref().map(str::trim) {
        None | Some("") => {
            next_agenda_number(&mut tx, scope_type.as_str(), scope_id, req.received_on).await?
        }
        Some(typed) => typed.to_string(),
    };
    let row = sqlx::query_as::<_, IncomingRow>(
        "INSERT INTO m_letters.ltr_incoming
            (id, scope_type, scope_id, agenda_number, received_on, letter_number,
             letter_date, sender, subject, nature, attachment_key, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         RETURNING id, agenda_number, received_on, letter_number, letter_date, sender,
                   subject, nature, attachment_key, status",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(agenda_number)
    .bind(req.received_on)
    .bind(req.letter_number.trim())
    .bind(req.letter_date)
    .bind(req.sender.trim())
    .bind(req.subject.trim())
    .bind(
        req.nature
            .unwrap_or_else(|| "BIASA".into())
            .to_ascii_uppercase(),
    )
    .bind(
        req.attachment_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(initial_status)
    .fetch_one(&mut *tx)
    .await?;

    if let Some((to_emp, instruction, note, due_on)) = inline_disp {
        let emp_ok = people::employee_in_scope(&mut *tx, scope_type, scope_id, to_emp).await?;
        if !emp_ok {
            return Err(AppError::bad_request(
                "EMPLOYEE_NOT_FOUND",
                "Pegawai penerima disposisi tidak ditemukan pada ruang kerja ini.",
            ));
        }
        let disp_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO m_letters.ltr_dispositions
                (id, scope_type, scope_id, incoming_id, to_employee_id, instruction, note, due_on, status)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'SENT')",
        )
        .bind(disp_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .bind(to_emp)
        .bind(&instruction)
        .bind(note.map(str::trim).filter(|s| !s.is_empty()))
        .bind(due_on)
        .execute(&mut *tx)
        .await?;
        AuditRecorder::record(
            &mut tx,
            AuditEntry {
                actor_user_id: Some(auth.user_id),
                foundation_id: auth.foundation_id,
                institution_id: auth.institution_id,
                entity_table: "ltr_dispositions",
                entity_id: disp_id,
                action: "DISPOSITION_CREATED",
                before_state: None,
                after_state: Some(serde_json::json!({
                    "incoming_id": id,
                    "to_employee_id": to_emp,
                    "instruction": instruction,
                    "status": "SENT",
                })),
                ip_address: auth.client_ip.as_deref(),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_dispositions(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<DispositionRow>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, DispositionRow>(
        "SELECT id, incoming_id, to_employee_id, instruction, note, due_on, status, response
         FROM m_letters.ltr_dispositions
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_letters.ltr_dispositions WHERE id = $3))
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

async fn create_disposition(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateDispositionRequest>,
) -> Result<Json<ApiResponse<DispositionRow>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::Approve])?;
    let instruction = normalize_instruction(&req.instruction)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let incoming_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_letters.ltr_incoming WHERE id = $1 AND scope_type = $2 AND scope_id = $3)",
    )
    .bind(req.incoming_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    if !incoming_ok {
        return Err(AppError::not_found(
            "INCOMING_LETTER_NOT_FOUND",
            "Surat masuk tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let emp_ok =
        people::employee_in_scope(&mut *tx, scope_type, scope_id, req.to_employee_id).await?;
    if !emp_ok {
        return Err(AppError::bad_request(
            "EMPLOYEE_NOT_FOUND",
            "Pegawai penerima disposisi tidak ditemukan pada ruang kerja ini.",
        ));
    }
    // System always initializes new dispositions as SENT.
    let row = sqlx::query_as::<_, DispositionRow>(
        "INSERT INTO m_letters.ltr_dispositions
            (id, scope_type, scope_id, incoming_id, to_employee_id, instruction, note, due_on, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'SENT')
         RETURNING id, incoming_id, to_employee_id, instruction, note, due_on, status, response",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.incoming_id)
    .bind(req.to_employee_id)
    .bind(&instruction)
    .bind(req.note.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(req.due_on)
    .fetch_one(&mut *tx)
    .await?;
    // Move parent incoming letter from NEW -> DISPOSED automatically.
    sqlx::query(
        "UPDATE m_letters.ltr_incoming
         SET status = 'DISPOSED', updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'NEW'",
    )
    .bind(req.incoming_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// System-managed disposition workflow transitions: `SENT -> READ` and `SENT|READ -> DONE`.
async fn transition_disposition_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<DispositionStatusRequest>,
) -> Result<Json<ApiResponse<DispositionRow>>, AppError> {
    require_any_permission(
        &auth,
        &[
            Permission::LetterProcess,
            Permission::Approve,
            Permission::HrWrite,
        ],
    )?;
    let target = req.status.trim().to_ascii_uppercase();
    if !matches!(target.as_str(), "READ" | "DONE") {
        return Err(AppError::bad_request(
            "INVALID_STATUS",
            "Status disposisi hanya dapat diubah sistem ke Dibaca atau Selesai.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let current = sqlx::query_as::<_, DispositionRow>(
        "SELECT id, incoming_id, to_employee_id, instruction, note, due_on, status, response
         FROM m_letters.ltr_dispositions
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
         FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("DISPOSITION_NOT_FOUND", "Disposisi tidak ditemukan."))?;
    let allowed = matches!(
        (current.status.as_str(), target.as_str()),
        ("SENT", "READ") | ("SENT", "DONE") | ("READ", "DONE")
    );
    if !allowed {
        return Err(AppError::conflict(
            "INVALID_TRANSITION",
            None,
            format!(
                "Perubahan status disposisi dari {} ke {} tidak diizinkan.",
                current.status, target
            ),
        ));
    }
    let clean_response = req
        .response
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let updated = sqlx::query_as::<_, DispositionRow>(
        "UPDATE m_letters.ltr_dispositions
         SET status = $1,
             response = COALESCE($2, response),
             updated_at = NOW()
         WHERE id = $3 AND scope_type = $4 AND scope_id = $5
         RETURNING id, incoming_id, to_employee_id, instruction, note, due_on, status, response",
    )
    .bind(&target)
    .bind(clean_response)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;

    // Once every disposition for an incoming letter is DONE, mark the letter DONE automatically.
    if target == "DONE" {
        let pending_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM m_letters.ltr_dispositions
             WHERE incoming_id = $1 AND scope_type = $2 AND scope_id = $3 AND status <> 'DONE'",
        )
        .bind(updated.incoming_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
        if pending_count == 0 {
            sqlx::query(
                "UPDATE m_letters.ltr_incoming
                 SET status = 'DONE', updated_at = NOW()
                 WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND status <> 'ARCHIVED'",
            )
            .bind(updated.incoming_id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .execute(&mut *tx)
            .await?;
        }
    }

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ltr_dispositions",
            entity_id: id,
            action: "DISPOSITION_STATUS_CHANGED",
            before_state: Some(serde_json::json!({ "status": current.status })),
            after_state: Some(serde_json::json!({ "status": target })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(updated)))
}
