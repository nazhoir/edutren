//! School Transport: fleet, routes, regular passengers, and attendance in the vehicle.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use edutren_core::notifications::GuardianNotice;
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::refs::{ensure_in_use, ensure_reference};
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, PaginatedResponse};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::common::{self, ListQuery, Listing};

const VEHICLES: Listing = Listing {
    table: "m_transport.trn_vehicles",
    search: Some("plate_no"),
    has_status: true,
    parent: None,
};
const ROUTES: Listing = Listing {
    table: "m_transport.trn_routes",
    search: Some("name"),
    has_status: true,
    parent: Some("vehicle_id"),
};
const PASSENGERS: Listing = Listing {
    table: "m_transport.trn_passengers",
    search: Some("passenger_name"),
    has_status: false,
    parent: Some("route_id"),
};
const BOARDINGS: Listing = Listing {
    table: "m_transport.trn_boardings",
    search: None,
    has_status: false,
    parent: Some("route_id"),
};

#[derive(Debug, Deserialize)]
pub struct VehicleRequest {
    pub plate_no: String,
    pub name: Option<String>,
    pub capacity: Option<i32>,
    pub driver_name: Option<String>,
    pub driver_phone: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RouteRequest {
    pub name: String,
    pub vehicle_id: Option<Uuid>,
    pub departs_at: Option<chrono::NaiveTime>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PassengerRequest {
    pub route_id: Uuid,
    pub passenger_name: Option<String>,
    pub person_id: Option<Uuid>,
    pub stop_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BoardingRequest {
    pub passenger_id: Uuid,
    pub direction: String,
}

pub async fn list_transport_vehicles(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AssetManage])?;
    Ok(Json(common::page(&state, &auth, &VEHICLES, &query).await?))
}

pub async fn create_transport_vehicle(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<VehicleRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AssetManage)?;
    let plate = common::required(&req.plate_no, "PLATE_REQUIRED", "Nomor polisi wajib diisi.")?
        .to_uppercase();
    let capacity = req.capacity.unwrap_or(1);
    if !(1..=100).contains(&capacity) {
        return Err(AppError::bad_request(
            "INVALID_CAPACITY",
            "Kapasitas harus 1 sampai 100 orang.",
        ));
    }
    let (scope_type, scope_id) = common::scope(&auth)?;
    let id = Uuid::now_v7();
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_transport.trn_vehicles
            (id, scope_type, scope_id, plate_no, name, capacity, driver_name, driver_phone)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (scope_type, scope_id, plate_no) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&plate)
    .bind(common::optional(&req.name))
    .bind(capacity)
    .bind(common::optional(&req.driver_name))
    .bind(common::optional(&req.driver_phone))
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "VEHICLE_EXISTS",
            None,
            "Nomor polisi ini sudah terdaftar.",
        ));
    }
    let row = common::one(&mut tx, VEHICLES.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_transport_routes(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AssetManage])?;
    Ok(Json(common::page(&state, &auth, &ROUTES, &query).await?))
}

pub async fn create_transport_route(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<RouteRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AssetManage)?;
    let name = common::required(&req.name, "ROUTE_NAME_REQUIRED", "Nama rute wajib diisi.")?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    if let Some(vehicle_id) = req.vehicle_id {
        common::one(&mut tx, VEHICLES.table, vehicle_id, scope_type, scope_id).await?;
        ensure_in_use(
            &mut *tx,
            VEHICLES.table,
            "vehicle_id",
            Some(vehicle_id),
            &["INACTIVE"],
            "Kendaraan ini sedang tidak dipakai. Pilih kendaraan lain.",
        )
        .await?;
    }
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_transport.trn_routes (id, scope_type, scope_id, name, vehicle_id, departs_at, note) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(name)
    .bind(req.vehicle_id)
    .bind(req.departs_at)
    .bind(common::optional(&req.note))
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, ROUTES.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_transport_passengers(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AssetManage])?;
    Ok(Json(
        common::page(&state, &auth, &PASSENGERS, &query).await?,
    ))
}

/// Add a regular passenger; a route's passenger count may not exceed its vehicle's capacity.
pub async fn create_transport_passenger(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<PassengerRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AssetManage)?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    ensure_reference(&mut *tx, "persons", "person_id", &auth, req.person_id).await?;
    let name = common::person_name(
        &mut tx,
        &req.passenger_name,
        req.person_id,
        "PASSENGER_NAME_REQUIRED",
        "Nama penumpang wajib diisi atau pilih dari data.",
    )
    .await?;
    // Lock the route first, then count in a separate statement: a request that waited for
    // the lock must see passengers committed by the request that held it.
    let capacity: Option<Option<i32>> = sqlx::query_scalar(
        r#"
        SELECT v.capacity
        FROM m_transport.trn_routes r
        LEFT JOIN m_transport.trn_vehicles v ON v.id = r.vehicle_id
        WHERE r.id = $1 AND r.scope_type = $2 AND r.scope_id = $3
        FOR UPDATE OF r
        "#,
    )
    .bind(req.route_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let capacity =
        capacity.ok_or_else(|| AppError::not_found("ROUTE_NOT_FOUND", "Rute tidak ditemukan."))?;
    ensure_in_use(
        &mut *tx,
        ROUTES.table,
        "route_id",
        Some(req.route_id),
        &["INACTIVE"],
        "Rute ini sedang tidak berjalan. Pilih rute lain.",
    )
    .await?;
    let taken: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM m_transport.trn_passengers
         WHERE route_id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.route_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    if let Some(capacity) = capacity
        && taken >= i64::from(capacity)
    {
        return Err(AppError::conflict(
            "ROUTE_FULL",
            None,
            format!("Kendaraan rute ini hanya muat {capacity} orang."),
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_transport.trn_passengers (id, scope_type, scope_id, route_id, person_id, passenger_name, stop_name)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.route_id)
    .bind(req.person_id)
    .bind(name)
    .bind(common::optional(&req.stop_name))
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, PASSENGERS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_transport_boardings(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AssetManage])?;
    Ok(Json(common::page(&state, &auth, &BOARDINGS, &query).await?))
}

/// Catat penumpang naik (jemput) atau turun (antar).
pub async fn record_transport_boarding(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<BoardingRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AssetManage)?;
    let direction = req.direction.trim();
    if !["PICKUP", "DROPOFF"].contains(&direction) {
        return Err(AppError::bad_request(
            "INVALID_DIRECTION",
            "Pilih jemput atau antar.",
        ));
    }
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let passenger = common::one(
        &mut tx,
        PASSENGERS.table,
        req.passenger_id,
        scope_type,
        scope_id,
    )
    .await?;
    let route_id = passenger
        .get("route_id")
        .and_then(Value::as_str)
        .and_then(|id| Uuid::parse_str(id).ok())
        .ok_or_else(|| AppError::not_found("ROUTE_NOT_FOUND", "Rute tidak ditemukan."))?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_transport.trn_boardings (id, scope_type, scope_id, route_id, passenger_id, direction) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(route_id)
    .bind(req.passenger_id)
    .bind(direction)
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, BOARDINGS.table, id, scope_type, scope_id).await?;
    let person = passenger
        .get("person_id")
        .and_then(Value::as_str)
        .and_then(|id| Uuid::parse_str(id).ok());
    if let Some(person_id) = person
        && let Some(student_id) =
            edutren_core::people::student_of_person(&mut *tx, scope_type, scope_id, person_id)
                .await?
    {
        GuardianNotice::new(
            &auth,
            student_id,
            "transport.boarding.recorded",
            "/guardian/notifications",
            format!("transport-boarding:{id}"),
            [
                (
                    "what",
                    if direction == "PICKUP" {
                        "sudah naik kendaraan jemputan"
                    } else {
                        "sudah turun dari kendaraan antar jemput"
                    }
                    .to_string(),
                ),
                (
                    "at",
                    (chrono::Utc::now() + chrono::Duration::hours(7))
                        .format("%H.%M WIB")
                        .to_string(),
                ),
            ],
        )
        .enqueue(&mut tx)
        .await?;
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Today's manifest: route passengers with their latest pick-up/drop-off status.
pub async fn transport_route_manifest(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    require_read_permission(&auth, &[Permission::AssetManage])?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    common::one(&mut tx, ROUTES.table, id, scope_type, scope_id).await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        r#"
        SELECT jsonb_build_object(
                   'passenger_id', p.id, 'passenger_name', p.passenger_name, 'stop_name', p.stop_name,
                   'picked_up_at', (SELECT MAX(b.boarded_at) FROM m_transport.trn_boardings b
                                    WHERE b.passenger_id = p.id AND b.direction = 'PICKUP'
                                      AND b.boarded_at >= date_trunc('day', NOW())),
                   'dropped_off_at', (SELECT MAX(b.boarded_at) FROM m_transport.trn_boardings b
                                      WHERE b.passenger_id = p.id AND b.direction = 'DROPOFF'
                                        AND b.boarded_at >= date_trunc('day', NOW())))
        FROM m_transport.trn_passengers p
        WHERE p.route_id = $1 AND p.scope_type = $2 AND p.scope_id = $3
        ORDER BY p.stop_name NULLS LAST, p.passenger_name
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}
