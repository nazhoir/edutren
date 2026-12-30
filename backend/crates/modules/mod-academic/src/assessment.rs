//! Assessment components, scores, remedial logs, and score writing.

use super::*;

#[derive(Debug, Deserialize)]
pub struct ComponentFilter {
    pub study_group_id: Option<Uuid>,
}

/// A teacher adds an assessment to a class they teach. Weight, KKTP, and remedial policy come from
/// the assessment rules of the workspace.
#[derive(Debug, Deserialize)]
pub struct CreateComponentRequest {
    /// Teaching assignment of the caller; the class and subject follow from it.
    pub assignment_id: Option<Uuid>,
    pub study_group_id: Option<Uuid>,
    pub subject: Option<String>,
    pub name: String,
    pub kind: Option<String>,
    pub objective_code: Option<String>,
    pub assessed_on: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateComponentRequest {
    pub name: Option<String>,
    pub objective_code: Option<String>,
    pub assessed_on: Option<NaiveDate>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ComponentRow {
    pub id: Uuid,
    pub study_group_id: Uuid,
    pub subject: String,
    pub name: String,
    pub weight_pct: i16,
    pub kktp: i16,
    pub remedial_policy: String,
    pub created_at: DateTime<Utc>,
    pub kind: Option<String>,
    pub objective_code: Option<String>,
    pub assessed_on: Option<NaiveDate>,
    /// Semester of the class.
    pub period_id: Option<Uuid>,
}

const COMPONENT_COLUMNS: &str = "id, study_group_id, subject, name, weight_pct, kktp, \
     remedial_policy, created_at, kind, objective_code, assessed_on, \
     (SELECT g.period_id FROM m_academic.edu_study_groups g WHERE g.id = study_group_id) AS period_id";

async fn component_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    id: Uuid,
) -> Result<ComponentRow, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query_as::<_, ComponentRow>(&format!(
        "SELECT {COMPONENT_COLUMNS} FROM m_academic.grd_components
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ACADEMIC_COMPONENT_NOT_FOUND",
            "Penilaian tidak ditemukan pada ruang kerja ini.",
        )
    })
}

pub async fn list_components(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<ComponentFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ComponentRow>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ComponentRow>(&format!(
        r#"
        SELECT {COMPONENT_COLUMNS}
        FROM m_academic.grd_components
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR study_group_id = $3)
        AND ($4::uuid IS NULL OR (subject, name, id) > (SELECT subject, name, id FROM m_academic.grd_components WHERE id = $4))
        ORDER BY subject, name, id LIMIT $5
        "#
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.study_group_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

fn component_name(value: &str) -> Result<String, AppError> {
    clean_text(value, 80).ok_or_else(|| {
        AppError::validation(
            "ACADEMIC_COMPONENT_NAME_INVALID",
            Some("FR-EDU-06"),
            "Nama penilaian wajib diisi, maksimal 80 karakter.",
            vec![FieldError {
                field: "name".to_string(),
                issue: value.to_string(),
            }],
        )
    })
}

fn duplicate_component() -> AppError {
    AppError::conflict(
        "ACADEMIC_COMPONENT_DUPLICATE",
        Some("FR-EDU-06"),
        "Penilaian dengan nama itu sudah ada untuk mapel dan kelas ini.",
    )
}

pub async fn create_component(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateComponentRequest>,
) -> Result<Json<ApiResponse<ComponentRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let name = component_name(&req.name)?;
    let kind = parse_allowed(
        req.kind.as_deref().unwrap_or("FORMATIF"),
        &ASSESSMENT_KINDS,
        "ACADEMIC_COMPONENT_KIND_INVALID",
        "kind",
    )?;
    let objective =
        edutren_core::input::optional_text(req.objective_code.as_deref(), "objective_code", 40)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let teacher = teacher_of(&state, &auth).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let class = taught_class(
        &mut tx,
        &auth,
        teacher,
        req.assignment_id,
        req.study_group_id,
        req.subject.as_deref(),
    )
    .await?;
    let rule = rule_for(&mut tx, &auth, kind, class.kktp_default).await?;

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.grd_components
            (id, scope_type, scope_id, study_group_id, subject, name, weight_pct, kktp,
             remedial_policy, kind, objective_code, assessed_on, weight_basis)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, COALESCE($12, CURRENT_DATE), 'KIND')
        ON CONFLICT (study_group_id, subject, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(class.study_group_id)
    .bind(&class.subject)
    .bind(&name)
    .bind(rule.weight_pct)
    .bind(rule.kktp)
    .bind(&rule.remedial_policy)
    .bind(kind)
    .bind(objective)
    .bind(req.assessed_on)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(duplicate_component());
    }
    let row = component_in(&mut tx, &auth, id).await?;
    record_change(
        &mut tx,
        &auth,
        "grd_components",
        id,
        "CREATED",
        None,
        serde_json::to_value(&row).ok(),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// `PATCH /grade-components/{id}`: the teacher corrects the name, objective, or date.
pub async fn update_component(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateComponentRequest>,
) -> Result<Json<ApiResponse<ComponentRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let name = req.name.as_deref().map(component_name).transpose()?;
    let objective =
        edutren_core::input::optional_text(req.objective_code.as_deref(), "objective_code", 40)?;
    let teacher = teacher_of(&state, &auth).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = component_in(&mut tx, &auth, id).await?;
    ensure_teaches(
        &mut tx,
        &auth,
        teacher,
        before.study_group_id,
        &before.subject,
    )
    .await?;
    let updated = sqlx::query(
        "UPDATE m_academic.grd_components SET name = COALESCE($4, name),
            objective_code = CASE WHEN $5 THEN $6 ELSE objective_code END,
            assessed_on = COALESCE($7, assessed_on)
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
           AND NOT EXISTS (SELECT 1 FROM m_academic.grd_components o
                           WHERE o.study_group_id = $8 AND o.subject = $9 AND o.name = $4 AND o.id <> $1)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(req.objective_code.is_some())
    .bind(objective)
    .bind(req.assessed_on)
    .bind(before.study_group_id)
    .bind(&before.subject)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(duplicate_component());
    }
    let row = component_in(&mut tx, &auth, id).await?;
    record_change(
        &mut tx,
        &auth,
        "grd_components",
        id,
        "UPDATED",
        serde_json::to_value(&before).ok(),
        serde_json::to_value(&row).ok(),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// `DELETE /grade-components/{id}`: only while no mark was entered.
pub async fn delete_component(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let teacher = teacher_of(&state, &auth).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = component_in(&mut tx, &auth, id).await?;
    ensure_teaches(
        &mut tx,
        &auth,
        teacher,
        before.study_group_id,
        &before.subject,
    )
    .await?;
    let deleted = sqlx::query(
        "DELETE FROM m_academic.grd_components
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
           AND NOT EXISTS (SELECT 1 FROM m_academic.grd_scores s WHERE s.component_id = $1)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if deleted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_COMPONENT_HAS_SCORES",
            Some("FR-EDU-06"),
            "Penilaian yang sudah berisi nilai tidak dapat dihapus.",
        ));
    }
    record_change(
        &mut tx,
        &auth,
        "grd_components",
        id,
        "DELETED",
        serde_json::to_value(&before).ok(),
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(json!({ "id": id, "deleted": true }))))
}

#[derive(Debug, Deserialize)]
pub struct ScoreRequest {
    pub student_id: Uuid,
    pub score: f64,
    pub letter: Option<String>,
    pub narrative: Option<String>,
    pub status: Option<String>,
    /// `TERCAPAI`, `BELUM`, or `PERLU_BIMBINGAN`.
    pub mark: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ScoreRow {
    pub id: Uuid,
    pub component_id: Uuid,
    pub student_id: Uuid,
    pub score: f64,
    pub letter: Option<String>,
    pub narrative: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub mark: Option<String>,
    /// Semester of the class.
    pub period_id: Option<Uuid>,
}

const SCORE_COLUMNS: &str = "id, component_id, student_id, score::float8 AS score, letter, \
     narrative, status, created_at, mark, \
     (SELECT g.period_id FROM m_academic.grd_components c \
      JOIN m_academic.edu_study_groups g ON g.id = c.study_group_id \
      WHERE c.id = component_id) AS period_id";

pub async fn list_scores(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(component_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ScoreRow>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ScoreRow>(&format!(
        r#"
        SELECT {SCORE_COLUMNS}
        FROM m_academic.grd_scores
        WHERE component_id = $1 AND scope_type = $2 AND scope_id = $3
        AND ($4::uuid IS NULL OR (student_id, id) > (SELECT student_id, id FROM m_academic.grd_scores WHERE id = $4))
        ORDER BY student_id, id LIMIT $5
        "#
    ))
    .bind(component_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

#[derive(Debug, Deserialize)]
pub struct ScoreFilter {
    pub component_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
}

pub async fn list_all_scores(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<ScoreFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ScoreRow>>, AppError> {
    require_permission(&auth, Permission::TeachingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ScoreRow>(&format!(
        r#"
        SELECT {SCORE_COLUMNS}
        FROM m_academic.grd_scores
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR component_id = $3)
          AND ($4::uuid IS NULL OR student_id = $4)
        AND ($5::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_academic.grd_scores WHERE id = $5))
        ORDER BY created_at DESC, id DESC LIMIT $6
        "#
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.component_id)
    .bind(filter.student_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

#[derive(Debug, Deserialize)]
pub struct RemedialFilter {
    pub score_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
}

/// A mark that was changed after the first one: what it was, what was entered, what it became.
#[derive(Debug, Serialize, FromRow)]
pub struct RemedialRow {
    pub id: Uuid,
    pub score_id: Uuid,
    pub student_id: Uuid,
    pub component_id: Uuid,
    pub previous_score: f64,
    /// The mark of this attempt, before the remedial policy of the component.
    pub raw_score: f64,
    pub new_score: f64,
    pub note: Option<String>,
    pub source_type: String,
    pub created_at: DateTime<Utc>,
}

/// The first mark of a pupil is logged too, but it is not a remedial and stays out of this list.
pub async fn list_remedial_logs(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<RemedialFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<RemedialRow>>, AppError> {
    require_permission(&auth, Permission::TeachingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, RemedialRow>(
        r#"
        SELECT l.id, l.score_id, s.student_id, s.component_id,
               l.previous_score::float8 AS previous_score, l.raw_score::float8 AS raw_score,
               l.new_score::float8 AS new_score, l.note, l.source_type, l.created_at
        FROM m_academic.grd_remedial_logs l
        JOIN m_academic.grd_scores s ON s.id = l.score_id
        WHERE l.scope_type = $1 AND l.scope_id = $2
          AND ($3::uuid IS NULL OR l.score_id = $3)
          AND ($4::uuid IS NULL OR s.student_id = $4)
          AND EXISTS (SELECT 1 FROM m_academic.grd_remedial_logs e
                      WHERE e.score_id = l.score_id AND (e.created_at, e.id) < (l.created_at, l.id))
        AND ($5::uuid IS NULL OR (l.created_at, l.id) < (SELECT created_at, id FROM m_academic.grd_remedial_logs WHERE id = $5))
        ORDER BY l.created_at DESC, l.id DESC LIMIT $6
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.score_id)
    .bind(filter.student_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

/// Recognized remedial policies; long name aliases are accepted and stored
/// in canonical form per the `grd_components` CHECK.
pub(super) fn normalize_remedial_policy(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_uppercase().as_str() {
        "HIGHEST" | "HIGHEST_SCORE" => Some("HIGHEST"),
        "CAPPED_KKM" | "CAPPED_AT_KKM" => Some("CAPPED_KKM"),
        "AVERAGE" => Some("AVERAGE"),
        _ => None,
    }
}

pub(super) fn round_score(value: f64) -> f64 {
    (value.clamp(0.0, 100.0) * 100.0).round() / 100.0
}

/// Final component score from all attempts (original score + remedials).
///
/// `HIGHEST` takes the highest; `CAPPED_KKM` caps remedial results at the
/// KKTP when the original score is below the KKTP; `AVERAGE` averages all attempts.
pub(super) fn final_score(policy: &str, kktp: i16, attempts: &[f64]) -> f64 {
    if attempts.is_empty() {
        return 0.0;
    }
    let highest = attempts.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let kktp = f64::from(kktp);
    let raw = match normalize_remedial_policy(policy).unwrap_or("HIGHEST") {
        "CAPPED_KKM" => {
            if attempts[0] >= kktp {
                highest
            } else {
                highest.min(kktp)
            }
        }
        "AVERAGE" => attempts.iter().sum::<f64>() / attempts.len() as f64,
        _ => highest,
    };
    round_score(raw)
}

pub(super) struct ScoreAttempt {
    pub(super) log_id: Uuid,
    pub(super) raw: f64,
    pub(super) source_type: String,
    pub(super) source_id: Option<Uuid>,
}

pub(super) struct ScoreWrite<'a> {
    pub(super) scope_type: &'a str,
    pub(super) scope_id: Uuid,
    pub(super) component_id: Uuid,
    pub(super) student_id: Uuid,
    pub(super) raw_score: f64,
    pub(super) letter: Option<&'a str>,
    pub(super) narrative: Option<&'a str>,
    pub(super) status: &'a str,
    pub(super) source_type: &'a str,
    pub(super) source_id: Option<Uuid>,
}

/// External scores (CBT/LMS) flowing into the academic gradebook.
pub struct ExternalScore<'a> {
    pub study_group_id: Uuid,
    pub subject: &'a str,
    pub student_id: Uuid,
    pub score: f64,
    pub source_type: &'a str,
    pub source_id: Uuid,
    pub note: Option<&'a str>,
}

pub(super) async fn load_score_attempts(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    score_id: Uuid,
) -> Result<Vec<ScoreAttempt>, AppError> {
    let rows: Vec<(Uuid, f64, String, Option<Uuid>)> = sqlx::query_as(
        r#"
        SELECT id, raw_score::float8, source_type, source_id
        FROM m_academic.grd_remedial_logs
        WHERE score_id = $1 AND scope_type = $2 AND scope_id = $3
        ORDER BY created_at, id
        "#,
    )
    .bind(score_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(log_id, raw, source_type, source_id)| ScoreAttempt {
            log_id,
            raw,
            source_type,
            source_id,
        })
        .collect())
}

/// Writes one original score/attempt, computes the final score per the component's remedial
/// policy, and stores the original score trail in `grd_remedial_logs`.
pub(super) async fn write_score_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    write: &ScoreWrite<'_>,
    kktp: i16,
    policy: &str,
) -> Result<ScoreRow, AppError> {
    let raw_score = round_score(write.raw_score);
    let previous: Option<(Uuid, f64)> = sqlx::query_as(
        r#"
        SELECT id, score::float8 FROM m_academic.grd_scores
        WHERE component_id = $1 AND student_id = $2
          AND scope_type = $3 AND scope_id = $4
        FOR UPDATE
        "#,
    )
    .bind(write.component_id)
    .bind(write.student_id)
    .bind(write.scope_type)
    .bind(write.scope_id)
    .fetch_optional(&mut **tx)
    .await?;

    let (id, mut attempts, previous_final) = match &previous {
        Some((id, final_value)) => {
            let mut attempts =
                load_score_attempts(tx, write.scope_type, write.scope_id, *id).await?;
            if attempts.is_empty() {
                // Old rows from before attempt trails existed: keep the stored score as the original score.
                let log_id = Uuid::now_v7();
                sqlx::query(
                    r#"
                    INSERT INTO m_academic.grd_remedial_logs
                        (id, scope_type, scope_id, score_id, previous_score, new_score,
                         raw_score, note, source_type)
                    VALUES ($1, $2, $3, $4, $5::numeric, $5::numeric, $5::numeric,
                            'NILAI_AWAL', 'MANUAL')
                    "#,
                )
                .bind(log_id)
                .bind(write.scope_type)
                .bind(write.scope_id)
                .bind(id)
                .bind(format!("{final_value:.2}"))
                .execute(&mut **tx)
                .await?;
                attempts.push(ScoreAttempt {
                    log_id,
                    raw: *final_value,
                    source_type: "MANUAL".to_string(),
                    source_id: None,
                });
            }
            (*id, attempts, Some(*final_value))
        }
        None => (Uuid::now_v7(), Vec::new(), None),
    };

    let mut new_attempt: Option<(Uuid, Option<Uuid>)> = None;
    let mut modified_log_id: Option<Uuid> = None;
    if let Some(source_id) = write.source_id {
        if let Some(existing) = attempts
            .iter_mut()
            .find(|a| a.source_type == write.source_type && a.source_id == Some(source_id))
        {
            if (existing.raw - raw_score).abs() > f64::EPSILON {
                existing.raw = raw_score;
                modified_log_id = Some(existing.log_id);
            }
        } else {
            let log_id = Uuid::now_v7();
            attempts.push(ScoreAttempt {
                log_id,
                raw: raw_score,
                source_type: write.source_type.to_string(),
                source_id: Some(source_id),
            });
            new_attempt = Some((log_id, Some(source_id)));
        }
    } else {
        let duplicate = attempts
            .last()
            .is_some_and(|a| (a.raw - raw_score).abs() <= f64::EPSILON);
        if !duplicate {
            let log_id = Uuid::now_v7();
            attempts.push(ScoreAttempt {
                log_id,
                raw: raw_score,
                source_type: write.source_type.to_string(),
                source_id: None,
            });
            new_attempt = Some((log_id, None));
        }
    }

    let raw_values: Vec<f64> = attempts.iter().map(|a| a.raw).collect();
    let computed = final_score(policy, kktp, &raw_values);

    sqlx::query(
        r#"
        INSERT INTO m_academic.grd_scores
            (id, scope_type, scope_id, component_id, student_id, score, letter, narrative, status)
        VALUES ($1, $2, $3, $4, $5, $6::numeric, $7, $8, $9)
        ON CONFLICT (component_id, student_id) DO UPDATE
        SET score = EXCLUDED.score, letter = EXCLUDED.letter,
            narrative = EXCLUDED.narrative, status = EXCLUDED.status
        "#,
    )
    .bind(id)
    .bind(write.scope_type)
    .bind(write.scope_id)
    .bind(write.component_id)
    .bind(write.student_id)
    .bind(format!("{computed:.2}"))
    .bind(write.letter)
    .bind(write.narrative)
    .bind(write.status)
    .execute(&mut **tx)
    .await?;

    if let Some((log_id, source_id)) = new_attempt {
        let previous_value = previous_final.unwrap_or(raw_score);
        sqlx::query(
            r#"
            INSERT INTO m_academic.grd_remedial_logs
                (id, scope_type, scope_id, score_id, previous_score, new_score,
                 raw_score, note, source_type, source_id)
            VALUES ($1, $2, $3, $4, $5::numeric, $6::numeric, $7::numeric, $8, $9, $10)
            "#,
        )
        .bind(log_id)
        .bind(write.scope_type)
        .bind(write.scope_id)
        .bind(id)
        .bind(format!("{previous_value:.2}"))
        .bind(format!("{computed:.2}"))
        .bind(format!("{raw_score:.2}"))
        .bind(write.narrative)
        .bind(write.source_type)
        .bind(source_id)
        .execute(&mut **tx)
        .await?;
    } else if let Some(log_id) = modified_log_id {
        sqlx::query(
            r#"
            UPDATE m_academic.grd_remedial_logs
            SET raw_score = $1::numeric, new_score = $2::numeric
            WHERE id = $3 AND scope_type = $4 AND scope_id = $5
            "#,
        )
        .bind(format!("{raw_score:.2}"))
        .bind(format!("{computed:.2}"))
        .bind(log_id)
        .bind(write.scope_type)
        .bind(write.scope_id)
        .execute(&mut **tx)
        .await?;
    }

    let row = sqlx::query_as::<_, ScoreRow>(&format!(
        r#"
        SELECT {SCORE_COLUMNS}
        FROM m_academic.grd_scores WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#
    ))
    .bind(id)
    .bind(write.scope_type)
    .bind(write.scope_id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(row)
}

/// Write port for other modules (CBT/LMS): exam/assignment results flow into the
/// matching subject+class score component. `None` when the component does not exist yet.
pub async fn sync_external_score_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    score: &ExternalScore<'_>,
) -> Result<Option<ScoreRow>, AppError> {
    if !score.score.is_finite() || !(0.0..=100.0).contains(&score.score) {
        return Err(AppError::validation(
            "ACADEMIC_SCORE_INVALID",
            Some("FR-EDU-06"),
            "score harus 0-100.",
            vec![FieldError {
                field: "score".to_string(),
                issue: score.score.to_string(),
            }],
        ));
    }
    if !matches!(score.source_type, "CBT" | "LMS") {
        return Err(AppError::validation(
            "ACADEMIC_SCORE_SOURCE_INVALID",
            Some("FR-EDU-06"),
            "source_type harus CBT atau LMS.",
            vec![FieldError {
                field: "source_type".to_string(),
                issue: score.source_type.to_string(),
            }],
        ));
    }
    let component: Option<(Uuid, i16, String)> = sqlx::query_as(
        r#"
        SELECT id, kktp, remedial_policy
        FROM m_academic.grd_components
        WHERE scope_type = $1 AND scope_id = $2
          AND study_group_id = $3 AND lower(subject) = lower($4)
        ORDER BY created_at, id
        LIMIT 1
        "#,
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(score.study_group_id)
    .bind(score.subject)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((component_id, kktp, policy)) = component else {
        return Ok(None);
    };
    let row = write_score_in_tx(
        tx,
        &ScoreWrite {
            scope_type,
            scope_id,
            component_id,
            student_id: score.student_id,
            raw_score: score.score,
            letter: None,
            narrative: score.note,
            status: "DRAFT",
            source_type: score.source_type,
            source_id: Some(score.source_id),
        },
        kktp,
        &policy,
    )
    .await?;
    Ok(Some(row))
}

pub async fn upsert_score(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(component_id): Path<Uuid>,
    Json(req): Json<ScoreRequest>,
) -> Result<Json<ApiResponse<ScoreRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    if !req.score.is_finite() || !(0.0..=100.0).contains(&req.score) {
        return Err(AppError::validation(
            "ACADEMIC_SCORE_INVALID",
            Some("FR-EDU-06"),
            "score harus 0-100.",
            vec![FieldError {
                field: "score".to_string(),
                issue: req.score.to_string(),
            }],
        ));
    }
    let letter = match req
        .letter
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) if value.chars().count() <= 4 => Some(value.to_ascii_uppercase()),
        Some(value) => {
            return Err(AppError::validation(
                "ACADEMIC_LETTER_INVALID",
                Some("FR-EDU-06"),
                "letter maksimal 4 karakter.",
                vec![FieldError {
                    field: "letter".to_string(),
                    issue: value.to_string(),
                }],
            ));
        }
        None => None,
    };
    let narrative = req
        .narrative
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(1000).collect::<String>());
    let status = match req.status.as_deref() {
        None => "DRAFT",
        Some(value) => parse_allowed(
            value,
            &["DRAFT", "FINAL"],
            "ACADEMIC_SCORE_STATUS_INVALID",
            "status",
        )?,
    };

    let mark = req
        .mark
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| {
            parse_allowed(
                value,
                &["TERCAPAI", "BELUM", "PERLU_BIMBINGAN"],
                "ACADEMIC_SCORE_MARK_INVALID",
                "mark",
            )
        })
        .transpose()?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let teacher = teacher_of(&state, &auth).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let component: Option<(i16, String, Uuid, String)> = sqlx::query_as(
        r#"
        SELECT kktp, remedial_policy, study_group_id, subject
        FROM m_academic.grd_components
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(component_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((kktp, policy, study_group_id, subject)) = component else {
        return Err(AppError::not_found(
            "ACADEMIC_COMPONENT_NOT_FOUND",
            "Komponen penilaian tidak ditemukan pada ruang kerja ini.",
        ));
    };
    ensure_teaches(&mut tx, &auth, teacher, study_group_id, &subject).await?;
    if !edutren_core::people::student_in_scope(&mut *tx, scope_type, scope_id, req.student_id)
        .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_STUDENT_NOT_FOUND",
            "Siswa tidak ditemukan pada ruang kerja ini.",
        ));
    }

    let mut row = write_score_in_tx(
        &mut tx,
        &ScoreWrite {
            scope_type: scope_type.as_str(),
            scope_id,
            component_id,
            student_id: req.student_id,
            raw_score: req.score,
            letter: letter.as_deref(),
            narrative: narrative.as_deref(),
            status,
            source_type: "MANUAL",
            source_id: None,
        },
        kktp,
        &policy,
    )
    .await?;
    if mark.is_some() {
        sqlx::query(
            "UPDATE m_academic.grd_scores SET mark = $4
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(row.id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(mark)
        .execute(&mut *tx)
        .await?;
        row.mark = mark.map(str::to_string);
    }
    record_change(
        &mut tx,
        &auth,
        "grd_scores",
        row.id,
        "SCORE_SAVED",
        None,
        Some(json!({
            "component_id": component_id,
            "student_id": req.student_id,
            "entered": req.score,
            "score": row.score,
            "status": row.status,
        })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}
