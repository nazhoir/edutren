//! Lesson schedules and teacher substitutions.

use super::*;
use edutren_core::people;

/// Like [`scoped_exists`], and also finds basic data an institution inherits from its
/// foundation (K-60: semesters, subjects).
pub(super) async fn basic_exists(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    table: &str,
    id: Uuid,
    auth: &AuthContext,
) -> Result<bool, AppError> {
    let (scope_type, scope_id, foundation_id) = setup::basic_read_scopes(auth)?;
    if table == "m_academic.edu_subjects" {
        return edutren_core::refs::reference_in_scope(
            &mut **tx,
            "subjects",
            scope_type,
            scope_id,
            foundation_id,
            id,
        )
        .await;
    }
    if scoped_exists(tx, table, id, scope_type.as_str(), scope_id).await? {
        return Ok(true);
    }
    match foundation_id {
        Some(foundation) => scoped_exists(tx, table, id, "FOUNDATION", foundation).await,
        None => Ok(false),
    }
}

// table names here are internal constants, never user input.
pub(super) async fn scoped_exists(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    table: &str,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<bool, AppError> {
    let sql = format!("SELECT 1 FROM {table} WHERE id = $1 AND scope_type = $2 AND scope_id = $3");
    let found: Option<i32> = sqlx::query_scalar(&sql)
        .bind(id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(found.is_some())
}

pub(super) fn parse_allowed<'a>(
    value: &str,
    allowed: &[&'a str],
    code: &'static str,
    field: &'static str,
) -> Result<&'a str, AppError> {
    let normalized = value.trim().to_ascii_uppercase();
    allowed
        .iter()
        .copied()
        .find(|item| *item == normalized)
        .ok_or_else(|| {
            AppError::validation(
                code,
                Some("FR-EDU-04"),
                format!("{field} tidak dikenal."),
                vec![FieldError {
                    field: field.to_string(),
                    issue: value.to_string(),
                }],
            )
        })
}

pub(super) fn parse_minutes(value: &str, field: &'static str) -> Result<i16, AppError> {
    let invalid = || {
        AppError::validation(
            "ACADEMIC_TIME_INVALID",
            Some("FR-EDU-05"),
            format!("{field} harus berformat HH:MM (00:00-23:59)."),
            vec![FieldError {
                field: field.to_string(),
                issue: value.to_string(),
            }],
        )
    };
    let (hour, minute) = value.trim().split_once(':').ok_or_else(invalid)?;
    let hour: i16 = hour.parse().map_err(|_| invalid())?;
    let minute: i16 = minute.parse().map_err(|_| invalid())?;
    if !(0..24).contains(&hour) || !(0..60).contains(&minute) {
        return Err(invalid());
    }
    Ok(hour * 60 + minute)
}

pub(super) fn resolve_minutes(
    clock: Option<&str>,
    minutes: Option<i16>,
    field: &'static str,
) -> Result<i16, AppError> {
    if let Some(raw) = clock.map(str::trim).filter(|s| !s.is_empty()) {
        return parse_minutes(raw, field);
    }
    if let Some(m) = minutes {
        if !(0..=1440).contains(&m) {
            return Err(AppError::validation(
                "ACADEMIC_TIME_INVALID",
                Some("FR-EDU-05"),
                format!("{field} harus 0..1440 menit."),
                vec![FieldError {
                    field: field.to_string(),
                    issue: m.to_string(),
                }],
            ));
        }
        return Ok(m);
    }
    Err(AppError::validation(
        "ACADEMIC_TIME_INVALID",
        Some("FR-EDU-05"),
        format!("{field} wajib diisi (HH:MM atau menit)."),
        vec![FieldError {
            field: field.to_string(),
            issue: String::new(),
        }],
    ))
}

#[derive(Debug, Deserialize, Default)]
pub struct ScheduleFilter {
    pub period_id: Option<Uuid>,
    pub study_group_id: Option<Uuid>,
    pub employee_id: Option<Uuid>,
    pub date: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct CreateScheduleRequest {
    pub period_id: Uuid,
    pub study_group_id: Uuid,
    pub subject: String,
    pub employee_id: Option<Uuid>,
    pub assignment_id: Option<Uuid>,
    pub day_of_week: i16,
    pub starts_at: Option<String>,
    pub ends_at: Option<String>,
    pub starts_minute: Option<i16>,
    pub ends_minute: Option<i16>,
    pub room: Option<String>,
    #[serde(default)]
    pub room_shared: bool,
    pub schedule_mode: Option<String>,
    pub cycle_length: Option<i16>,
    pub active_weeks: Option<Vec<i16>>,
    pub cycle_anchor_date: Option<NaiveDate>,
    pub specific_dates: Option<Vec<NaiveDate>>,
    pub week_label: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ScheduleRow {
    pub id: Uuid,
    pub period_id: Uuid,
    pub study_group_id: Uuid,
    pub subject: String,
    pub employee_id: Option<Uuid>,
    /// Sent along because most roles that read the timetable may not list employees.
    #[sqlx(default)]
    pub employee_name: Option<String>,
    pub assignment_id: Option<Uuid>,
    pub group_label: Option<String>,
    pub day_of_week: i16,
    pub starts_at: String,
    pub ends_at: String,
    pub starts_minute: i16,
    pub ends_minute: i16,
    pub room: Option<String>,
    pub room_shared: bool,
    pub schedule_mode: String,
    pub cycle_length: i16,
    pub active_weeks: Value,
    pub cycle_anchor_date: Option<NaiveDate>,
    pub specific_dates: Value,
    pub week_label: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSubstitutionRequest {
    pub substitute_employee_id: Uuid,
    pub substitute_date: String,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SubstitutionRow {
    pub id: Uuid,
    pub schedule_id: Uuid,
    pub substitute_employee_id: Uuid,
    pub substitute_date: NaiveDate,
    pub reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub(super) const SCHEDULE_COLUMNS: &str = r#"
    s.id, s.period_id, s.study_group_id, s.subject, s.employee_id, s.assignment_id,
    a.group_label, s.day_of_week,
    lpad((s.starts_minute / 60)::text, 2, '0') || ':' || lpad((s.starts_minute % 60)::text, 2, '0') AS starts_at,
    lpad((s.ends_minute / 60)::text, 2, '0') || ':' || lpad((s.ends_minute % 60)::text, 2, '0') AS ends_at,
    s.starts_minute, s.ends_minute, s.room, s.room_shared, s.schedule_mode, s.cycle_length, s.active_weeks, s.cycle_anchor_date,
    s.specific_dates, s.week_label, s.created_at
"#;

pub(super) async fn name_schedule_teachers(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope: &str,
    scope_id: Uuid,
    rows: &mut [ScheduleRow],
) -> Result<(), AppError> {
    let ids: Vec<Uuid> = rows.iter().filter_map(|r| r.employee_id).collect();
    let names: std::collections::HashMap<Uuid, String> =
        edutren_core::people::employee_labels(&mut **tx, scope, scope_id, &ids)
            .await?
            .into_iter()
            .collect();
    for row in rows {
        row.employee_name = row.employee_id.and_then(|id| names.get(&id).cloned());
    }
    Ok(())
}

pub async fn list_schedules(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<ScheduleFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ScheduleRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let sql = format!(
        "SELECT {SCHEDULE_COLUMNS} FROM m_academic.edu_schedules s
         JOIN m_academic.edu_academic_periods p ON p.id = s.period_id
         LEFT JOIN m_academic.edu_teaching_assignments a ON a.id = s.assignment_id
         WHERE s.scope_type = $1 AND s.scope_id = $2
           AND ($3::uuid IS NULL OR s.period_id = $3)
           AND ($4::uuid IS NULL OR s.study_group_id = $4)
           AND ($5::uuid IS NULL OR s.employee_id = $5)
           AND (
               $6::date IS NULL
               OR edu_schedule_matches_date(
                    $6::date, s.day_of_week, s.schedule_mode, s.cycle_length,
                    s.active_weeks, s.cycle_anchor_date, s.specific_dates, p.starts_on
                  )
           )
         AND ($7::uuid IS NULL OR (s.day_of_week, s.starts_minute, s.id) > (SELECT day_of_week, starts_minute, id FROM m_academic.edu_schedules WHERE id = $7))
        ORDER BY s.day_of_week, s.starts_minute, s.id LIMIT $8"
    );
    let mut rows = sqlx::query_as::<_, ScheduleRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(filter.period_id)
        .bind(filter.study_group_id)
        .bind(filter.employee_id)
        .bind(filter.date)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&mut *tx)
        .await?;
    name_schedule_teachers(&mut tx, scope_type.as_str(), scope_id, &mut rows).await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_schedule(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateScheduleRequest>,
) -> Result<Json<ApiResponse<ScheduleRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    timetable::require_scheduler(&auth)?;
    let subject = clean_text(&req.subject, 80).ok_or_else(|| {
        AppError::validation(
            "ACADEMIC_SUBJECT_INVALID",
            Some("FR-EDU-05"),
            "Mapel wajib diisi, maksimal 80 karakter.",
            vec![FieldError {
                field: "subject".to_string(),
                issue: req.subject.clone(),
            }],
        )
    })?;
    if !(1..=7).contains(&req.day_of_week) {
        return Err(AppError::validation(
            "ACADEMIC_DAY_INVALID",
            Some("FR-EDU-05"),
            "day_of_week harus 1 (Senin) sampai 7 (Minggu).",
            vec![FieldError {
                field: "day_of_week".to_string(),
                issue: req.day_of_week.to_string(),
            }],
        ));
    }
    let starts_minute = resolve_minutes(req.starts_at.as_deref(), req.starts_minute, "starts_at")?;
    let ends_minute = resolve_minutes(req.ends_at.as_deref(), req.ends_minute, "ends_at")?;
    if ends_minute <= starts_minute {
        return Err(AppError::validation(
            "ACADEMIC_TIME_RANGE_INVALID",
            Some("FR-EDU-05"),
            "ends_at harus setelah starts_at.",
            vec![FieldError {
                field: "ends_at".to_string(),
                issue: req
                    .ends_at
                    .clone()
                    .unwrap_or_else(|| ends_minute.to_string()),
            }],
        ));
    }

    let schedule_mode = match req.schedule_mode.as_deref() {
        None => "EVERY_WEEK".to_string(),
        Some(value) => parse_allowed(
            value,
            &["EVERY_WEEK", "CYCLE", "CUSTOM_DATES"],
            "ACADEMIC_SCHEDULE_MODE_INVALID",
            "schedule_mode",
        )?
        .to_string(),
    };
    let cycle_length = req
        .cycle_length
        .unwrap_or(if schedule_mode == "CYCLE" { 2 } else { 1 });
    if !(1..=52).contains(&cycle_length) {
        return Err(AppError::validation(
            "ACADEMIC_CYCLE_LENGTH_INVALID",
            Some("FR-EDU-05"),
            "cycle_length harus antara 1 dan 52 pekan.",
            vec![FieldError {
                field: "cycle_length".to_string(),
                issue: cycle_length.to_string(),
            }],
        ));
    }
    let mut active_weeks = req.active_weeks.clone().unwrap_or_else(|| vec![1]);
    active_weeks.sort_unstable();
    active_weeks.dedup();
    if schedule_mode != "CUSTOM_DATES"
        && (active_weeks.is_empty() || active_weeks.iter().any(|&w| w < 1 || w > cycle_length))
    {
        return Err(AppError::validation(
            "ACADEMIC_ACTIVE_WEEKS_INVALID",
            Some("FR-EDU-05"),
            "active_weeks harus berisi nomor pekan 1..cycle_length.",
            vec![FieldError {
                field: "active_weeks".to_string(),
                issue: format!("{active_weeks:?}"),
            }],
        ));
    }
    if active_weeks.is_empty() {
        active_weeks.push(1);
    }
    let specific_dates = req.specific_dates.clone().unwrap_or_default();
    if schedule_mode == "CUSTOM_DATES" && specific_dates.is_empty() {
        return Err(AppError::validation(
            "ACADEMIC_SPECIFIC_DATES_REQUIRED",
            Some("FR-EDU-05"),
            "specific_dates wajib diisi jika schedule_mode adalah CUSTOM_DATES.",
            vec![FieldError {
                field: "specific_dates".to_string(),
                issue: "[]".to_string(),
            }],
        ));
    }
    let week_label = match req
        .week_label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => Some(clean_text(raw, 60).ok_or_else(|| {
            AppError::validation(
                "ACADEMIC_WEEK_LABEL_INVALID",
                Some("FR-EDU-05"),
                "week_label maksimal 60 karakter.",
                vec![FieldError {
                    field: "week_label".to_string(),
                    issue: raw.to_string(),
                }],
            )
        })?),
        None => None,
    };

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let group_period: Option<Uuid> = sqlx::query_scalar(
        "SELECT period_id FROM m_academic.edu_study_groups WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.study_group_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(group_period) = group_period else {
        return Err(AppError::not_found(
            "ACADEMIC_GROUP_NOT_FOUND",
            "Rombel tidak ditemukan pada ruang kerja ini.",
        ));
    };
    if group_period != req.period_id {
        return Err(AppError::validation(
            "ACADEMIC_SCHEDULE_PERIOD_MISMATCH",
            Some("FR-EDU-05"),
            "Periode jadwal harus sama dengan periode rombel.",
            vec![FieldError {
                field: "period_id".to_string(),
                issue: req.period_id.to_string(),
            }],
        ));
    }
    if let Some(employee_id) = req.employee_id
        && !scoped_exists(
            &mut tx,
            "m_employees.mod_employees",
            employee_id,
            scope_type.as_str(),
            scope_id,
        )
        .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_HOMEROOM_NOT_FOUND",
            "Guru tidak ditemukan pada ruang kerja ini.",
        ));
    }
    if let Some(assignment_id) = req.assignment_id {
        let a_row: Option<(Uuid, Uuid, Uuid)> = sqlx::query_as(
            "SELECT period_id, study_group_id, employee_id
             FROM m_academic.edu_teaching_assignments
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(assignment_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((a_period, a_group, a_emp)) = a_row else {
            return Err(AppError::not_found(
                "ACADEMIC_ASSIGNMENT_NOT_FOUND",
                "Penugasan mengajar tidak ditemukan pada ruang kerja ini.",
            ));
        };
        if a_period != req.period_id || a_group != req.study_group_id {
            return Err(AppError::validation(
                "ACADEMIC_ASSIGNMENT_MISMATCH",
                Some("FR-EDU-05"),
                "Penugasan mengajar harus sesuai dengan periode dan rombel jadwal.",
                vec![FieldError {
                    field: "assignment_id".to_string(),
                    issue: assignment_id.to_string(),
                }],
            ));
        }
        if let Some(emp) = req.employee_id
            && emp != a_emp
        {
            return Err(AppError::validation(
                "ACADEMIC_ASSIGNMENT_TEACHER_MISMATCH",
                Some("FR-EDU-05"),
                "Guru pada jadwal harus sama dengan guru pada penugasan yang dipilih.",
                vec![FieldError {
                    field: "employee_id".to_string(),
                    issue: emp.to_string(),
                }],
            ));
        }
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.edu_schedules
            (id, scope_type, scope_id, period_id, study_group_id, subject, employee_id,
             assignment_id, day_of_week, starts_minute, ends_minute, room,
             schedule_mode, cycle_length, active_weeks, cycle_anchor_date, specific_dates, week_label,
             room_shared)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.period_id)
    .bind(req.study_group_id)
    .bind(&subject)
    .bind(req.employee_id)
    .bind(req.assignment_id)
    .bind(req.day_of_week)
    .bind(starts_minute)
    .bind(ends_minute)
    .bind(req.room.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(&schedule_mode)
    .bind(cycle_length)
    .bind(json!(active_weeks))
    .bind(req.cycle_anchor_date)
    .bind(json!(specific_dates))
    .bind(week_label)
    .bind(req.room_shared)
    .execute(&mut *tx)
    .await;
    match inserted {
        Ok(_) => {}
        Err(err)
            if err
                .as_database_error()
                .is_some_and(timetable::names_the_clash) =>
        {
            return Err(timetable::clash_error(err));
        }
        Err(sqlx::Error::Database(db))
            if matches!(
                db.constraint(),
                Some("ex_edu_schedule_teacher") | Some("ex_edu_schedule_group")
            ) || db.code().as_deref() == Some("23P01") =>
        {
            return Err(AppError::conflict(
                "ACADEMIC_SCHEDULE_CONFLICT",
                Some("FR-EDU-05"),
                "Jadwal bentrok dengan guru atau rombel lain pada jam, pekan, dan kelompok yang sama.",
            ));
        }
        Err(err) => return Err(err.into()),
    }

    let sql = format!(
        "SELECT {SCHEDULE_COLUMNS} FROM m_academic.edu_schedules s
         LEFT JOIN m_academic.edu_teaching_assignments a ON a.id = s.assignment_id
         WHERE s.id = $1 AND s.scope_type = $2 AND s.scope_id = $3"
    );
    let mut row = sqlx::query_as::<_, ScheduleRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
    name_schedule_teachers(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        std::slice::from_mut(&mut row),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(sqlx::FromRow)]
struct SubstitutedLesson {
    employee_id: Option<Uuid>,
    /// The lesson takes place on the asked date.
    held: Option<bool>,
    /// The class the substitute already teaches at that hour.
    busy_in: Option<String>,
}

pub async fn create_substitution(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(schedule_id): Path<Uuid>,
    Json(req): Json<CreateSubstitutionRequest>,
) -> Result<Json<ApiResponse<SubstitutionRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    timetable::require_scheduler(&auth)?;
    let substitute_date = parse_date(&req.substitute_date, "substitute_date")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if !scoped_exists(
        &mut tx,
        "m_academic.edu_schedules",
        schedule_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_SCHEDULE_NOT_FOUND",
            "Jadwal tidak ditemukan pada ruang kerja ini.",
        ));
    }
    if !scoped_exists(
        &mut tx,
        "m_employees.mod_employees",
        req.substitute_employee_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_HOMEROOM_NOT_FOUND",
            "Guru pengganti tidak ditemukan pada ruang kerja ini.",
        ));
    }

    // The lesson has to take place on that date, and the substitute has to be free.
    let lesson: Option<SubstitutedLesson> = sqlx::query_as(
        r#"
        SELECT s.employee_id,
               $2 BETWEEN p.starts_on AND p.ends_on AND edu_schedule_matches_date(
                   $2, s.day_of_week, s.schedule_mode, s.cycle_length, s.active_weeks,
                   s.cycle_anchor_date, s.specific_dates, p.starts_on) AS held,
               (SELECT g.name
                FROM m_academic.edu_schedules o
                JOIN m_academic.edu_study_groups g ON g.id = o.study_group_id
                JOIN m_academic.edu_academic_periods op ON op.id = o.period_id
                LEFT JOIN m_academic.edu_schedule_substitutions sub
                    ON sub.schedule_id = o.id AND sub.substitute_date = $2
                WHERE o.id <> s.id
                  AND COALESCE(sub.substitute_employee_id, o.employee_id) = $3
                  AND o.starts_minute < s.ends_minute AND o.ends_minute > s.starts_minute
                  AND $2 BETWEEN op.starts_on AND op.ends_on
                  AND edu_schedule_matches_date(
                      $2, o.day_of_week, o.schedule_mode, o.cycle_length, o.active_weeks,
                      o.cycle_anchor_date, o.specific_dates, op.starts_on)
                LIMIT 1) AS busy_in
        FROM m_academic.edu_schedules s
        JOIN m_academic.edu_academic_periods p ON p.id = s.period_id
        WHERE s.id = $1 AND s.scope_type = $4 AND s.scope_id = $5
        "#,
    )
    .bind(schedule_id)
    .bind(substitute_date)
    .bind(req.substitute_employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let absent = lesson.as_ref().and_then(|lesson| lesson.employee_id);
    if let Some(lesson) = lesson {
        if !lesson.held.unwrap_or(false) {
            return Err(AppError::bad_request(
                "ACADEMIC_SUBSTITUTION_DATE_INVALID",
                "Pelajaran ini tidak berlangsung pada tanggal itu. Pilih tanggal sesuai hari, pekan, dan semester jadwalnya.",
            ));
        }
        if lesson.employee_id == Some(req.substitute_employee_id) {
            return Err(AppError::bad_request(
                "ACADEMIC_SUBSTITUTION_SAME_TEACHER",
                "Guru pengganti harus berbeda dari guru pengampunya.",
            ));
        }
        if let Some(group) = lesson.busy_in {
            return Err(AppError::conflict(
                "ACADEMIC_SUBSTITUTION_BUSY",
                None,
                format!("Guru pengganti sedang mengajar di {group} pada jam itu."),
            ));
        }
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.edu_schedule_substitutions
            (id, scope_type, scope_id, schedule_id, substitute_employee_id, substitute_date, reason)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (schedule_id, substitute_date) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(schedule_id)
    .bind(req.substitute_employee_id)
    .bind(substitute_date)
    .bind(
        req.reason
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_SUBSTITUTION_DUPLICATE",
            Some("FR-EDU-05"),
            "Guru pengganti untuk tanggal tersebut sudah ditetapkan.",
        ));
    }

    if let Some(teacher) = absent {
        let needs =
            people::open_substitute_needs(&mut *tx, scope_type, scope_id, teacher, substitute_date)
                .await?;
        for (need, from, to) in needs {
            let uncovered: bool = sqlx::query_scalar(
                r#"
                SELECT EXISTS (
                    SELECT 1 FROM generate_series($2::date, $3::date, interval '1 day') AS g(day)
                    JOIN m_academic.edu_schedules s ON s.employee_id = $1
                    JOIN m_academic.edu_academic_periods p ON p.id = s.period_id
                        AND g.day::date BETWEEN p.starts_on AND p.ends_on
                    WHERE edu_schedule_matches_date(
                            g.day::date, s.day_of_week, s.schedule_mode, s.cycle_length,
                            s.active_weeks, s.cycle_anchor_date, s.specific_dates, p.starts_on)
                      AND NOT EXISTS (
                            SELECT 1 FROM m_academic.edu_schedule_substitutions sub
                            WHERE sub.schedule_id = s.id AND sub.substitute_date = g.day::date))
                "#,
            )
            .bind(teacher)
            .bind(from)
            .bind(to)
            .fetch_one(&mut *tx)
            .await?;
            if !uncovered {
                people::substitute_need_met(&mut *tx, need).await?;
            }
        }
    }

    let row = sqlx::query_as::<_, SubstitutionRow>(
        r#"
        SELECT id, schedule_id, substitute_employee_id, substitute_date, reason, created_at
        FROM m_academic.edu_schedule_substitutions WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
