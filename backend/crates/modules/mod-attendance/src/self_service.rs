//! Employees record their own attendance from the phone. The employee, the date, and the time
//! come from the server; the phone only sends where it is.
use axum::{Json, extract::State};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::distance_meters;

#[derive(Debug, Deserialize)]
pub struct PositionRequest {
    pub latitude: f64,
    pub longitude: f64,
    /// Android reports positions that come from a mock location app.
    #[serde(default)]
    pub mocked: bool,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct TodayRow {
    pub id: Uuid,
    pub attendance_date: NaiveDate,
    pub status: String,
    pub method: String,
    pub check_in: DateTime<Utc>,
    pub check_out: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
pub struct TodayDto {
    pub date: NaiveDate,
    pub timezone: String,
    pub employee_id: Option<Uuid>,
    /// Null when the institution has not set its location yet.
    pub radius_m: Option<i32>,
    pub record: Option<TodayRow>,
    pub can_check_in: bool,
    pub can_check_out: bool,
    /// Why neither button works, ready to show.
    pub message: Option<String>,
}

/// Location and local date of the active institution.
#[derive(Debug, FromRow)]
struct Place {
    latitude: Option<f64>,
    longitude: Option<f64>,
    geofence_radius_m: i32,
    timezone: String,
    today: NaiveDate,
}

const LOCATION_NOT_SET: &str =
    "Lokasi lembaga belum diatur. Minta admin mengisinya di Pengaturan, bagian Lokasi presensi.";

async fn place(state: &AppState, auth: &AuthContext) -> Result<Place, AppError> {
    let institution_id = auth.institution_id.ok_or_else(|| {
        AppError::bad_request(
            "INSTITUTION_REQUIRED",
            "Presensi mandiri hanya tersedia di lembaga, bukan di yayasan.",
        )
    })?;
    // An unknown zone name would fail the whole query, so it falls back to Jakarta.
    sqlx::query_as(
        r#"
        SELECT i.latitude::float8 AS latitude, i.longitude::float8 AS longitude,
               i.geofence_radius_m, z.name AS timezone,
               (NOW() AT TIME ZONE z.name)::date AS today
        FROM core_institutions i
        CROSS JOIN LATERAL (
            SELECT COALESCE((SELECT t.name FROM pg_timezone_names t WHERE t.name = i.timezone LIMIT 1),
                            'Asia/Jakarta') AS name
        ) z
        WHERE i.id = $1
        "#,
    )
    .bind(institution_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("INSTITUTION_NOT_FOUND", "Lembaga tidak ditemukan."))
}

/// Refuse positions that are faked, impossible, or outside the institution's radius.
fn check_position(
    center: Option<(f64, f64)>,
    radius_m: i32,
    position: &PositionRequest,
) -> Result<(), AppError> {
    let (center_lat, center_lon) =
        center.ok_or_else(|| AppError::bad_request("LOCATION_NOT_SET", LOCATION_NOT_SET))?;
    if position.mocked {
        return Err(AppError::forbidden(
            "LOCATION_MOCKED",
            Some("BR-ATT-01"),
            "Lokasi berasal dari aplikasi lokasi palsu. Matikan aplikasi itu, lalu coba lagi.",
        ));
    }
    if !(-90.0..=90.0).contains(&position.latitude)
        || !(-180.0..=180.0).contains(&position.longitude)
    {
        return Err(AppError::bad_request(
            "GPS_INVALID",
            "Lokasi dari perangkat tidak valid. Coba lagi.",
        ));
    }
    let distance = distance_meters(
        center_lat,
        center_lon,
        position.latitude,
        position.longitude,
    );
    if distance > f64::from(radius_m) {
        return Err(AppError::forbidden(
            "OUTSIDE_GEOFENCE",
            Some("BR-ATT-01"),
            format!("Lokasi Anda {distance:.0} m dari lembaga, batas {radius_m} m."),
        ));
    }
    Ok(())
}

async fn record_of(
    conn: &mut sqlx::PgConnection,
    scope_id: Uuid,
    employee_id: Uuid,
    date: NaiveDate,
) -> Result<Option<TodayRow>, AppError> {
    Ok(sqlx::query_as(
        "SELECT id, attendance_date, status, method, check_in, check_out
         FROM m_attendance.mod_attendance
         WHERE scope_type = 'INSTITUTION' AND scope_id = $1 AND person_id = $2
           AND person_type = 'GTK' AND attendance_date = $3",
    )
    .bind(scope_id)
    .bind(employee_id)
    .bind(date)
    .fetch_optional(conn)
    .await?)
}

/// Whether check-in and check-out are open for a record. Leave and absence are set by others.
fn open_actions(record: Option<&TodayRow>) -> (bool, bool) {
    match record {
        None => (true, false),
        Some(row) => (
            false,
            row.check_out.is_none() && row.method != "LEAVE" && row.status == "PRESENT",
        ),
    }
}

/// What the phone shows before a button is pressed. Guardians and students have no employee
/// record, so both buttons stay off and they only see the history.
pub async fn today(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<TodayDto>>, AppError> {
    edutren_core::portal_self::staff_actor(&state, &auth).await?;
    let place = place(&state, &auth).await?;
    let employee_id = auth.linked_employee(&state.pool).await?;
    let located = place.latitude.is_some() && place.longitude.is_some();
    let mut dto = TodayDto {
        date: place.today,
        timezone: place.timezone,
        employee_id,
        radius_m: located.then_some(place.geofence_radius_m),
        record: None,
        can_check_in: false,
        can_check_out: false,
        message: None,
    };
    let Some(employee_id) = employee_id else {
        return Ok(Json(ApiResponse::new(dto)));
    };
    let (_, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    dto.record = record_of(&mut tx, scope_id, employee_id, dto.date).await?;
    tx.commit().await?;
    if located {
        (dto.can_check_in, dto.can_check_out) = open_actions(dto.record.as_ref());
    } else {
        dto.message = Some(LOCATION_NOT_SET.to_string());
    }
    Ok(Json(ApiResponse::new(dto)))
}

pub async fn check_in(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<PositionRequest>,
) -> Result<Json<ApiResponse<TodayRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    // Students and guardians hold that permission too, but have no employee record.
    let employee_id = auth.own_employee(&state.pool, None).await?;
    let place = place(&state, &auth).await?;
    check_position(
        place.latitude.zip(place.longitude),
        place.geofence_radius_m,
        &req,
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row: TodayRow = sqlx::query_as(
        r#"
        INSERT INTO m_attendance.mod_attendance
            (id, scope_type, scope_id, person_id, person_type, attendance_date, method,
             latitude, longitude, status, check_in)
        VALUES ($1, $2, $3, $4, 'GTK', $5, 'GPS', $6, $7, 'PRESENT', NOW())
        ON CONFLICT (scope_id, person_id, attendance_date) DO NOTHING
        RETURNING id, attendance_date, status, method, check_in, check_out
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(employee_id)
    .bind(place.today)
    .bind(req.latitude)
    .bind(req.longitude)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::conflict(
            "ALREADY_RECORDED",
            None,
            "Kehadiran Anda hari ini sudah tercatat.",
        )
    })?;
    audit(&mut tx, &auth, row.id, "SELF_CHECK_IN", &row).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn check_out(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<PositionRequest>,
) -> Result<Json<ApiResponse<TodayRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    // Students and guardians hold that permission too, but have no employee record.
    let employee_id = auth.own_employee(&state.pool, None).await?;
    let place = place(&state, &auth).await?;
    check_position(
        place.latitude.zip(place.longitude),
        place.geofence_radius_m,
        &req,
    )?;
    let (_, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = record_of(&mut tx, scope_id, employee_id, place.today).await?;
    let id = match &before {
        Some(row) if open_actions(Some(row)).1 => row.id,
        Some(_) => {
            return Err(AppError::conflict(
                "CHECK_OUT_CLOSED",
                None,
                "Jam pulang hari ini sudah tercatat atau Anda sedang cuti.",
            ));
        }
        None => {
            return Err(AppError::conflict(
                "CHECK_IN_FIRST",
                None,
                "Catat kehadiran masuk dulu sebelum mencatat jam pulang.",
            ));
        }
    };
    let row: TodayRow = sqlx::query_as(
        "UPDATE m_attendance.mod_attendance SET check_out = NOW()
         WHERE id = $1 AND scope_id = $2 AND check_out IS NULL
         RETURNING id, attendance_date, status, method, check_in, check_out",
    )
    .bind(id)
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::conflict(
            "CHECK_OUT_CLOSED",
            None,
            "Jam pulang hari ini sudah tercatat.",
        )
    })?;
    audit(&mut tx, &auth, row.id, "SELF_CHECK_OUT", &row).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn audit(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    id: Uuid,
    action: &str,
    row: &TodayRow,
) -> Result<(), AppError> {
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_attendance",
            entity_id: id,
            action,
            before_state: None,
            after_state: AuditRecorder::to_json_opt(Some(row)),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(latitude: f64, longitude: f64) -> PositionRequest {
        PositionRequest {
            latitude,
            longitude,
            mocked: false,
        }
    }

    #[test]
    fn only_positions_inside_the_radius_count() {
        let center = Some((-6.2, 106.8));
        assert!(check_position(center, 100, &at(-6.2005, 106.8)).is_ok());
        let code = |result: Result<(), AppError>| format!("{:?}", result.unwrap_err());
        assert!(code(check_position(center, 100, &at(-6.21, 106.8))).contains("OUTSIDE_GEOFENCE"));
        assert!(code(check_position(None, 100, &at(-6.2, 106.8))).contains("LOCATION_NOT_SET"));
        assert!(code(check_position(center, 100, &at(f64::NAN, 106.8))).contains("GPS_INVALID"));
        let mut faked = at(-6.2, 106.8);
        faked.mocked = true;
        assert!(code(check_position(center, 100, &faked)).contains("LOCATION_MOCKED"));
    }

    #[test]
    fn check_out_needs_an_open_check_in() {
        assert_eq!(open_actions(None), (true, false));
        let mut row = TodayRow {
            id: Uuid::nil(),
            attendance_date: NaiveDate::from_ymd_opt(2026, 12, 24).unwrap(),
            status: "PRESENT".into(),
            method: "GPS".into(),
            check_in: Utc::now(),
            check_out: None,
        };
        assert_eq!(open_actions(Some(&row)), (false, true));
        row.method = "LEAVE".into();
        assert_eq!(open_actions(Some(&row)), (false, false));
        row.method = "GPS".into();
        row.check_out = Some(Utc::now());
        assert_eq!(open_actions(Some(&row)), (false, false));
    }
}
