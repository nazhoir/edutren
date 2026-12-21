//! ACT-06 / K-51: token-based numbering formats per foundation/institution (`core_number_formats`).
//!
//! One source of truth for numbering:
//! - Subject = main document type (`LETTER`, `INVOICE`, `JOURNAL`, `POS_SALE`, …).
//! - `kind` = type within the subject (e.g. `LETTER` + `UNDANGAN`), K-51. A
//!   `(subject, kind)` format applies over the subject's default format (`kind = NULL`).
//! - Number issuance: `edutren_shared::numbering::next_number` (uses `core_sequences`
//!   and `next_value`), rendered by the same function as the preview.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post},
};

use edutren_shared::numbering::{self, PatternContext, SUBJECTS, normalize_kind, subject_for_key};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    state::AppState,
};

const RESET_PERIODS: [&str; 3] = ["NEVER", "YEARLY", "MONTHLY"];

/// Render a token number pattern without advancing the sequence (same as issuance).
pub fn render_pattern(
    pattern: &str,
    seq: i32,
    padding: usize,
    classification: Option<&str>,
    prodi_code: Option<&str>,
    program: Option<&str>,
) -> String {
    numbering::render_pattern(pattern, seq, padding, classification, prodi_code, program)
}

#[derive(Debug, Serialize)]
pub struct NumberFormatDto {
    pub id: Uuid,
    pub subject: String,
    pub kind: Option<String>,
    pub pattern: String,
    pub reset_period: String,
    pub padding: i16,
    pub next_value: i32,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertNumberFormatRequest {
    pub subject: String,
    /// Document type within the subject (e.g. `UNDANGAN` for `LETTER`). Empty = the subject default.
    #[serde(default)]
    pub kind: Option<String>,
    pub pattern: String,
    pub reset_period: Option<String>,
    pub padding: Option<i16>,
    pub next_value: Option<i32>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PreviewRequest {
    pub pattern: String,
    pub seq: Option<i32>,
    pub padding: Option<i16>,
    pub classification: Option<String>,
    pub prodi_code: Option<String>,
    pub program: Option<String>,
    #[serde(default)]
    pub unit_code: Option<String>,
    #[serde(default)]
    pub institution_code: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PreviewResponse {
    pub preview: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct FormatQuery {
    #[serde(default)]
    pub subject: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
}

/// Recognized sequence number tokens: `{SEQ}`, `{SEQ:n}`, `{SEQn}`, `{nomor}`.
fn has_sequence_token(pattern: &str) -> bool {
    if pattern.contains("{nomor}") {
        return true;
    }
    let mut rest = pattern;
    while let Some(pos) = rest.find("{SEQ") {
        let tail = &rest[pos + 4..];
        if tail.starts_with('}') {
            return true;
        }
        if let Some(digits) = tail.strip_prefix(':') {
            let len = digits.bytes().take_while(u8::is_ascii_digit).count();
            if len > 0 && digits[len..].starts_with('}') {
                return true;
            }
        }
        let len = tail.bytes().take_while(u8::is_ascii_digit).count();
        if len > 0 && tail[len..].starts_with('}') {
            return true;
        }
        rest = tail;
    }
    false
}

fn validate_pattern(raw: &str) -> Result<String, AppError> {
    let pattern = raw.trim().to_string();
    if pattern.is_empty() || pattern.len() > 120 {
        return Err(AppError::bad_request(
            "INVALID_PATTERN",
            "Pola penomoran wajib 1–120 karakter.",
        ));
    }
    if !has_sequence_token(&pattern) {
        return Err(AppError::bad_request(
            "INVALID_PATTERN",
            "Pola wajib memuat {SEQ}, {SEQ:n}, {SEQn}, atau {nomor} agar setiap nomor unik.",
        ));
    }
    Ok(pattern)
}

fn validate_reset(raw: Option<&str>, fallback: &str) -> Result<String, AppError> {
    let value = raw.unwrap_or(fallback).trim().to_ascii_uppercase();
    if !RESET_PERIODS.contains(&value.as_str()) {
        return Err(AppError::bad_request(
            "INVALID_RESET_PERIOD",
            "Periode reset harus NEVER, YEARLY, atau MONTHLY.",
        ));
    }
    Ok(value)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_formats).post(upsert_format))
        .route("/preview", post(preview_format))
        .route("/{id}", patch(update_format).delete(delete_format))
}

async fn list_formats(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<FormatQuery>,
) -> Result<Json<ApiResponse<Vec<NumberFormatDto>>>, AppError> {
    crate::permissions::require_any_permission(
        &auth,
        &[Permission::Manage, Permission::LetterProcess],
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query(
        "SELECT id, subject, kind, pattern, reset_period, padding, next_value, description
         FROM core_number_formats
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::text IS NULL OR subject = $3)
         ORDER BY subject, kind NULLS FIRST",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(
        query
            .subject
            .as_deref()
            .map(|s| s.trim().to_ascii_uppercase()),
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let items = rows
        .into_iter()
        .map(|r| NumberFormatDto {
            id: r.get("id"),
            subject: r.get("subject"),
            kind: r.get("kind"),
            pattern: r.get("pattern"),
            reset_period: r.get("reset_period"),
            padding: r.get("padding"),
            next_value: r.get("next_value"),
            description: r.get("description"),
        })
        .collect();
    Ok(Json(ApiResponse::new(items)))
}

fn dto(r: &sqlx::postgres::PgRow) -> NumberFormatDto {
    NumberFormatDto {
        id: r.get("id"),
        subject: r.get("subject"),
        kind: r.get("kind"),
        pattern: r.get("pattern"),
        reset_period: r.get("reset_period"),
        padding: r.get("padding"),
        next_value: r.get("next_value"),
        description: r.get("description"),
    }
}

async fn upsert_format(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpsertNumberFormatRequest>,
) -> Result<Json<ApiResponse<NumberFormatDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let subject = req.subject.trim().to_ascii_uppercase();
    if !SUBJECTS.contains(&subject.as_str()) {
        return Err(AppError::bad_request(
            "INVALID_SUBJECT",
            "Jenis penomoran tidak dikenali.",
        ));
    }
    let kind = normalize_kind(req.kind.as_deref());
    if let Some(value) = &kind
        && (value.len() > 40 || value.contains(' '))
    {
        return Err(AppError::bad_request(
            "INVALID_KIND",
            "Jenis dokumen maksimal 40 karakter tanpa spasi.",
        ));
    }
    let pattern = validate_pattern(&req.pattern)?;
    let reset_period = validate_reset(req.reset_period.as_deref(), "YEARLY")?;
    let padding = req.padding.unwrap_or(4).clamp(1, 10);
    let next_value = req.next_value.unwrap_or(1).max(1);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let r = sqlx::query(
        "INSERT INTO core_number_formats
            (id, scope_type, scope_id, subject, kind, pattern, reset_period, padding, next_value, description)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         ON CONFLICT (scope_id, subject, COALESCE(kind, '')) DO UPDATE SET
            pattern = EXCLUDED.pattern,
            reset_period = EXCLUDED.reset_period,
            padding = EXCLUDED.padding,
            next_value = EXCLUDED.next_value,
            description = EXCLUDED.description,
            updated_at = NOW()
         RETURNING id, subject, kind, pattern, reset_period, padding, next_value, description",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&subject)
    .bind(&kind)
    .bind(&pattern)
    .bind(&reset_period)
    .bind(padding)
    .bind(next_value)
    .bind(req.description.as_deref())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(dto(&r))))
}

async fn update_format(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpsertNumberFormatRequest>,
) -> Result<Json<ApiResponse<NumberFormatDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let pattern = validate_pattern(&req.pattern)?;
    let reset_period = match req.reset_period.as_deref() {
        Some(raw) => Some(validate_reset(Some(raw), "YEARLY")?),
        None => None,
    };
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let r = sqlx::query(
        "UPDATE core_number_formats SET
            pattern = $1,
            reset_period = COALESCE($2, reset_period),
            padding = COALESCE($3, padding),
            next_value = COALESCE($4, next_value),
            description = COALESCE($5, description),
            updated_at = NOW()
         WHERE id = $6 AND scope_type = $7 AND scope_id = $8
         RETURNING id, subject, kind, pattern, reset_period, padding, next_value, description",
    )
    .bind(&pattern)
    .bind(reset_period.as_deref())
    .bind(req.padding.map(|p| p.clamp(1, 10)))
    .bind(req.next_value.map(|v| v.max(1)))
    .bind(req.description.as_deref())
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Format penomoran tidak ditemukan."))?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(dto(&r))))
}

async fn delete_format(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query(
        "DELETE FROM core_number_formats WHERE id = $1 AND scope_type = $2 AND scope_id = $3
         RETURNING subject, kind",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Format penomoran tidak ditemukan."))?;
    let subject: String = row.get("subject");
    let kind: Option<String> = row.get("kind");
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_number_formats",
            entity_id: id,
            action: "NUMBER_FORMAT_DELETED",
            before_state: None,
            after_state: Some(serde_json::json!({"subject": subject, "kind": kind})),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({"deleted": true}))))
}

async fn preview_format(
    auth: AuthContext,
    Json(req): Json<PreviewRequest>,
) -> Result<Json<ApiResponse<PreviewResponse>>, AppError> {
    crate::permissions::require_any_permission(
        &auth,
        &[Permission::Manage, Permission::LetterProcess],
    )?;
    let ctx = PatternContext {
        classification: req.classification.as_deref(),
        prodi_code: req.prodi_code.as_deref(),
        program: req.program.as_deref(),
        institution_code: req.institution_code.as_deref(),
        unit_code: req.unit_code.as_deref(),
    };
    let preview = numbering::render_pattern_at(
        &req.pattern,
        req.seq.unwrap_or(1) as i64,
        req.padding.unwrap_or(4) as usize,
        &ctx,
        chrono::Utc::now(),
    );
    Ok(Json(ApiResponse::new(PreviewResponse { preview })))
}

/// Issue the next number for the subject (+ document type) in the active scope.
/// Used by modules that need numbers outside `SequenceNumberEngine`.
pub async fn issue_number(
    tx: &mut sqlx::PgConnection,
    scope_id: Uuid,
    foundation_id: Option<Uuid>,
    subject: &str,
    kind: Option<&str>,
) -> Result<String, AppError> {
    let subject = subject.trim().to_ascii_uppercase();
    let resolved_subject = if SUBJECTS.contains(&subject.as_str()) {
        subject
    } else {
        subject_for_key(&subject.to_ascii_lowercase()).to_string()
    };
    let kind = normalize_kind(kind);
    numbering::next_number_with_kind(
        &mut *tx,
        scope_id,
        foundation_id,
        &resolved_subject,
        kind.as_deref(),
        &PatternContext::default(),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Datelike, TimeZone};

    #[test]
    fn renders_seq_and_tokens() {
        let out = render_pattern(
            "{SEQ:3}/{KLASIFIKASI}/SMAAH/{BULAN_ROMAWI}/{TAHUN}",
            7,
            4,
            Some("PP.03"),
            None,
            None,
        );
        assert!(out.starts_with("007/PP.03/SMAAH/"));
        assert!(out.ends_with(&format!("{}", chrono::Utc::now().year())));
    }

    #[test]
    fn preview_and_issue_share_renderer() {
        let now = chrono::Utc.with_ymd_and_hms(2026, 3, 5, 0, 0, 0).unwrap();
        let pattern = "INV/{TAHUN}/{BULAN}/{SEQ:5}";
        let previewed =
            numbering::render_pattern_at(pattern, 42, 4, &PatternContext::default(), now);
        assert_eq!(previewed, "INV/2026/03/00042");
        assert!(matches!(
            validate_pattern("  "),
            Err(AppError::BadRequest {
                code: "INVALID_PATTERN",
                ..
            })
        ));
        assert!(matches!(
            validate_reset(Some("weekly"), "YEARLY"),
            Err(AppError::BadRequest {
                code: "INVALID_RESET_PERIOD",
                ..
            })
        ));
        assert_eq!(validate_reset(None, "YEARLY").unwrap(), "YEARLY");
        assert_eq!(normalize_kind(Some(" undangan ")), Some("UNDANGAN".into()));
    }
}
