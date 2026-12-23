//! Which students each teacher takes when one subject of a class is split into groups.
//!
//! `/teaching-assignments/{id}/members` sets one group; moving a student between groups there
//! takes two calls in the right order. This places the whole class at once.
use std::collections::{HashMap, HashSet};

use axum::{
    Json,
    extract::{Path, State},
};
use edutren_core::change_log::{Change, record_change};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::registry::ScopeType;
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, people, state::AppState};
use edutren_shared::{ApiResponse, AppError, FieldError};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{apply_teaching_group_members, timetable::require_scheduler};

#[derive(Debug, Serialize)]
pub struct Roster {
    class_name: String,
    subject: String,
    groups: Vec<RosterGroup>,
    students: Vec<RosterStudent>,
}

#[derive(Debug, Serialize)]
struct RosterGroup {
    assignment_id: Uuid,
    label: Option<String>,
    teacher: Option<String>,
}

#[derive(Debug, Serialize)]
struct RosterStudent {
    student_id: Uuid,
    full_name: String,
    nis: Option<String>,
    /// The group this student is in; `None` while not placed.
    assignment_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct SaveRoster {
    /// Students left out are in no group.
    placements: Vec<Placement>,
}

#[derive(Debug, Deserialize)]
struct Placement {
    student_id: Uuid,
    assignment_id: Uuid,
}

/// The assignments that share the class, subject, and semester of the one opened.
struct Split {
    study_group_id: Uuid,
    class_name: String,
    subject: String,
    /// (assignment, label, teacher)
    groups: Vec<(Uuid, Option<String>, Uuid)>,
}

async fn load_split(
    tx: &mut Transaction<'_, Postgres>,
    scope_type: ScopeType,
    scope_id: Uuid,
    assignment_id: Uuid,
    lock: bool,
) -> Result<Split, AppError> {
    let (study_group_id, subject_id, period_id, class_name, subject): (
        Uuid,
        Uuid,
        Uuid,
        String,
        String,
    ) = sqlx::query_as(
        "SELECT a.study_group_id, a.subject_id, a.period_id, g.name, sb.name
         FROM m_academic.edu_teaching_assignments a
         JOIN m_academic.edu_study_groups g ON g.id = a.study_group_id
         JOIN m_academic.edu_subjects sb ON sb.id = a.subject_id
         WHERE a.id = $1 AND a.scope_type = $2 AND a.scope_id = $3 AND a.status = 'ACTIVE'",
    )
    .bind(assignment_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ACADEMIC_ASSIGNMENT_NOT_FOUND",
            "Penugasan mengajar tidak ditemukan atau sudah tidak aktif.",
        )
    })?;
    // Locked on save so two people dividing the same class do not mix their results.
    let groups = sqlx::query_as(&format!(
        "SELECT id, group_label, employee_id FROM m_academic.edu_teaching_assignments
         WHERE study_group_id = $1 AND subject_id = $2 AND period_id = $3
           AND scope_type = $4 AND scope_id = $5 AND status = 'ACTIVE'
         ORDER BY group_label NULLS FIRST, id {}",
        if lock { "FOR UPDATE" } else { "" }
    ))
    .bind(study_group_id)
    .bind(subject_id)
    .bind(period_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut **tx)
    .await?;
    Ok(Split {
        study_group_id,
        class_name,
        subject,
        groups,
    })
}

async fn roster_of(
    tx: &mut Transaction<'_, Postgres>,
    scope_type: ScopeType,
    scope_id: Uuid,
    split: Split,
) -> Result<Roster, AppError> {
    let ids: Vec<Uuid> = split.groups.iter().map(|(id, _, _)| *id).collect();
    let placed: HashMap<Uuid, Uuid> = sqlx::query_as::<_, (Uuid, Uuid)>(
        "SELECT student_id, assignment_id FROM m_academic.edu_teaching_group_members
         WHERE assignment_id = ANY($1) AND scope_type = $2 AND scope_id = $3",
    )
    .bind(&ids)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut **tx)
    .await?
    .into_iter()
    .collect();
    // A student belongs to a class through its member list or through their home class.
    let mut in_class: HashSet<Uuid> = sqlx::query_scalar(
        "SELECT student_id FROM m_academic.edu_study_group_memberships
         WHERE study_group_id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(split.study_group_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut **tx)
    .await?
    .into_iter()
    .collect();
    in_class.extend(
        people::homeroom_student_ids(&mut **tx, scope_type, scope_id, split.study_group_id).await?,
    );
    let student_ids: Vec<Uuid> = in_class.into_iter().collect();
    let mut students: Vec<RosterStudent> =
        people::student_labels(&mut **tx, scope_type, scope_id, &student_ids)
            .await?
            .into_iter()
            .map(|(student_id, full_name, nis)| RosterStudent {
                student_id,
                full_name,
                nis,
                assignment_id: placed.get(&student_id).copied(),
            })
            .collect();
    students.sort_by(|a, b| {
        (a.full_name.to_lowercase(), a.student_id).cmp(&(b.full_name.to_lowercase(), b.student_id))
    });

    let teacher_ids: Vec<Uuid> = split.groups.iter().map(|(_, _, id)| *id).collect();
    let teachers: HashMap<Uuid, String> =
        people::employee_labels(&mut **tx, scope_type.as_str(), scope_id, &teacher_ids)
            .await?
            .into_iter()
            .collect();
    Ok(Roster {
        class_name: split.class_name,
        subject: split.subject,
        groups: split
            .groups
            .into_iter()
            .map(|(assignment_id, label, employee_id)| RosterGroup {
                assignment_id,
                label,
                teacher: teachers.get(&employee_id).cloned(),
            })
            .collect(),
        students,
    })
}

pub async fn show_group_roster(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(assignment_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Roster>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let split = load_split(&mut tx, scope_type, scope_id, assignment_id, false).await?;
    let roster = roster_of(&mut tx, scope_type, scope_id, split).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(roster)))
}

pub async fn save_group_roster(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(assignment_id): Path<Uuid>,
    Json(req): Json<SaveRoster>,
) -> Result<Json<ApiResponse<Roster>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_scheduler(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let split = load_split(&mut tx, scope_type, scope_id, assignment_id, true).await?;
    let ids: Vec<Uuid> = split.groups.iter().map(|(id, _, _)| *id).collect();

    let mut by_group: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    let mut seen = HashSet::new();
    for item in &req.placements {
        let issue = if !ids.contains(&item.assignment_id) {
            "Kelompok ini bukan bagian dari mapel dan rombel yang sama."
        } else if !seen.insert(item.student_id) {
            "Satu siswa hanya boleh masuk satu kelompok."
        } else {
            by_group
                .entry(item.assignment_id)
                .or_default()
                .push(item.student_id);
            continue;
        };
        return Err(AppError::validation(
            "ACADEMIC_ROSTER_INVALID",
            Some("FR-EDU-05"),
            issue,
            vec![FieldError {
                field: "placements".to_string(),
                issue: issue.to_string(),
            }],
        ));
    }

    // Emptied first: a student may move from one group to the other.
    let before: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "DELETE FROM m_academic.edu_teaching_group_members
         WHERE assignment_id = ANY($1) AND scope_type = $2 AND scope_id = $3
         RETURNING assignment_id, student_id",
    )
    .bind(&ids)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    let mut old_groups: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    for (id, student) in before {
        old_groups.entry(id).or_default().push(student);
    }
    for (id, students) in &by_group {
        apply_teaching_group_members(
            &mut tx,
            scope_type.as_str(),
            scope_id,
            *id,
            split.study_group_id,
            students,
        )
        .await?;
    }
    // A group without students counts as the whole class. Writing the schedules again runs their
    // clash check against the new groups, which the member rows alone do not trigger.
    let checked = sqlx::query(
        "UPDATE m_academic.edu_schedules SET assignment_id = assignment_id
         WHERE assignment_id = ANY($1) AND scope_type = $2 AND scope_id = $3",
    )
    .bind(&ids)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await;
    match checked {
        Err(sqlx::Error::Database(db)) if db.code().as_deref() == Some("23P01") => {
            return Err(AppError::conflict(
                "ACADEMIC_ROSTER_CLASH",
                Some("FR-EDU-05"),
                "Pembagian ini membuat jadwal bentrok. Kelompok tanpa siswa dianggap satu kelas penuh, jadi isi semua kelompok yang jamnya bersamaan.",
            ));
        }
        other => other?,
    };

    let split_class = split.study_group_id;
    let roster = roster_of(&mut tx, scope_type, scope_id, split).await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "TEACHING_GROUPS_SET",
            table: "edu_teaching_group_members",
            id: split_class,
            before: Some(json!({ "groups": old_groups })),
            after: Some(json!({ "groups": by_group })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(roster)))
}
