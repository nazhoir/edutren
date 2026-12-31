//! Academic advisors (dosen PA): who advises which students, filled in for many students at once.
//!
//! The advisor decides on the study plans of their students, so only the academic office
//! appoints one.
use std::collections::{HashMap, HashSet};

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use edutren_core::{
    change_log::{Change, record_change},
    db::begin_tenant_tx,
    input::field_error,
    middleware::AuthContext,
    people,
    permissions::{
        Permission, require_academic_office, require_permission, require_read_permission,
    },
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

/// Changes one save may carry.
const MAX_CHANGES: usize = 500;

pub fn router() -> Router<AppState> {
    Router::new().route("/advisors", get(list_advisors)).route(
        "/advisors/{employee_id}/students",
        get(show_advisees).patch(save_advisees),
    )
}

#[derive(Debug, Serialize)]
pub struct Advisors {
    /// Active students without an advisor; their study plans cannot be submitted.
    unassigned: i64,
    advisors: Vec<Advisor>,
}

#[derive(Debug, Serialize)]
struct Advisor {
    employee_id: Uuid,
    full_name: String,
    students: i64,
}

/// The same shape as a class roster, which the same dialog fills in.
#[derive(Debug, Serialize)]
pub struct Advisees {
    class_name: String,
    quota: Option<i32>,
    /// A student has one advisor at a time.
    homeroom: bool,
    students: Vec<Advisee>,
}

#[derive(Debug, Serialize)]
struct Advisee {
    student_id: Uuid,
    full_name: String,
    nis: Option<String>,
    member: bool,
    other_class: Option<String>,
    last_class: Option<String>,
}

/// Only what changed is sent, so two people can divide the students at the same time.
#[derive(Debug, Deserialize)]
pub struct AdviseeChanges {
    /// Students without an advisor.
    #[serde(default)]
    add: Vec<Uuid>,
    /// Students who leave another advisor.
    #[serde(default)]
    transfer: Vec<Uuid>,
    #[serde(default)]
    remove: Vec<Uuid>,
}

/// `GET /advisors`: everyone who works here, with the number of students they advise.
async fn list_advisors(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Advisors>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let counts: Vec<(Option<Uuid>, i64)> = sqlx::query_as(
        "SELECT advisor_employee_id, COUNT(*) FROM m_students.mod_students
         WHERE scope_type = $1 AND scope_id = $2 AND status IN ('ACTIVE', 'ON_LEAVE')
         GROUP BY advisor_employee_id",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    let mut counts: HashMap<Option<Uuid>, i64> = counts.into_iter().collect();
    let unassigned = counts.remove(&None).unwrap_or(0);
    let mut people =
        people::active_employee_labels(&mut *tx, scope_type.as_str(), scope_id).await?;
    // Someone who left still advises until their students are handed over.
    let working: HashSet<Uuid> = people.iter().map(|(id, _)| *id).collect();
    let left: Vec<Uuid> = counts
        .keys()
        .flatten()
        .filter(|id| !working.contains(id))
        .copied()
        .collect();
    if !left.is_empty() {
        people
            .extend(people::employee_labels(&mut *tx, scope_type.as_str(), scope_id, &left).await?);
    }
    tx.commit().await?;
    let advisors = people
        .into_iter()
        .map(|(employee_id, full_name)| Advisor {
            students: counts.remove(&Some(employee_id)).unwrap_or(0),
            employee_id,
            full_name,
        })
        .collect();
    Ok(Json(ApiResponse::new(Advisors {
        unassigned,
        advisors,
    })))
}

async fn roster(
    conn: &mut PgConnection,
    auth: &AuthContext,
    employee_id: Uuid,
) -> Result<Advisees, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let class_name = people::employee_name(&mut *conn, scope_type, scope_id, employee_id)
        .await?
        .ok_or_else(|| {
            AppError::not_found(
                "ADVISOR_NOT_FOUND",
                "Dosen tidak ditemukan pada ruang kerja ini.",
            )
        })?;
    let rows: Vec<(Uuid, String, Option<String>, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, full_name, nis, advisor_employee_id FROM m_students.mod_students
         WHERE scope_type = $1 AND scope_id = $2
           AND (status IN ('ACTIVE', 'ON_LEAVE') OR advisor_employee_id = $3)
         ORDER BY LOWER(full_name), id",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(employee_id)
    .fetch_all(&mut *conn)
    .await?;
    let others: Vec<Uuid> = rows.iter().filter_map(|row| row.3).collect();
    let names: HashMap<Uuid, String> =
        people::employee_labels(&mut *conn, scope_type.as_str(), scope_id, &others)
            .await?
            .into_iter()
            .collect();
    Ok(Advisees {
        class_name,
        quota: None,
        homeroom: true,
        students: rows
            .into_iter()
            .map(|(student_id, full_name, nis, advisor)| Advisee {
                student_id,
                full_name,
                nis,
                member: advisor == Some(employee_id),
                other_class: advisor.filter(|id| *id != employee_id).map(|id| {
                    names
                        .get(&id)
                        .cloned()
                        .unwrap_or_else(|| "dosen lain".into())
                }),
                last_class: None,
            })
            .collect(),
    })
}

/// `GET /advisors/{employee_id}/students`: their students, and who can still be added.
async fn show_advisees(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(employee_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Advisees>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let answer = roster(&mut tx, &auth, employee_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(answer)))
}

/// `PATCH /advisors/{employee_id}/students`: hand students to this advisor, or take them back.
async fn save_advisees(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(employee_id): Path<Uuid>,
    Json(req): Json<AdviseeChanges>,
) -> Result<Json<ApiResponse<Advisees>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_academic_office(&auth)?;
    let total = req.add.len() + req.transfer.len() + req.remove.len();
    let distinct: HashSet<&Uuid> = req
        .add
        .iter()
        .chain(&req.transfer)
        .chain(&req.remove)
        .collect();
    if total == 0 || total > MAX_CHANGES || distinct.len() != total {
        return Err(field_error(
            "add",
            "ADVISEES_INVALID",
            format!("Kirim 1 sampai {MAX_CHANGES} mahasiswa, masing-masing satu kali."),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = roster(&mut tx, &auth, employee_id).await?;
    if req.add.len() + req.transfer.len() > 0
        && !people::active_employee_labels(&mut *tx, scope_type.as_str(), scope_id)
            .await?
            .iter()
            .any(|(id, _)| *id == employee_id)
    {
        return Err(AppError::conflict(
            "ADVISOR_INACTIVE",
            None,
            "Pegawai ini sudah tidak aktif, jadi tidak bisa menerima mahasiswa bimbingan baru.",
        ));
    }
    for (ids, target, condition) in [
        (&req.remove, None, "advisor_employee_id = $5"),
        (&req.add, Some(employee_id), "advisor_employee_id IS NULL"),
        (
            &req.transfer,
            Some(employee_id),
            "advisor_employee_id <> $5",
        ),
    ] {
        if ids.is_empty() {
            continue;
        }
        let changed = sqlx::query(&format!(
            "UPDATE m_students.mod_students SET advisor_employee_id = $4
             WHERE scope_type = $1 AND scope_id = $2 AND id = ANY($3) AND {condition}"
        ))
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(ids)
        .bind(target)
        .bind(employee_id)
        .execute(&mut *tx)
        .await?;
        if changed.rows_affected() != ids.len() as u64 {
            return Err(AppError::conflict(
                "ADVISEES_CHANGED",
                None,
                "Dosen PA sebagian mahasiswa baru saja diubah orang lain. Muat ulang daftarnya, lalu ulangi.",
            ));
        }
    }
    let after = roster(&mut tx, &auth, employee_id).await?;
    let members = |list: &Advisees| -> Vec<Uuid> {
        let inside = list.students.iter().filter(|one| one.member);
        inside.map(|one| one.student_id).collect()
    };
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "ADVISEES_CHANGED",
            table: "mod_employees",
            id: employee_id,
            before: Some(json!({"advisees": members(&before)})),
            after: Some(json!({"advisees": members(&after)})),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(after)))
}
