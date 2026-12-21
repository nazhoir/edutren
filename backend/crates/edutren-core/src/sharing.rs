//! Shared dataset catalog, two-sided policies, and the Sharing
//! Gateway.
//!
//! Datasets come from module manifests (`sharing.datasets`); only datasets
//! that are actually served have an entry here, so manifest ids
//! without a read model cannot be read. Every read through
//! `/api/v1/shared/{dataset}` goes through one transaction: the policy is checked,
//! rows are read in the **owner's** tenant context, masks are applied, and the access
//! log is written. Without an active policy the result is a 404 with no leak.
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::middleware::AuthContext;
use crate::permissions::{Permission, require_permission};
use crate::state::AppState;

/// Row limit per call so one request does not pull the whole table.
/// `shortcut: no pagination; add a cursor when datasets grow large`.
const MAX_ROWS: i64 = 500;

/// Read models served by the gateway. Columns and SQL are written here (not from
/// user input), so there is no SQL injection path.
struct Dataset {
    id: &'static str,
    modes: &'static [&'static str],
    table: &'static str,
    columns: &'static [&'static str],
    maskable: &'static [&'static str],
    aggregate_sql: &'static str,
    permission: Permission,
}

const DATASETS: &[Dataset] = &[
    Dataset {
        id: "students.directory",
        modes: &["AGGREGATE", "READ"],
        table: "m_students.mod_students",
        columns: &["id", "nisn", "nis", "full_name", "grade", "status"],
        maskable: &["full_name", "nisn", "nis"],
        aggregate_sql: "SELECT grade, status, COUNT(*)::int8 AS total
                          FROM m_students.mod_students
                         WHERE scope_type = $1 AND scope_id = $2
                         GROUP BY grade, status
                         ORDER BY grade NULLS LAST, status",
        permission: Permission::AcademicRead,
    },
    Dataset {
        id: "employees.directory",
        modes: &["AGGREGATE", "READ"],
        table: "m_employees.mod_employees",
        columns: &["id", "full_name", "position", "status"],
        maskable: &["full_name"],
        aggregate_sql: "SELECT position, status, COUNT(*)::int8 AS total
                          FROM m_employees.mod_employees
                         WHERE scope_type = $1 AND scope_id = $2
                         GROUP BY position, status
                         ORDER BY position NULLS LAST, status",
        permission: Permission::HrRead,
    },
    Dataset {
        id: "invoicing.receivable_summary",
        modes: &["AGGREGATE", "READ"],
        table: "m_invoicing.mod_invoices",
        columns: &[
            "invoice_number",
            "student_id",
            "total_minor",
            "paid_minor",
            "status",
            "created_at",
        ],
        maskable: &["invoice_number"],
        aggregate_sql: "SELECT status,
                               COUNT(*)::int8 AS invoices,
                               COALESCE(SUM(total_minor), 0)::int8 AS total_minor,
                               COALESCE(SUM(paid_minor), 0)::int8 AS paid_minor
                          FROM m_invoicing.mod_invoices
                         WHERE scope_type = $1 AND scope_id = $2
                         GROUP BY status
                         ORDER BY status",
        permission: Permission::FinanceRead,
    },
    Dataset {
        id: "academic.enrollment_stats",
        modes: &["AGGREGATE"],
        table: "m_students.mod_students",
        columns: &[],
        maskable: &[],
        aggregate_sql: "SELECT grade, COUNT(*)::int8 AS students
                          FROM m_students.mod_students
                         WHERE scope_type = $1 AND scope_id = $2
                         GROUP BY grade
                         ORDER BY grade NULLS LAST",
        permission: Permission::AcademicRead,
    },
];

fn dataset_of(id: &str) -> Option<&'static Dataset> {
    DATASETS.iter().find(|dataset| dataset.id == id)
}

/// Modes served for one dataset, used by the federation module so it does not
/// grant a wider mode than the core gateway knows.
pub fn dataset_modes(id: &str) -> Option<&'static [&'static str]> {
    dataset_of(id).map(|dataset| dataset.modes)
}

fn mode_rank(mode: &str) -> Option<u8> {
    match mode {
        "AGGREGATE" => Some(1),
        "READ" => Some(2),
        "READ_WRITE" => Some(3),
        _ => None,
    }
}

/// Effective mode of the two policy chains: the narrowest wins.
fn narrower(left: &str, right: &str) -> String {
    match (mode_rank(left), mode_rank(right)) {
        (Some(a), Some(b)) if a <= b => left.to_string(),
        (Some(_), Some(_)) => right.to_string(),
        _ => "AGGREGATE".to_string(),
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/datasets", get(list_datasets))
        .route("/policies", get(list_policies).post(create_policy))
        .route("/policies/{id}/approve", post(approve_policy))
        .route("/policies/{id}/revoke", post(revoke_policy))
}

/// Gateway baca. Dipasang terpisah di `/api/v1/shared`.
pub fn gateway_router() -> Router<AppState> {
    Router::new().route("/{dataset}", get(read_dataset))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DatasetDto {
    pub id: String,
    pub classification: String,
    pub modes: Vec<String>,
    /// Columns that may be masked (used by the policy UI).
    pub maskable: Vec<String>,
    /// `true` when a read model is available; manifest datasets without a read model
    /// are shown as unavailable, not silently failing.
    pub supported: bool,
}

#[utoipa::path(
    get,
    path = "/api/v1/sharing/datasets",
    tag = "Sharing",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<DatasetDto>>))
)]
pub async fn list_datasets(
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<DatasetDto>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let mut items: Vec<DatasetDto> = crate::module_catalog::sharing_datasets()
        .into_iter()
        .map(|(id, classification, modes)| {
            let maskable = dataset_of(&id)
                .map(|dataset| {
                    dataset
                        .maskable
                        .iter()
                        .map(|column| column.to_string())
                        .collect()
                })
                .unwrap_or_default();
            DatasetDto {
                supported: dataset_of(&id).is_some(),
                maskable,
                id,
                classification,
                modes,
            }
        })
        .collect();
    items.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(Json(ApiResponse::new(items)))
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct SharingPolicyDto {
    pub id: Uuid,
    pub dataset_id: String,
    pub owner_scope_type: String,
    pub owner_scope_id: Uuid,
    pub grantee_scope_type: String,
    pub grantee_scope_id: Uuid,
    pub mode: String,
    pub mask_columns: Vec<String>,
    pub row_filter: Option<Value>,
    pub valid_from: Option<DateTime<Utc>>,
    pub valid_until: Option<DateTime<Utc>>,
    pub owner_approved_at: Option<DateTime<Utc>>,
    pub grantee_approved_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

const POLICY_COLUMNS: &str = "id, dataset_id, owner_scope_type, owner_scope_id,
     grantee_scope_type, grantee_scope_id, mode, mask_columns, row_filter,
     valid_from, valid_until, owner_approved_at, grantee_approved_at, revoked_at, created_at";

#[utoipa::path(
    get,
    path = "/api/v1/sharing/policies",
    tag = "Sharing",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<SharingPolicyDto>>))
)]
pub async fn list_policies(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<SharingPolicyDto>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, SharingPolicyDto>(&format!(
        "SELECT {POLICY_COLUMNS} FROM core_sharing_policies ORDER BY created_at DESC"
    ))
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreatePolicyRequest {
    pub dataset_id: String,
    pub mode: String,
    #[serde(default)]
    pub mask_columns: Vec<String>,
    #[serde(default)]
    pub row_filter: Option<Map<String, Value>>,
    #[serde(default)]
    pub valid_from: Option<DateTime<Utc>>,
    #[serde(default)]
    pub valid_until: Option<DateTime<Utc>>,
    /// A foundation can pick specific partner institutions; an institution cannot pick
    /// (its partner is always its foundation).
    #[serde(default)]
    pub grantee_scope_id: Option<Uuid>,
}

/// The other side of a policy is decided from the foundation's **MANAGED** institutions,
/// not from body input: policies can only target partners that are already
/// linked, so data cannot be sent to a foreign workspace.
async fn counterpart_of(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    requested: Option<Uuid>,
) -> Result<(String, Uuid), AppError> {
    let row = if scope_type == "FOUNDATION" {
        sqlx::query(
            "SELECT 'INSTITUTION' AS side, id AS counterpart_id
               FROM core_institutions
              WHERE foundation_id = $1 AND governance_mode = 'MANAGED' AND deleted_at IS NULL
                AND ($2::uuid IS NULL OR id = $2::uuid)
              ORDER BY created_at LIMIT 1",
        )
        .bind(scope_id)
        .bind(requested)
        .fetch_optional(&mut **tx)
        .await?
    } else {
        sqlx::query(
            "SELECT 'FOUNDATION' AS side, foundation_id AS counterpart_id
               FROM core_institutions
              WHERE id = $1 AND governance_mode = 'MANAGED' AND foundation_id IS NOT NULL
                AND deleted_at IS NULL",
        )
        .bind(scope_id)
        .fetch_optional(&mut **tx)
        .await?
    };
    let Some(row) = row else {
        return Err(AppError::bad_request(
            "SHARING_COUNTERPART_REQUIRED",
            "Tidak ada relasi yayasan–lembaga aktif untuk membagikan dataset ini.",
        ));
    };
    Ok((row.get("side"), row.get("counterpart_id")))
}

#[utoipa::path(
    post,
    path = "/api/v1/sharing/policies",
    tag = "Sharing",
    security(("bearer_auth" = [])),
    request_body = CreatePolicyRequest,
    responses((status = 200, body = ApiResponse<SharingPolicyDto>))
)]
pub async fn create_policy(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(payload): Json<CreatePolicyRequest>,
) -> Result<Json<ApiResponse<SharingPolicyDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let dataset = dataset_of(&payload.dataset_id).ok_or_else(|| {
        AppError::not_found(
            "SHARING_DATASET_NOT_FOUND",
            "Dataset berbagi tidak dikenal.",
        )
    })?;
    if !dataset.modes.contains(&payload.mode.as_str()) {
        return Err(AppError::bad_request(
            "SHARING_MODE_UNSUPPORTED",
            "Mode tidak didukung dataset ini.",
        ));
    }
    if payload
        .mask_columns
        .iter()
        .any(|column| !dataset.maskable.contains(&column.as_str()))
    {
        return Err(AppError::bad_request(
            "SHARING_MASK_UNKNOWN_COLUMN",
            "Kolom masker bukan kolom yang dapat dimasker dataset ini.",
        ));
    }
    let row_filter = validate_filter(dataset, payload.row_filter.as_ref())?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope_type = scope_type.as_str().to_string();
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let (other_type, other_id) =
        counterpart_of(&mut tx, &scope_type, scope_id, payload.grantee_scope_id).await?;
    // The proposer is always the data owner (the one offering); the partner must approve.
    let owner = (scope_type.clone(), scope_id);
    let grantee = (other_type, other_id);
    let id = Uuid::now_v7();
    let existing: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM core_sharing_policies
          WHERE dataset_id = $1 AND owner_scope_type = $2 AND owner_scope_id = $3
            AND grantee_scope_type = $4 AND grantee_scope_id = $5",
    )
    .bind(&payload.dataset_id)
    .bind(&owner.0)
    .bind(owner.1)
    .bind(&grantee.0)
    .bind(grantee.1)
    .fetch_optional(&mut *tx)
    .await?;
    if existing.is_some() {
        return Err(AppError::conflict(
            "SHARING_POLICY_EXISTS",
            None,
            "Kebijakan untuk pasangan ini sudah ada; cabut dulu bila ingin mengubahnya.",
        ));
    }

    sqlx::query(
        "INSERT INTO core_sharing_policies
             (id, dataset_id, owner_scope_type, owner_scope_id, grantee_scope_type,
              grantee_scope_id, mode, mask_columns, row_filter, valid_from, valid_until,
              owner_approved_at, owner_approved_by, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NOW(), $12, $12)",
    )
    .bind(id)
    .bind(&payload.dataset_id)
    .bind(&owner.0)
    .bind(owner.1)
    .bind(&grantee.0)
    .bind(grantee.1)
    .bind(&payload.mode)
    .bind(&payload.mask_columns)
    .bind(row_filter.as_ref())
    .bind(payload.valid_from)
    .bind(payload.valid_until)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_sharing_policies",
            entity_id: id,
            action: "SHARING_POLICY_PROPOSED",
            before_state: None,
            after_state: Some(json!({
                "dataset_id": payload.dataset_id,
                "mode": payload.mode,
                "owner": {"scope_type": owner.0, "scope_id": owner.1},
                "grantee": {"scope_type": grantee.0, "scope_id": grantee.1},
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    let created = fetch_policy(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(created)))
}

fn validate_filter(
    dataset: &Dataset,
    filter: Option<&Map<String, Value>>,
) -> Result<Option<Value>, AppError> {
    let Some(filter) = filter else {
        return Ok(None);
    };
    for (column, value) in filter {
        if !dataset.columns.contains(&column.as_str()) {
            return Err(AppError::bad_request(
                "SHARING_FILTER_UNKNOWN_COLUMN",
                "Kolom filter bukan kolom dataset ini.",
            ));
        }
        if !value.is_string() && !value.is_number() && !value.is_boolean() {
            return Err(AppError::bad_request(
                "SHARING_FILTER_INVALID",
                "Nilai filter harus skalar.",
            ));
        }
    }
    Ok(Some(Value::Object(filter.clone())))
}

async fn fetch_policy(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: Uuid,
) -> Result<SharingPolicyDto, AppError> {
    sqlx::query_as::<_, SharingPolicyDto>(&format!(
        "SELECT {POLICY_COLUMNS} FROM core_sharing_policies WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| AppError::not_found("SHARING_POLICY_NOT_FOUND", "Kebijakan tidak ditemukan."))
}

#[utoipa::path(
    post,
    path = "/api/v1/sharing/policies/{id}/approve",
    tag = "Sharing",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "id kebijakan")),
    responses((status = 200, body = ApiResponse<SharingPolicyDto>))
)]
pub async fn approve_policy(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<SharingPolicyDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope_type = scope_type.as_str().to_string();
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let policy = fetch_policy(&mut tx, id).await?;
    let is_owner = policy.owner_scope_type == scope_type && policy.owner_scope_id == scope_id;
    let is_grantee = policy.grantee_scope_type == scope_type && policy.grantee_scope_id == scope_id;
    if !is_owner && !is_grantee {
        return Err(AppError::forbidden(
            "SHARING_POLICY_NOT_YOURS",
            None,
            "Kebijakan ini bukan milik ruang kerja aktif.",
        ));
    }
    if policy.revoked_at.is_some() {
        return Err(AppError::conflict(
            "SHARING_POLICY_REVOKED",
            None,
            "Kebijakan sudah dicabut.",
        ));
    }
    let already = if is_owner {
        policy.owner_approved_at.is_some()
    } else {
        policy.grantee_approved_at.is_some()
    };
    if already {
        return Err(AppError::conflict(
            "SHARING_POLICY_ALREADY_APPROVED",
            None,
            "Ruang kerja ini sudah menyetujui kebijakan tersebut.",
        ));
    }
    sqlx::query(
        "UPDATE core_sharing_policies
            SET owner_approved_at = CASE WHEN $2 THEN NOW() ELSE owner_approved_at END,
                owner_approved_by = CASE WHEN $2 THEN $3 ELSE owner_approved_by END,
                grantee_approved_at = CASE WHEN $2 THEN grantee_approved_at ELSE NOW() END,
                grantee_approved_by = CASE WHEN $2 THEN grantee_approved_by ELSE $3 END,
                updated_at = NOW()
          WHERE id = $1",
    )
    .bind(id)
    .bind(is_owner)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_sharing_policies",
            entity_id: id,
            action: "SHARING_POLICY_APPROVED",
            before_state: None,
            after_state: Some(json!({"side": if is_owner { "OWNER" } else { "GRANTEE" }})),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    let updated = fetch_policy(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(updated)))
}

#[utoipa::path(
    post,
    path = "/api/v1/sharing/policies/{id}/revoke",
    tag = "Sharing",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "id kebijakan")),
    responses((status = 200, body = ApiResponse<SharingPolicyDto>))
)]
pub async fn revoke_policy(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<SharingPolicyDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope_type = scope_type.as_str().to_string();
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let policy = fetch_policy(&mut tx, id).await?;
    let is_owner = policy.owner_scope_type == scope_type && policy.owner_scope_id == scope_id;
    let is_grantee = policy.grantee_scope_type == scope_type && policy.grantee_scope_id == scope_id;
    // The data owner may always revoke; the recipient may also give up its access.
    if !is_owner && !is_grantee {
        return Err(AppError::forbidden(
            "SHARING_POLICY_NOT_YOURS",
            None,
            "Kebijakan ini bukan milik ruang kerja aktif.",
        ));
    }
    if policy.revoked_at.is_some() {
        return Err(AppError::conflict(
            "SHARING_POLICY_REVOKED",
            None,
            "Kebijakan sudah dicabut.",
        ));
    }
    sqlx::query(
        "UPDATE core_sharing_policies
            SET revoked_at = NOW(), revoked_by = $2, updated_at = NOW()
          WHERE id = $1",
    )
    .bind(id)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_sharing_policies",
            entity_id: id,
            action: "SHARING_POLICY_REVOKED",
            before_state: None,
            after_state: Some(json!({"side": if is_owner { "OWNER" } else { "GRANTEE" }})),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    let updated = fetch_policy(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(updated)))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SharedScopeDto {
    pub scope_type: String,
    pub scope_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SharedDatasetDto {
    pub dataset: String,
    pub mode: String,
    pub owner: SharedScopeDto,
    pub masked_columns: Vec<String>,
    pub rows: Vec<Value>,
}

/// Active policy conditions, qualified per table alias so they are not ambiguous in
/// the two-chain join.
fn active_policy(alias: &str) -> String {
    format!(
        "{alias}.revoked_at IS NULL
       AND ({alias}.valid_from IS NULL OR {alias}.valid_from <= NOW())
       AND ({alias}.valid_until IS NULL OR {alias}.valid_until >= NOW())
       AND {alias}.owner_approved_at IS NOT NULL
       AND {alias}.grantee_approved_at IS NOT NULL"
    )
}

/// Read the owner's rows for one dataset. Used by the core Sharing Gateway and the
/// federation module; mask columns are always filtered to `dataset.maskable` and row
/// filters use columns already validated when the policy was created.
#[allow(clippy::type_complexity)]
pub async fn read_owner_rows(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    dataset_id: &str,
    owner_type: &str,
    owner_id: Uuid,
    mode: &str,
    mask_columns: Vec<String>,
    row_filter: Option<Value>,
) -> Result<(Vec<String>, Vec<Value>), AppError> {
    let dataset = dataset_of(dataset_id).ok_or_else(|| {
        AppError::not_found(
            "SHARING_DATASET_NOT_FOUND",
            "Dataset berbagi tidak dikenal.",
        )
    })?;
    let masked_columns: Vec<String> = mask_columns
        .into_iter()
        .filter(|column| dataset.maskable.contains(&column.as_str()))
        .collect();

    let rows = match mode {
        "AGGREGATE" => {
            let rows = sqlx::query(&format!(
                "SELECT to_jsonb(q) FROM ({}) q",
                dataset.aggregate_sql
            ))
            .bind(owner_type)
            .bind(owner_id)
            .fetch_all(&mut **tx)
            .await?;
            rows.iter()
                .map(|row| row.get::<Value, _>(0))
                .collect::<Vec<_>>()
        }
        _ => {
            let mut sql = format!(
                "SELECT to_jsonb(q) FROM (SELECT {} FROM {} WHERE scope_type = $1 AND scope_id = $2",
                dataset.columns.join(", "),
                dataset.table
            );
            let mut values: Vec<String> = Vec::new();
            if let Some(Value::Object(filter)) = row_filter {
                for (column, value) in &filter {
                    // Columns were already validated against the dataset list on creation.
                    values.push(match value {
                        Value::String(text) => text.clone(),
                        other => other.to_string(),
                    });
                    sql.push_str(&format!(" AND {column}::text = ${}", values.len() + 2));
                }
            }
            sql.push_str(&format!(" LIMIT {MAX_ROWS}) q"));
            let mut query = sqlx::query(&sql).bind(owner_type).bind(owner_id);
            for value in &values {
                query = query.bind(value);
            }
            let rows = query.fetch_all(&mut **tx).await?;
            rows.iter()
                .map(|row| {
                    let mut value: Value = row.get::<Value, _>(0);
                    if let Value::Object(object) = &mut value {
                        for column in &masked_columns {
                            object.insert(column.clone(), Value::String("***".into()));
                        }
                    }
                    value
                })
                .collect::<Vec<_>>()
        }
    };
    Ok((masked_columns, rows))
}

#[utoipa::path(
    get,
    path = "/api/v1/shared/{dataset}",
    tag = "Sharing",
    security(("bearer_auth" = [])),
    params(("dataset" = String, Path, description = "id dataset, mis. students.directory")),
    responses((status = 200, body = ApiResponse<SharedDatasetDto>))
)]
pub async fn read_dataset(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(dataset_id): Path<String>,
) -> Result<Json<ApiResponse<SharedDatasetDto>>, AppError> {
    let dataset = dataset_of(&dataset_id).ok_or_else(|| {
        AppError::not_found(
            "SHARING_DATASET_NOT_FOUND",
            "Dataset berbagi tidak dikenal.",
        )
    })?;
    require_permission(&auth, dataset.permission)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope_type = scope_type.as_str().to_string();

    // Intentional RLS bypass: the owner's rows are read here, and the only
    // access condition is the active policy checked in the same transaction.
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let (owner_type, owner_id, mode, mask_columns, row_filter, policy_id) =
        resolve_access(&mut tx, &dataset_id, &scope_type, scope_id).await?;

    let (masked_columns, rows) = read_owner_rows(
        &mut tx,
        &dataset_id,
        &owner_type,
        owner_id,
        &mode,
        mask_columns,
        row_filter,
    )
    .await?;

    sqlx::query(
        "INSERT INTO core_sharing_access_log
             (id, dataset_id, policy_id, owner_scope_type, owner_scope_id,
              grantee_scope_type, grantee_scope_id, actor_user_id, mode,
              row_count, masked_columns, ip_address)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12::inet)",
    )
    .bind(Uuid::now_v7())
    .bind(&dataset_id)
    .bind(policy_id)
    .bind(&owner_type)
    .bind(owner_id)
    .bind(&scope_type)
    .bind(scope_id)
    .bind(auth.user_id)
    .bind(&mode)
    .bind(rows.len() as i32)
    .bind(&masked_columns)
    .bind(auth.client_ip.as_deref())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(SharedDatasetDto {
        dataset: dataset_id,
        mode,
        owner: SharedScopeDto {
            scope_type: owner_type,
            scope_id: owner_id,
        },
        masked_columns,
        rows,
    })))
}

#[allow(clippy::type_complexity)]
async fn resolve_access(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    dataset_id: &str,
    grantee_type: &str,
    grantee_id: Uuid,
) -> Result<(String, Uuid, String, Vec<String>, Option<Value>, Uuid), AppError> {
    // One policy grants access to the caller. When that policy's owner is a
    // FOUNDATION and the foundation itself receives the dataset from the original owner (an institution),
    // that original owner is what gets read — this is the two-sided chain between institutions.
    let row = sqlx::query(&format!(
        "SELECT g.id AS policy_id, g.owner_scope_type, g.owner_scope_id, g.mode,
                g.mask_columns, g.row_filter,
                up.owner_scope_type AS source_type, up.owner_scope_id AS source_id,
                up.mode AS source_mode, up.mask_columns AS source_mask
           FROM core_sharing_policies g
           LEFT JOIN LATERAL (
                SELECT u.owner_scope_type, u.owner_scope_id, u.mode, u.mask_columns
                  FROM core_sharing_policies u
                 WHERE g.owner_scope_type = 'FOUNDATION'
                   AND u.dataset_id = g.dataset_id
                   AND u.grantee_scope_type = 'FOUNDATION'
                   AND u.grantee_scope_id = g.owner_scope_id
                   AND {}
                 ORDER BY u.created_at DESC LIMIT 1
           ) up ON TRUE
          WHERE g.dataset_id = $1
            AND g.grantee_scope_type = $2
            AND g.grantee_scope_id = $3
            AND {}
          ORDER BY g.created_at DESC LIMIT 1",
        active_policy("u"),
        active_policy("g")
    ))
    .bind(dataset_id)
    .bind(grantee_type)
    .bind(grantee_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(row) = row else {
        // No permission: 404 without leaking the dataset or its owner.
        return Err(AppError::not_found(
            "SHARING_POLICY_NOT_FOUND",
            "Tidak ada kebijakan berbagi aktif untuk dataset ini.",
        ));
    };

    let grant_mode: String = row.get("mode");
    let mut mask: Vec<String> = row.get::<Vec<String>, _>("mask_columns");
    let source_type: Option<String> = row.get("source_type");
    let (owner_type, owner_id, mode) = match source_type {
        Some(source_type) => {
            let source_mode: String = row.get("source_mode");
            mask.extend(row.get::<Vec<String>, _>("source_mask"));
            (
                source_type,
                row.get::<Uuid, _>("source_id"),
                narrower(&grant_mode, &source_mode),
            )
        }
        None => (
            row.get("owner_scope_type"),
            row.get("owner_scope_id"),
            grant_mode,
        ),
    };
    Ok((
        owner_type,
        owner_id,
        mode,
        mask,
        row.get("row_filter"),
        row.get("policy_id"),
    ))
}

/// Used by unit tests and the manifest consistency check.
pub fn dataset_ids() -> Vec<&'static str> {
    DATASETS.iter().map(|dataset| dataset.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The manifest is the catalog's source of truth; every declared dataset
    /// must have a read model in the gateway, and vice versa.
    #[test]
    fn dataset_manifest_dan_read_model_sama() {
        let mut manifest: Vec<String> = crate::module_catalog::sharing_datasets()
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();
        manifest.sort_unstable();
        let mut gateway = dataset_ids();
        gateway.sort_unstable();
        assert_eq!(manifest, gateway);
    }

    /// The two-sided chain uses the narrowest mode.
    #[test]
    fn mode_lebih_sempit_menang() {
        assert_eq!(narrower("READ", "AGGREGATE"), "AGGREGATE");
        assert_eq!(narrower("AGGREGATE", "READ"), "AGGREGATE");
        assert_eq!(narrower("READ_WRITE", "READ"), "READ");
    }
}
