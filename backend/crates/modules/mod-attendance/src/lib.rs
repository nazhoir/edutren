use axum::{
    Json, Router,
    extract::{Query, State},
    routing::{get, post},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{
    change_log::{Change, record_change},
    db::begin_tenant_tx,
    input::optional_text,
    middleware::AuthContext,
    notifications::GuardianNotice,
    refs::{self, ensure_reference},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

pub mod kiosk;
mod self_service;

/// Read port: the employee already has attendance in the date range. For `GTK` rows,
/// `mod_attendance.person_id` holds the employee id.
pub async fn has_attendance_between<'e, E>(
    executor: E,
    scope_id: Uuid,
    employee_id: Uuid,
    start: chrono::NaiveDate,
    end: chrono::NaiveDate,
) -> Result<bool, AppError>
where
    E: sqlx::PgExecutor<'e>,
{
    Ok(sqlx::query_scalar::<_, Option<Uuid>>(
        "SELECT id FROM m_attendance.mod_attendance
         WHERE scope_id = $1 AND person_id = $2 AND attendance_date BETWEEN $3 AND $4
         LIMIT 1",
    )
    .bind(scope_id)
    .bind(employee_id)
    .bind(start)
    .bind(end)
    .fetch_optional(executor)
    .await?
    .is_some())
}

/// Write port: record `LEAVE` attendance for every day in the range
/// (BR-HR-04), skipping days that already have attendance.
pub async fn record_leave_days(
    conn: &mut sqlx::PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    employee_id: Uuid,
    start: chrono::NaiveDate,
    end: chrono::NaiveDate,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO m_attendance.mod_attendance
            (id, scope_type, scope_id, person_id, person_type, attendance_date, method, check_in)
         SELECT gen_random_uuid(), $1, $2, $3, 'GTK', d::date, 'LEAVE', NOW()
         FROM generate_series($4::date, $5::date, '1 day') d
         ON CONFLICT (scope_id, person_id, attendance_date) DO NOTHING",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(employee_id)
    .bind(start)
    .bind(end)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub person_id: Uuid,
    pub person_type: String,
    pub attendance_date: String,
    pub method: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    /// `PRESENT` when empty.
    pub status: Option<String>,
    /// The moment of recording when empty.
    pub check_in: Option<String>,
    pub note: Option<String>,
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
    /// Filled in the list, for readers who may not open the student or employee list.
    #[sqlx(default)]
    pub person_name: Option<String>,
    pub person_type: String,
    pub attendance_date: chrono::NaiveDate,
    pub method: String,
    pub check_in: chrono::DateTime<chrono::Utc>,
    pub check_out: Option<chrono::DateTime<chrono::Utc>>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub status: String,
    pub note: Option<String>,
}

/// GTK attendance summary for a date range; `LEAVE` days are not counted as absent (BR-HR-04).
#[derive(Debug, Default, Serialize, sqlx::FromRow)]
pub struct AttendanceSummary {
    pub present_days: i32,
    pub leave_days: i32,
    pub alpha_days: i32,
}

pub async fn attendance_summary(
    conn: &mut sqlx::PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    employee_id: Uuid,
    from: chrono::NaiveDate,
    to: chrono::NaiveDate,
) -> Result<AttendanceSummary, AppError> {
    Ok(sqlx::query_as::<_, AttendanceSummary>(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE method <> 'LEAVE' AND status = 'PRESENT')::int AS present_days,
            COUNT(*) FILTER (WHERE method = 'LEAVE' OR status = 'CUTI_RESMI')::int AS leave_days,
            COUNT(*) FILTER (WHERE method <> 'LEAVE' AND status = 'ALPA')::int AS alpha_days
        FROM m_attendance.mod_attendance
        WHERE scope_type = $1 AND scope_id = $2 AND person_type = 'GTK'
          AND person_id = $3 AND attendance_date BETWEEN $4::date AND $5::date
        "#,
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(employee_id)
    .bind(from)
    .bind(to)
    .fetch_one(&mut *conn)
    .await?)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/fingerprint", post(fingerprint))
}

/// Portal route: own attendance (teacher) or a child's (guardian), identified from the token.
pub fn portal_router() -> Router<AppState> {
    Router::new()
        .route("/", get(portal_attendance))
        .route("/today", get(self_service::today))
        .route("/check-in", post(self_service::check_in))
        .route("/check-out", post(self_service::check_out))
}

pub async fn portal_attendance(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<serde_json::Value>>, AppError> {
    let actor = edutren_core::portal_self::staff_actor(&state, &auth).await?;
    // `mod_attendance.person_id` holds the student or employee id, so the ids of the actor
    // are taken from the kernel port (without joining `mod_students`/`mod_employees`).
    let student_ids = edutren_core::portal_self::owned_student_ids(&state, &actor).await?;
    let employee_ids = edutren_core::portal_self::owned_employee_ids(&state, &actor).await?;
    let limit = page.clamped_limit();
    let rows = sqlx::query(
        r#"
        SELECT to_jsonb(a) || jsonb_build_object(
                   CASE a.person_type WHEN 'STUDENT' THEN 'student_id' ELSE 'employee_id' END,
                   a.person_id) AS row
        FROM m_attendance.mod_attendance a
        WHERE a.scope_type = $1 AND a.scope_id = $2
          AND ((a.person_type = 'STUDENT' AND a.person_id = ANY($3))
               OR (a.person_type = 'GTK' AND a.person_id = ANY($6)))
        AND ($4::uuid IS NULL OR (a.attendance_date, a.id) < (SELECT attendance_date, id FROM m_attendance.mod_attendance WHERE id = $4))
        ORDER BY a.attendance_date DESC, a.id DESC LIMIT $5
        "#,
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(&student_ids)
    .bind(page.cursor)
    .bind(limit + 1)
    .bind(&employee_ids)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|row| sqlx::Row::get::<serde_json::Value, _>(&row, "row"))
    .collect();
    edutren_core::portal_self::page_of(&state, &actor, rows, limit).await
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

/// All days, newest first; `date` narrows the list to one day.
pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<DateQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<AttendanceRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead, Permission::HrRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let date = match query.date.as_deref().map(str::trim) {
        Some(text) if !text.is_empty() => Some(
            text.parse::<chrono::NaiveDate>()
                .map_err(|_| AppError::bad_request("INVALID_DATE", "Tanggal tidak valid."))?,
        ),
        _ => None,
    };
    let limit = page.clamped_limit();
    let mut rows = sqlx::query_as::<_, AttendanceRow>(
        r#"
        SELECT id, person_id, person_type, attendance_date, method, check_in, check_out,
               latitude, longitude, status, note
        FROM m_attendance.mod_attendance
        WHERE scope_type = $1 AND scope_id = $2 AND ($3::date IS NULL OR attendance_date = $3)
        AND ($4::uuid IS NULL OR (attendance_date, check_in, id) <
             (SELECT attendance_date, check_in, id FROM m_attendance.mod_attendance WHERE id = $4))
        ORDER BY attendance_date DESC, check_in DESC, id DESC LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(date)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    for (person_type, list) in [("STUDENT", "students"), ("GTK", "employees")] {
        let of_type = |row: &&mut AttendanceRow| row.person_type == person_type;
        let ids: Vec<Uuid> = rows
            .iter_mut()
            .filter(of_type)
            .map(|row| row.person_id)
            .collect();
        if ids.is_empty() {
            continue;
        }
        let names = refs::labels(
            &state.pool,
            list,
            scope_type.as_str(),
            scope_id,
            auth.foundation_id,
            &ids,
        )
        .await?;
        for row in rows.iter_mut().filter(of_type) {
            row.person_name = names.get(&row.person_id).cloned();
        }
    }
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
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
    // Attendance names the pupil or the employee, not the person behind them.
    let people = if person_type == "GTK" {
        "employees"
    } else {
        "students"
    };
    ensure_reference(&state.pool, people, "person_id", &auth, Some(req.person_id)).await?;
    let date = chrono::NaiveDate::parse_from_str(req.attendance_date.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::bad_request("INVALID_DATE", "Tanggal harus YYYY-MM-DD."))?;

    let status = req
        .status
        .as_deref()
        .map(|status| status.trim().to_uppercase())
        .filter(|status| !status.is_empty())
        .unwrap_or_else(|| "PRESENT".to_string());
    if !["PRESENT", "CUTI_RESMI", "ALPA"].contains(&status.as_str()) {
        return Err(AppError::bad_request(
            "INVALID_STATUS",
            "Status harus hadir, cuti resmi, atau alpa.",
        ));
    }
    let check_in = req
        .check_in
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(chrono::DateTime::parse_from_rfc3339)
        .transpose()
        .map_err(|_| AppError::bad_request("INVALID_CHECK_IN", "Jam masuk tidak valid."))?;
    let note = optional_text(req.note.as_deref(), "note", 300)?;

    if method == "GPS" {
        let (lat, lon) = match (req.latitude, req.longitude) {
            (Some(lat), Some(lon)) => (lat, lon),
            _ => {
                return Err(AppError::bad_request(
                    "GPS_REQUIRED",
                    "Presensi GPS memerlukan garis lintang dan garis bujur.",
                ));
            }
        };
        if let Some(institution_id) = auth.institution_id {
            let geo: Option<(f64, f64, i32)> = sqlx::query_as(
                r#"
                SELECT latitude, longitude, geofence_radius_m
                FROM core_institutions WHERE id = $1 AND latitude IS NOT NULL AND longitude IS NOT NULL
                "#,
            )
            .bind(institution_id)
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
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let result = sqlx::query(
        r#"
        INSERT INTO m_attendance.mod_attendance
            (id, scope_type, scope_id, person_id, person_type, attendance_date, method,
             latitude, longitude, status, check_in, note)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, COALESCE($11, NOW()), $12)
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
    .bind(&status)
    .bind(check_in)
    .bind(note)
    .execute(&mut *tx)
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
        SELECT id, person_id, person_type, attendance_date, method, check_in, check_out,
               latitude, longitude, status, note
        FROM m_attendance.mod_attendance WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "ATTENDANCE_RECORDED",
            table: "mod_attendance",
            id,
            before: None,
            after: Some(serde_json::json!({
                "person_id": req.person_id, "date": date, "status": &status, "method": &method,
            })),
        },
    )
    .await?;
    // Old days typed in afterwards are no news.
    if person_type == "STUDENT"
        && status == "ALPA"
        && date >= edutren_core::input::today() - chrono::Duration::days(3)
    {
        GuardianNotice::new(
            &auth,
            req.person_id,
            "attendance.absent.guardian",
            "/guardian/notifications",
            format!("attendance-absent:{id}"),
            [("date", date.format("%d-%m-%Y").to_string())],
        )
        .enqueue(&mut tx)
        .await?;
    }
    tx.commit().await?;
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
            status: None,
            check_in: None,
            note: None,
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
