//! T-255: pra-pemeriksaan bergabung ke yayasan dan rekonsiliasi identitas.
//!
//! Rekonsiliasi mencocokkan NIK profil lembaga dengan direktori yayasan dan
//! membuat `core_person_links` **tanpa memindahkan kepemilikan data** (K-22,
//! BR-ORG-05). Tautan bukan penggabungan: kedua profil tetap milik ruang
//! kerjanya masing-masing.
use axum::{
    Json,
    extract::{Path, State},
};
use postren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::Serialize;
use sqlx::{PgConnection, Row};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::begin_system_tx,
    middleware::{ADMIN_ROLES, AuthContext, require_roles},
    module_catalog,
    state::AppState,
};

use super::ensure_institution_admin;

#[derive(Debug, Serialize, ToSchema)]
pub struct DependencyConflictDto {
    pub module: String,
    pub requires: String,
    pub inheritable: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IdentitySummaryDto {
    pub institution_persons: i64,
    pub foundation_persons: i64,
    pub nik_overlap: i64,
    pub confirmed_links: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PreflightDto {
    pub link_id: Uuid,
    pub status: String,
    pub proposed_mode: String,
    pub foundation_id: Uuid,
    pub institution_id: Uuid,
    pub institution_governance_mode: String,
    pub foundation_modules: Vec<String>,
    pub institution_modules: Vec<String>,
    /// Prasyarat yang tidak dipasang lembaga tetapi tersedia di yayasan dan
    /// ditandai `inheritable`.
    pub inherited_modules: Vec<String>,
    pub dependency_conflicts: Vec<DependencyConflictDto>,
    pub foundation_domains: Vec<String>,
    pub institution_domains: Vec<String>,
    pub identity: IdentitySummaryDto,
    /// Kebijakan berbagi selalu mulai OFF; diaktifkan per dataset lewat T-251.
    pub sharing_policy_default: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AnomalyDto {
    /// `BIRTH_DATE_MISMATCH` atau `NAME_MISMATCH`.
    pub kind: String,
    /// NIK termasker (4 digit terakhir) agar laporan tidak membocorkan identitas.
    pub nik: String,
    pub institution_person_id: Uuid,
    pub foundation_person_id: Option<Uuid>,
    pub detail: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReconcileReportDto {
    pub confirmed: i64,
    pub proposed: i64,
    pub already_linked: i64,
    pub anomalies: Vec<AnomalyDto>,
}

struct LinkInfo {
    status: String,
    proposed_mode: String,
    foundation_id: Uuid,
    institution_id: Uuid,
}

async fn load_link(conn: &mut PgConnection, link_id: Uuid) -> Result<LinkInfo, AppError> {
    let row = sqlx::query(
        "SELECT status, proposed_mode, foundation_id, institution_id
           FROM core_foundation_institution_links
          WHERE id = $1",
    )
    .bind(link_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| {
        AppError::not_found("LINK_NOT_FOUND", "Relasi yayasan–lembaga tidak ditemukan.")
    })?;
    Ok(LinkInfo {
        status: row.get("status"),
        proposed_mode: row.get("proposed_mode"),
        foundation_id: row.get("foundation_id"),
        institution_id: row.get("institution_id"),
    })
}

/// Preflight boleh dipanggil sejak undangan (`PENDING_INSTITUTION`) agar hasilnya
/// bisa dipakai sebelum lembaga memutuskan bergabung.
fn ensure_link_actor(auth: &AuthContext, link: &LinkInfo) -> Result<(), AppError> {
    require_roles(auth, ADMIN_ROLES)?;
    if auth.is_superadmin
        || auth.foundation_id == Some(link.foundation_id)
        || auth.institution_id == Some(link.institution_id)
    {
        return Ok(());
    }
    Err(AppError::forbidden(
        "LINK_ACCESS_DENIED",
        None,
        "Hanya admin yayasan atau admin lembaga pada relasi ini yang dapat membuka pra-pemeriksaan.",
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/organization-links/{link_id}/preflight",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    params(("link_id" = Uuid, Path, description = "id relasi yayasan–lembaga")),
    responses((status = 200, body = ApiResponse<PreflightDto>))
)]
pub async fn preflight(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(link_id): Path<Uuid>,
) -> Result<Json<ApiResponse<PreflightDto>>, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let link = load_link(&mut tx, link_id).await?;
    ensure_link_actor(&auth, &link)?;

    let governance_mode: String = sqlx::query_scalar(
        "SELECT governance_mode FROM core_institutions WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(link.institution_id)
    .fetch_one(&mut *tx)
    .await?;

    let modules: Vec<(String, String)> = sqlx::query_as(
        "SELECT scope_type, module_code
           FROM core_workspace_modules
          WHERE is_enabled = true AND scope_id IN ($1, $2)",
    )
    .bind(link.foundation_id)
    .bind(link.institution_id)
    .fetch_all(&mut *tx)
    .await?;
    let mut foundation_modules = Vec::new();
    let mut institution_modules = Vec::new();
    for (scope_type, code) in modules {
        if scope_type == "FOUNDATION" {
            foundation_modules.push(code);
        } else {
            institution_modules.push(code);
        }
    }
    foundation_modules.sort();
    institution_modules.sort();

    // Prasyarat yang diwarisi hanya sah bila modul yang meminta menandainya
    // `inheritable` dan yayasan benar-benar mengaktifkannya.
    let mut inherited = Vec::new();
    let mut conflicts = Vec::new();
    for code in &institution_modules {
        let Some(manifest) = module_catalog::builtin()
            .iter()
            .find(|manifest| manifest.id == *code)
        else {
            continue;
        };
        for dep in &manifest.dependencies.requires {
            if institution_modules.contains(&dep.module) {
                continue;
            }
            if dep.inheritable && foundation_modules.contains(&dep.module) {
                inherited.push(dep.module.clone());
            } else {
                conflicts.push(DependencyConflictDto {
                    module: code.clone(),
                    requires: dep.module.clone(),
                    inheritable: dep.inheritable,
                });
            }
        }
    }
    inherited.sort();
    inherited.dedup();

    let domains: Vec<(String, String)> = sqlx::query_as(
        "SELECT scope_type, hostname
           FROM core_workspace_domains
          WHERE scope_id IN ($1, $2)",
    )
    .bind(link.foundation_id)
    .bind(link.institution_id)
    .fetch_all(&mut *tx)
    .await?;
    let mut foundation_domains: Vec<String> = Vec::new();
    let mut institution_domains: Vec<String> = Vec::new();
    for (scope_type, hostname) in domains {
        if scope_type == "FOUNDATION" {
            foundation_domains.push(hostname);
        } else {
            institution_domains.push(hostname);
        }
    }
    foundation_domains.sort();
    institution_domains.sort();

    let identity: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT
            (SELECT COUNT(*) FROM core_persons
              WHERE owner_institution_id = $1 AND deleted_at IS NULL),
            (SELECT COUNT(*) FROM core_persons
              WHERE owner_foundation_id = $2 AND deleted_at IS NULL),
            (SELECT COUNT(*) FROM core_persons i
               JOIN core_persons f ON f.nik = i.nik AND f.owner_foundation_id = $2
              WHERE i.owner_institution_id = $1
                AND i.deleted_at IS NULL AND f.deleted_at IS NULL),
            (SELECT COUNT(*) FROM core_person_links
              WHERE status = 'CONFIRMED'
                AND left_scope_id = $1 AND right_scope_id = $2)",
    )
    .bind(link.institution_id)
    .bind(link.foundation_id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(Json(ApiResponse::new(PreflightDto {
        link_id,
        status: link.status,
        proposed_mode: link.proposed_mode,
        foundation_id: link.foundation_id,
        institution_id: link.institution_id,
        institution_governance_mode: governance_mode,
        foundation_modules,
        institution_modules,
        inherited_modules: inherited,
        dependency_conflicts: conflicts,
        foundation_domains,
        institution_domains,
        identity: IdentitySummaryDto {
            institution_persons: identity.0,
            foundation_persons: identity.1,
            nik_overlap: identity.2,
            confirmed_links: identity.3,
        },
        sharing_policy_default: "OFF".to_string(),
    })))
}

fn mask_nik(nik: &str) -> String {
    let tail: String = nik
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("***{tail}")
}

/// Rekonsiliasi identitas: NIK sama dan tanggal lahir sama → CONFIRMED; NIK sama
/// tetapi tanggal lahir berbeda → PROPOSED (butuh keputusan manusia). Nama yang
/// berbeda tetap dilaporkan sebagai anomali meski tautan dikonfirmasi.
#[utoipa::path(
    post,
    path = "/api/v1/organization-links/{link_id}/reconcile",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    params(("link_id" = Uuid, Path, description = "id relasi yayasan–lembaga")),
    responses((status = 200, body = ApiResponse<ReconcileReportDto>))
)]
pub async fn reconcile(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(link_id): Path<Uuid>,
) -> Result<Json<ApiResponse<ReconcileReportDto>>, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let link = load_link(&mut tx, link_id).await?;
    ensure_link_actor(&auth, &link)?;
    if link.status != "ACTIVE" {
        return Err(AppError::conflict(
            "LINK_NOT_ACTIVE",
            Some("BR-ORG-03"),
            "Rekonsiliasi identitas hanya berlaku pada relasi yang sudah aktif.",
        ));
    }
    ensure_institution_admin(&state, &auth, link.institution_id).await?;

    let pairs: Vec<(
        Uuid,
        String,
        chrono::NaiveDate,
        String,
        Uuid,
        chrono::NaiveDate,
        String,
    )> = sqlx::query_as(
        "SELECT i.id, i.nik, i.birth_date, i.full_name,
                    f.id, f.birth_date, f.full_name
               FROM core_persons i
               JOIN core_persons f
                 ON f.nik = i.nik
                AND f.owner_foundation_id = $2
                AND f.deleted_at IS NULL
              WHERE i.owner_institution_id = $1
                AND i.deleted_at IS NULL
              ORDER BY i.nik, f.id",
    )
    .bind(link.institution_id)
    .bind(link.foundation_id)
    .fetch_all(&mut *tx)
    .await?;

    let mut confirmed = 0i64;
    let mut proposed = 0i64;
    let mut already_linked = 0i64;
    let mut anomalies = Vec::new();

    for (inst_id, nik, inst_birth, inst_name, found_id, found_birth, found_name) in &pairs {
        let existing: Option<String> = sqlx::query_scalar(
            "SELECT status FROM core_person_links
              WHERE left_person_id = $1 AND right_person_id = $2",
        )
        .bind(inst_id)
        .bind(found_id)
        .fetch_optional(&mut *tx)
        .await?;
        if existing.is_some() {
            already_linked += 1;
            continue;
        }

        let same_birth = inst_birth == found_birth;
        let status = if same_birth { "CONFIRMED" } else { "PROPOSED" };
        sqlx::query(
            "INSERT INTO core_person_links
                 (id, left_person_id, right_person_id, left_scope_type, left_scope_id,
                  right_scope_type, right_scope_id, status, created_by,
                  confirmed_by, confirmed_at)
             VALUES ($1, $2, $3, 'INSTITUTION', $4, 'FOUNDATION', $5, $6, $7,
                     CASE WHEN $6 = 'CONFIRMED' THEN $7 END,
                     CASE WHEN $6 = 'CONFIRMED' THEN NOW() END)
             ON CONFLICT (left_person_id, right_person_id) DO NOTHING",
        )
        .bind(Uuid::now_v7())
        .bind(inst_id)
        .bind(found_id)
        .bind(link.institution_id)
        .bind(link.foundation_id)
        .bind(status)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;

        if same_birth {
            confirmed += 1;
        } else {
            proposed += 1;
            anomalies.push(AnomalyDto {
                kind: "BIRTH_DATE_MISMATCH".to_string(),
                nik: mask_nik(nik),
                institution_person_id: *inst_id,
                foundation_person_id: Some(*found_id),
                detail: format!(
                    "Tanggal lahir berbeda (lembaga {inst_birth}, yayasan {found_birth}); tautan menunggu keputusan."
                ),
            });
        }
        if inst_name != found_name {
            anomalies.push(AnomalyDto {
                kind: "NAME_MISMATCH".to_string(),
                nik: mask_nik(nik),
                institution_person_id: *inst_id,
                foundation_person_id: Some(*found_id),
                detail: format!("Nama berbeda: \"{inst_name}\" vs \"{found_name}\"."),
            });
        }
    }

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: Some(link.foundation_id),
            institution_id: Some(link.institution_id),
            entity_table: "core_foundation_institution_links",
            entity_id: link_id,
            action: "ORG_RECONCILED",
            before_state: None,
            after_state: Some(serde_json::json!({
                "confirmed": confirmed,
                "proposed": proposed,
                "already_linked": already_linked,
                "anomalies": anomalies.len(),
            })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(ReconcileReportDto {
        confirmed,
        proposed,
        already_linked,
        anomalies,
    })))
}
