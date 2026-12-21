//! Anjungan Mandiri: pendaftaran perangkat layar mandiri, kode pasangan
//! perangkat, dan sinyal hidup perangkat.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, PaginatedResponse};
use rand::Rng;
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::common::{self, ListQuery, Listing, StatusRequest};

const DEVICES: Listing = Listing {
    table: "m_kiosk.ksk_devices",
    search: Some("name"),
    has_status: true,
    parent: None,
};

pub const FEATURES: &[&str] = &["BALANCE", "SCHEDULE", "ATTENDANCE", "QUEUE"];

#[derive(Debug, Deserialize)]
pub struct DeviceRequest {
    pub name: String,
    pub location: Option<String>,
    pub features: Option<Vec<String>>,
}

/// Kode pasangan 8 karakter tanpa huruf/angka yang mirip (0/O, 1/I).
pub fn pairing_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::thread_rng();
    (0..8)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect()
}

pub async fn list_kiosk_devices(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    Ok(Json(common::page(&state, &auth, &DEVICES, &query).await?))
}

pub async fn create_kiosk_device(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<DeviceRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let name = common::required(
        &req.name,
        "DEVICE_NAME_REQUIRED",
        "Nama perangkat wajib diisi.",
    )?;
    let features: Vec<String> = match &req.features {
        Some(list) if !list.is_empty() => list.iter().map(|f| f.trim().to_uppercase()).collect(),
        _ => vec!["BALANCE".into(), "SCHEDULE".into(), "ATTENDANCE".into()],
    };
    if features
        .iter()
        .any(|feature| !FEATURES.contains(&feature.as_str()))
    {
        return Err(AppError::bad_request(
            "INVALID_FEATURE",
            "Fitur anjungan tidak dikenal.",
        ));
    }
    let (scope_type, scope_id) = common::scope(&auth)?;
    let id = Uuid::now_v7();
    let mut tx = common::tenant_tx(&state, &auth).await?;
    sqlx::query(
        r#"
        INSERT INTO m_kiosk.ksk_devices (id, scope_type, scope_id, name, location, device_code, features)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(name)
    .bind(common::optional(&req.location))
    .bind(pairing_code())
    .bind(&features)
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, DEVICES.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn set_kiosk_device_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let row = common::set_status(
        &mut tx,
        DEVICES.table,
        id,
        scope_type,
        scope_id,
        req.status.trim(),
        &["ACTIVE", "INACTIVE"],
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Ganti kode pasangan (mis. perangkat hilang); kode lama langsung tidak berlaku.
pub async fn rotate_kiosk_code(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let result = sqlx::query(
        "UPDATE m_kiosk.ksk_devices SET device_code = $1, updated_at = NOW() \
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(pairing_code())
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "DEVICE_NOT_FOUND",
            "Perangkat tidak ditemukan.",
        ));
    }
    let row = common::one(&mut tx, DEVICES.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Sinyal hidup perangkat (dipanggil aplikasi anjungan setiap beberapa menit).
pub async fn kiosk_heartbeat(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let result = sqlx::query(
        "UPDATE m_kiosk.ksk_devices SET last_seen_at = NOW() \
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'ACTIVE'",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "DEVICE_NOT_FOUND",
            "Perangkat aktif tidak ditemukan.",
        ));
    }
    let row = common::one(&mut tx, DEVICES.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_code_has_no_ambiguous_characters() {
        for _ in 0..50 {
            let code = pairing_code();
            assert_eq!(code.len(), 8);
            assert!(!code.contains(['0', 'O', '1', 'I']));
        }
    }
}
