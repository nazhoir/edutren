//! Write port for the self-service kiosk: attendance of someone who scanned their card.
use chrono::{DateTime, NaiveDate, Utc};
use edutren_shared::AppError;
use serde::Serialize;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct DayRecord {
    pub status: String,
    pub check_in: DateTime<Utc>,
    pub check_out: Option<DateTime<Utc>>,
}

/// Who is recorded: a student or an employee (`STUDENT`, `GTK`) of the institution.
#[derive(Debug, Clone, Copy)]
pub struct Attendee {
    pub institution_id: Uuid,
    pub id: Uuid,
    pub kind: &'static str,
    pub date: NaiveDate,
}

pub async fn day_record(
    conn: &mut PgConnection,
    who: Attendee,
) -> Result<Option<DayRecord>, AppError> {
    Ok(sqlx::query_as(
        "SELECT status, check_in, check_out FROM m_attendance.mod_attendance
         WHERE scope_type = 'INSTITUTION' AND scope_id = $1 AND person_id = $2
           AND person_type = $3 AND attendance_date = $4",
    )
    .bind(who.institution_id)
    .bind(who.id)
    .bind(who.kind)
    .bind(who.date)
    .fetch_optional(conn)
    .await?)
}

/// The first press of the day is the arrival, the second the departure. Leave and absence were
/// decided by people, so the kiosk leaves them alone.
pub async fn press(conn: &mut PgConnection, who: Attendee) -> Result<DayRecord, AppError> {
    let arrived: Option<DayRecord> = sqlx::query_as(
        "INSERT INTO m_attendance.mod_attendance
            (id, scope_type, scope_id, person_id, person_type, attendance_date, method, status, check_in)
         VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, 'RFID', 'PRESENT', NOW())
         ON CONFLICT (scope_id, person_id, attendance_date) DO NOTHING
         RETURNING status, check_in, check_out",
    )
    .bind(Uuid::now_v7())
    .bind(who.institution_id)
    .bind(who.id)
    .bind(who.kind)
    .bind(who.date)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(record) = arrived {
        return Ok(record);
    }
    let left: Option<DayRecord> = sqlx::query_as(
        "UPDATE m_attendance.mod_attendance SET check_out = NOW()
         WHERE scope_id = $1 AND person_id = $2 AND attendance_date = $3
           AND status = 'PRESENT' AND check_out IS NULL
         RETURNING status, check_in, check_out",
    )
    .bind(who.institution_id)
    .bind(who.id)
    .bind(who.date)
    .fetch_optional(conn)
    .await?;
    left.ok_or_else(|| {
        AppError::conflict(
            "ALREADY_RECORDED",
            None,
            "Kehadiran hari ini sudah lengkap atau dicatat oleh petugas.",
        )
    })
}
