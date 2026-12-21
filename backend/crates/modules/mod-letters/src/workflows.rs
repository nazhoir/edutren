//! ACT-14: letter templates, letter requests, incoming letters, and dispositions.

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use chrono::NaiveDate;
use edutren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_any_permission, require_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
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
    pub requester_name: String,
    pub purpose: String,
    pub needed_by: Option<NaiveDate>,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateLetterRequest {
    pub template_id: Uuid,
    pub requester_kind: String,
    pub requester_name: String,
    pub student_id: Option<Uuid>,
    pub purpose: String,
    pub needed_by: Option<NaiveDate>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct IncomingRow {
    pub id: Uuid,
    pub agenda_number: Option<String>,
    pub received_on: NaiveDate,
    pub letter_number: String,
    pub sender: String,
    pub subject: String,
    pub nature: String,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateIncomingRequest {
    pub agenda_number: Option<String>,
    pub received_on: NaiveDate,
    pub letter_number: String,
    pub letter_date: Option<NaiveDate>,
    pub sender: String,
    pub subject: String,
    pub nature: Option<String>,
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
}

#[derive(Debug, Deserialize)]
pub struct CreateDispositionRequest {
    pub incoming_id: Uuid,
    pub to_employee_id: Uuid,
    pub instruction: String,
    pub note: Option<String>,
    pub due_on: Option<NaiveDate>,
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
        "SELECT id, request_number, template_id, requester_kind, requester_name,
                purpose, needed_by, status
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
    require_permission(&auth, Permission::SelfService)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, RequestRow>(
        "INSERT INTO m_letters.ltr_requests
            (id, scope_type, scope_id, template_id, requester_kind, requester_name,
             requester_user_id, student_id, purpose, needed_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         RETURNING id, request_number, template_id, requester_kind, requester_name,
                   purpose, needed_by, status",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.template_id)
    .bind(req.requester_kind.trim().to_ascii_uppercase())
    .bind(req.requester_name.trim())
    .bind(auth.user_id)
    .bind(req.student_id)
    .bind(req.purpose.trim())
    .bind(req.needed_by)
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
        "SELECT id, agenda_number, received_on, letter_number, sender, subject, nature, status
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

async fn create_incoming(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateIncomingRequest>,
) -> Result<Json<ApiResponse<IncomingRow>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, IncomingRow>(
        "INSERT INTO m_letters.ltr_incoming
            (id, scope_type, scope_id, agenda_number, received_on, letter_number,
             letter_date, sender, subject, nature)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         RETURNING id, agenda_number, received_on, letter_number, sender, subject, nature, status",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.agenda_number.as_deref())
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
    .fetch_one(&mut *tx)
    .await?;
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
        "SELECT id, incoming_id, to_employee_id, instruction, note, due_on, status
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
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, DispositionRow>(
        "INSERT INTO m_letters.ltr_dispositions
            (id, scope_type, scope_id, incoming_id, to_employee_id, instruction, note, due_on)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, incoming_id, to_employee_id, instruction, note, due_on, status",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.incoming_id)
    .bind(req.to_employee_id)
    .bind(req.instruction.trim().to_ascii_uppercase())
    .bind(req.note.as_deref())
    .bind(req.due_on)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}
