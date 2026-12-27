//! Teaching assignments and their group members.

use super::*;

#[derive(Debug, Deserialize, Default)]
pub struct TeachingAssignmentFilter {
    pub period_id: Option<Uuid>,
    pub employee_id: Option<Uuid>,
    pub study_group_id: Option<Uuid>,
    pub subject_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTeachingAssignmentRequest {
    pub period_id: Uuid,
    pub employee_id: Uuid,
    pub subject_id: Uuid,
    pub study_group_id: Uuid,
    pub weekly_hours: i32,
    pub sk_number: Option<String>,
    pub group_label: Option<String>,
    pub student_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Deserialize)]
pub struct SetTeachingGroupMembersRequest {
    pub student_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct TeachingAssignmentRow {
    pub id: Uuid,
    pub period_id: Uuid,
    pub employee_id: Uuid,
    pub subject_id: Uuid,
    pub study_group_id: Uuid,
    pub weekly_hours: i32,
    pub sk_number: Option<String>,
    pub group_label: Option<String>,
    pub member_count: i64,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct TeachingGroupMemberRow {
    pub id: Uuid,
    pub assignment_id: Uuid,
    pub student_id: Uuid,
    pub full_name: String,
    pub nis: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_teaching_assignments(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<TeachingAssignmentFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<TeachingAssignmentRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, TeachingAssignmentRow>(
        r#"
        SELECT a.id, a.period_id, a.employee_id, a.subject_id, a.study_group_id, a.weekly_hours,
               a.sk_number, a.group_label,
               (SELECT COUNT(*) FROM m_academic.edu_teaching_group_members m WHERE m.assignment_id = a.id) AS member_count,
               a.status, a.created_at
        FROM m_academic.edu_teaching_assignments a
        WHERE a.scope_type = $1 AND a.scope_id = $2
          AND ($3::uuid IS NULL OR a.period_id = $3)
          AND ($4::uuid IS NULL OR a.employee_id = $4)
          AND ($5::uuid IS NULL OR a.study_group_id = $5)
          AND ($6::uuid IS NULL OR a.subject_id = $6)
        AND ($7::uuid IS NULL OR (a.created_at, a.id) < (SELECT created_at, id FROM m_academic.edu_teaching_assignments WHERE id = $7))
        ORDER BY a.created_at DESC, a.id DESC LIMIT $8
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.period_id)
    .bind(filter.employee_id)
    .bind(filter.study_group_id)
    .bind(filter.subject_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub(super) async fn apply_teaching_group_members(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    assignment_id: Uuid,
    study_group_id: Uuid,
    student_ids: &[Uuid],
) -> Result<(), AppError> {
    let mut unique_ids = student_ids.to_vec();
    unique_ids.sort_unstable();
    unique_ids.dedup();

    sqlx::query(
        "DELETE FROM m_academic.edu_teaching_group_members
         WHERE assignment_id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(assignment_id)
    .bind(scope_type)
    .bind(scope_id)
    .execute(&mut **tx)
    .await?;

    for student_id in unique_ids {
        let in_membership: bool = sqlx::query_scalar(
            "SELECT EXISTS (
                 SELECT 1 FROM m_academic.edu_study_group_memberships m
                 WHERE m.study_group_id = $1 AND m.student_id = $2
                   AND m.scope_type = $3 AND m.scope_id = $4
             )",
        )
        .bind(study_group_id)
        .bind(student_id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_one(&mut **tx)
        .await?;
        let in_group = in_membership
            || edutren_core::people::student_homeroom_is(
                &mut **tx,
                scope_type,
                scope_id,
                student_id,
                study_group_id,
            )
            .await?;
        if !in_group {
            return Err(AppError::validation(
                "ACADEMIC_STUDENT_NOT_IN_GROUP",
                Some("FR-EDU-05"),
                "Siswa harus terdaftar sebagai anggota rombel terkait.",
                vec![FieldError {
                    field: "student_ids".to_string(),
                    issue: student_id.to_string(),
                }],
            ));
        }

        let inserted = sqlx::query(
            "INSERT INTO m_academic.edu_teaching_group_members
                (id, scope_type, scope_id, assignment_id, student_id)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(scope_type)
        .bind(scope_id)
        .bind(assignment_id)
        .bind(student_id)
        .execute(&mut **tx)
        .await;
        match inserted {
            Ok(_) => {}
            Err(sqlx::Error::Database(db)) if db.code().as_deref() == Some("23P01") => {
                return Err(AppError::conflict(
                    "ACADEMIC_GROUP_MEMBER_CONFLICT",
                    Some("FR-EDU-05"),
                    db.message(),
                ));
            }
            Err(err) => return Err(err.into()),
        }
    }
    Ok(())
}

pub async fn create_teaching_assignment(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateTeachingAssignmentRequest>,
) -> Result<Json<ApiResponse<TeachingAssignmentRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if req.weekly_hours < 0 {
        return Err(AppError::validation(
            "ACADEMIC_WEEKLY_HOURS_INVALID",
            Some("FR-EDU-05"),
            "weekly_hours tidak boleh negatif.",
            vec![FieldError {
                field: "weekly_hours".to_string(),
                issue: req.weekly_hours.to_string(),
            }],
        ));
    }
    let group_label = match req
        .group_label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => Some(clean_text(raw, 40).ok_or_else(|| {
            AppError::validation(
                "ACADEMIC_GROUP_LABEL_INVALID",
                Some("FR-EDU-05"),
                "group_label maksimal 40 karakter.",
                vec![FieldError {
                    field: "group_label".to_string(),
                    issue: raw.to_string(),
                }],
            )
        })?),
        None => None,
    };
    let sk_number = req
        .sk_number
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(80).collect::<String>());

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    for (table, id, field) in [
        (
            "m_academic.edu_academic_periods",
            req.period_id,
            "period_id",
        ),
        ("m_employees.mod_employees", req.employee_id, "employee_id"),
        ("m_academic.edu_subjects", req.subject_id, "subject_id"),
        (
            "m_academic.edu_study_groups",
            req.study_group_id,
            "study_group_id",
        ),
    ] {
        let inherited = matches!(field, "period_id" | "subject_id");
        let found = if inherited {
            basic_exists(&mut tx, table, id, &auth).await?
        } else {
            scoped_exists(&mut tx, table, id, scope_type.as_str(), scope_id).await?
        };
        if !found {
            return Err(AppError::not_found(
                "ACADEMIC_REFERENCE_NOT_FOUND",
                format!("{field} tidak ditemukan pada ruang kerja ini."),
            ));
        }
    }

    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_academic.edu_teaching_assignments
            (id, scope_type, scope_id, period_id, employee_id, subject_id, study_group_id,
             weekly_hours, sk_number, group_label)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.period_id)
    .bind(req.employee_id)
    .bind(req.subject_id)
    .bind(req.study_group_id)
    .bind(req.weekly_hours)
    .bind(&sk_number)
    .bind(&group_label)
    .execute(&mut *tx)
    .await?;

    if let Some(student_ids) = &req.student_ids {
        apply_teaching_group_members(
            &mut tx,
            scope_type.as_str(),
            scope_id,
            id,
            req.study_group_id,
            student_ids,
        )
        .await?;
    }

    let row = sqlx::query_as::<_, TeachingAssignmentRow>(
        r#"
        SELECT a.id, a.period_id, a.employee_id, a.subject_id, a.study_group_id, a.weekly_hours,
               a.sk_number, a.group_label,
               (SELECT COUNT(*) FROM m_academic.edu_teaching_group_members m WHERE m.assignment_id = a.id) AS member_count,
               a.status, a.created_at
        FROM m_academic.edu_teaching_assignments a
        WHERE a.id = $1 AND a.scope_type = $2 AND a.scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_teaching_group_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(assignment_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<TeachingGroupMemberRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if !scoped_exists(
        &mut tx,
        "m_academic.edu_teaching_assignments",
        assignment_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_ASSIGNMENT_NOT_FOUND",
            "Penugasan mengajar tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let rows = teaching_group_members_in(&mut tx, scope_type, scope_id, assignment_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub(super) async fn teaching_group_members_in(
    conn: &mut sqlx::PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    assignment_id: Uuid,
) -> Result<Vec<TeachingGroupMemberRow>, AppError> {
    let base: Vec<(Uuid, Uuid, Uuid, DateTime<Utc>)> = sqlx::query_as(
        "SELECT m.id, m.assignment_id, m.student_id, m.created_at
         FROM m_academic.edu_teaching_group_members m
         WHERE m.assignment_id = $1 AND m.scope_type = $2 AND m.scope_id = $3",
    )
    .bind(assignment_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *conn)
    .await?;
    let ids: Vec<Uuid> = base
        .iter()
        .map(|(_, _, student_id, _)| *student_id)
        .collect();
    let labels = edutren_core::people::student_labels(&mut *conn, scope_type, scope_id, &ids)
        .await?
        .into_iter()
        .map(|(id, name, nis)| (id, (name, nis)))
        .collect::<std::collections::HashMap<_, _>>();
    let mut rows: Vec<TeachingGroupMemberRow> = base
        .into_iter()
        .filter_map(|(id, assignment_id, student_id, created_at)| {
            let (full_name, nis) = labels.get(&student_id)?.clone();
            Some(TeachingGroupMemberRow {
                id,
                assignment_id,
                student_id,
                full_name,
                nis,
                created_at,
            })
        })
        .collect();
    rows.sort_by(|a, b| a.full_name.cmp(&b.full_name));
    Ok(rows)
}

pub async fn set_teaching_group_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(assignment_id): Path<Uuid>,
    Json(req): Json<SetTeachingGroupMembersRequest>,
) -> Result<Json<ApiResponse<Vec<TeachingGroupMemberRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let study_group_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT study_group_id FROM m_academic.edu_teaching_assignments
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(assignment_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(study_group_id) = study_group_id else {
        return Err(AppError::not_found(
            "ACADEMIC_ASSIGNMENT_NOT_FOUND",
            "Penugasan mengajar tidak ditemukan pada ruang kerja ini.",
        ));
    };

    apply_teaching_group_members(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        assignment_id,
        study_group_id,
        &req.student_ids,
    )
    .await?;

    let rows = teaching_group_members_in(&mut tx, scope_type, scope_id, assignment_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}
