//! Status changes of plain records: a room under repair, a vehicle out of service, a finished
//! placement. Statuses that move money, stock, or other records keep their own handler.
//!
//! `gen_ui_capabilities.py` reads [`STATUS_STEPS`], so the screens offer exactly these steps.
use axum::{
    Json,
    extract::{Path, State},
};
use edutren_shared::{ApiResponse, AppError};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    change_log::{Change, record_change},
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_any_permission},
    state::AppState,
};

pub struct StatusSteps {
    pub module: &'static str,
    pub table: &'static str,
    /// One of these is enough: the same that adds the record.
    pub permissions: &'static [Permission],
    /// From each status to the ones that may follow.
    pub steps: &'static [(&'static str, &'static [&'static str])],
}

const ON_OFF: &[(&str, &[&str])] = &[("ACTIVE", &["INACTIVE"]), ("INACTIVE", &["ACTIVE"])];

pub const STATUS_STEPS: &[StatusSteps] = &[
    StatusSteps {
        module: "academic",
        table: "edu_rooms",
        permissions: &[Permission::AcademicWrite],
        steps: &[("ACTIVE", &["MAINTENANCE"]), ("MAINTENANCE", &["ACTIVE"])],
    },
    StatusSteps {
        module: "academic",
        table: "pt_ceremonies",
        permissions: &[Permission::AcademicWrite],
        steps: &[
            ("PLANNED", &["OPEN"]),
            ("OPEN", &["PLANNED", "DONE"]),
            ("DONE", &["OPEN"]),
        ],
    },
    StatusSteps {
        module: "alumni",
        table: "alm_alumni",
        permissions: &[Permission::AcademicWrite],
        steps: ON_OFF,
    },
    StatusSteps {
        module: "appraisals",
        table: "mod_appraisal_cycles",
        permissions: &[Permission::HrWrite],
        steps: &[("OPEN", &["CLOSED"]), ("CLOSED", &["OPEN"])],
    },
    StatusSteps {
        module: "appraisals",
        table: "mod_appraisals",
        permissions: &[Permission::HrWrite],
        steps: &[
            ("DRAFT", &["SUBMITTED"]),
            ("SUBMITTED", &["DRAFT", "FINAL"]),
        ],
    },
    StatusSteps {
        module: "boarding",
        table: "pst_halaqahs",
        permissions: &[Permission::AcademicWrite],
        steps: ON_OFF,
    },
    StatusSteps {
        module: "boarding",
        table: "pst_visits",
        permissions: &[Permission::AcademicWrite],
        steps: &[
            ("BOOKED", &["CHECKED_IN", "CANCELLED"]),
            ("CHECKED_IN", &["DONE"]),
        ],
    },
    StatusSteps {
        module: "cooperative",
        table: "kop_members",
        permissions: &[Permission::StoreManage],
        steps: ON_OFF,
    },
    StatusSteps {
        module: "cooperative",
        table: "kop_loans",
        permissions: &[Permission::StoreManage],
        steps: &[("ACTIVE", &["WRITTEN_OFF"]), ("WRITTEN_OFF", &["ACTIVE"])],
    },
    StatusSteps {
        module: "counseling",
        table: "bk_programs",
        permissions: &[Permission::CounselingWrite],
        steps: &[
            ("DRAFT", &["ACTIVE"]),
            ("ACTIVE", &["DRAFT", "DONE"]),
            ("DONE", &["ACTIVE"]),
        ],
    },
    StatusSteps {
        module: "counseling",
        table: "bk_requests",
        permissions: &[Permission::CounselingWrite],
        steps: &[
            ("OPEN", &["SCHEDULED", "DONE", "CANCELLED"]),
            ("SCHEDULED", &["OPEN", "DONE", "CANCELLED"]),
            ("CANCELLED", &["OPEN"]),
        ],
    },
    StatusSteps {
        module: "courses",
        table: "crs_programs",
        permissions: &[Permission::AcademicWrite],
        steps: ON_OFF,
    },
    StatusSteps {
        module: "courses",
        table: "crs_batches",
        permissions: &[Permission::AcademicWrite],
        steps: &[
            ("DRAFT", &["OPEN", "CANCELLED"]),
            ("OPEN", &["DRAFT", "RUNNING", "CANCELLED"]),
            ("RUNNING", &["OPEN", "COMPLETED", "CANCELLED"]),
            ("COMPLETED", &["RUNNING"]),
            ("CANCELLED", &["OPEN"]),
        ],
    },
    StatusSteps {
        module: "courses",
        table: "crs_enrollments",
        permissions: &[Permission::AcademicWrite],
        steps: &[
            ("ACTIVE", &["COMPLETED", "DROPPED"]),
            ("COMPLETED", &["ACTIVE"]),
        ],
    },
    StatusSteps {
        module: "courses",
        table: "crs_placements",
        permissions: &[Permission::AcademicWrite],
        steps: &[
            ("PLACED", &["ACTIVE", "ENDED"]),
            ("ACTIVE", &["ENDED"]),
            ("ENDED", &["ACTIVE"]),
        ],
    },
    StatusSteps {
        module: "courses",
        table: "crs_certificates",
        permissions: &[Permission::Approve],
        steps: &[("ISSUED", &["REVOKED"])],
    },
    StatusSteps {
        module: "elearning",
        table: "lms_courses",
        permissions: &[Permission::AcademicWrite],
        steps: &[
            ("DRAFT", &["ACTIVE"]),
            ("ACTIVE", &["DRAFT", "ARCHIVED"]),
            ("ARCHIVED", &["ACTIVE"]),
        ],
    },
    StatusSteps {
        module: "employees",
        table: "hr_positions",
        permissions: &[Permission::HrWrite],
        steps: ON_OFF,
    },
    StatusSteps {
        module: "guest_house",
        table: "gst_rooms",
        permissions: &[Permission::AssetManage],
        steps: ON_OFF,
    },
    StatusSteps {
        module: "industry",
        table: "ind_bkk_jobs",
        permissions: &[Permission::AcademicWrite],
        steps: &[("OPEN", &["CLOSED"]), ("CLOSED", &["OPEN"])],
    },
    StatusSteps {
        module: "industry",
        table: "ind_pkl_placements",
        permissions: &[Permission::AcademicWrite],
        steps: &[
            ("PLANNED", &["ACTIVE"]),
            ("ACTIVE", &["COMPLETED"]),
            ("COMPLETED", &["ACTIVE"]),
        ],
    },
    StatusSteps {
        module: "library",
        table: "lib_book_copies",
        permissions: &[Permission::AcademicWrite],
        steps: &[
            ("AVAILABLE", &["DAMAGED", "LOST"]),
            ("DAMAGED", &["AVAILABLE", "LOST"]),
            ("LOST", &["AVAILABLE"]),
        ],
    },
    StatusSteps {
        module: "parent_shop",
        table: "shp_products",
        permissions: &[Permission::StoreManage],
        steps: ON_OFF,
    },
    StatusSteps {
        module: "time_off",
        table: "mod_substitute_triggers",
        permissions: &[Permission::Approve, Permission::HrWrite],
        steps: &[
            ("OPEN", &["ASSIGNED", "CLOSED"]),
            ("ASSIGNED", &["OPEN", "CLOSED"]),
            ("CLOSED", &["OPEN"]),
        ],
    },
    StatusSteps {
        module: "transport",
        table: "trn_vehicles",
        permissions: &[Permission::AssetManage],
        steps: ON_OFF,
    },
    StatusSteps {
        module: "transport",
        table: "trn_routes",
        permissions: &[Permission::AssetManage],
        steps: ON_OFF,
    },
];

fn find(module: &str, table: &str) -> Option<&'static StatusSteps> {
    STATUS_STEPS
        .iter()
        .find(|entry| entry.module == module && entry.table == table)
}

fn next_steps(entry: &StatusSteps, current: &str) -> &'static [&'static str] {
    entry
        .steps
        .iter()
        .find(|(from, _)| *from == current)
        .map_or(&[], |(_, to)| *to)
}

#[derive(Debug, Deserialize)]
pub struct StatusStepRequest {
    pub status: String,
}

/// `POST /api/v1/rows/{module}/{table}/{id}/status`: the next status of one record.
pub(crate) async fn set_row_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((module, table, id)): Path<(String, String, Uuid)>,
    Json(req): Json<StatusStepRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    let entry = find(&module, &table).ok_or_else(|| {
        AppError::not_found(
            "TABLE_NOT_UPDATABLE",
            "Status data ini tidak diubah dari sini.",
        )
    })?;
    require_any_permission(&auth, entry.permissions)?;
    crate::generic_crud::authorize_status_change(&state, &auth, entry.module, entry.table).await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let qualified = crate::generic_crud::qualified_table(entry.module, entry.table);
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let mut filter = "t.id = $1 AND t.scope_type = $2 AND t.scope_id = $3";
    if entry.table == "mod_appraisals" {
        filter = "t.id = $1 AND EXISTS (SELECT 1 FROM m_appraisals.mod_appraisal_cycles c
                  WHERE c.id = t.cycle_id AND c.scope_type = $2 AND c.scope_id = $3)";
    }
    let current: String = sqlx::query_scalar(&format!(
        "SELECT t.status FROM {qualified} t WHERE {filter} FOR UPDATE OF t"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ROW_NOT_FOUND",
            "Data tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    let wanted = req.status.trim().to_ascii_uppercase();
    let Some(next) = next_steps(entry, &current)
        .iter()
        .find(|step| **step == wanted)
    else {
        return Err(AppError::conflict(
            "STATUS_STEP_INVALID",
            None,
            "Status ini tidak bisa dipilih dari status yang sekarang. Muat ulang halaman, lalu pilih lagi.",
        ));
    };
    sqlx::query(&format!("UPDATE {qualified} SET status = $2 WHERE id = $1"))
        .bind(id)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "STATUS_CHANGED",
            table: entry.table,
            id,
            before: Some(json!({ "status": current })),
            after: Some(json!({ "status": next })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(json!({ "id": id, "status": next }))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_leads_to_a_known_status() {
        for entry in STATUS_STEPS {
            assert!(!entry.permissions.is_empty(), "{}", entry.table);
            for (from, to) in entry.steps {
                assert!(!to.contains(from), "{} {from}", entry.table);
            }
        }
        let batch = find("courses", "crs_batches").unwrap();
        assert!(next_steps(batch, "RUNNING").contains(&"COMPLETED"));
        assert!(!next_steps(batch, "DRAFT").contains(&"COMPLETED"));
        assert!(find("courses", "mod_students").is_none());
    }
}
