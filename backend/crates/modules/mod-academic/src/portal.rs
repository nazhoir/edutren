//! Student and guardian portal reads: schedules, classes, KRS, report cards, grades.

use super::*;

/// Lesson schedule of the class the student/child is enrolled in (supports per-subject group splits
/// and an optional `?date=YYYY-MM-DD` for cycle/flexible date schedules).
pub async fn portal_schedules(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<PortalScheduleFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let sql = format!(
        r#"
        SELECT to_jsonb(sc)
            || jsonb_build_object('group_label', a.group_label) AS row
        FROM m_academic.edu_schedules sc
        JOIN m_academic.edu_academic_periods p ON p.id = sc.period_id
        JOIN m_academic.edu_study_group_memberships m ON m.study_group_id = sc.study_group_id
        LEFT JOIN m_academic.edu_teaching_assignments a ON a.id = sc.assignment_id
        WHERE sc.scope_type = $1 AND sc.scope_id = $2
          AND m.scope_type = $1 AND m.scope_id = $2
          AND {}
          AND (
              sc.assignment_id IS NULL
              OR NOT EXISTS (
                  SELECT 1 FROM m_academic.edu_teaching_group_members gm
                  WHERE gm.assignment_id = sc.assignment_id
              )
              OR EXISTS (
                  SELECT 1 FROM m_academic.edu_teaching_group_members gm
                  WHERE gm.assignment_id = sc.assignment_id AND gm.student_id = m.student_id
              )
          )
          AND (
              $4::date IS NULL
              OR edu_schedule_matches_date(
                    $4::date, sc.day_of_week, sc.schedule_mode, sc.cycle_length,
                    sc.active_weeks, sc.cycle_anchor_date, sc.specific_dates, p.starts_on
                 )
          )
        AND ($5::uuid IS NULL OR (sc.day_of_week, sc.starts_minute, sc.id) > (SELECT day_of_week, starts_minute, id FROM m_academic.edu_schedules WHERE id = $5))
        ORDER BY sc.day_of_week, sc.starts_minute, sc.id LIMIT $6
        "#,
        edutren_core::portal_self::owned_person("m")
    );
    let rows: Vec<Value> = sqlx::query_scalar(&sql)
        .bind(actor.scope_type.as_str())
        .bind(actor.scope_id)
        .bind(actor.person_id)
        .bind(filter.date)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    edutren_core::portal_self::page_of(&state, &actor, rows, limit).await
}

#[derive(Debug, Deserialize, Default)]
pub struct PortalScheduleFilter {
    pub date: Option<NaiveDate>,
}

/// Classes the student/child attends.
pub async fn portal_classes(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    edutren_core::portal_self::rows(
        &state,
        &actor,
        &format!(
            r#"
            SELECT DISTINCT ON (g.id) to_jsonb(g) AS row
            FROM m_academic.edu_study_groups g
            JOIN m_academic.edu_study_group_memberships m ON m.study_group_id = g.id
            WHERE g.scope_type = $1 AND g.scope_id = $2
              AND m.scope_type = $1 AND m.scope_id = $2
              AND {}
            ORDER BY g.id LIMIT 50
            "#,
            edutren_core::portal_self::owned_person("m")
        ),
    )
    .await
}

/// KRS of the student (and the guardian's children) in the active workspace.
pub async fn portal_krs(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let student_ids = edutren_core::portal_self::owned_student_ids(&state, &actor).await?;
    let limit = page.clamped_limit();
    let rows = mod_higher_ed::portal_krs_rows(
        &state.pool,
        actor.scope_type.as_str(),
        actor.scope_id,
        &student_ids,
        page.cursor,
        limit,
    )
    .await?;
    edutren_core::portal_self::page_of(&state, &actor, rows, limit).await
}

/// Published report cards/semester report cards for the student/child.
pub async fn portal_report_cards(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    edutren_core::portal_self::rows(
        &state,
        &actor,
        &format!(
            r#"
            SELECT to_jsonb(c) AS row
            FROM m_academic.rpt_cards c
            WHERE c.scope_type = $1 AND c.scope_id = $2
              AND c.status = 'PUBLISHED'
              AND {}
            ORDER BY c.created_at DESC LIMIT 50
            "#,
            edutren_core::portal_self::owned_person("c")
        ),
    )
    .await
}

/// Assessment scores of the student/child, with the subject and component they belong to.
pub async fn portal_grades(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_scalar::<_, Value>(
        r#"
        SELECT jsonb_build_object(
                   'id', g.id, 'component_id', g.component_id, 'student_id', g.student_id,
                   'score', g.score::float8, 'letter', g.letter, 'narrative', g.narrative,
                   'status', g.status, 'created_at', g.created_at, 'mark', g.mark,
                   'subject', c.subject, 'component_name', c.name, 'kktp', c.kktp)
        FROM m_academic.grd_scores g
        JOIN m_academic.grd_components c ON c.id = g.component_id
        WHERE g.scope_type = $1 AND g.scope_id = $2
          AND (g.person_id = $3
               OR g.person_id IN (
                   SELECT student_person_id FROM core_guardianships WHERE guardian_person_id = $3))
        AND ($4::uuid IS NULL OR (g.created_at, g.id) < (SELECT created_at, id FROM m_academic.grd_scores WHERE id = $4))
        ORDER BY g.created_at DESC, g.id DESC LIMIT $5
        "#,
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    edutren_core::portal_self::page_of(&state, &actor, rows, limit).await
}

pub async fn portal_semesters(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let limit = page.clamped_limit();
    let rows = mod_higher_ed::portal_semester_rows(
        &state.pool,
        &actor.scope_type,
        actor.scope_id,
        actor.person_id,
        page.cursor,
        limit,
    )
    .await?;
    edutren_core::portal_self::page_of(&state, &actor, rows, limit).await
}
