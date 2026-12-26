//! Publishing report cards. Students and guardians only see a card once it is published; a whole
//! class is published at once, and one card can be taken back to correct it.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use edutren_core::{
    classes,
    db::begin_tenant_tx,
    input::{field_error, one_of, optional_text},
    middleware::AuthContext,
    people,
    permissions::{Permission, require_permission, require_read_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::{FromRow, Postgres, Transaction};
use std::collections::HashMap;
use uuid::Uuid;

use crate::ReportCardRow;

/// Name of the template made for a workspace that has none yet.
const DEFAULT_TEMPLATE: &str = "Rapor semester";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/report-cards/class", get(show_class_cards))
        .route("/report-cards/publish", post(publish_class_cards))
        .route("/report-cards/{id}/status", post(set_card_status))
}

#[derive(Debug, Deserialize)]
pub struct ClassCardsQuery {
    pub study_group_id: Uuid,
}

#[derive(Debug, Serialize)]
pub struct ClassCards {
    pub class_name: String,
    /// Head of the institution on the card published last, offered again.
    pub principal_name: Option<String>,
    pub students: Vec<ClassCard>,
}

#[derive(Debug, Serialize)]
pub struct ClassCard {
    pub student_id: Uuid,
    pub full_name: String,
    pub nis: Option<String>,
    /// Subjects with at least one score in the semester of the class.
    pub subjects: i64,
    pub card_id: Option<Uuid>,
    pub status: Option<String>,
    pub published_at: Option<DateTime<Utc>>,
}

#[derive(Debug, FromRow)]
struct CardState {
    student_id: Uuid,
    id: Uuid,
    status: String,
    published_at: Option<DateTime<Utc>>,
}

/// The newest card per student of one semester.
async fn cards_of(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    period_id: Uuid,
    students: &[Uuid],
) -> Result<HashMap<Uuid, CardState>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let cards: Vec<CardState> = sqlx::query_as(
        "SELECT DISTINCT ON (student_id) student_id, id, status, published_at
         FROM m_academic.rpt_cards
         WHERE scope_type = $1 AND scope_id = $2 AND period_id = $3 AND student_id = ANY($4)
         ORDER BY student_id, created_at DESC, id DESC",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(period_id)
    .bind(students)
    .fetch_all(&mut **tx)
    .await?;
    Ok(cards.into_iter().map(|c| (c.student_id, c)).collect())
}

async fn members(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    class_id: Uuid,
) -> Result<Vec<Uuid>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT student_id FROM m_academic.edu_study_group_memberships
         WHERE study_group_id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(class_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut **tx)
    .await?)
}

/// Everyone in the class: who has scores, and whose report card is already published.
pub async fn show_class_cards(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ClassCardsQuery>,
) -> Result<Json<ApiResponse<ClassCards>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let class = classes::find(&mut tx, scope_type, scope_id, query.study_group_id).await?;
    let ids = members(&mut tx, &auth, class.id).await?;
    let mut labels = people::student_labels(&mut *tx, scope_type, scope_id, &ids).await?;
    labels.sort_by_cached_key(|(id, name, _)| (name.to_lowercase(), *id));
    let subjects: HashMap<Uuid, i64> = sqlx::query_as::<_, (Uuid, i64)>(
        "SELECT sc.student_id, COUNT(DISTINCT gc.subject)
         FROM m_academic.grd_scores sc
         JOIN m_academic.grd_components gc ON gc.id = sc.component_id
         JOIN m_academic.edu_study_groups g ON g.id = gc.study_group_id
         WHERE sc.scope_type = $1 AND sc.scope_id = $2 AND g.period_id = $3
           AND sc.student_id = ANY($4)
         GROUP BY sc.student_id",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(class.period_id)
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let mut cards = cards_of(&mut tx, &auth, class.period_id, &ids).await?;
    let principal_name: Option<String> = sqlx::query_scalar(
        "SELECT payload->>'principal_name' FROM m_academic.rpt_cards
         WHERE scope_type = $1 AND scope_id = $2 AND payload->>'principal_name' <> ''
         ORDER BY published_at DESC NULLS LAST LIMIT 1",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let students = labels
        .into_iter()
        .map(|(student_id, full_name, nis)| {
            let card = cards.remove(&student_id);
            ClassCard {
                student_id,
                full_name,
                nis,
                subjects: subjects.get(&student_id).copied().unwrap_or(0),
                card_id: card.as_ref().map(|c| c.id),
                published_at: card.as_ref().and_then(|c| c.published_at),
                status: card.map(|c| c.status),
            }
        })
        .collect();
    Ok(Json(ApiResponse::new(ClassCards {
        class_name: class.name,
        principal_name,
        students,
    })))
}

#[derive(Debug, Deserialize)]
pub struct PublishCardsRequest {
    pub study_group_id: Uuid,
    pub student_ids: Vec<Uuid>,
    /// Head of the institution, printed under the signature line.
    pub principal_name: Option<String>,
}

/// The template new cards refer to: the oldest one, or a first one for a new workspace.
async fn template_for_cards(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
) -> Result<Uuid, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let existing: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_academic.rpt_templates
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY (format = 'ACADEMIC') DESC, created_at, id LIMIT 1",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(id) = existing {
        return Ok(id);
    }
    // `DO UPDATE` returns the row another class made at the same moment.
    Ok(sqlx::query_scalar(
        "INSERT INTO m_academic.rpt_templates (id, scope_type, scope_id, name, format)
         VALUES ($1, $2, $3, $4, 'ACADEMIC')
         ON CONFLICT (scope_id, name) DO UPDATE SET name = EXCLUDED.name
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(DEFAULT_TEMPLATE)
    .fetch_one(&mut **tx)
    .await?)
}

/// Publish the cards of the chosen students, making the ones that do not exist yet. Cards that
/// are already published stay as they are.
pub async fn publish_class_cards(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<PublishCardsRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let principal = optional_text(req.principal_name.as_deref(), "principal_name", 120)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // Two people publishing the same class wait for each other instead of making double cards.
    let class = classes::lock(&mut tx, scope_type, scope_id, req.study_group_id).await?;
    let mut students = req.student_ids;
    students.sort_unstable();
    students.dedup();
    if students.is_empty() {
        return Err(field_error(
            "student_ids",
            "REPORT_STUDENTS_REQUIRED",
            "Pilih minimal satu siswa.",
        ));
    }
    let members = members(&mut tx, &auth, class.id).await?;
    if students.iter().any(|id| !members.contains(id)) {
        return Err(field_error(
            "student_ids",
            "REPORT_STUDENT_NOT_IN_CLASS",
            "Ada siswa yang bukan anggota rombel ini. Muat ulang daftarnya.",
        ));
    }

    let mut extra = Map::new();
    if let Some(name) = principal {
        extra.insert("principal_name".into(), Value::String(name));
    }
    let extra = Value::Object(extra);
    let cards = cards_of(&mut tx, &auth, class.period_id, &students).await?;
    let drafts: Vec<Uuid> = cards
        .values()
        .filter(|card| card.status != "PUBLISHED")
        .map(|card| card.id)
        .collect();
    let missing: Vec<Uuid> = students
        .iter()
        .copied()
        .filter(|id| !cards.contains_key(id))
        .collect();
    let mut published = sqlx::query(
        "UPDATE m_academic.rpt_cards
         SET status = 'PUBLISHED', published_at = NOW(), payload = payload || $4
         WHERE scope_type = $1 AND scope_id = $2 AND id = ANY($3)",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&drafts)
    .bind(&extra)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if !missing.is_empty() {
        let template = template_for_cards(&mut tx, &auth).await?;
        let ids: Vec<Uuid> = missing.iter().map(|_| Uuid::now_v7()).collect();
        published += sqlx::query(
            "INSERT INTO m_academic.rpt_cards
                 (id, scope_type, scope_id, period_id, student_id, template_id, payload, status,
                  published_at)
             SELECT n.id, $1, $2, $3, n.student_id, $4, $5, 'PUBLISHED', NOW()
             FROM UNNEST($6::uuid[], $7::uuid[]) AS n (id, student_id)",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(class.period_id)
        .bind(template)
        .bind(&extra)
        .bind(&ids)
        .bind(&missing)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(json!({ "published": published }))))
}

#[derive(Debug, Deserialize)]
pub struct CardStatusRequest {
    pub status: String,
}

/// Publish one card, or take it back to a draft so the portal no longer shows it.
pub async fn set_card_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<CardStatusRequest>,
) -> Result<Json<ApiResponse<ReportCardRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = one_of(&req.status, "status", &["DRAFT", "PUBLISHED"])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, ReportCardRow>(
        "UPDATE m_academic.rpt_cards
         SET published_at = CASE WHEN $4 = 'DRAFT' THEN NULL
                                 WHEN status = 'PUBLISHED' THEN published_at
                                 ELSE NOW() END,
             status = $4
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
         RETURNING id, period_id, student_id, template_id, payload, status, published_at,
                   created_at",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(status)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ACADEMIC_CARD_NOT_FOUND",
            "Rapor tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}
