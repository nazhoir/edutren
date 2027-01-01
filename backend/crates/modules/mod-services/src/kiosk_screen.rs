//! The kiosk screen. It has no account: every request carries the pairing code of its device, and
//! the card on the reader decides whose data is shown. Everything after the code is read inside
//! the workspace of the device.
use axum::{Json, extract::State};
use chrono::NaiveDate;
use edutren_core::{
    db::{begin_system_tx, begin_tenant_tx},
    people,
    registry::ScopeType,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, ModuleCode};
use mod_attendance::kiosk::{Attendee, DayRecord};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgConnection, Postgres, Transaction};
use uuid::Uuid;

#[derive(Debug, FromRow)]
struct Device {
    id: Uuid,
    name: String,
    scope_type: String,
    scope_id: Uuid,
    features: Vec<String>,
    place: String,
    foundation_id: Option<Uuid>,
    today: NaiveDate,
}

impl Device {
    fn scope(&self) -> ScopeType {
        if self.scope_type == "INSTITUTION" {
            ScopeType::Institution
        } else {
            ScopeType::Foundation
        }
    }

    /// A transaction that sees only the workspace the device stands in.
    async fn begin<'a>(&self, state: &'a AppState) -> Result<Transaction<'a, Postgres>, AppError> {
        let institution = (self.scope_type == "INSTITUTION").then_some(self.scope_id);
        let mut tx = begin_tenant_tx(&state.pool, self.foundation_id, institution).await?;
        // Public routes run without row-level security; here it applies again.
        sqlx::query("SELECT set_config('app.bypass_rls', 'off', true)")
            .execute(&mut *tx)
            .await?;
        Ok(tx)
    }
}

/// The device behind a pairing code, noting that it was heard from. Its features are the chosen
/// ones whose module is still active.
async fn device(state: &AppState, code: &str) -> Result<Device, AppError> {
    // The screen has no account: until its code is found, no workspace is known.
    let mut tx = begin_system_tx(&state.pool).await?;
    let found: Option<Device> = sqlx::query_as(
        "UPDATE m_kiosk.ksk_devices d SET last_seen_at = NOW()
         FROM (
            SELECT k.id, COALESCE(i.name, f.name, '') AS place,
                   COALESCE(i.foundation_id, f.id) AS foundation_id,
                   (NOW() AT TIME ZONE COALESCE(
                       (SELECT z.name FROM pg_timezone_names z WHERE z.name = i.timezone LIMIT 1),
                       'Asia/Jakarta'))::date AS today
            FROM m_kiosk.ksk_devices k
            LEFT JOIN core_institutions i ON k.scope_type = 'INSTITUTION' AND i.id = k.scope_id
            LEFT JOIN core_foundations f ON k.scope_type = 'FOUNDATION' AND f.id = k.scope_id
            WHERE k.device_code = $1 AND k.status = 'ACTIVE'
            LIMIT 1
         ) w
         WHERE d.id = w.id
         RETURNING d.id, d.name, d.scope_type, d.scope_id, d.features, w.place, w.foundation_id,
                   w.today",
    )
    .bind(code.trim().to_uppercase())
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let refused = || {
        AppError::not_found(
            "KIOSK_NOT_PAIRED",
            "Kode anjungan tidak dikenal atau perangkatnya dinonaktifkan. Minta kode baru kepada admin.",
        )
    };
    let mut device = found.ok_or_else(refused)?;
    let enabled = state
        .modules
        .get_enabled_modules(device.scope(), device.scope_id)
        .await?;
    if !enabled.contains(&ModuleCode::Kiosk) {
        return Err(refused());
    }
    device.features.retain(|feature| match feature.as_str() {
        "BALANCE" => enabled.contains(&ModuleCode::Wallet),
        "SCHEDULE" => enabled.contains(&ModuleCode::Academic),
        "ATTENDANCE" => {
            enabled.contains(&ModuleCode::Attendance) && device.scope_type == "INSTITUTION"
        }
        _ => false,
    });
    Ok(device)
}

#[derive(Debug, Deserialize)]
pub struct SessionRequest {
    pub code: String,
}

#[derive(Debug, Serialize)]
pub struct SessionDto {
    pub name: String,
    pub place: String,
    pub features: Vec<String>,
}

/// Pair the screen, and tell every few minutes that it still runs.
pub async fn open_session(
    State(state): State<AppState>,
    Json(req): Json<SessionRequest>,
) -> Result<Json<ApiResponse<SessionDto>>, AppError> {
    let device = device(&state, &req.code).await?;
    Ok(Json(ApiResponse::new(SessionDto {
        name: device.name,
        place: device.place,
        features: device.features,
    })))
}

#[derive(Debug, Deserialize)]
pub struct ScanRequest {
    pub code: String,
    /// What the reader typed: the chip number or the text of the QR code.
    pub card: String,
}

#[derive(Debug, Serialize)]
pub struct Balance {
    pub balance_minor: i64,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct ScanDto {
    pub holder_name: String,
    pub balance: Option<Balance>,
    pub lessons: Option<Vec<mod_academic::LessonOfDay>>,
    pub attendance: Option<DayRecord>,
    /// The attendance button does something for this person now.
    pub can_press: bool,
}

/// A card holder as this workspace knows them.
struct Holder {
    name: String,
    person_id: Uuid,
    student_id: Option<Uuid>,
    employee_id: Option<Uuid>,
}

impl Holder {
    fn attendee(&self, device: &Device) -> Option<Attendee> {
        let (id, kind) = match (self.student_id, self.employee_id) {
            (Some(id), _) => (id, "STUDENT"),
            (None, Some(id)) => (id, "GTK"),
            (None, None) => return None,
        };
        Some(Attendee {
            institution_id: device.scope_id,
            id,
            kind,
            date: device.today,
        })
    }
}

async fn holder(conn: &mut PgConnection, device: &Device, card: &str) -> Result<Holder, AppError> {
    let card = mod_id_cards::scan::scanned_card(conn, &device.scope_type, device.scope_id, card)
        .await?
        .ok_or_else(|| {
            AppError::not_found(
                "CARD_UNKNOWN",
                "Kartu tidak dikenal atau sudah tidak berlaku. Hubungi tata usaha.",
            )
        })?;
    Ok(Holder {
        student_id: people::student_of_person(
            &mut *conn,
            device.scope(),
            device.scope_id,
            card.person_id,
        )
        .await?,
        employee_id: people::employee_of_person(
            &mut *conn,
            device.scope(),
            device.scope_id,
            card.person_id,
        )
        .await?,
        name: card.holder_name,
        person_id: card.person_id,
    })
}

pub async fn scan(
    State(state): State<AppState>,
    Json(req): Json<ScanRequest>,
) -> Result<Json<ApiResponse<ScanDto>>, AppError> {
    let device = device(&state, &req.code).await?;
    let mut tx = device.begin(&state).await?;
    let holder = holder(&mut tx, &device, &req.card).await?;
    let has = |feature: &str| device.features.iter().any(|name| name == feature);

    let balance = if has("BALANCE") {
        let wallets = device.foundation_id.unwrap_or(device.scope_id);
        mod_wallet::balance_of_person(&mut tx, wallets, holder.person_id)
            .await?
            .map(|(balance_minor, status)| Balance {
                balance_minor,
                status,
            })
    } else {
        None
    };
    let lessons = if has("SCHEDULE") {
        let groups = match holder.student_id {
            Some(id) => mod_academic::student_group_ids(&mut tx, id).await?,
            None => Vec::new(),
        };
        Some(
            mod_academic::lessons_of_day(
                &mut tx,
                device.scope_id,
                &groups,
                holder.employee_id,
                device.today,
            )
            .await?,
        )
    } else {
        None
    };
    let attendee = holder.attendee(&device).filter(|_| has("ATTENDANCE"));
    let attendance = match attendee {
        Some(attendee) => mod_attendance::kiosk::day_record(&mut tx, attendee).await?,
        None => None,
    };
    tx.commit().await?;
    Ok(Json(ApiResponse::new(ScanDto {
        can_press: attendee.is_some()
            && attendance
                .as_ref()
                .is_none_or(|record| record.status == "PRESENT" && record.check_out.is_none()),
        holder_name: holder.name,
        balance,
        lessons,
        attendance,
    })))
}

/// Record the arrival, or later the departure, of the person whose card is on the reader.
pub async fn press_attendance(
    State(state): State<AppState>,
    Json(req): Json<ScanRequest>,
) -> Result<Json<ApiResponse<DayRecord>>, AppError> {
    let device = device(&state, &req.code).await?;
    let mut tx = device.begin(&state).await?;
    let holder = holder(&mut tx, &device, &req.card).await?;
    let attendee = holder
        .attendee(&device)
        .filter(|_| device.features.iter().any(|name| name == "ATTENDANCE"))
        .ok_or_else(|| {
            AppError::conflict(
                "KIOSK_ATTENDANCE_OFF",
                None,
                "Presensi tidak tersedia di anjungan ini.",
            )
        })?;
    let record = mod_attendance::kiosk::press(&mut tx, attendee).await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: None,
            foundation_id: device.foundation_id,
            institution_id: Some(device.scope_id),
            entity_table: "mod_attendance",
            entity_id: attendee.id,
            action: "KIOSK_ATTENDANCE",
            before_state: None,
            after_state: Some(json!({ "device_id": device.id, "record": record })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(record)))
}
