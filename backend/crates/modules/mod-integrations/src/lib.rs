//! Outside service integrations still at the planning stage: Dapodik & EMIS, WhatsApp,
//! and the AI Assistant.
//!
//! This base code already installs the module fully (module code, schema, settings
//! table, permissions, menu), but does not call outside services yet. Actions that
//! need an outside service answer `INTEGRATION_NOT_AVAILABLE` until their connector
//! is built. The plan per integration lives in `docs/modules/<code>.md`.

use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

/// Work stage of each integration.
pub const STAGE: &str = "PLANNED";

fn not_available(what: &str) -> AppError {
    AppError::service_unavailable(
        "INTEGRATION_NOT_AVAILABLE",
        format!("{what} masih dalam tahap rencana dan belum tersambung ke layanan luar."),
    )
}

async fn settings_row(
    state: &AppState,
    auth: &AuthContext,
    sql: &'static str,
) -> Result<Option<Value>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row: Option<Value> = sqlx::query_scalar(sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(row)
}

/// The workspace settings row as a list (0 or 1 rows) for the generic screen.
async fn settings_list(
    state: &AppState,
    auth: &AuthContext,
    sql: &'static str,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    Ok(Json(ApiResponse::new(
        settings_row(state, auth, sql).await?.into_iter().collect(),
    )))
}

fn status_body(label: &str, settings: Option<Value>, plan: &[&str]) -> Value {
    json!({
        "stage": STAGE,
        "label": label,
        "configured": settings.is_some(),
        "settings": settings,
        "plan": plan,
    })
}

// ---------------------------------------------------------------- Dapodik & EMIS

pub const DAPODIK_PLAN: &[&str] = &[
    "Tarik data siswa, GTK, dan rombel dari Dapodik/EMIS lewat Web Service resmi",
    "Bandingkan dengan data Edutren dan tampilkan selisih sebelum disimpan",
    "Kirim perubahan dari Edutren ke Dapodik/EMIS setelah disetujui admin",
];

#[derive(Debug, Deserialize)]
pub struct DapodikSettingsRequest {
    pub npsn: Option<String>,
    pub nsm: Option<String>,
    pub sync_students: Option<bool>,
    pub sync_employees: Option<bool>,
    pub sync_study_groups: Option<bool>,
}

fn optional(value: &Option<String>) -> Option<&str> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

fn digits_only(value: Option<&str>, code: &'static str, label: &str) -> Result<(), AppError> {
    if let Some(text) = value
        && (!text.chars().all(|c| c.is_ascii_digit()) || text.len() > 16)
    {
        return Err(AppError::bad_request(
            code,
            format!("{label} hanya berisi angka."),
        ));
    }
    Ok(())
}

pub async fn dapodik_status(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let settings = settings_row(
        &state,
        &auth,
        "SELECT to_jsonb(s) FROM m_dapodik_emis.dpd_settings s WHERE s.scope_type = $1 AND s.scope_id = $2",
    )
    .await?;
    Ok(Json(ApiResponse::new(status_body(
        "Konektor Dapodik & EMIS",
        settings,
        DAPODIK_PLAN,
    ))))
}

pub async fn list_dapodik_settings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    settings_list(
        &state,
        &auth,
        "SELECT to_jsonb(s) FROM m_dapodik_emis.dpd_settings s WHERE s.scope_type = $1 AND s.scope_id = $2",
    )
    .await
}

pub async fn save_dapodik_settings(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<DapodikSettingsRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    digits_only(optional(&req.npsn), "INVALID_NPSN", "NPSN")?;
    digits_only(optional(&req.nsm), "INVALID_NSM", "NSM")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row: Value = sqlx::query_scalar(
        r#"
        INSERT INTO m_dapodik_emis.dpd_settings
            (id, scope_type, scope_id, npsn, nsm, sync_students, sync_employees, sync_study_groups)
        VALUES ($1, $2, $3, $4, $5, COALESCE($6, TRUE), COALESCE($7, TRUE), COALESCE($8, TRUE))
        ON CONFLICT (scope_type, scope_id) DO UPDATE
        SET npsn = COALESCE(EXCLUDED.npsn, m_dapodik_emis.dpd_settings.npsn),
            nsm = COALESCE(EXCLUDED.nsm, m_dapodik_emis.dpd_settings.nsm),
            sync_students = COALESCE($6, m_dapodik_emis.dpd_settings.sync_students),
            sync_employees = COALESCE($7, m_dapodik_emis.dpd_settings.sync_employees),
            sync_study_groups = COALESCE($8, m_dapodik_emis.dpd_settings.sync_study_groups),
            updated_at = NOW()
        RETURNING to_jsonb(m_dapodik_emis.dpd_settings.*)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(optional(&req.npsn))
    .bind(optional(&req.nsm))
    .bind(req.sync_students)
    .bind(req.sync_employees)
    .bind(req.sync_study_groups)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn dapodik_sync(auth: AuthContext) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    Err(not_available("Sinkronisasi Dapodik & EMIS"))
}

// ---------------------------------------------------------------- WhatsApp

pub const WHATSAPP_PLAN: &[&str] = &[
    "Sambungkan nomor pengirim resmi lembaga lewat penyedia WhatsApp Business API",
    "Kirim kabar tagihan, presensi, izin, dan pengumuman memakai templat yang disetujui",
    "Catat status terkirim dan dibaca per pesan",
];

pub const WHATSAPP_EVENTS: &[&str] = &[
    "INVOICE_DUE",
    "INVOICE_PAID",
    "ATTENDANCE_ABSENT",
    "PERMIT_APPROVED",
    "ANNOUNCEMENT",
];

#[derive(Debug, Deserialize)]
pub struct WhatsappSettingsRequest {
    pub sender_label: Option<String>,
    pub notify_invoices: Option<bool>,
    pub notify_attendance: Option<bool>,
    pub notify_permits: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct WhatsappTemplateRequest {
    pub event: String,
    pub body: String,
}

pub async fn whatsapp_status(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let settings = settings_row(
        &state,
        &auth,
        "SELECT to_jsonb(s) FROM m_whatsapp.wa_settings s WHERE s.scope_type = $1 AND s.scope_id = $2",
    )
    .await?;
    Ok(Json(ApiResponse::new(status_body(
        "Notifikasi WhatsApp",
        settings,
        WHATSAPP_PLAN,
    ))))
}

pub async fn list_whatsapp_settings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    settings_list(
        &state,
        &auth,
        "SELECT to_jsonb(s) FROM m_whatsapp.wa_settings s WHERE s.scope_type = $1 AND s.scope_id = $2",
    )
    .await
}

pub async fn save_whatsapp_settings(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<WhatsappSettingsRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row: Value = sqlx::query_scalar(
        r#"
        INSERT INTO m_whatsapp.wa_settings
            (id, scope_type, scope_id, sender_label, notify_invoices, notify_attendance, notify_permits)
        VALUES ($1, $2, $3, $4, COALESCE($5, TRUE), COALESCE($6, FALSE), COALESCE($7, TRUE))
        ON CONFLICT (scope_type, scope_id) DO UPDATE
        SET sender_label = COALESCE(EXCLUDED.sender_label, m_whatsapp.wa_settings.sender_label),
            notify_invoices = COALESCE($5, m_whatsapp.wa_settings.notify_invoices),
            notify_attendance = COALESCE($6, m_whatsapp.wa_settings.notify_attendance),
            notify_permits = COALESCE($7, m_whatsapp.wa_settings.notify_permits),
            updated_at = NOW()
        RETURNING to_jsonb(m_whatsapp.wa_settings.*)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(optional(&req.sender_label))
    .bind(req.notify_invoices)
    .bind(req.notify_attendance)
    .bind(req.notify_permits)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_whatsapp_templates(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT to_jsonb(t) FROM m_whatsapp.wa_templates t WHERE t.scope_type = $1 AND t.scope_id = $2 ORDER BY t.event",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// Save a template per event (one active template per event).
pub async fn save_whatsapp_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<WhatsappTemplateRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let event = req.event.trim();
    if !WHATSAPP_EVENTS.contains(&event) {
        return Err(AppError::bad_request(
            "INVALID_EVENT",
            "Peristiwa templat tidak dikenal.",
        ));
    }
    let body = req.body.trim();
    if body.is_empty() || body.chars().count() > 1024 {
        return Err(AppError::bad_request(
            "INVALID_TEMPLATE",
            "Isi templat wajib diisi, paling banyak 1.024 karakter.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row: Value = sqlx::query_scalar(
        r#"
        INSERT INTO m_whatsapp.wa_templates (id, scope_type, scope_id, event, body)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (scope_type, scope_id, event) DO UPDATE
        SET body = EXCLUDED.body, updated_at = NOW()
        RETURNING to_jsonb(m_whatsapp.wa_templates.*)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(event)
    .bind(body)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn whatsapp_send_test(auth: AuthContext) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    Err(not_available("Pengiriman WhatsApp"))
}

// ---------------------------------------------------------------- Asisten AI

pub const AI_PLAN: &[&str] = &[
    "Jawab pertanyaan rutin admin, guru, dan wali hanya dari data yang boleh mereka lihat",
    "Rangkum data modul (tagihan, presensi, nilai) tanpa mengirim data pribadi yang tidak perlu",
    "Batasi jumlah pertanyaan per hari dan catat setiap jawaban untuk ditinjau",
];

#[derive(Debug, Deserialize)]
pub struct AiSettingsRequest {
    pub allow_staff: Option<bool>,
    pub allow_guardians: Option<bool>,
    pub daily_question_limit: Option<i32>,
}

pub async fn ai_status(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let settings = settings_row(
        &state,
        &auth,
        "SELECT to_jsonb(s) FROM m_ai_assistant.ai_settings s WHERE s.scope_type = $1 AND s.scope_id = $2",
    )
    .await?;
    Ok(Json(ApiResponse::new(status_body(
        "Asisten AI",
        settings,
        AI_PLAN,
    ))))
}

pub async fn list_ai_settings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    settings_list(
        &state,
        &auth,
        "SELECT to_jsonb(s) FROM m_ai_assistant.ai_settings s WHERE s.scope_type = $1 AND s.scope_id = $2",
    )
    .await
}

pub async fn save_ai_settings(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AiSettingsRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    if req
        .daily_question_limit
        .is_some_and(|limit| !(1..=10_000).contains(&limit))
    {
        return Err(AppError::bad_request(
            "INVALID_LIMIT",
            "Batas pertanyaan harian 1 sampai 10.000.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row: Value = sqlx::query_scalar(
        r#"
        INSERT INTO m_ai_assistant.ai_settings
            (id, scope_type, scope_id, allow_staff, allow_guardians, daily_question_limit)
        VALUES ($1, $2, $3, COALESCE($4, TRUE), COALESCE($5, FALSE), COALESCE($6, 50))
        ON CONFLICT (scope_type, scope_id) DO UPDATE
        SET allow_staff = COALESCE($4, m_ai_assistant.ai_settings.allow_staff),
            allow_guardians = COALESCE($5, m_ai_assistant.ai_settings.allow_guardians),
            daily_question_limit = COALESCE($6, m_ai_assistant.ai_settings.daily_question_limit),
            updated_at = NOW()
        RETURNING to_jsonb(m_ai_assistant.ai_settings.*)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.allow_staff)
    .bind(req.allow_guardians)
    .bind(req.daily_question_limit)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn ai_ask(auth: AuthContext) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    Err(not_available("Asisten AI"))
}

// ---------------------------------------------------------------- router

/// `/api/v1/dapodik_emis`
pub fn dapodik_emis_router() -> Router<AppState> {
    Router::new()
        .route("/status", get(dapodik_status))
        .route(
            "/settings",
            get(list_dapodik_settings).post(save_dapodik_settings),
        )
        .route("/sync", post(dapodik_sync))
}

/// `/api/v1/whatsapp`
pub fn whatsapp_router() -> Router<AppState> {
    Router::new()
        .route("/status", get(whatsapp_status))
        .route(
            "/settings",
            get(list_whatsapp_settings).post(save_whatsapp_settings),
        )
        .route(
            "/templates",
            get(list_whatsapp_templates).post(save_whatsapp_template),
        )
        .route("/send-test", post(whatsapp_send_test))
}

/// `/api/v1/ai_assistant`
pub fn ai_assistant_router() -> Router<AppState> {
    Router::new()
        .route("/status", get(ai_status))
        .route("/settings", get(list_ai_settings).post(save_ai_settings))
        .route("/ask", post(ai_ask))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_body_reports_plan_stage() {
        let body = status_body("Asisten AI", None, AI_PLAN);
        assert_eq!(body["stage"], "PLANNED");
        assert_eq!(body["configured"], false);
        assert_eq!(body["plan"].as_array().unwrap().len(), AI_PLAN.len());
    }

    #[test]
    fn npsn_must_be_digits() {
        assert!(digits_only(Some("20212345"), "INVALID_NPSN", "NPSN").is_ok());
        assert!(digits_only(Some("2021A345"), "INVALID_NPSN", "NPSN").is_err());
        assert!(digits_only(None, "INVALID_NPSN", "NPSN").is_ok());
    }
}
