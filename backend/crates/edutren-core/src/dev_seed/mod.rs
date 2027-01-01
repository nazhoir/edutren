//! Workspace-scoped sample data for development licenses (`environment = "development"`) and
//! for demo workspaces on a demo server.
//!
//! The route is strictly gated to workspaces whose active license (or parent foundation license)
//! reports `development` mode in `core_license_status`. Every generated identifier and
//! record is deterministic per `(scope_type, scope_id)` so repeated runs are idempotent
//! and never leak into other workspaces.

mod campus;
mod dormitory;
mod names;
mod office;
mod people;
mod plan;
mod school;
mod writer;

use std::collections::HashSet;

use axum::{Json, Router, extract::State, routing::post};
use chrono::{Datelike, Days, NaiveDate};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::Serialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    db::{begin_system_tx, begin_tenant_tx},
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    registry::ScopeType,
    state::AppState,
};
use plan::Stage;
use writer::Seeder;

/// What one run added. Rows that were already there are not counted.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct DevSeedSummary {
    pub modules_enabled: usize,
    pub number_formats: usize,
    pub persons: usize,
    pub employees: usize,
    pub students: usize,
    pub academic_periods: usize,
    pub guardians: usize,
    pub classes: usize,
    pub lessons: usize,
    pub invoices: usize,
    /// Everything else: attendance, marks, books, permits, and so on.
    pub other_records: usize,
    /// Parts that could not be filled because the workspace already has data in their way.
    pub skipped: Vec<&'static str>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/", post(seed_current_workspace))
}

/// Rejects non-development workspaces with `403 DEVELOPMENT_LICENSE_REQUIRED`.
pub fn dev_license_required_error() -> AppError {
    AppError::forbidden(
        "DEVELOPMENT_LICENSE_REQUIRED",
        None,
        "Data dummy hanya tersedia pada lisensi mode pengembangan.",
    )
}

/// Deterministic UUID derived from `(scope_id, slot)` so re-running seeding stays idempotent.
pub fn scoped_uuid(scope_id: Uuid, slot: &str) -> Uuid {
    let mut hasher = Sha256::new();
    hasher.update(b"edutren-dev-seed-v1:");
    hasher.update(scope_id.as_bytes());
    hasher.update(b":");
    hasher.update(slot.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

/// Synthetic 16-digit NIK (`99` prefix) unique per `(scope_id, slot)`.
pub fn synthetic_nik(scope_id: Uuid, slot: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"edutren-dev-nik-v1:");
    hasher.update(scope_id.as_bytes());
    hasher.update(b":");
    hasher.update(slot.as_bytes());
    let digest = hasher.finalize();
    let mut raw = [0u8; 8];
    raw.copy_from_slice(&digest[..8]);
    let suffix = u64::from_be_bytes(raw) % 100_000_000_000_000;
    format!("99{suffix:014}")
}

/// Starter modules of a development workspace: what this kind of institution works with daily.
pub fn starter_modules(
    scope_type: ScopeType,
    category: Option<&str>,
    sub_type: Option<&str>,
) -> Vec<&'static str> {
    if scope_type == ScopeType::Foundation {
        // The foundation sets the school year for its institutions (K-61).
        return vec!["employees", "academic"];
    }
    let stage = Stage::of(category, sub_type);
    let mut codes = vec![
        "students",
        "employees",
        "academic",
        "attendance",
        "invoicing",
    ];
    codes.extend(match stage {
        Stage::Higher => ["course_registration", "admissions"].as_slice(),
        _ => &["timetable", "report_cards", "admissions"],
    });
    codes.extend(match stage {
        Stage::Early | Stage::Diniyah => [].as_slice(),
        Stage::Primary => &["library", "student_affairs", "discipline"],
        Stage::Junior | Stage::Senior | Stage::Vocational => {
            &["library", "student_affairs", "discipline", "counseling"]
        }
        Stage::Pesantren => &[
            "library",
            "discipline",
            "boarding",
            "tahfidz",
            "permits",
            "health",
            "wallet",
        ],
        Stage::Course => &["courses"],
        Stage::Higher => &["library", "student_affairs", "counseling"],
    });
    codes
}

fn student_number_pattern(category: Option<&str>) -> &'static str {
    match category.unwrap_or("FORMAL").trim().to_uppercase().as_str() {
        "HIGHER_ED" => "{YY}{KODE_PRODI}{SEQ:4}",
        "PESANTREN" | "DINIYAH" => "{TAHUN_HIJRIAH}.{SEQ:4}",
        "NON_FORMAL" => "LKP-{TAHUN}-{SEQ:4}",
        _ => "{TAHUN_MASUK}{SEQ:4}",
    }
}

/// School year and semester that a day falls in: July to December is odd, January to June even.
struct Term {
    year_name: String,
    year_start: NaiveDate,
    year_end: NaiveDate,
    period_name: String,
    semester: &'static str,
    starts_on: NaiveDate,
    ends_on: NaiveDate,
}

impl Term {
    fn on(day: NaiveDate) -> Self {
        let odd = day.month() >= 7;
        let first = if odd { day.year() } else { day.year() - 1 };
        let date = |year, month, day| NaiveDate::from_ymd_opt(year, month, day).expect("tanggal");
        let year_name = format!("{first}/{}", first + 1);
        let (semester, word, starts_on, ends_on) = if odd {
            ("GANJIL", "Ganjil", date(first, 7, 1), date(first, 12, 31))
        } else {
            (
                "GENAP",
                "Genap",
                date(first + 1, 1, 1),
                date(first + 1, 6, 30),
            )
        };
        Self {
            period_name: format!("{year_name} {word}"),
            year_name,
            year_start: date(first, 7, 1),
            year_end: date(first + 1, 6, 30),
            semester,
            starts_on,
            ends_on,
        }
    }

    fn previous(&self) -> Self {
        Self::on(self.starts_on - Days::new(1))
    }

    /// The year in which this school year began.
    fn first_year(&self) -> i32 {
        self.year_start.year()
    }
}

/// Returns `true` only when the workspace's active license (or parent foundation license)
/// is recorded with `environment = 'development'` in `core_license_status`.
pub async fn is_workspace_development(
    state: &AppState,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<bool, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let token: Option<String> = match scope_type {
        ScopeType::Foundation => sqlx::query_scalar(
            "SELECT edutren_license_token FROM core_foundations WHERE id = $1 AND deleted_at IS NULL",
        )
        .bind(scope_id)
        .fetch_optional(&mut *tx)
        .await?
        .flatten(),
        ScopeType::Institution => {
            let row: Option<(Option<String>, Option<Uuid>)> = sqlx::query_as(
                "SELECT edutren_license_token, foundation_id
                 FROM core_institutions
                 WHERE id = $1 AND deleted_at IS NULL",
            )
            .bind(scope_id)
            .fetch_optional(&mut *tx)
            .await?;
            match row {
                Some((Some(tok), _)) if !tok.trim().is_empty() => Some(tok),
                Some((_, Some(fid))) => sqlx::query_scalar(
                    "SELECT edutren_license_token FROM core_foundations WHERE id = $1 AND deleted_at IS NULL",
                )
                .bind(fid)
                .fetch_optional(&mut *tx)
                .await?
                .flatten(),
                _ => None,
            }
        }
    };
    let Some(token) = token
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
    else {
        return Ok(false);
    };
    let hash = crate::license::token_hash(&token);
    let environment: Option<String> =
        sqlx::query_scalar("SELECT environment FROM core_license_status WHERE token_hash = $1")
            .bind(hash)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
    tx.commit().await?;
    Ok(environment.as_deref() == Some("development"))
}

struct Workspace {
    foundation_id: Option<Uuid>,
    name: String,
    category: Option<String>,
    sub_type: Option<String>,
}

async fn find_workspace(
    state: &AppState,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<Workspace, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    // Foundation, name, category, and kind.
    type Row = (Option<Uuid>, String, Option<String>, Option<String>);
    let found: Option<Row> = match scope_type {
        ScopeType::Foundation => {
            sqlx::query_as(
                "SELECT id, name, NULL::text, NULL::text
                 FROM core_foundations WHERE id = $1 AND deleted_at IS NULL",
            )
            .bind(scope_id)
            .fetch_optional(&mut *tx)
            .await?
        }
        ScopeType::Institution => {
            sqlx::query_as(
                "SELECT foundation_id, name, category::text, sub_type::text
                 FROM core_institutions WHERE id = $1 AND deleted_at IS NULL",
            )
            .bind(scope_id)
            .fetch_optional(&mut *tx)
            .await?
        }
    };
    tx.commit().await?;
    let (foundation_id, name, category, sub_type) = found.unwrap_or_else(|| {
        (
            (scope_type == ScopeType::Foundation).then_some(scope_id),
            String::new(),
            None,
            None,
        )
    });
    Ok(Workspace {
        foundation_id,
        name,
        category,
        sub_type,
    })
}

/// Fills `(scope_type, scope_id)` with sample data that fits its kind of institution: people,
/// a school year, classes or study programs, and a few weeks of work in every starter module.
///
/// Every row has an id derived from the workspace, so a second run only adds what is missing.
/// A part that collides with the user's own data is left out and named in `skipped`.
pub async fn seed_workspace(
    state: &AppState,
    scope_type: ScopeType,
    scope_id: Uuid,
    category_hint: Option<&str>,
    actor_user_id: Uuid,
) -> Result<DevSeedSummary, AppError> {
    let today = crate::input::today();
    seed_workspace_on(
        state,
        scope_type,
        scope_id,
        category_hint,
        actor_user_id,
        today,
    )
    .await
}

/// The same as if `today` were that day: what is due, past, or running depends on it.
pub async fn seed_workspace_on(
    state: &AppState,
    scope_type: ScopeType,
    scope_id: Uuid,
    category_hint: Option<&str>,
    actor_user_id: Uuid,
    today: NaiveDate,
) -> Result<DevSeedSummary, AppError> {
    let workspace = find_workspace(state, scope_type, scope_id).await?;
    let foundation_id = workspace.foundation_id;
    let institution_id = (scope_type == ScopeType::Institution).then_some(scope_id);
    let category = category_hint.map(str::to_string).or(workspace.category);
    let sub_type = workspace.sub_type.unwrap_or_default().trim().to_uppercase();
    let starter = starter_modules(scope_type, category.as_deref(), Some(&sub_type));
    // The boarding modules refuse an institution that did not say it has a dormitory.
    if scope_type == ScopeType::Institution && starter.contains(&"boarding") {
        let mut sys_tx = begin_system_tx(&state.pool).await?;
        sqlx::query(
            "INSERT INTO core_institution_capabilities (id, scope_type, scope_id, capability)
             VALUES ($1, 'INSTITUTION', $2, 'boarding') ON CONFLICT DO NOTHING",
        )
        .bind(scoped_uuid(scope_id, "capability-boarding"))
        .bind(scope_id)
        .execute(&mut *sys_tx)
        .await?;
        sys_tx.commit().await?;
    }
    let installed = state
        .modules
        .install_many(scope_type, scope_id, &starter, actor_user_id, None)
        .await;
    if let Err(err) = &installed {
        tracing::warn!(%err, %scope_id, "dev seed starter module installation failed");
    }

    let mut tx = begin_tenant_tx(&state.pool, foundation_id, institution_id).await?;
    let modules: HashSet<String> = sqlx::query_scalar(
        "SELECT module_code::text FROM core_workspace_modules
         WHERE scope_type = $1 AND scope_id = $2 AND is_enabled",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    // Without a single module there is nothing to fill in, and saying it went well would hide why.
    if modules.is_empty() {
        installed?;
    }
    let mut number_formats = 0usize;
    if scope_type == ScopeType::Foundation {
        number_formats += sqlx::query(
            "INSERT INTO core_number_formats
                (id, scope_type, scope_id, subject, pattern, reset_period, padding, next_value, description)
             VALUES ($1, 'FOUNDATION', $2, 'FOUNDATION_PERSON', 'DEV-{TAHUN_MASUK}-{SEQ:5}', 'YEARLY', 5, 1, 'Nomor induk yayasan (contoh)')
             ON CONFLICT (scope_id, subject, (COALESCE(kind, ''))) DO NOTHING",
        )
        .bind(scoped_uuid(scope_id, "fmt-foundation-person"))
        .bind(scope_id)
        .execute(&mut *tx)
        .await?
        .rows_affected() as usize;
    } else {
        let stu_pattern = student_number_pattern(category.as_deref());
        number_formats += sqlx::query(
            "INSERT INTO core_number_formats
                (id, scope_type, scope_id, subject, pattern, reset_period, padding, next_value, description)
             VALUES ($1, 'INSTITUTION', $2, 'STUDENT', $3, 'YEARLY', 4, 1, 'Nomor induk peserta didik (contoh)')
             ON CONFLICT (scope_id, subject, (COALESCE(kind, ''))) DO NOTHING",
        )
        .bind(scoped_uuid(scope_id, "fmt-student"))
        .bind(scope_id)
        .bind(stu_pattern)
        .execute(&mut *tx)
        .await?
        .rows_affected() as usize;

        number_formats += sqlx::query(
            "INSERT INTO core_number_formats
                (id, scope_type, scope_id, subject, pattern, reset_period, padding, next_value, description)
             VALUES ($1, 'INSTITUTION', $2, 'EMPLOYEE', 'PEG-{TAHUN}-{SEQ:4}', 'YEARLY', 4, 1, 'Nomor induk pegawai (contoh)')
             ON CONFLICT (scope_id, subject, (COALESCE(kind, ''))) DO NOTHING",
        )
        .bind(scoped_uuid(scope_id, "fmt-employee"))
        .bind(scope_id)
        .execute(&mut *tx)
        .await?
        .rows_affected() as usize;
    }

    let summary = DevSeedSummary {
        modules_enabled: starter
            .iter()
            .filter(|code| modules.contains(**code))
            .count(),
        number_formats,
        ..DevSeedSummary::default()
    };
    let mut seeder = Seeder {
        tx,
        scope_type,
        scope_id,
        foundation_id,
        institution_id,
        actor: actor_user_id,
        workspace_name: workspace.name,
        stage: Stage::of(category.as_deref(), Some(&sub_type)),
        sub_type,
        modules,
        today,
        mix: (scope_id.as_u128() % 9973) as usize,
        summary,
    };
    seeder.fill().await?;
    let Seeder {
        mut tx, summary, ..
    } = seeder;

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(actor_user_id),
            foundation_id,
            institution_id,
            entity_table: "core_workspace_modules",
            entity_id: scope_id,
            action: "DEV_SEED_APPLIED",
            before_state: None,
            after_state: Some(serde_json::to_value(&summary).unwrap_or_default()),
            ip_address: None,
        },
    )
    .await?;

    tx.commit().await?;
    Ok(summary)
}

/// `POST /api/v1/dev-seed`: idempotently seed sample data into the active workspace
/// when the active license is in development mode.
async fn seed_current_workspace(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<DevSeedSummary>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !is_workspace_development(&state, scope_type, scope_id).await? {
        return Err(dev_license_required_error());
    }
    let summary = seed_workspace(&state, scope_type, scope_id, None, auth.user_id).await?;
    Ok(Json(ApiResponse::new(summary)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoped_ids_and_niks_are_deterministic_and_isolated() {
        let a = Uuid::nil();
        let b = Uuid::from_u128(1);
        assert_eq!(scoped_uuid(a, "emp-1"), scoped_uuid(a, "emp-1"));
        assert_ne!(scoped_uuid(a, "emp-1"), scoped_uuid(a, "emp-2"));
        assert_ne!(scoped_uuid(a, "emp-1"), scoped_uuid(b, "emp-1"));

        let nik_a = synthetic_nik(a, "stu-1");
        let nik_b = synthetic_nik(b, "stu-1");
        assert_eq!(nik_a.len(), 16);
        assert!(nik_a.starts_with("99"));
        assert!(nik_a.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(nik_a, synthetic_nik(a, "stu-1"));
        assert_ne!(nik_a, nik_b);
    }

    #[test]
    fn sample_school_year_contains_the_day() {
        for (day, period, semester) in [
            ((2026, 12, 24), "2026/2027 Ganjil", "GANJIL"),
            ((2027, 1, 1), "2026/2027 Genap", "GENAP"),
            ((2027, 7, 1), "2027/2028 Ganjil", "GANJIL"),
        ] {
            let day = NaiveDate::from_ymd_opt(day.0, day.1, day.2).unwrap();
            let term = Term::on(day);
            assert_eq!(
                (term.period_name.as_str(), term.semester),
                (period, semester)
            );
            assert!(term.starts_on <= day && day <= term.ends_on);
            assert!(term.year_start <= term.starts_on && term.ends_on <= term.year_end);
        }
    }

    #[test]
    fn starter_modules_follow_scope_and_kind() {
        let of = |category, sub_type| {
            starter_modules(ScopeType::Institution, Some(category), Some(sub_type))
        };
        assert_eq!(
            starter_modules(ScopeType::Foundation, None, None),
            ["employees", "academic"]
        );
        assert!(of("PESANTREN", "PONDOK_SALAF").contains(&"boarding"));
        assert!(!of("PESANTREN", "DINIYAH").contains(&"boarding"));
        assert!(of("HIGHER_ED", "UNIVERSITAS").contains(&"course_registration"));
        assert!(of("FORMAL", "SMA").contains(&"counseling"));
        assert!(!of("FORMAL", "TK").contains(&"counseling"));
        assert!(of("NON_FORMAL", "LKP_KURSUS").contains(&"courses"));
        assert_eq!(
            student_number_pattern(Some("HIGHER_ED")),
            "{YY}{KODE_PRODI}{SEQ:4}"
        );
    }
}
