//! Portal pegawai (K-66 Tahap 6): pegawai membaca profilnya sendiri dan
//! memperbarui kontak. Perubahan apa pun ditandai `NEEDS_REVIEW` agar staf SDM
//! memverifikasi; portal tidak dapat mengubah klasifikasi, status, atau SK.
use axum::{Json, Router, extract::State, routing::get};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, portal_self, state::AppState};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError};
use serde::Deserialize;
use serde_json::Value;
use sqlx::Row;

/// Rute di bawah `/portal/employees` (audiens portal).
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/me", get(me).patch(update_me))
}

/// `GET /portal/employees/me`: profil, penugasan aktif, dan SK terbit milik sendiri.
pub async fn me(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    let actor = portal_self::staff_actor(&state, &auth).await?;
    let employee: Option<Value> = sqlx::query(
        r#"
        SELECT jsonb_build_object(
                   'id', e.id,
                   'full_name', e.full_name,
                   'nik', e.nik,
                   'birth_date', e.birth_date,
                   'birth_place', e.birth_place,
                   'gender', e.gender,
                   'education', e.education,
                   'position', e.position,
                   'member_number', e.member_number,
                   'nip', e.nip,
                   'nuptk', e.nuptk,
                   'nidn', e.nidn,
                   'nidk', e.nidk,
                   'nup', e.nup,
                   'employee_class', e.employee_class,
                   'workforce_category', e.workforce_category,
                   'employment_status', e.employment_status,
                   'functional_role', e.functional_role,
                   'functional_position', e.functional_position,
                   'started_on', e.started_on,
                   'appointed_on', e.appointed_on,
                   'satminkal_type', e.satminkal_type,
                   'satminkal_name', e.satminkal_name,
                   'phone', e.phone,
                   'email', e.email,
                   'status', e.status,
                   'data_verification_status', e.data_verification_status
               ) AS row
        FROM m_employees.mod_employees e
        WHERE e.scope_type = $1 AND e.scope_id = $2
          AND e.person_id = $3
        LIMIT 1
        "#,
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .fetch_optional(&state.pool)
    .await?
    .map(|row| row.get::<Value, _>("row"));
    let Some(employee) = employee else {
        return Err(AppError::not_found(
            "EMPLOYEE_PROFILE_NOT_FOUND",
            "Profil pegawai untuk akun ini belum tersedia.",
        ));
    };
    let employee_id = employee
        .get("id")
        .and_then(Value::as_str)
        .and_then(|value| uuid::Uuid::parse_str(value).ok());
    let Some(employee_id) = employee_id else {
        return Err(AppError::Internal(
            "id pegawai pada profil tidak dapat dibaca".to_string(),
        ));
    };
    let assignments: Vec<Value> = sqlx::query(
        r#"
        SELECT jsonb_build_object(
                   'id', a.id,
                   'position_name', p.name,
                   'assignment_kind', a.assignment_kind,
                   'unit_type', a.unit_type,
                   'unit_label', a.unit_label,
                   'starts_on', a.starts_on,
                   'ends_on', a.ends_on,
                   'status', a.status
               ) AS row
        FROM m_employees.hr_position_assignments a
        JOIN m_employees.hr_positions p ON p.id = a.position_id
        WHERE a.scope_type = $1 AND a.scope_id = $2 AND a.employee_id = $4
          AND a.status IN ('ACTIVE', 'PLANNED')
        ORDER BY a.starts_on DESC
        "#,
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .bind(employee_id)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|row| row.get::<Value, _>("row"))
    .collect();
    let sk_documents: Vec<Value> = sqlx::query(
        r#"
        SELECT jsonb_build_object(
                   'id', d.id,
                   'purpose', d.purpose,
                   'decree_kind', d.decree_kind,
                   'number', d.number,
                   'title', d.title,
                   'issued_on', d.issued_on,
                   'effective_on', d.effective_on,
                   'ends_on', d.ends_on,
                   'status', d.status,
                   'has_file', d.file_key IS NOT NULL
               ) AS row
        FROM m_employees.hr_sk_documents d
        WHERE d.scope_type = $1 AND d.scope_id = $2 AND d.employee_id = $4
          AND d.status IN ('ISSUED', 'SUPERSEDED', 'REVOKED')
        ORDER BY COALESCE(d.issued_on, d.created_at::date) DESC
        "#,
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .bind(employee_id)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|row| row.get::<Value, _>("row"))
    .collect();
    Ok(Json(ApiResponse::new(serde_json::json!({
        "profile": employee,
        "assignments": assignments,
        "sk_documents": sk_documents,
    }))))
}

#[derive(Debug, Deserialize)]
pub struct SelfUpdateRequest {
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
}

/// `PATCH /portal/employees/me`: perbarui kontak sendiri, lalu tandai NEEDS_REVIEW.
pub async fn update_me(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<SelfUpdateRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    let actor = portal_self::staff_actor(&state, &auth).await?;
    let phone = req
        .phone
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let email = req
        .email
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if phone.is_none() && email.is_none() {
        return Err(AppError::validation(
            "EMPTY_UPDATE",
            None,
            "Kirim telepon atau email yang ingin diperbarui.",
            vec![FieldError {
                field: "phone".to_string(),
                issue: "Isi minimal satu kontak.".to_string(),
            }],
        ));
    }
    if let Some(email) = email
        && (!email.contains('@') || email.len() > 160)
    {
        return Err(AppError::validation(
            "INVALID_EMAIL",
            None,
            "Alamat email tidak sah.",
            vec![FieldError {
                field: "email".to_string(),
                issue: "Periksa kembali alamat email.".to_string(),
            }],
        ));
    }
    if let Some(phone) = phone
        && phone.len() > 30
    {
        return Err(AppError::validation(
            "INVALID_PHONE",
            None,
            "Nomor telepon terlalu panjang (maks. 30 karakter).",
            vec![FieldError {
                field: "phone".to_string(),
                issue: "Periksa kembali nomor telepon.".to_string(),
            }],
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing: Option<(uuid::Uuid, Option<String>, Option<String>)> = sqlx::query_as(
        r#"
        SELECT id, phone, email
        FROM m_employees.mod_employees e
        WHERE e.scope_type = $1 AND e.scope_id = $2 AND e.person_id = $3
        FOR UPDATE
        "#,
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((employee_id, old_phone, old_email)) = existing else {
        return Err(AppError::not_found(
            "EMPLOYEE_PROFILE_NOT_FOUND",
            "Profil pegawai untuk akun ini belum tersedia.",
        ));
    };
    let row = sqlx::query(
        r#"
        UPDATE m_employees.mod_employees
        SET phone = COALESCE($2, phone),
            email = COALESCE($3, email),
            data_verification_status = 'NEEDS_REVIEW'
        WHERE id = $1 AND scope_type = $4 AND scope_id = $5
        RETURNING to_jsonb(mod_employees) AS row
        "#,
    )
    .bind(employee_id)
    .bind(phone)
    .bind(email)
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_employees",
            entity_id: employee_id,
            action: "EMPLOYEE_SELF_UPDATED",
            before_state: Some(serde_json::json!({
                "phone": old_phone,
                "email": old_email,
            })),
            after_state: Some(serde_json::json!({
                "phone": phone,
                "email": email,
                "data_verification_status": "NEEDS_REVIEW",
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row.get("row"))))
}
