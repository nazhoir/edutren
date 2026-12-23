//! Subject catalog by national curriculum, and which institutions show each Foundation subject.
//!
//! `catalog/subjects.json` lists the subjects of Kurikulum Merdeka and K13 with their phase,
//! group, and weekly hours; every entry names the regulation it was taken from. `cluster` is
//! Edutren's own grouping for filtering, the regulations do not define one.
//!
//! A Foundation picks catalog subjects for chosen institutions. A standalone institution picks
//! for itself. An institution under a Foundation only sees the result (K-75).

use std::{
    collections::{BTreeMap, HashMap},
    sync::LazyLock,
};

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post, put},
};
use edutren_core::{
    db::begin_system_tx,
    foundation_basic::VISIBLE_SUBJECT_FILTER,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    registry::ScopeType,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Postgres, Transaction};
use uuid::Uuid;

use crate::setup::basic_read_scopes;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub key: String,
    pub framework: String,
    pub stage: String,
    pub code: String,
    pub name: String,
    pub cluster: String,
    pub group: String,
    pub category: String,
    pub phases: Vec<String>,
    /// Weekly lesson hours per grade.
    pub grade_hours: BTreeMap<String, f64>,
    /// The highest weekly hours of any grade, rounded up.
    pub weekly_hours: i32,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

static CATALOG: LazyLock<Vec<CatalogEntry>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../catalog/subjects.json")).expect("katalog mapel valid")
});

#[derive(Debug, Serialize)]
struct CatalogItem {
    #[serde(flatten)]
    entry: &'static CatalogEntry,
    /// The subject already created from this entry, when this workspace sees one.
    subject_id: Option<Uuid>,
}

#[derive(Debug, Serialize, FromRow)]
struct InstitutionOption {
    id: Uuid,
    name: String,
    category: String,
}

#[derive(Debug, Serialize, FromRow)]
struct DistributedSubject {
    id: Uuid,
    code: String,
    name: String,
    framework_type: Option<String>,
    stage: Option<String>,
    cluster: Option<String>,
    subject_group: Option<String>,
    phases: Option<String>,
    weekly_hours: i32,
    catalog_key: Option<String>,
    shown_in: String,
    institution_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize)]
struct Distribution {
    institutions: Vec<InstitutionOption>,
    subjects: Vec<DistributedSubject>,
}

#[derive(Debug, Deserialize)]
struct AdoptRequest {
    keys: Vec<String>,
    /// Every institution of the Foundation, including ones added later.
    #[serde(default)]
    all_institutions: bool,
    #[serde(default)]
    institution_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize)]
struct SkippedSubject {
    key: String,
    code: String,
    name: String,
}

#[derive(Debug, Serialize)]
struct AdoptResult {
    created: usize,
    /// Already chosen before; only the institutions were added.
    updated: usize,
    /// Not created because a subject with the same code already exists.
    skipped: Vec<SkippedSubject>,
}

#[derive(Debug, Deserialize)]
struct InstitutionsRequest {
    #[serde(default)]
    all_institutions: bool,
    #[serde(default)]
    institution_ids: Vec<Uuid>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/subject-catalog", get(list_catalog))
        .route("/subject-catalog/adopt", post(adopt))
        .route("/subjects/distribution", get(distribution))
        .route("/subjects/{id}/institutions", put(set_institutions))
}

async fn list_catalog(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<CatalogItem>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id, foundation_id) = basic_read_scopes(&auth)?;
    let mut tx =
        edutren_core::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id)
            .await?;
    let chosen: Vec<(String, Uuid)> = sqlx::query_as(&format!(
        "SELECT catalog_key, id FROM m_academic.edu_subjects
         WHERE catalog_key IS NOT NULL AND {VISIBLE_SUBJECT_FILTER}"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let chosen: HashMap<String, Uuid> = chosen.into_iter().collect();
    Ok(Json(ApiResponse::new(
        CATALOG
            .iter()
            .map(|entry| CatalogItem {
                subject_id: chosen.get(&entry.key).copied(),
                entry,
            })
            .collect(),
    )))
}

fn foundation_scope(auth: &AuthContext) -> Result<Uuid, AppError> {
    match auth.active_module_scope()? {
        (ScopeType::Foundation, id) => Ok(id),
        _ => Err(AppError::forbidden(
            "FOUNDATION_SCOPE_REQUIRED",
            None,
            "Pembagian mata pelajaran ke lembaga diatur dari ruang kerja Yayasan.",
        )),
    }
}

async fn distribution(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Distribution>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let foundation = foundation_scope(&auth)?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let institutions = sqlx::query_as(
        "SELECT id, name, category FROM core_institutions
         WHERE foundation_id = $1 AND deleted_at IS NULL ORDER BY name, id",
    )
    .bind(foundation)
    .fetch_all(&mut *tx)
    .await?;
    let subjects = sqlx::query_as(
        "SELECT s.id, s.code, s.name, s.framework_type, s.stage, s.cluster, s.subject_group,
                s.phases, s.weekly_hours, s.catalog_key, s.shown_in,
                ARRAY(SELECT a.institution_id FROM m_academic.edu_subject_adoptions a
                      WHERE a.subject_id = s.id ORDER BY a.institution_id) AS institution_ids
         FROM m_academic.edu_subjects s
         WHERE s.scope_type = 'FOUNDATION' AND s.scope_id = $1
         ORDER BY s.name, s.code",
    )
    .bind(foundation)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(Distribution {
        institutions,
        subjects,
    })))
}

/// The requested institutions, without repeats, after checking they belong to the Foundation.
async fn own_institutions(
    tx: &mut Transaction<'_, Postgres>,
    foundation: Uuid,
    requested: &[Uuid],
) -> Result<Vec<Uuid>, AppError> {
    let mut ids = requested.to_vec();
    ids.sort();
    ids.dedup();
    let known: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM core_institutions
         WHERE id = ANY($1) AND foundation_id = $2 AND deleted_at IS NULL",
    )
    .bind(&ids)
    .bind(foundation)
    .fetch_one(&mut **tx)
    .await?;
    if usize::try_from(known).ok() != Some(ids.len()) {
        return Err(AppError::bad_request(
            "INSTITUTION_OUTSIDE_FOUNDATION",
            "Pilihan memuat lembaga di luar Yayasan ini.",
        ));
    }
    Ok(ids)
}

async fn show_in(
    tx: &mut Transaction<'_, Postgres>,
    foundation: Uuid,
    subject: Uuid,
    institutions: &[Uuid],
) -> Result<(), AppError> {
    let ids: Vec<Uuid> = institutions.iter().map(|_| Uuid::now_v7()).collect();
    sqlx::query(
        "INSERT INTO m_academic.edu_subject_adoptions
            (id, scope_type, scope_id, subject_id, institution_id)
         SELECT n.id, 'FOUNDATION', $1, $2, n.institution_id
         FROM unnest($3::uuid[], $4::uuid[]) AS n(id, institution_id)
         ON CONFLICT (subject_id, institution_id) DO NOTHING",
    )
    .bind(foundation)
    .bind(subject)
    .bind(ids)
    .bind(institutions)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn adopt(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AdoptRequest>,
) -> Result<Json<ApiResponse<AdoptResult>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if auth.is_foundation_managed_institution() {
        return Err(AppError::forbidden(
            "SUBJECT_CATALOG_MANAGED_BY_FOUNDATION",
            None,
            "Mapel dari katalog dipilih Yayasan. Lembaga tetap dapat menambah mapelnya sendiri di daftar Mata pelajaran.",
        ));
    }
    let entries = req
        .keys
        .iter()
        .map(|key| {
            CATALOG
                .iter()
                .find(|entry| entry.key == *key)
                .ok_or_else(|| {
                    AppError::bad_request(
                        "SUBJECT_CATALOG_KEY_UNKNOWN",
                        format!("Mapel {key} tidak ada di katalog."),
                    )
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if entries.is_empty() {
        return Err(AppError::bad_request(
            "SUBJECT_SELECTION_EMPTY",
            "Pilih minimal satu mata pelajaran.",
        ));
    }
    let in_foundation = scope_type == ScopeType::Foundation;
    let everywhere = !in_foundation || req.all_institutions;
    if !everywhere && req.institution_ids.is_empty() {
        return Err(AppError::bad_request(
            "SUBJECT_INSTITUTIONS_EMPTY",
            "Pilih minimal satu lembaga yang akan menampilkan mapel ini.",
        ));
    }

    let mut tx = begin_system_tx(&state.pool).await?;
    let institutions = if everywhere {
        Vec::new()
    } else {
        own_institutions(&mut tx, scope_id, &req.institution_ids).await?
    };
    let mut result = AdoptResult {
        created: 0,
        updated: 0,
        skipped: Vec::new(),
    };
    for entry in entries {
        let existing: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM m_academic.edu_subjects
             WHERE scope_type = $1 AND scope_id = $2 AND catalog_key = $3 FOR UPDATE",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(&entry.key)
        .fetch_optional(&mut *tx)
        .await?;
        let subject = if let Some(id) = existing {
            if in_foundation && everywhere {
                sqlx::query(
                    "UPDATE m_academic.edu_subjects SET shown_in = 'ALL', updated_at = NOW()
                     WHERE id = $1 AND scope_type = 'FOUNDATION' AND scope_id = $2",
                )
                .bind(id)
                .bind(scope_id)
                .execute(&mut *tx)
                .await?;
            }
            result.updated += 1;
            id
        } else {
            let created: Option<Uuid> = sqlx::query_scalar(
                "INSERT INTO m_academic.edu_subjects
                    (id, scope_type, scope_id, code, name, category, weekly_hours, framework_type,
                     stage, cluster, subject_group, phases, grade_hours, catalog_key, shown_in)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
                 ON CONFLICT (scope_id, code) DO NOTHING
                 RETURNING id",
            )
            .bind(Uuid::now_v7())
            .bind(scope_type.as_str())
            .bind(scope_id)
            .bind(&entry.code)
            .bind(&entry.name)
            .bind(&entry.category)
            .bind(entry.weekly_hours)
            .bind(&entry.framework)
            .bind(&entry.stage)
            .bind(&entry.cluster)
            .bind(&entry.group)
            .bind((!entry.phases.is_empty()).then(|| entry.phases.join(",")))
            .bind(sqlx::types::Json(&entry.grade_hours))
            .bind(&entry.key)
            .bind(if everywhere { "ALL" } else { "SELECTED" })
            .fetch_optional(&mut *tx)
            .await?;
            let Some(id) = created else {
                result.skipped.push(SkippedSubject {
                    key: entry.key.clone(),
                    code: entry.code.clone(),
                    name: entry.name.clone(),
                });
                continue;
            };
            result.created += 1;
            id
        };
        if !institutions.is_empty() {
            show_in(&mut tx, scope_id, subject, &institutions).await?;
        }
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "edu_subjects",
            entity_id: scope_id,
            action: "SUBJECTS_ADOPTED",
            before_state: None,
            after_state: Some(serde_json::json!({
                "keys": req.keys,
                "all_institutions": everywhere,
                "institution_ids": institutions,
                "created": result.created,
                "updated": result.updated,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(result)))
}

/// Replaces the institutions that show one Foundation subject. An institution that already
/// teaches or schedules the subject cannot lose it.
async fn set_institutions(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<InstitutionsRequest>,
) -> Result<Json<ApiResponse<Vec<Uuid>>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let foundation = foundation_scope(&auth)?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let before: Option<(String, Vec<Uuid>)> = sqlx::query_as(
        "SELECT s.shown_in,
                ARRAY(SELECT a.institution_id FROM m_academic.edu_subject_adoptions a
                      WHERE a.subject_id = s.id)
         FROM m_academic.edu_subjects s
         WHERE s.id = $1 AND s.scope_type = 'FOUNDATION' AND s.scope_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(foundation)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((shown_before, institutions_before)) = before else {
        return Err(AppError::not_found(
            "SUBJECT_NOT_FOUND",
            "Mata pelajaran tidak ditemukan.",
        ));
    };
    let institutions = if req.all_institutions {
        Vec::new()
    } else {
        own_institutions(&mut tx, foundation, &req.institution_ids).await?
    };
    if !req.all_institutions {
        let in_use: Vec<String> = sqlx::query_scalar(
            "SELECT i.name FROM core_institutions i
             WHERE i.foundation_id = $2 AND i.id <> ALL($3)
               AND (EXISTS (SELECT 1 FROM m_academic.edu_teaching_assignments t
                            WHERE t.subject_id = $1 AND t.scope_type = 'INSTITUTION' AND t.scope_id = i.id)
                 OR EXISTS (SELECT 1 FROM m_academic.edu_schedules c
                            WHERE c.subject_id = $1 AND c.scope_type = 'INSTITUTION' AND c.scope_id = i.id))
             ORDER BY i.name",
        )
        .bind(id)
        .bind(foundation)
        .bind(&institutions)
        .fetch_all(&mut *tx)
        .await?;
        if !in_use.is_empty() {
            return Err(AppError::conflict(
                "SUBJECT_IN_USE",
                None,
                format!(
                    "Mapel ini sudah dipakai di penugasan atau jadwal {}. Lembaga itu tidak dapat dilepas.",
                    in_use.join(", ")
                ),
            ));
        }
    }
    let shown_in = if req.all_institutions {
        "ALL"
    } else {
        "SELECTED"
    };
    sqlx::query(
        "UPDATE m_academic.edu_subjects SET shown_in = $3, updated_at = NOW()
         WHERE id = $1 AND scope_type = 'FOUNDATION' AND scope_id = $2",
    )
    .bind(id)
    .bind(foundation)
    .bind(shown_in)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM m_academic.edu_subject_adoptions
         WHERE subject_id = $1 AND scope_type = 'FOUNDATION' AND scope_id = $2
           AND institution_id <> ALL($3)",
    )
    .bind(id)
    .bind(foundation)
    .bind(&institutions)
    .execute(&mut *tx)
    .await?;
    show_in(&mut tx, foundation, id, &institutions).await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: None,
            entity_table: "edu_subjects",
            entity_id: id,
            action: "SUBJECT_INSTITUTIONS_CHANGED",
            before_state: Some(serde_json::json!({
                "shown_in": shown_before,
                "institution_ids": institutions_before,
            })),
            after_state: Some(serde_json::json!({
                "shown_in": shown_in,
                "institution_ids": institutions,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(institutions)))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::CATALOG;

    #[test]
    fn catalog_is_consistent() {
        let mut keys = HashSet::new();
        let mut codes = HashSet::new();
        for entry in CATALOG.iter() {
            assert!(keys.insert(&entry.key), "kunci ganda: {}", entry.key);
            assert!(codes.insert(&entry.code), "kode ganda: {}", entry.code);
            assert!(entry.code.len() <= 30 && entry.name.len() <= 120);
            assert!(entry.cluster.len() <= 60 && entry.group.len() <= 60);
            assert!(!entry.source.is_empty(), "{} tanpa sumber", entry.key);
            assert!(matches!(entry.framework.as_str(), "MERDEKA" | "K13"));
            // Only Kurikulum Merdeka has phases.
            assert_eq!(entry.phases.is_empty(), entry.framework == "K13");
            let grades = match entry.stage.as_str() {
                "SD" => 1..=6,
                "SMP" => 7..=9,
                "SMA" | "SMK" => 10..=12,
                other => panic!("jenjang {other}"),
            };
            assert!(!entry.grade_hours.is_empty());
            for grade in entry.grade_hours.keys() {
                assert!(grades.contains(&grade.parse::<i32>().unwrap()));
            }
            let highest = entry.grade_hours.values().copied().fold(0.0, f64::max);
            assert!((highest.ceil() - f64::from(entry.weekly_hours)).abs() < f64::EPSILON);
        }
        for framework in ["MERDEKA", "K13"] {
            for stage in ["SD", "SMP", "SMA", "SMK"] {
                assert!(
                    CATALOG
                        .iter()
                        .any(|e| e.framework == framework && e.stage == stage)
                );
            }
        }
    }
}
