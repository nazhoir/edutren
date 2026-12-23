//! Fill a class from one screen: who is in it, who can still join, and one save for all changes.
use std::collections::{HashMap, HashSet};

use axum::{
    Json,
    extract::{Path, State},
};
use edutren_core::change_log::{Change, record_change};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::registry::ScopeType;
use edutren_core::{
    classes, db::begin_tenant_tx, middleware::AuthContext, people, state::AppState,
};
use edutren_shared::{ApiResponse, AppError, FieldError};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

/// Changes one save may carry; more than any class or grade needs.
const MAX_CHANGES: usize = 500;

#[derive(Debug, Serialize)]
pub struct ClassRoster {
    class_name: String,
    quota: i32,
    /// A home class: joining it means leaving the home class of the same semester.
    homeroom: bool,
    students: Vec<ClassStudent>,
}

#[derive(Debug, Serialize)]
struct ClassStudent {
    student_id: Uuid,
    full_name: String,
    nis: Option<String>,
    member: bool,
    /// Home class in this semester, when it is another class.
    other_class: Option<String>,
    /// Home class of an earlier semester, to find last year's classmates.
    last_class: Option<String>,
}

/// Only what changed is sent, so two people can fill one class without undoing each other.
#[derive(Debug, Deserialize)]
pub struct MemberChanges {
    #[serde(default)]
    add: Vec<Uuid>,
    /// Students who leave their home class of this semester to join this one.
    #[serde(default)]
    transfer: Vec<Uuid>,
    #[serde(default)]
    remove: Vec<Uuid>,
}

async fn roster(
    tx: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    class: &classes::Class,
) -> Result<ClassRoster, AppError> {
    let members: HashSet<Uuid> = sqlx::query_scalar(
        "SELECT student_id FROM m_academic.edu_study_group_memberships WHERE study_group_id = $1",
    )
    .bind(class.id)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    // Oldest first, so the newest earlier class is the one that stays in the map.
    let homes: Vec<(Uuid, Uuid, Uuid, String)> = sqlx::query_as(
        "SELECT m.student_id, m.study_group_id, g.period_id, g.name
         FROM m_academic.edu_study_group_memberships m
         JOIN m_academic.edu_study_groups g ON g.id = m.study_group_id
         WHERE m.scope_type = $1 AND m.scope_id = $2 AND m.primary_period_id IS NOT NULL
         ORDER BY m.joined_on, m.created_at",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    let mut other: HashMap<Uuid, String> = HashMap::new();
    let mut last: HashMap<Uuid, String> = HashMap::new();
    for (student_id, class_id, period_id, name) in homes {
        if class_id == class.id {
            continue;
        }
        let names = if period_id == class.period_id {
            &mut other
        } else {
            &mut last
        };
        names.insert(student_id, name);
    }

    let mut people = people::active_students(&mut *tx, scope_type, scope_id).await?;
    // Members who graduated or left stay listed, otherwise nobody could take them out.
    let listed: HashSet<Uuid> = people.iter().map(|(id, ..)| *id).collect();
    let inactive: Vec<Uuid> = members.difference(&listed).copied().collect();
    if !inactive.is_empty() {
        people.extend(people::student_labels(&mut *tx, scope_type, scope_id, &inactive).await?);
    }
    Ok(ClassRoster {
        class_name: class.name.clone(),
        quota: class.quota,
        homeroom: class.homeroom,
        students: people
            .into_iter()
            .map(|(student_id, full_name, nis)| ClassStudent {
                student_id,
                full_name,
                nis,
                member: members.contains(&student_id),
                other_class: other.remove(&student_id),
                last_class: last.remove(&student_id),
            })
            .collect(),
    })
}

fn member_ids(roster: &ClassRoster) -> Vec<Uuid> {
    let inside = roster.students.iter().filter(|s| s.member);
    inside.map(|s| s.student_id).collect()
}

pub async fn show_class_roster(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(class_id): Path<Uuid>,
) -> Result<Json<ApiResponse<ClassRoster>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let class = classes::find(&mut tx, scope_type, scope_id, class_id).await?;
    let roster = roster(&mut tx, scope_type, scope_id, &class).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(roster)))
}

pub async fn save_class_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(class_id): Path<Uuid>,
    Json(req): Json<MemberChanges>,
) -> Result<Json<ApiResponse<ClassRoster>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut joining: Vec<(Uuid, bool)> = req
        .add
        .iter()
        .map(|id| (*id, false))
        .chain(req.transfer.iter().map(|id| (*id, true)))
        .collect();
    joining.sort_unstable();
    let total = joining.len() + req.remove.len();
    let distinct: HashSet<&Uuid> = joining
        .iter()
        .map(|(id, _)| id)
        .chain(&req.remove)
        .collect();
    if total == 0 || total > MAX_CHANGES || distinct.len() != total {
        let issue = if total == 0 {
            "Belum ada perubahan yang dikirim.".to_string()
        } else if total > MAX_CHANGES {
            format!("Paling banyak {MAX_CHANGES} siswa dalam satu kali simpan.")
        } else {
            "Satu siswa hanya boleh disebut satu kali.".to_string()
        };
        return Err(AppError::validation(
            "ACADEMIC_MEMBERS_INVALID",
            Some("FR-EDU-04"),
            issue.clone(),
            vec![FieldError {
                field: "add".to_string(),
                issue,
            }],
        ));
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let class = classes::lock(&mut tx, scope_type, scope_id, class_id).await?;
    let before = roster(&mut tx, scope_type, scope_id, &class).await?;
    // Seats are freed before new students take them.
    classes::leave(&mut tx, scope_type, scope_id, class.id, &req.remove).await?;
    for (student_id, moving) in joining {
        classes::join(&mut tx, scope_type, scope_id, &class, student_id, moving).await?;
    }
    let after = roster(&mut tx, scope_type, scope_id, &class).await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "CLASS_MEMBERS_CHANGED",
            table: "edu_study_group_memberships",
            id: class.id,
            before: Some(json!({ "members": member_ids(&before) })),
            after: Some(json!({ "members": member_ids(&after) })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(after)))
}
