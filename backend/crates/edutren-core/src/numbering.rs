//! ACT-06: format penomoran bertoken per yayasan/lembaga (`core_number_formats`).

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, patch, post},
};
use chrono::{Datelike, Utc};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    state::AppState,
};

const ROMAN: [&str; 12] = [
    "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII",
];

const VALID_SUBJECTS: [&str; 6] = [
    "FOUNDATION_PERSON",
    "STUDENT",
    "EMPLOYEE",
    "LETTER",
    "CERTIFICATE",
    "TRANSFER",
];

#[derive(Debug, Serialize)]
pub struct NumberFormatDto {
    pub id: Uuid,
    pub subject: String,
    pub pattern: String,
    pub reset_period: String,
    pub padding: i16,
    pub next_value: i32,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertNumberFormatRequest {
    pub subject: String,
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
}

#[derive(Debug, Serialize)]
pub struct PreviewResponse {
    pub preview: String,
}

/// Render pola nomor bertoken tanpa menaikkan urutan.
pub fn render_pattern(
    pattern: &str,
    seq: i32,
    padding: usize,
    classification: Option<&str>,
    prodi_code: Option<&str>,
    program: Option<&str>,
) -> String {
    let now = Utc::now();
    let year = now.year();
    let yy = format!("{:02}", year % 100);
    let hijri = year - 578; // perkiraan tahun Hijriah untuk penomoran cepat
    let month_roman = ROMAN[(now.month() as usize).saturating_sub(1).min(11)];

    let mut out = pattern
        .replace("{TAHUN_MASUK}", &year.to_string())
        .replace("{TAHUN_HIJRIAH}", &hijri.to_string())
        .replace("{TAHUN}", &year.to_string())
        .replace("{YY}", &yy)
        .replace("{BULAN_ROMAWI}", month_roman)
        .replace("{KLASIFIKASI}", classification.unwrap_or("PP.03"))
        .replace("{KODE_PRODI}", prodi_code.unwrap_or("101"))
        .replace("{PROGRAM}", program.unwrap_or("UMUM"));

    // Tangani token {SEQ:n}
    while let Some(start) = out.find("{SEQ:") {
        if let Some(end_rel) = out[start..].find('}') {
            let end = start + end_rel;
            let width = out[start + 5..end]
                .parse::<usize>()
                .unwrap_or(padding)
                .clamp(1, 10);
            let formatted = format!("{seq:0width$}");
            out.replace_range(start..=end, &formatted);
        } else {
            break;
        }
    }
    let default_seq = format!("{seq:0width$}", width = padding.clamp(1, 10));
    out.replace("{SEQ}", &default_seq)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_formats).post(upsert_format))
        .route("/preview", post(preview_format))
        .route("/{id}", patch(update_format))
}

async fn list_formats(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<NumberFormatDto>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query(
        "SELECT id, subject, pattern, reset_period, padding, next_value, description
         FROM core_number_formats
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY subject",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let items = rows
        .into_iter()
        .map(|r| NumberFormatDto {
            id: r.get("id"),
            subject: r.get("subject"),
            pattern: r.get("pattern"),
            reset_period: r.get("reset_period"),
            padding: r.get("padding"),
            next_value: r.get("next_value"),
            description: r.get("description"),
        })
        .collect();
    Ok(Json(ApiResponse::new(items)))
}

async fn upsert_format(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpsertNumberFormatRequest>,
) -> Result<Json<ApiResponse<NumberFormatDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let subject = req.subject.trim().to_ascii_uppercase();
    if !VALID_SUBJECTS.contains(&subject.as_str()) {
        return Err(AppError::bad_request(
            "INVALID_SUBJECT",
            "Jenis penomoran tidak dikenali.",
        ));
    }
    let pattern = req.pattern.trim().to_string();
    if pattern.is_empty() || pattern.len() > 120 {
        return Err(AppError::bad_request(
            "INVALID_PATTERN",
            "Pola penomoran wajib 1–120 karakter.",
        ));
    }
    let reset_period = req
        .reset_period
        .unwrap_or_else(|| "YEARLY".into())
        .to_ascii_uppercase();
    let padding = req.padding.unwrap_or(4).clamp(1, 10);
    let next_value = req.next_value.unwrap_or(1).max(1);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let r = sqlx::query(
        "INSERT INTO core_number_formats
            (id, scope_type, scope_id, subject, pattern, reset_period, padding, next_value, description)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (scope_id, subject) DO UPDATE SET
            pattern = EXCLUDED.pattern,
            reset_period = EXCLUDED.reset_period,
            padding = EXCLUDED.padding,
            next_value = EXCLUDED.next_value,
            description = EXCLUDED.description,
            updated_at = NOW()
         RETURNING id, subject, pattern, reset_period, padding, next_value, description",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&subject)
    .bind(&pattern)
    .bind(&reset_period)
    .bind(padding)
    .bind(next_value)
    .bind(req.description.as_deref())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(NumberFormatDto {
        id: r.get("id"),
        subject: r.get("subject"),
        pattern: r.get("pattern"),
        reset_period: r.get("reset_period"),
        padding: r.get("padding"),
        next_value: r.get("next_value"),
        description: r.get("description"),
    })))
}

async fn update_format(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpsertNumberFormatRequest>,
) -> Result<Json<ApiResponse<NumberFormatDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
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
         RETURNING id, subject, pattern, reset_period, padding, next_value, description",
    )
    .bind(req.pattern.trim())
    .bind(req.reset_period.as_deref())
    .bind(req.padding)
    .bind(req.next_value)
    .bind(req.description.as_deref())
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Format penomoran tidak ditemukan."))?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(NumberFormatDto {
        id: r.get("id"),
        subject: r.get("subject"),
        pattern: r.get("pattern"),
        reset_period: r.get("reset_period"),
        padding: r.get("padding"),
        next_value: r.get("next_value"),
        description: r.get("description"),
    })))
}

async fn preview_format(
    auth: AuthContext,
    Json(req): Json<PreviewRequest>,
) -> Result<Json<ApiResponse<PreviewResponse>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let preview = render_pattern(
        &req.pattern,
        req.seq.unwrap_or(1),
        req.padding.unwrap_or(4) as usize,
        req.classification.as_deref(),
        req.prodi_code.as_deref(),
        req.program.as_deref(),
    );
    Ok(Json(ApiResponse::new(PreviewResponse { preview })))
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}
