//! Academic periods (semesters): list, create, update, activate.

use super::*;

pub async fn list_periods(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PeriodRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id, foundation_id) = setup::basic_read_scopes(&auth)?;
    let limit = page.clamped_limit();
    // The keyset cursor row is read with the same scope filter as the page itself.
    let rows = sqlx::query_as::<_, PeriodRow>(&format!(
        "SELECT {PERIOD_COLUMNS} FROM m_academic.edu_academic_periods
         WHERE {}
           AND ($4::uuid IS NULL OR (starts_on, id) < (
                SELECT starts_on, id FROM m_academic.edu_academic_periods
                 WHERE id = $4
                   AND ((scope_type = $1 AND scope_id = $2)
                        OR ($3::uuid IS NOT NULL AND scope_type = 'FOUNDATION' AND scope_id = $3))))
         ORDER BY starts_on DESC, id DESC LIMIT $5",
        setup::INHERITED_SCOPE_FILTER
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_period(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePeriodRequest>,
) -> Result<Json<ApiResponse<PeriodRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    ensure_foundation_basic_writable(&auth, "academic", "edu_academic_periods")?;
    let starts_on = parse_date(&req.starts_on, "Tanggal mulai")?;
    let ends_on = parse_date(&req.ends_on, "Tanggal selesai")?;
    if ends_on <= starts_on {
        return Err(AppError::validation(
            "ACADEMIC_PERIOD_RANGE_INVALID",
            Some("FR-EDU-04"),
            "Tanggal selesai harus setelah tanggal mulai.",
            vec![FieldError {
                field: "ends_on".to_string(),
                issue: req.ends_on,
            }],
        ));
    }
    let semester = parse_semester(req.semester.as_deref())?;
    if semester.is_some() && req.academic_year_id.is_none() {
        return Err(AppError::validation(
            "ACADEMIC_YEAR_REQUIRED",
            Some("FR-EDU-04"),
            "Pilih tahun ajaran lebih dulu untuk semester ini.",
            vec![FieldError {
                field: "academic_year_id".to_string(),
                issue: "Wajib dipilih bila semester diisi.".to_string(),
            }],
        ));
    }

    let (scope_type, scope_id, foundation_id) = setup::basic_read_scopes(&auth)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;

    let mut year_name: Option<String> = None;
    let mut year_scope: Option<String> = None;
    if let Some(year_id) = req.academic_year_id {
        let year: Option<(String, NaiveDate, NaiveDate, String)> = sqlx::query_as(
            "SELECT name, starts_on, ends_on, scope_type FROM m_academic.edu_academic_years
             WHERE id = $1 AND ((scope_type = $2 AND scope_id = $3)
                OR ($4::uuid IS NOT NULL AND scope_type = 'FOUNDATION' AND scope_id = $4))",
        )
        .bind(year_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(foundation_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((name, year_starts, year_ends, scope)) = year else {
            return Err(AppError::validation(
                "ACADEMIC_YEAR_NOT_FOUND",
                Some("FR-EDU-04"),
                "Tahun ajaran tidak ditemukan pada ruang kerja ini.",
                vec![FieldError {
                    field: "academic_year_id".to_string(),
                    issue: "Tidak ditemukan.".to_string(),
                }],
            ));
        };
        if starts_on < year_starts || ends_on > year_ends {
            return Err(AppError::validation(
                "ACADEMIC_PERIOD_OUTSIDE_YEAR",
                Some("FR-EDU-04"),
                "Rentang semester harus berada di dalam rentang tahun ajaran.",
                vec![FieldError {
                    field: "starts_on".to_string(),
                    issue: format!("{year_starts} s.d. {year_ends}"),
                }],
            ));
        }
        year_name = Some(name);
        year_scope = Some(scope);
    }

    // The name is built from the academic year + semester so it is not typed twice.
    let requested_name = req.name.as_deref().unwrap_or("");
    let name = match (year_name.as_deref(), semester.as_deref()) {
        (Some(year), Some(code)) if requested_name.trim().is_empty() => {
            format!("{year} {}", semester_label(code))
        }
        _ => clean_text(requested_name, 60).ok_or_else(|| invalid_period_name(requested_name))?,
    };
    if name.chars().count() > 60 {
        return Err(invalid_period_name(&name));
    }

    if req.is_active {
        sqlx::query(
            r#"
            UPDATE m_academic.edu_academic_periods SET is_active = FALSE
            WHERE scope_type = $1 AND scope_id = $2 AND is_active
            "#,
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.edu_academic_periods
            (id, scope_type, scope_id, name, starts_on, ends_on, is_active, academic_year_id, semester)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        ON CONFLICT DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(starts_on)
    .bind(ends_on)
    .bind(req.is_active)
    .bind(req.academic_year_id)
    .bind(semester.as_deref())
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_PERIOD_DUPLICATE",
            Some("FR-EDU-04"),
            "Semester atau periode ini sudah ada: nama yang sama, atau semester yang sama pada tahun ajaran itu.",
        ));
    }
    if req.is_active
        && let Some(year_id) = req.academic_year_id
        && year_scope.as_deref() == Some(scope_type.as_str())
    {
        setup::activate_year_tx(&mut tx, scope_type.as_str(), scope_id, year_id).await?;
    }

    let row = sqlx::query_as::<_, PeriodRow>(&format!(
        "SELECT {PERIOD_COLUMNS} FROM m_academic.edu_academic_periods
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct UpdatePeriodRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub starts_on: Option<String>,
    #[serde(default)]
    pub ends_on: Option<String>,
    #[serde(default)]
    pub academic_year_id: Option<Uuid>,
    #[serde(default)]
    pub semester: Option<String>,
}

/// Change a semester/period. When the academic year or semester changes and no name is sent,
/// the name is rebuilt so it still matches both.
pub async fn update_period(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdatePeriodRequest>,
) -> Result<Json<ApiResponse<PeriodRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    ensure_foundation_basic_writable(&auth, "academic", "edu_academic_periods")?;
    let (scope_type, scope_id, foundation_id) = setup::basic_read_scopes(&auth)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let current = sqlx::query_as::<_, PeriodRow>(&format!(
        "SELECT {PERIOD_COLUMNS} FROM m_academic.edu_academic_periods
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ACADEMIC_PERIOD_NOT_FOUND",
            "Periode akademik tidak ditemukan.",
        )
    })?;

    let starts_on = match req.starts_on.as_deref() {
        Some(raw) => parse_date(raw, "Tanggal mulai")?,
        None => current.starts_on,
    };
    let ends_on = match req.ends_on.as_deref() {
        Some(raw) => parse_date(raw, "Tanggal selesai")?,
        None => current.ends_on,
    };
    if ends_on <= starts_on {
        return Err(AppError::validation(
            "ACADEMIC_PERIOD_RANGE_INVALID",
            Some("FR-EDU-04"),
            "Tanggal selesai harus setelah tanggal mulai.",
            vec![FieldError {
                field: "ends_on".to_string(),
                issue: ends_on.to_string(),
            }],
        ));
    }
    let semester = match req.semester.as_deref() {
        Some(raw) => parse_semester(Some(raw))?,
        None => current.semester.clone(),
    };
    let year_id = req.academic_year_id.or(current.academic_year_id);
    if semester.is_some() && year_id.is_none() {
        return Err(AppError::validation(
            "ACADEMIC_YEAR_REQUIRED",
            Some("FR-EDU-04"),
            "Pilih tahun ajaran lebih dulu untuk semester ini.",
            vec![FieldError {
                field: "academic_year_id".to_string(),
                issue: "Wajib dipilih bila semester diisi.".to_string(),
            }],
        ));
    }
    let mut year_name: Option<String> = None;
    if let Some(year_id) = year_id {
        let year: Option<(String, NaiveDate, NaiveDate)> = sqlx::query_as(
            "SELECT name, starts_on, ends_on FROM m_academic.edu_academic_years
             WHERE id = $1 AND ((scope_type = $2 AND scope_id = $3)
                OR ($4::uuid IS NOT NULL AND scope_type = 'FOUNDATION' AND scope_id = $4))",
        )
        .bind(year_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(foundation_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((name, year_starts, year_ends)) = year else {
            return Err(AppError::validation(
                "ACADEMIC_YEAR_NOT_FOUND",
                Some("FR-EDU-04"),
                "Tahun ajaran tidak ditemukan pada ruang kerja ini.",
                vec![FieldError {
                    field: "academic_year_id".to_string(),
                    issue: "Tidak ditemukan.".to_string(),
                }],
            ));
        };
        if starts_on < year_starts || ends_on > year_ends {
            return Err(AppError::validation(
                "ACADEMIC_PERIOD_OUTSIDE_YEAR",
                Some("FR-EDU-04"),
                "Rentang semester harus berada di dalam rentang tahun ajaran.",
                vec![FieldError {
                    field: "starts_on".to_string(),
                    issue: format!("{year_starts} s.d. {year_ends}"),
                }],
            ));
        }
        year_name = Some(name);
    }
    let relinked = year_id != current.academic_year_id || semester != current.semester;
    let name = match req.name.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        Some(explicit) => clean_text(explicit, 60).ok_or_else(|| invalid_period_name(explicit))?,
        None if relinked => match (year_name.as_deref(), semester.as_deref()) {
            (Some(year), Some(code)) => format!("{year} {}", semester_label(code)),
            _ => current.name.clone(),
        },
        None => current.name.clone(),
    };
    if name.chars().count() > 60 {
        return Err(invalid_period_name(&name));
    }

    let updated = sqlx::query(
        "UPDATE m_academic.edu_academic_periods
            SET name = $4, starts_on = $5, ends_on = $6, academic_year_id = $7, semester = $8
          WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(starts_on)
    .bind(ends_on)
    .bind(year_id)
    .bind(semester.as_deref())
    .execute(&mut *tx)
    .await;
    match updated {
        Ok(_) => {}
        Err(sqlx::Error::Database(db)) if db.code().as_deref() == Some("23505") => {
            return Err(AppError::conflict(
                "ACADEMIC_PERIOD_DUPLICATE",
                Some("FR-EDU-04"),
                "Semester atau periode ini sudah ada: nama yang sama, atau semester yang sama pada tahun ajaran itu.",
            ));
        }
        Err(err) => return Err(err.into()),
    }

    let row = sqlx::query_as::<_, PeriodRow>(&format!(
        "SELECT {PERIOD_COLUMNS} FROM m_academic.edu_academic_periods
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn activate_period(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<PeriodRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    ensure_foundation_basic_writable(&auth, "academic", "edu_academic_periods")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let found: Option<(Option<Uuid>, Option<String>)> = sqlx::query_as(
        r#"
        SELECT p.academic_year_id, y.scope_type
        FROM m_academic.edu_academic_periods p
        LEFT JOIN m_academic.edu_academic_years y ON y.id = p.academic_year_id
        WHERE p.id = $1 AND p.scope_type = $2 AND p.scope_id = $3 FOR UPDATE OF p
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((year_id, year_scope)) = found else {
        return Err(AppError::not_found(
            "ACADEMIC_PERIOD_NOT_FOUND",
            "Periode akademik tidak ditemukan.",
        ));
    };

    // Deactivate first: the partial unique index is checked per row, so a single
    // UPDATE that flips one row on before another goes off would collide.
    sqlx::query(
        r#"
        UPDATE m_academic.edu_academic_periods SET is_active = FALSE
        WHERE scope_type = $1 AND scope_id = $2 AND is_active
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        UPDATE m_academic.edu_academic_periods SET is_active = TRUE
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    // The active semester is always in the active academic year of the same workspace.
    // Foundation academic years are still controlled by the Foundation.
    if let Some(year_id) = year_id
        && year_scope.as_deref() == Some(scope_type.as_str())
    {
        setup::activate_year_tx(&mut tx, scope_type.as_str(), scope_id, year_id).await?;
    }

    let row = sqlx::query_as::<_, PeriodRow>(&format!(
        "SELECT {PERIOD_COLUMNS} FROM m_academic.edu_academic_periods
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}
