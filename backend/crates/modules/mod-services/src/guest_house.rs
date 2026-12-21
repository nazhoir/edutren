//! Penginapan Tamu: kamar tamu, pemesanan untuk wali yang berkunjung, dan cek
//! ketersediaan. Basis data menolak pemesanan aktif yang tanggalnya bertumpuk.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::NaiveDate;
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, PaginatedResponse};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::common::{self, ListQuery, Listing, StatusRequest};

const ROOMS: Listing = Listing {
    table: "m_guest_house.gst_rooms",
    search: Some("name"),
    has_status: true,
    parent: None,
};
const BOOKINGS: Listing = Listing {
    table: "m_guest_house.gst_bookings",
    search: Some("guest_name"),
    has_status: true,
    parent: Some("room_id"),
};

#[derive(Debug, Deserialize)]
pub struct RoomRequest {
    pub name: String,
    pub capacity: Option<i32>,
    pub rate_minor: Option<i64>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BookingRequest {
    pub room_id: Uuid,
    pub guest_name: String,
    pub guest_phone: Option<String>,
    pub guest_count: Option<i32>,
    pub check_in: NaiveDate,
    pub check_out: NaiveDate,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AvailabilityQuery {
    pub check_in: NaiveDate,
    pub check_out: NaiveDate,
}

pub fn booking_transition_allowed(from: &str, to: &str) -> bool {
    matches!(
        (from, to),
        ("BOOKED", "CHECKED_IN") | ("CHECKED_IN", "CHECKED_OUT") | ("BOOKED", "CANCELLED")
    )
}

pub async fn list_guest_rooms(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AssetManage])?;
    Ok(Json(common::page(&state, &auth, &ROOMS, &query).await?))
}

pub async fn create_guest_room(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<RoomRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AssetManage)?;
    let name = common::required(&req.name, "ROOM_NAME_REQUIRED", "Nama kamar wajib diisi.")?;
    let capacity = req.capacity.unwrap_or(1);
    if !(1..=50).contains(&capacity) || req.rate_minor.is_some_and(|rate| rate < 0) {
        return Err(AppError::bad_request(
            "INVALID_ROOM",
            "Kapasitas 1–50 orang dan tarif tidak boleh negatif.",
        ));
    }
    let (scope_type, scope_id) = common::scope(&auth)?;
    let id = Uuid::now_v7();
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_guest_house.gst_rooms (id, scope_type, scope_id, name, capacity, rate_minor, note)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (scope_type, scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(name)
    .bind(capacity)
    .bind(req.rate_minor.unwrap_or(0))
    .bind(common::optional(&req.note))
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ROOM_EXISTS",
            None,
            "Nama kamar ini sudah ada.",
        ));
    }
    let row = common::one(&mut tx, ROOMS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_guest_bookings(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AssetManage])?;
    Ok(Json(common::page(&state, &auth, &BOOKINGS, &query).await?))
}

pub async fn create_guest_booking(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<BookingRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AssetManage)?;
    let guest = common::required(
        &req.guest_name,
        "GUEST_NAME_REQUIRED",
        "Nama tamu wajib diisi.",
    )?;
    if req.check_out <= req.check_in {
        return Err(AppError::bad_request(
            "INVALID_DATES",
            "Tanggal keluar harus sesudah tanggal masuk.",
        ));
    }
    let guests = req.guest_count.unwrap_or(1);
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let room: Option<(i32, String)> = sqlx::query_as(
        "SELECT capacity, status FROM m_guest_house.gst_rooms WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.room_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (capacity, status) =
        room.ok_or_else(|| AppError::not_found("ROOM_NOT_FOUND", "Kamar tidak ditemukan."))?;
    if status != "ACTIVE" {
        return Err(AppError::conflict(
            "ROOM_INACTIVE",
            None,
            "Kamar ini sedang tidak dipakai.",
        ));
    }
    if guests < 1 || guests > capacity {
        return Err(AppError::bad_request(
            "OVER_CAPACITY",
            format!("Kamar ini muat {capacity} orang."),
        ));
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_guest_house.gst_bookings
            (id, scope_type, scope_id, room_id, guest_name, guest_phone, guest_count, check_in, check_out, note)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.room_id)
    .bind(guest)
    .bind(common::optional(&req.guest_phone))
    .bind(guests)
    .bind(req.check_in)
    .bind(req.check_out)
    .bind(common::optional(&req.note))
    .execute(&mut *tx)
    .await;
    match inserted {
        Ok(_) => {}
        Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some("23P01") => {
            return Err(AppError::conflict(
                "ROOM_ALREADY_BOOKED",
                None,
                "Kamar sudah dipesan pada tanggal itu.",
            ));
        }
        Err(error) => return Err(error.into()),
    }
    let row = common::one(&mut tx, BOOKINGS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn set_guest_booking_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AssetManage)?;
    let target = req.status.trim();
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let current: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_guest_house.gst_bookings WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let current = current
        .ok_or_else(|| AppError::not_found("BOOKING_NOT_FOUND", "Pemesanan tidak ditemukan."))?;
    if !booking_transition_allowed(&current, target) {
        return Err(AppError::conflict(
            "INVALID_BOOKING_TRANSITION",
            None,
            format!("Pemesanan berstatus {current} tidak bisa diubah ke {target}."),
        ));
    }
    let row = common::set_status(
        &mut tx,
        BOOKINGS.table,
        id,
        scope_type,
        scope_id,
        target,
        &["CHECKED_IN", "CHECKED_OUT", "CANCELLED"],
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Kamar aktif yang kosong pada rentang tanggal.
pub async fn guest_room_availability(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<AvailabilityQuery>,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    require_read_permission(&auth, &[Permission::AssetManage])?;
    if query.check_out <= query.check_in {
        return Err(AppError::bad_request(
            "INVALID_DATES",
            "Tanggal keluar harus sesudah tanggal masuk.",
        ));
    }
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        r#"
        SELECT to_jsonb(r) FROM m_guest_house.gst_rooms r
        WHERE r.scope_type = $1 AND r.scope_id = $2 AND r.status = 'ACTIVE'
          AND NOT EXISTS (
              SELECT 1 FROM m_guest_house.gst_bookings b
              WHERE b.room_id = r.id AND b.status IN ('BOOKED', 'CHECKED_IN')
                AND daterange(b.check_in, b.check_out, '[)') && daterange($3, $4, '[)'))
        ORDER BY r.name
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(query.check_in)
    .bind(query.check_out)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn booking_transitions() {
        assert!(booking_transition_allowed("BOOKED", "CHECKED_IN"));
        assert!(booking_transition_allowed("CHECKED_IN", "CHECKED_OUT"));
        assert!(!booking_transition_allowed("CHECKED_OUT", "BOOKED"));
        assert!(!booking_transition_allowed("CHECKED_IN", "CANCELLED"));
    }
}
