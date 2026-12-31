//! Who takes part in an extracurricular activity, per semester. The coach picks the students;
//! only they get a grade for the activity (see `mod-academic`, `report_extras`).
use std::collections::{HashMap, HashSet};

use axum::{
    Json,
    extract::{Path, Query, State},
};
use edutren_core::{
    activities,
    change_log::{Change, record_change},
    classes,
    db::begin_tenant_tx,
    input::field_error,
    middleware::AuthContext,
    people,
    permissions::{Permission, require_permission, require_read_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

/// Changes one save may carry; more than any activity needs.
const MAX_CHANGES: usize = 500;

/// An activity the caller coaches.
#[derive(Debug, Serialize, FromRow)]
pub struct CoachedActivity {
    pub id: Uuid,
    pub name: String,
    /// Members in the semester that holds today.
    pub member_count: i64,
}

/// `GET /extracurriculars/mine`: activities whose members and grades the caller fills in.
pub async fn list_my_extracurriculars(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<CoachedActivity>>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead, Permission::TeachingRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let Some(employee_id) = auth.linked_employee(&state.pool).await? else {
        return Ok(Json(ApiResponse::new(Vec::new())));
    };
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as(
        "SELECT x.id, x.name, COUNT(m.id) AS member_count
         FROM m_student_affairs.saf_extracurriculars x
         LEFT JOIN m_student_affairs.saf_extracurricular_members m
                ON m.extracurricular_id = x.id
               AND m.period_id = edutren_period_at($1, $2, CURRENT_DATE)
         WHERE x.scope_type = $1 AND x.scope_id = $2 AND x.coach_employee_id = $3
         GROUP BY x.id, x.name ORDER BY x.name, x.id LIMIT 200",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(employee_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// Same shape as the roster of a class, so both are filled on the same screen.
#[derive(Debug, Serialize)]
pub struct ActivityRoster {
    class_name: String,
    quota: Option<i32>,
    homeroom: bool,
    period_id: Uuid,
    students: Vec<ActivityStudent>,
}

#[derive(Debug, Serialize)]
struct ActivityStudent {
    student_id: Uuid,
    full_name: String,
    nis: Option<String>,
    member: bool,
    /// Home class in this semester.
    other_class: Option<String>,
    /// Earlier semester in which the student took part.
    last_class: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct MemberQuery {
    /// Without it, the semester that holds today.
    period_id: Option<Uuid>,
}

/// Only what changed is sent, so an old screen does not undo someone else's work.
#[derive(Debug, Deserialize)]
pub struct MemberChanges {
    #[serde(default)]
    pub add: Vec<Uuid>,
    #[serde(default)]
    pub remove: Vec<Uuid>,
}

async fn roster(
    tx: &mut PgConnection,
    auth: &AuthContext,
    activity: &activities::Activity,
    (period_id, period_name): (Uuid, &str),
) -> Result<ActivityRoster, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let members: HashSet<Uuid> = activities::member_ids(tx, activity.id, period_id)
        .await?
        .into_iter()
        .collect();
    let mut homes: HashMap<Uuid, String> = classes::homes(tx, scope_type, scope_id, period_id)
        .await?
        .into_iter()
        .collect();
    let mut earlier: HashMap<Uuid, String> =
        activities::earlier_members(tx, activity.id, period_id)
            .await?
            .into_iter()
            .collect();
    let mut people = people::active_students(&mut *tx, scope_type, scope_id).await?;
    // Members who left the school stay listed, otherwise nobody could take them out.
    let listed: HashSet<Uuid> = people.iter().map(|(id, ..)| *id).collect();
    let gone: Vec<Uuid> = members.difference(&listed).copied().collect();
    if !gone.is_empty() {
        people.extend(people::student_labels(&mut *tx, scope_type, scope_id, &gone).await?);
    }
    Ok(ActivityRoster {
        class_name: format!("{} · {period_name}", activity.name),
        quota: None,
        homeroom: false,
        period_id,
        students: people
            .into_iter()
            .map(|(student_id, full_name, nis)| ActivityStudent {
                student_id,
                full_name,
                nis,
                member: members.contains(&student_id),
                other_class: homes.remove(&student_id),
                last_class: earlier.remove(&student_id),
            })
            .collect(),
    })
}

fn member_ids(roster: &ActivityRoster) -> Vec<Uuid> {
    let inside = roster.students.iter().filter(|s| s.member);
    inside.map(|s| s.student_id).collect()
}

pub async fn show_extracurricular_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Query(query): Query<MemberQuery>,
) -> Result<Json<ApiResponse<ActivityRoster>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead, Permission::TeachingRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let activity = activities::find(&mut tx, scope_type, scope_id, id, false).await?;
    let (period_id, name) = activities::semester(&mut tx, &auth, query.period_id).await?;
    let roster = roster(&mut tx, &auth, &activity, (period_id, &name)).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(roster)))
}

/// `PATCH /extracurriculars/{id}/members`: the coach adds and removes members of one semester.
pub async fn save_extracurricular_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Query(query): Query<MemberQuery>,
    Json(req): Json<MemberChanges>,
) -> Result<Json<ApiResponse<ActivityRoster>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let total = req.add.len() + req.remove.len();
    let distinct: HashSet<&Uuid> = req.add.iter().chain(&req.remove).collect();
    if total == 0 || total > MAX_CHANGES || distinct.len() != total {
        return Err(field_error(
            "add",
            "EXTRACURRICULAR_MEMBERS_INVALID",
            "Kirim 1 sampai 500 perubahan, dan sebut setiap siswa satu kali saja.",
        ));
    }
    let employee_id = auth.linked_employee(&state.pool).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let activity = activities::find(&mut tx, scope_type, scope_id, id, true).await?;
    activity.ensure_coach(employee_id)?;
    let (period_id, name) = activities::semester(&mut tx, &auth, query.period_id).await?;
    let before = roster(&mut tx, &auth, &activity, (period_id, &name)).await?;

    let known: HashSet<Uuid> = before.students.iter().map(|s| s.student_id).collect();
    if req.add.iter().any(|student| !known.contains(student)) {
        return Err(field_error(
            "add",
            "REFERENCE_NOT_FOUND",
            "Ada siswa yang tidak ditemukan atau sudah tidak aktif di lembaga ini.",
        ));
    }
    let graded = activities::graded_ids(&mut tx, id, period_id, &req.remove).await?;
    if !graded.is_empty() {
        let names: Vec<&str> = before
            .students
            .iter()
            .filter(|s| graded.contains(&s.student_id))
            .map(|s| s.full_name.as_str())
            .take(5)
            .collect();
        return Err(AppError::conflict(
            "EXTRACURRICULAR_MEMBER_GRADED",
            Some("FR-EDU-10"),
            format!(
                "Sudah punya nilai pada semester ini: {}. Hapus nilainya dulu, baru keluarkan dari peserta.",
                names.join(", ")
            ),
        ));
    }
    sqlx::query(
        "INSERT INTO m_student_affairs.saf_extracurricular_members
            (scope_type, scope_id, extracurricular_id, student_id, period_id)
         SELECT $1, $2, $3, student_id, $4 FROM UNNEST($5::uuid[]) AS new(student_id)
         ON CONFLICT (extracurricular_id, period_id, student_id) DO NOTHING",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(period_id)
    .bind(&req.add)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM m_student_affairs.saf_extracurricular_members
         WHERE extracurricular_id = $1 AND period_id = $2 AND student_id = ANY($3)
           AND scope_type = $4 AND scope_id = $5",
    )
    .bind(id)
    .bind(period_id)
    .bind(&req.remove)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let after = roster(&mut tx, &auth, &activity, (period_id, &name)).await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "EXTRACURRICULAR_MEMBERS_CHANGED",
            table: "saf_extracurricular_members",
            id,
            before: Some(json!({ "period_id": period_id, "members": member_ids(&before) })),
            after: Some(json!({ "period_id": period_id, "members": member_ids(&after) })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(after)))
}
