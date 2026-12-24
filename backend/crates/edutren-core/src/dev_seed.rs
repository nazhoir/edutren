//! Workspace-scoped sample data for development licenses (`environment = "development"`) and
//! for demo workspaces on a demo server.
//!
//! The route is strictly gated to workspaces whose active license (or parent foundation license)
//! reports `development` mode in `core_license_status`. Every generated identifier and
//! record is deterministic per `(scope_type, scope_id)` so repeated runs are idempotent
//! and never leak into other workspaces.

use axum::{Json, Router, extract::State, routing::post};
use chrono::{Datelike, NaiveDate};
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

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DevSeedSummary {
    pub modules_enabled: usize,
    pub number_formats: usize,
    pub persons: usize,
    pub employees: usize,
    pub students: usize,
    pub academic_periods: usize,
}

#[derive(Debug, Clone, Copy)]
struct SamplePerson {
    slot: &'static str,
    full_name: &'static str,
    birth_place: &'static str,
    birth_date: (i32, u32, u32),
    gender: &'static str,
    kind: SampleKind,
    role_or_grade: &'static str,
    education: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SampleKind {
    Employee,
    Student,
}

const SAMPLE_PERSONS: &[SamplePerson] = &[
    SamplePerson {
        slot: "emp-1",
        full_name: "Ahmad Fauzi, S.Pd.",
        birth_place: "Bandung",
        birth_date: (1990, 3, 10),
        gender: "L",
        kind: SampleKind::Employee,
        role_or_grade: "Guru Matematika",
        education: "S1 Pendidikan Matematika",
    },
    SamplePerson {
        slot: "emp-2",
        full_name: "Siti Aminah, S.Pd.",
        birth_place: "Surabaya",
        birth_date: (1992, 7, 21),
        gender: "P",
        kind: SampleKind::Employee,
        role_or_grade: "Guru Bahasa Indonesia",
        education: "S1 Pendidikan Bahasa Indonesia",
    },
    SamplePerson {
        slot: "stu-1",
        full_name: "Rizky Ramadhan",
        birth_place: "Jakarta",
        birth_date: (2009, 8, 15),
        gender: "L",
        kind: SampleKind::Student,
        role_or_grade: "X-1",
        education: "",
    },
    SamplePerson {
        slot: "stu-2",
        full_name: "Nadia Putri",
        birth_place: "Yogyakarta",
        birth_date: (2009, 9, 10),
        gender: "P",
        kind: SampleKind::Student,
        role_or_grade: "X-1",
        education: "",
    },
    SamplePerson {
        slot: "stu-3",
        full_name: "Fajar Wijaya",
        birth_place: "Semarang",
        birth_date: (2009, 10, 11),
        gender: "L",
        kind: SampleKind::Student,
        role_or_grade: "X-2",
        education: "",
    },
];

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

/// Recommended starter modules for a development workspace.
pub fn starter_modules(scope_type: ScopeType, category: Option<&str>) -> &'static [&'static str] {
    if scope_type == ScopeType::Foundation {
        return &["employees"];
    }
    match category.unwrap_or("FORMAL").trim().to_uppercase().as_str() {
        "HIGHER_ED" => &[
            "students",
            "academic",
            "course_registration",
            "invoicing",
            "employees",
        ],
        "PESANTREN" => &[
            "students",
            "boarding",
            "tahfidz",
            "invoicing",
            "wallet",
            "employees",
        ],
        "DINIYAH" | "NON_FORMAL" => &[
            "students",
            "academic",
            "attendance",
            "invoicing",
            "employees",
        ],
        _ => &[
            "students",
            "academic",
            "attendance",
            "invoicing",
            "employees",
        ],
    }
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
}

/// Two classes with their pupils and a small timetable.
async fn seed_classes(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_id: Uuid,
    period_name: &str,
    employees_ready: bool,
) -> Result<(), AppError> {
    let period_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_academic.edu_academic_periods WHERE scope_id = $1 AND name = $2",
    )
    .bind(scope_id)
    .bind(period_name)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(period_id) = period_id else {
        return Ok(());
    };
    let level_id = scoped_uuid(scope_id, "grade-level");
    sqlx::query(
        "INSERT INTO m_academic.edu_grade_levels (id, scope_type, scope_id, name, sequence)
         VALUES ($1, 'INSTITUTION', $2, 'X', 10) ON CONFLICT DO NOTHING",
    )
    .bind(level_id)
    .bind(scope_id)
    .execute(&mut **tx)
    .await?;
    let known: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_academic.edu_grade_levels WHERE id = $1)",
    )
    .bind(level_id)
    .fetch_one(&mut **tx)
    .await?;
    if !known {
        // The institution already set up its own grades; its classes are left alone.
        return Ok(());
    }
    for (class, teacher) in [("X-1", "emp-1"), ("X-2", "emp-2")] {
        let group_id = scoped_uuid(scope_id, &format!("class:{period_name}:{class}"));
        let employee_id =
            employees_ready.then(|| scoped_uuid(scope_id, &format!("employee:{teacher}")));
        sqlx::query(
            "INSERT INTO m_academic.edu_study_groups
                (id, scope_type, scope_id, period_id, grade_level_id, name, group_type,
                 homeroom_employee_id)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, 'PRIMARY_HOMEROOM',
                     (SELECT id FROM m_employees.mod_employees WHERE id = $6))
             ON CONFLICT DO NOTHING",
        )
        .bind(group_id)
        .bind(scope_id)
        .bind(period_id)
        .bind(level_id)
        .bind(class)
        .bind(employee_id)
        .execute(&mut **tx)
        .await?;
        for sample in SAMPLE_PERSONS
            .iter()
            .filter(|sample| sample.kind == SampleKind::Student && sample.role_or_grade == class)
        {
            let student_id = scoped_uuid(scope_id, &format!("student:{}", sample.slot));
            sqlx::query(
                "INSERT INTO m_academic.edu_study_group_memberships
                    (id, scope_type, scope_id, study_group_id, student_id, primary_period_id)
                 SELECT $1, 'INSTITUTION', $2, $3, s.id, $5
                 FROM m_students.mod_students s WHERE s.id = $4
                 ON CONFLICT DO NOTHING",
            )
            .bind(scoped_uuid(
                scope_id,
                &format!("member:{group_id}:{}", sample.slot),
            ))
            .bind(scope_id)
            .bind(group_id)
            .bind(student_id)
            .bind(period_id)
            .execute(&mut **tx)
            .await?;
            sqlx::query(
                "UPDATE m_students.mod_students SET study_group_id = $2
                 WHERE id = $1 AND study_group_id IS NULL",
            )
            .bind(student_id)
            .bind(group_id)
            .execute(&mut **tx)
            .await?;
        }
        for (day, subject) in [
            (1, "Matematika"),
            (2, "Bahasa Indonesia"),
            (3, "Bahasa Inggris"),
        ] {
            sqlx::query(
                "INSERT INTO m_academic.edu_schedules
                    (id, scope_type, scope_id, period_id, study_group_id, subject, employee_id,
                     day_of_week, starts_minute, ends_minute, room)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, $5,
                         (SELECT id FROM m_employees.mod_employees WHERE id = $6),
                         $7, 420, 510, $8)
                 ON CONFLICT DO NOTHING",
            )
            .bind(scoped_uuid(scope_id, &format!("lesson:{group_id}:{day}")))
            .bind(scope_id)
            .bind(period_id)
            .bind(group_id)
            .bind(subject)
            .bind(employee_id)
            .bind(day as i16)
            .bind(format!("Ruang {class}"))
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(())
}

/// One open tuition bill per sample student, when the invoicing module is on.
async fn seed_bills(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_id: Uuid,
) -> Result<(), AppError> {
    let ready: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM core_workspace_modules
          WHERE scope_type = 'INSTITUTION' AND scope_id = $1
            AND module_code = 'invoicing' AND is_enabled)",
    )
    .bind(scope_id)
    .fetch_one(&mut **tx)
    .await?;
    if !ready {
        return Ok(());
    }
    let students = SAMPLE_PERSONS
        .iter()
        .filter(|sample| sample.kind == SampleKind::Student);
    for (sample, number) in students.zip(1..) {
        let id = scoped_uuid(scope_id, &format!("invoice:{}", sample.slot));
        let added = sqlx::query(
            "INSERT INTO m_invoicing.mod_invoices
                (id, scope_type, scope_id, invoice_number, student_id, total_minor, title)
             SELECT $1, 'INSTITUTION', $2, $3, s.id, 25000000, 'SPP bulan ini'
             FROM m_students.mod_students s WHERE s.id = $4
             ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(scope_id)
        .bind(format!("CONTOH-{number:03}"))
        .bind(scoped_uuid(scope_id, &format!("student:{}", sample.slot)))
        .execute(&mut **tx)
        .await?
        .rows_affected();
        if added == 1 {
            sqlx::query(
                "INSERT INTO m_invoicing.mod_invoice_ledgers (id, invoice_id, label, amount_minor)
                 VALUES ($1, $2, 'SPP', 25000000) ON CONFLICT DO NOTHING",
            )
            .bind(scoped_uuid(scope_id, &format!("ledger:{}", sample.slot)))
            .bind(id)
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(())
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

/// Seeds starter modules, number formats, sample people, employees, students, and an
/// active academic year/period strictly inside `(scope_type, scope_id)`.
pub async fn seed_workspace(
    state: &AppState,
    scope_type: ScopeType,
    scope_id: Uuid,
    category_hint: Option<&str>,
    actor_user_id: Uuid,
) -> Result<DevSeedSummary, AppError> {
    let (foundation_id, institution_id, workspace_name, resolved_category) = {
        let mut sys_tx = begin_system_tx(&state.pool).await?;
        let meta = match scope_type {
            ScopeType::Foundation => {
                let name: Option<String> = sqlx::query_scalar(
                    "SELECT name FROM core_foundations WHERE id = $1 AND deleted_at IS NULL",
                )
                .bind(scope_id)
                .fetch_optional(&mut *sys_tx)
                .await?;
                (Some(scope_id), None, name.unwrap_or_default(), None)
            }
            ScopeType::Institution => {
                let row: Option<(Option<Uuid>, String, String)> = sqlx::query_as(
                    "SELECT foundation_id, name, category
                     FROM core_institutions
                     WHERE id = $1 AND deleted_at IS NULL",
                )
                .bind(scope_id)
                .fetch_optional(&mut *sys_tx)
                .await?;
                match row {
                    Some((fid, name, cat)) => (fid, Some(scope_id), name, Some(cat)),
                    None => (None, Some(scope_id), String::new(), None),
                }
            }
        };
        sys_tx.commit().await?;
        meta
    };

    let category = category_hint.map(str::to_string).or(resolved_category);
    let starter = starter_modules(scope_type, category.as_deref());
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
    let mut modules_enabled = 0usize;
    if let Err(err) = state
        .modules
        .install_many(scope_type, scope_id, starter, actor_user_id, None)
        .await
    {
        tracing::warn!(%err, %scope_id, "dev seed starter module installation partially failed");
    }

    let mut tx = begin_tenant_tx(&state.pool, foundation_id, institution_id).await?;
    let enabled_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM core_workspace_modules
         WHERE scope_type = $1 AND scope_id = $2
           AND module_code = ANY($3) AND is_enabled = TRUE",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(starter)
    .fetch_one(&mut *tx)
    .await?;
    modules_enabled += enabled_count.max(0) as usize;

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

    let employees_ready: bool = sqlx::query_scalar(
        "SELECT to_regclass('m_employees.mod_employees') IS NOT NULL
            AND EXISTS (
                SELECT 1 FROM core_workspace_modules
                WHERE scope_type = $1 AND scope_id = $2
                  AND module_code = 'employees' AND is_enabled = TRUE
            )",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;

    let students_ready: bool = if scope_type == ScopeType::Institution {
        sqlx::query_scalar(
            "SELECT to_regclass('m_students.mod_students') IS NOT NULL
                AND EXISTS (
                    SELECT 1 FROM core_workspace_modules
                    WHERE scope_type = 'INSTITUTION' AND scope_id = $1
                      AND module_code = 'students' AND is_enabled = TRUE
                )",
        )
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?
    } else {
        false
    };

    let mut persons = 0usize;
    let mut employees = 0usize;
    let mut students = 0usize;
    let employee_class = if scope_type == ScopeType::Foundation {
        "YAYASAN"
    } else {
        "SATUAN_PENDIDIKAN"
    };

    for sample in SAMPLE_PERSONS {
        let birth_date = NaiveDate::from_ymd_opt(
            sample.birth_date.0,
            sample.birth_date.1,
            sample.birth_date.2,
        )
        .expect("valid sample date");
        let nik = synthetic_nik(scope_id, sample.slot);
        let person_id_seed = scoped_uuid(scope_id, &format!("person:{}", sample.slot));

        persons += sqlx::query(
            "INSERT INTO core_persons
                (id, owner_foundation_id, owner_institution_id, nik, full_name, birth_place, birth_date, gender)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT DO NOTHING",
        )
        .bind(person_id_seed)
        .bind(foundation_id)
        .bind(institution_id)
        .bind(&nik)
        .bind(sample.full_name)
        .bind(sample.birth_place)
        .bind(birth_date)
        .bind(sample.gender)
        .execute(&mut *tx)
        .await?
        .rows_affected() as usize;

        let person_id: Option<Uuid> = if let Some(fid) = foundation_id {
            sqlx::query_scalar(
                "SELECT id FROM core_persons
                 WHERE owner_foundation_id = $1 AND nik = $2 AND deleted_at IS NULL
                 LIMIT 1",
            )
            .bind(fid)
            .bind(&nik)
            .fetch_optional(&mut *tx)
            .await?
        } else {
            sqlx::query_scalar(
                "SELECT id FROM core_persons
                 WHERE owner_institution_id = $1 AND owner_foundation_id IS NULL
                   AND nik = $2 AND deleted_at IS NULL
                 LIMIT 1",
            )
            .bind(institution_id)
            .bind(&nik)
            .fetch_optional(&mut *tx)
            .await?
        };

        match sample.kind {
            SampleKind::Employee if employees_ready => {
                let emp_id = scoped_uuid(scope_id, &format!("employee:{}", sample.slot));
                employees += sqlx::query(
                    "INSERT INTO m_employees.mod_employees
                        (id, scope_type, scope_id, nik, full_name, birth_date, education, position,
                         status, person_id, gtk_type, workforce_category, employee_class,
                         satminkal_type, satminkal_id, satminkal_name)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'ACTIVE', $9, 'GURU', 'PENDIDIK', $10, $2, $3, $11)
                     ON CONFLICT (scope_id, nik) DO NOTHING",
                )
                .bind(emp_id)
                .bind(scope_type.as_str())
                .bind(scope_id)
                .bind(&nik)
                .bind(sample.full_name)
                .bind(birth_date)
                .bind(sample.education)
                .bind(sample.role_or_grade)
                .bind(person_id)
                .bind(employee_class)
                .bind(&workspace_name)
                .execute(&mut *tx)
                .await?
                .rows_affected() as usize;
            }
            SampleKind::Student if students_ready => {
                let stu_id = scoped_uuid(scope_id, &format!("student:{}", sample.slot));
                students += sqlx::query(
                    "INSERT INTO m_students.mod_students
                        (id, scope_type, scope_id, nik, full_name, birth_date, grade, status, person_id)
                     VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, $6, 'ACTIVE', $7)
                     ON CONFLICT (scope_id, nik) DO NOTHING",
                )
                .bind(stu_id)
                .bind(scope_id)
                .bind(&nik)
                .bind(sample.full_name)
                .bind(birth_date)
                .bind(sample.role_or_grade)
                .bind(person_id)
                .execute(&mut *tx)
                .await?
                .rows_affected() as usize;
            }
            _ => {}
        }
    }

    let mut academic_periods = 0usize;
    if scope_type == ScopeType::Institution {
        let academic_ready: bool = sqlx::query_scalar(
            "SELECT to_regclass('m_academic.edu_academic_years') IS NOT NULL
                AND to_regclass('m_academic.edu_academic_periods') IS NOT NULL
                AND EXISTS (
                    SELECT 1 FROM core_workspace_modules
                    WHERE scope_type = 'INSTITUTION' AND scope_id = $1
                      AND module_code = 'academic' AND is_enabled = TRUE
                )",
        )
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
        if academic_ready {
            let term = Term::on(crate::input::today());
            sqlx::query(
                "INSERT INTO m_academic.edu_academic_years
                    (id, scope_type, scope_id, name, starts_on, ends_on, status)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, 'ACTIVE')
                 ON CONFLICT (scope_id, name) DO NOTHING",
            )
            .bind(scoped_uuid(scope_id, &format!("ay-{}", term.year_name)))
            .bind(scope_id)
            .bind(&term.year_name)
            .bind(term.year_start)
            .bind(term.year_end)
            .execute(&mut *tx)
            .await?;

            let ay_id: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM m_academic.edu_academic_years
                 WHERE scope_id = $1 AND name = $2
                 LIMIT 1",
            )
            .bind(scope_id)
            .bind(&term.year_name)
            .fetch_optional(&mut *tx)
            .await?;

            if let Some(ay_id) = ay_id {
                academic_periods += sqlx::query(
                    "INSERT INTO m_academic.edu_academic_periods
                        (id, scope_type, scope_id, name, starts_on, ends_on, is_active, academic_year_id, semester)
                     VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, TRUE, $6, $7)
                     ON CONFLICT (scope_id, name) DO NOTHING",
                )
                .bind(scoped_uuid(scope_id, &format!("period-{}", term.period_name)))
                .bind(scope_id)
                .bind(&term.period_name)
                .bind(term.starts_on)
                .bind(term.ends_on)
                .bind(ay_id)
                .bind(term.semester)
                .execute(&mut *tx)
                .await?
                .rows_affected() as usize;
                let classes = category.as_deref() != Some("HIGHER_ED");
                if classes && students_ready {
                    seed_classes(&mut tx, scope_id, &term.period_name, employees_ready).await?;
                }
            }
        }
        if students_ready {
            seed_bills(&mut tx, scope_id).await?;
        }
        sqlx::query(
            "INSERT INTO core_announcements
                (id, scope_type, scope_id, title, body, audience, pinned, published_at, created_by)
             VALUES ($1, 'INSTITUTION', $2, 'Selamat datang di Edutren',
                     'Ruang kerja ini berisi data contoh. Silakan ubah, tambah, atau hapus sesukanya.',
                     'SEMUA', TRUE, NOW(), $3)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(scoped_uuid(scope_id, "announcement-welcome"))
        .bind(scope_id)
        .bind(actor_user_id)
        .execute(&mut *tx)
        .await?;
    }

    let summary = DevSeedSummary {
        modules_enabled,
        number_formats,
        persons,
        employees,
        students,
        academic_periods,
    };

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
    fn starter_modules_follow_scope_and_category() {
        assert_eq!(starter_modules(ScopeType::Foundation, None), &["employees"]);
        assert!(starter_modules(ScopeType::Institution, Some("PESANTREN")).contains(&"boarding"));
        assert!(
            starter_modules(ScopeType::Institution, Some("HIGHER_ED"))
                .contains(&"course_registration")
        );
        assert!(starter_modules(ScopeType::Institution, Some("FORMAL")).contains(&"academic"));
        assert_eq!(
            student_number_pattern(Some("HIGHER_ED")),
            "{YY}{KODE_PRODI}{SEQ:4}"
        );
    }
}
