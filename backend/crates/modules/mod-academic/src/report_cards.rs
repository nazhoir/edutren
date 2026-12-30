//! Report templates, report cards, printing, and dispensations.

use super::*;

pub(super) const REPORT_FORMATS: &[&str] = &[
    "ACADEMIC",
    "P5_PROJECT",
    "PESANTREN_TAHFIDZ",
    "PAUD_NARRATIVE",
    "COURSE_PROGRESS",
    "HIGHER_ED_KHS",
];

#[derive(Debug, Deserialize)]
pub struct CreateReportTemplateRequest {
    pub name: String,
    pub format: String,
    #[serde(default)]
    pub layout: Option<Value>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ReportTemplateRow {
    pub id: Uuid,
    pub name: String,
    pub format: String,
    pub layout: Value,
    pub created_at: DateTime<Utc>,
}

pub async fn list_report_templates(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ReportTemplateRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ReportTemplateRow>(
        r#"
        SELECT id, name, format, layout, created_at
        FROM m_academic.rpt_templates
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (name, id) > (SELECT name, id FROM m_academic.rpt_templates WHERE id = $3))
        ORDER BY name, id LIMIT $4
        "#,
    )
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

pub async fn create_report_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateReportTemplateRequest>,
) -> Result<Json<ApiResponse<ReportTemplateRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 80).ok_or_else(|| {
        AppError::validation(
            "ACADEMIC_TEMPLATE_NAME_INVALID",
            Some("FR-EDU-06"),
            "Nama template wajib diisi, maksimal 80 karakter.",
            vec![FieldError {
                field: "name".to_string(),
                issue: req.name.clone(),
            }],
        )
    })?;
    let format = parse_allowed(
        &req.format,
        REPORT_FORMATS,
        "ACADEMIC_REPORT_FORMAT_INVALID",
        "format",
    )?;
    let layout = req.layout.unwrap_or_else(|| json!({}));
    if !layout.is_object() {
        return Err(AppError::validation(
            "ACADEMIC_LAYOUT_INVALID",
            Some("FR-EDU-06"),
            "layout harus berupa objek JSON.",
            vec![FieldError {
                field: "layout".to_string(),
                issue: layout.to_string(),
            }],
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.rpt_templates (id, scope_type, scope_id, name, format, layout)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(format)
    .bind(&layout)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_TEMPLATE_DUPLICATE",
            Some("FR-EDU-06"),
            "Nama template rapor sudah ada pada ruang kerja ini.",
        ));
    }

    let row = sqlx::query_as::<_, ReportTemplateRow>(
        r#"
        SELECT id, name, format, layout, created_at FROM m_academic.rpt_templates WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CardFilter {
    pub period_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreateReportCardRequest {
    pub period_id: Uuid,
    pub student_id: Uuid,
    pub template_id: Uuid,
    #[serde(default)]
    pub payload: Option<Value>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ReportCardRow {
    pub id: Uuid,
    pub period_id: Uuid,
    pub student_id: Uuid,
    pub template_id: Uuid,
    pub payload: Value,
    pub status: String,
    pub published_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_report_cards(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<CardFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ReportCardRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ReportCardRow>(
        r#"
        SELECT id, period_id, student_id, template_id, payload, status, published_at, created_at
        FROM m_academic.rpt_cards
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR period_id = $3)
          AND ($4::uuid IS NULL OR student_id = $4)
        AND ($5::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_academic.rpt_cards WHERE id = $5))
        ORDER BY created_at DESC, id DESC LIMIT $6
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.period_id)
    .bind(filter.student_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

/// One subject line on a printed report card: the weighted average of the scored
/// components of that subject in the student's study groups for the card's period.
#[derive(Debug, Serialize, FromRow)]
pub struct ReportCardSubjectLine {
    pub subject: String,
    pub score: Option<f64>,
    pub kktp: Option<f64>,
    pub narrative: Option<String>,
}

#[derive(Debug, FromRow)]
pub(super) struct ReportCardPrintHead {
    pub(super) id: Uuid,
    pub(super) student_id: Uuid,
    pub(super) payload: Value,
    pub(super) status: String,
    pub(super) published_at: Option<DateTime<Utc>>,
    pub(super) period_name: String,
    pub(super) template_name: String,
    pub(super) template_format: String,
}

/// Data for printing one report card in the browser with the workspace print profile
/// (letterhead, paper, font). Holds only what a printed report card shows: no NIK,
/// address, or contact data of the student.
pub async fn report_card_print(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    report_card_data(&state, &auth, id, None).await
}

/// The same print data for the student or their guardian: published cards of their own only.
pub async fn portal_report_card_print(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    report_card_data(&state, &auth, id, Some(actor.person_id)).await
}

/// `reader` is the portal account's person; staff pass `None`.
pub(super) async fn report_card_data(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
    reader: Option<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope = scope_type.as_str();

    let card = sqlx::query_as::<_, ReportCardPrintHead>(
        r#"
        SELECT c.id, c.student_id, c.payload, c.status, c.published_at,
               p.name AS period_name, t.name AS template_name, t.format AS template_format
        FROM m_academic.rpt_cards c
        JOIN m_academic.edu_academic_periods p
          ON p.id = c.period_id
         AND ((p.scope_type = c.scope_type AND p.scope_id = c.scope_id)
              OR (p.scope_type = 'FOUNDATION' AND p.scope_id = $5))
        JOIN m_academic.rpt_templates t
          ON t.id = c.template_id AND t.scope_type = c.scope_type AND t.scope_id = c.scope_id
        WHERE c.id = $1 AND c.scope_type = $2 AND c.scope_id = $3
          AND ($4::uuid IS NULL OR (c.status = 'PUBLISHED' AND (c.person_id = $4
               OR c.person_id IN (
                    SELECT student_person_id FROM core_guardianships
                    WHERE guardian_person_id = $4))))
        "#,
    )
    .bind(id)
    .bind(scope)
    .bind(scope_id)
    .bind(reader)
    .bind(auth.foundation_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ACADEMIC_CARD_NOT_FOUND",
            "Rapor tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    let card_id = card.id;
    let student_id = card.student_id;
    let (full_name, nis, nisn) = edutren_core::people::student_report_identity(
        &state.pool,
        scope_type,
        scope_id,
        student_id,
    )
    .await?
    .unwrap_or_default();

    let homeroom: Option<(String, Option<Uuid>)> = sqlx::query_as(
        r#"
        SELECT g.name, g.homeroom_employee_id
        FROM m_academic.edu_study_group_memberships m
        JOIN m_academic.edu_study_groups g
          ON g.id = m.study_group_id AND g.scope_type = m.scope_type AND g.scope_id = m.scope_id
        JOIN m_academic.rpt_cards c ON c.period_id = g.period_id AND c.id = $4
        WHERE m.student_id = $1 AND m.scope_type = $2 AND m.scope_id = $3
          AND g.group_type = 'PRIMARY_HOMEROOM'
        LIMIT 1
        "#,
    )
    .bind(student_id)
    .bind(scope)
    .bind(scope_id)
    .bind(card_id)
    .fetch_optional(&state.pool)
    .await?;
    let homeroom_teacher = match homeroom.as_ref().and_then(|(_, teacher)| *teacher) {
        Some(employee_id) => {
            edutren_core::people::employee_name(&state.pool, scope_type, scope_id, employee_id)
                .await?
        }
        None => None,
    };

    let subjects = sqlx::query_as::<_, ReportCardSubjectLine>(
        r#"
        SELECT m.subject,
               COALESCE(ROUND(SUM(m.score * m.weight) / NULLIF(SUM(m.weight), 0), 2),
                        ROUND(AVG(m.score), 2))::float8 AS score,
               ROUND(AVG(m.kktp), 0)::float8 AS kktp,
               string_agg(NULLIF(m.narrative, ''), ' ' ORDER BY m.created_at) AS narrative
        FROM (
        SELECT gc.subject, sc.score, gc.kktp, sc.narrative, gc.created_at,
               -- A configured weight belongs to the kind, shared by its assessments.
               CASE WHEN gc.weight_basis = 'KIND'
                    THEN gc.weight_pct::numeric
                         / COUNT(*) OVER (PARTITION BY gc.subject, gc.kind, gc.weight_basis)
                    ELSE gc.weight_pct END AS weight
        FROM m_academic.grd_components gc
        JOIN m_academic.edu_study_groups g
          ON g.id = gc.study_group_id AND g.scope_type = gc.scope_type AND g.scope_id = gc.scope_id
        JOIN m_academic.rpt_cards c ON c.period_id = g.period_id AND c.id = $4
        JOIN m_academic.grd_scores sc
          ON sc.component_id = gc.id AND sc.student_id = $1
         AND sc.scope_type = gc.scope_type AND sc.scope_id = gc.scope_id
        WHERE gc.scope_type = $2 AND gc.scope_id = $3
        ) m
        GROUP BY m.subject
        ORDER BY m.subject
        "#,
    )
    .bind(student_id)
    .bind(scope)
    .bind(scope_id)
    .bind(card_id)
    .fetch_all(&state.pool)
    .await?;

    let grades: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
        r#"
        SELECT eg.extracurricular_id, eg.predicate, eg.note
        FROM m_academic.rpt_extracurricular_grades eg
        JOIN m_academic.rpt_cards c ON c.period_id = eg.period_id AND c.id = $4
        WHERE eg.student_id = $1 AND eg.scope_type = $2 AND eg.scope_id = $3
        "#,
    )
    .bind(student_id)
    .bind(scope)
    .bind(scope_id)
    .bind(card_id)
    .fetch_all(&state.pool)
    .await?;
    let ids: Vec<Uuid> = grades.iter().map(|(id, _, _)| *id).collect();
    let names: std::collections::HashMap<Uuid, String> =
        edutren_core::people::extracurricular_names(&state.pool, scope_type, scope_id, &ids)
            .await?
            .into_iter()
            .collect();
    let mut extracurriculars: Vec<Value> = grades
        .into_iter()
        .map(|(id, predicate, note)| {
            json!({
                "name": names.get(&id).cloned().unwrap_or_else(|| "-".to_string()),
                "predicate": predicate,
                "note": note,
            })
        })
        .collect();
    extracurriculars.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));

    let cocurricular: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        r#"
        SELECT k.theme, k.dimension, k.level, k.note
        FROM m_academic.rpt_cocurricular k
        JOIN m_academic.rpt_cards c ON c.period_id = k.period_id AND c.id = $4
        WHERE k.student_id = $1 AND k.scope_type = $2 AND k.scope_id = $3
        ORDER BY k.theme, k.dimension
        "#,
    )
    .bind(student_id)
    .bind(scope)
    .bind(scope_id)
    .bind(card_id)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(ApiResponse::new(json!({
        "id": card.id,
        "status": card.status,
        "published_at": card.published_at,
        "payload": card.payload,
        "period_name": card.period_name,
        "template": { "name": card.template_name, "format": card.template_format },
        "student": { "full_name": full_name, "nis": nis, "nisn": nisn },
        "study_group": homeroom.as_ref().map(|(name, _)| name),
        "homeroom_teacher": homeroom_teacher,
        "subjects": subjects,
        "extracurriculars": extracurriculars,
        "cocurricular": cocurricular
            .into_iter()
            .map(|(theme, dimension, level, note)| json!({
                "theme": theme, "dimension": dimension, "level": level, "note": note
            }))
            .collect::<Vec<_>>(),
    }))))
}

pub async fn create_report_card(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateReportCardRequest>,
) -> Result<Json<ApiResponse<ReportCardRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let payload = req.payload.unwrap_or_else(|| json!({}));
    if !payload.is_object() {
        return Err(AppError::validation(
            "ACADEMIC_PAYLOAD_INVALID",
            Some("FR-EDU-06"),
            "payload harus berupa objek JSON.",
            vec![FieldError {
                field: "payload".to_string(),
                issue: payload.to_string(),
            }],
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    for (table, id, field) in [
        (
            "m_academic.edu_academic_periods",
            req.period_id,
            "period_id",
        ),
        ("m_academic.rpt_templates", req.template_id, "template_id"),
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
    if !edutren_core::people::student_in_scope(&mut *tx, scope_type, scope_id, req.student_id)
        .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_REFERENCE_NOT_FOUND",
            "student_id tidak ditemukan pada ruang kerja ini.",
        ));
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.rpt_cards (id, scope_type, scope_id, period_id, student_id, template_id, payload)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (period_id, student_id, template_id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.period_id)
    .bind(req.student_id)
    .bind(req.template_id)
    .bind(&payload)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_CARD_DUPLICATE",
            Some("FR-EDU-06"),
            "Rapor siswa untuk periode dan template itu sudah ada.",
        ));
    }

    let row = sqlx::query_as::<_, ReportCardRow>(
        r#"
        SELECT id, period_id, student_id, template_id, payload, status, published_at, created_at
        FROM m_academic.rpt_cards WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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

#[derive(Debug, Deserialize)]
pub struct DispensationRequest {
    pub reason: String,
    pub valid_until: Option<String>,
}

pub async fn grant_dispensation(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(card_id): Path<Uuid>,
    Json(req): Json<DispensationRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let reason = clean_text(&req.reason, 200).ok_or_else(|| {
        AppError::validation(
            "ACADEMIC_DISPENSATION_REASON_INVALID",
            Some("FR-EDU-06"),
            "Alasan dispensasi wajib diisi, maksimal 200 karakter.",
            vec![FieldError {
                field: "reason".to_string(),
                issue: req.reason.clone(),
            }],
        )
    })?;
    let valid_until = match req.valid_until.as_deref() {
        Some(value) => Some(parse_date(value, "valid_until")?),
        None => None,
    };

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if !scoped_exists(
        &mut tx,
        "m_academic.rpt_cards",
        card_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_CARD_NOT_FOUND",
            "Rapor tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.rpt_dispensations (id, scope_type, scope_id, card_id, reason, valid_until)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (card_id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(card_id)
    .bind(&reason)
    .bind(valid_until)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_DISPENSATION_DUPLICATE",
            Some("FR-EDU-06"),
            "Dispensasi untuk rapor ini sudah ada.",
        ));
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        json!({ "id": id, "card_id": card_id, "reason": reason, "valid_until": valid_until }),
    )))
}
