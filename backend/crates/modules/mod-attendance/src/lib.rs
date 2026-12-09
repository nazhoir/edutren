use axum::{
    Json, Router,
    extract::{Query, State},
    routing::{get, post},
};
use postren_core::permissions::{Permission, require_permission};
use postren_core::{middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub person_id: Uuid,
    pub person_type: String,
    pub attendance_date: String,
    pub method: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct FingerprintRequest {
    pub person_id: Uuid,
    pub person_type: String,
    pub attendance_date: String,
    pub device_id: String,
}

#[derive(Debug, Deserialize)]
pub struct DateQuery {
    pub date: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AttendanceRow {
    pub id: Uuid,
    pub person_id: Uuid,
    pub person_type: String,
    pub attendance_date: chrono::NaiveDate,
    pub method: String,
    pub check_in: chrono::DateTime<chrono::Utc>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/fingerprint", post(fingerprint))
}

fn valid_method(method: &str) -> bool {
    matches!(
        method.to_uppercase().as_str(),
        "MANUAL" | "QR" | "RFID" | "GPS" | "FINGERPRINT"
    )
}

/// Great-circle distance in meters. Used for GPS geofence checks.
pub fn distance_meters(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let to_rad = std::f64::consts::PI / 180.0;
    let dlat = (lat2 - lat1) * to_rad;
    let dlon = (lon2 - lon1) * to_rad;
    let a = (dlat / 2.0).sin().powi(2)
        + (lat1 * to_rad).cos() * (lat2 * to_rad).cos() * (dlon / 2.0).sin().powi(2);
    6_371_000.0 * 2.0 * a.sqrt().asin()
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<DateQuery>,
) -> Result<Json<ApiResponse<Vec<AttendanceRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let date = query
        .date
        .unwrap_or_else(|| chrono::Utc::now().format("%Y-%m-%d").to_string());
    let rows = sqlx::query_as::<_, AttendanceRow>(
        r#"
        SELECT id, person_id, person_type, attendance_date, method, check_in, latitude, longitude
        FROM mod_attendance
        WHERE scope_type = $1 AND scope_id = $2 AND attendance_date = $3::date
        ORDER BY check_in DESC LIMIT 500
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(date)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<AttendanceRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let method = req.method.trim().to_uppercase();
    if !valid_method(&method) {
        return Err(AppError::bad_request(
            "INVALID_METHOD",
            "Metode harus MANUAL, QR, RFID, GPS, atau FINGERPRINT.",
        ));
    }
    let person_type = req.person_type.trim().to_uppercase();
    if person_type != "GTK" && person_type != "STUDENT" {
        return Err(AppError::bad_request(
            "INVALID_PERSON_TYPE",
            "Jenis orang harus GTK atau STUDENT.",
        ));
    }
    let date = chrono::NaiveDate::parse_from_str(req.attendance_date.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::bad_request("INVALID_DATE", "Tanggal harus YYYY-MM-DD."))?;

    if method == "GPS" {
        let (lat, lon) = match (req.latitude, req.longitude) {
            (Some(lat), Some(lon)) => (lat, lon),
            _ => {
                return Err(AppError::bad_request(
                    "GPS_REQUIRED",
                    "Presensi GPS memerlukan latitude dan longitude.",
                ));
            }
        };
        let geo: Option<(f64, f64, i32)> = sqlx::query_as(
            r#"
            SELECT latitude, longitude, geofence_radius_m
            FROM core_institutions WHERE id = $1 AND latitude IS NOT NULL AND longitude IS NOT NULL
            "#,
        )
        .bind(auth.institution_id.unwrap_or_default())
        .fetch_optional(&state.pool)
        .await?;
        if let Some((inst_lat, inst_lon, radius)) = geo {
            let distance = distance_meters(inst_lat, inst_lon, lat, lon);
            if distance > radius as f64 {
                return Err(AppError::forbidden(
                    "OUTSIDE_GEOFENCE",
                    Some("BR-ATT-01"),
                    format!(
                        "Lokasi Anda {:.0} m dari lembaga, batas {radius} m.",
                        distance
                    ),
                ));
            }
        }
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let result = sqlx::query(
        r#"
        INSERT INTO mod_attendance
            (id, scope_type, scope_id, person_id, person_type, attendance_date, method, latitude, longitude)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        ON CONFLICT (scope_id, person_id, attendance_date) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.person_id)
    .bind(&person_type)
    .bind(date)
    .bind(&method)
    .bind(req.latitude)
    .bind(req.longitude)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ALREADY_RECORDED",
            None,
            "Presensi untuk orang dan tanggal ini sudah ada.",
        ));
    }

    let row = sqlx::query_as::<_, AttendanceRow>(
        r#"
        SELECT id, person_id, person_type, attendance_date, method, check_in, latitude, longitude
        FROM mod_attendance WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn fingerprint(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<FingerprintRequest>,
) -> Result<Json<ApiResponse<AttendanceRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if req.device_id.trim().is_empty() {
        return Err(AppError::bad_request(
            "DEVICE_REQUIRED",
            "device_id wajib diisi.",
        ));
    }
    create(
        State(state),
        auth,
        Json(CreateRequest {
            person_id: req.person_id,
            person_type: req.person_type,
            attendance_date: req.attendance_date,
            method: "FINGERPRINT".to_string(),
            latitude: None,
            longitude: None,
        }),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gps_distance_uses_earth_radius() {
        let d = distance_meters(-6.2, 106.8, -6.2009, 106.8);
        assert!((d - 100.0).abs() < 2.0);
    }

    #[test]
    fn same_point_has_zero_distance() {
        assert_eq!(distance_meters(-6.2, 106.8, -6.2, 106.8), 0.0);
    }

    #[test]
    fn accepts_known_methods() {
        assert!(valid_method("qr"));
        assert!(valid_method("GPS"));
        assert!(!valid_method("FACE"));
    }
}
