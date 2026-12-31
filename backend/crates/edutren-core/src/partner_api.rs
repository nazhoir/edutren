//! `/api/v1/partner/*`: read-only data for third-party apps an owner approved on the dashboard.
//!
//! The app sends its `etm_…` key. The installation knows only the SHA-256 of it, from
//! `entitlements.partner_permissions` of the license, together with the data the owner allowed.
//! A revoked permission is gone from the next license report on. National id numbers, addresses,
//! and family data are never part of an answer.
use axum::{
    Json, Router,
    extract::{FromRequestParts, Path, Query, State},
    http::{HeaderValue, header, request::Parts},
    response::{IntoResponse, Response},
    routing::get,
};
use chrono::{NaiveDate, Utc};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, KeysetQuery, PaginatedResponse,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    db::begin_system_tx,
    license::{is_locked, token_hash, verify_partner_key},
    registry::ScopeType,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/institutions", get(institutions))
        .route("/students", get(students))
        .route("/students/{id}/photo", get(student_photo))
        .route("/employees", get(employees))
        .route("/invoices", get(invoices))
        .route("/attendance", get(attendance))
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct Institution {
    id: Uuid,
    code: String,
    name: String,
    npsn: Option<String>,
    category: String,
}

/// An app with a valid key: what it may read, and for which institutions.
pub struct Partner {
    app: String,
    permission_id: Option<String>,
    scopes: Vec<String>,
    institutions: Vec<Institution>,
    client_ip: Option<String>,
}

fn key_invalid() -> AppError {
    AppError::unauthorized(
        "PARTNER_KEY_INVALID",
        "Kunci aplikasi mitra tidak dikenal atau izinnya sudah dicabut.",
    )
}

#[derive(sqlx::FromRow)]
struct LicenseRow {
    token_hash: String,
    status: String,
    lock_after: Option<chrono::DateTime<Utc>>,
    entitlements: Option<Value>,
}

impl FromRequestParts<AppState> for Partner {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let key = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|value| value.starts_with("etm_"))
            .ok_or_else(|| {
                AppError::unauthorized(
                    "PARTNER_KEY_REQUIRED",
                    "Kirim kunci aplikasi mitra di header Authorization: Bearer etm_….",
                )
            })?;
        let client_ip = crate::middleware::client_ip(
            &state.config,
            &parts.headers,
            parts
                .extensions
                .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
                .map(|info| info.0),
        );
        let mut tx = begin_system_tx(&state.pool).await?;
        let licenses: Vec<LicenseRow> = sqlx::query_as(
            "SELECT token_hash, status, lock_after, entitlements FROM core_license_status
             WHERE entitlements ? 'partner_permissions'",
        )
        .fetch_all(&mut *tx)
        .await?;
        let now = Utc::now();
        let (license, found) = licenses
            .into_iter()
            .filter(|row| !is_locked(&row.status, row.lock_after, now))
            .find_map(|row| {
                let found = verify_partner_key(row.entitlements.as_ref(), key)?;
                Some((row, found))
            })
            .ok_or_else(key_invalid)?;
        // scope-lint: allow — the license token itself says which workspace the key belongs to.
        let owners: Vec<(String, Uuid, String)> = sqlx::query_as(
            "SELECT 'FOUNDATION', id, edutren_license_token FROM core_foundations
             WHERE deleted_at IS NULL AND edutren_license_token IS NOT NULL
             UNION ALL
             SELECT 'INSTITUTION', id, edutren_license_token FROM core_institutions
             WHERE deleted_at IS NULL AND edutren_license_token IS NOT NULL",
        )
        .fetch_all(&mut *tx)
        .await?;
        let (kind, owner_id, _) = owners
            .into_iter()
            .find(|(_, _, token)| token_hash(token.trim()) == license.token_hash)
            .ok_or_else(key_invalid)?;
        let institutions: Vec<Institution> = sqlx::query_as(
            "SELECT id, code, name, npsn, category FROM core_institutions
             WHERE deleted_at IS NULL
               AND CASE WHEN $1 = 'FOUNDATION' THEN foundation_id = $2 ELSE id = $2 END
               AND ($3::text IS NULL OR upper(code) = upper($3))
             ORDER BY code",
        )
        .bind(&kind)
        .bind(owner_id)
        .bind(&found.institution_code)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Self {
            app: found.app,
            permission_id: found.permission_id,
            scopes: found.scopes,
            institutions,
            client_ip,
        })
    }
}

impl Partner {
    fn require(&self, scope: &str) -> Result<(), AppError> {
        if self.scopes.iter().any(|granted| granted == scope) {
            return Ok(());
        }
        Err(AppError::forbidden(
            "PARTNER_SCOPE_MISSING",
            None,
            format!("Pemilik lembaga tidak memberi izin '{scope}' untuk aplikasi ini."),
        ))
    }

    /// The institution asked for, or the only one.
    fn institution(&self, code: Option<&str>) -> Result<&Institution, AppError> {
        match code.map(str::trim).filter(|code| !code.is_empty()) {
            Some(code) => self
                .institutions
                .iter()
                .find(|item| item.code.eq_ignore_ascii_case(code))
                .ok_or_else(|| {
                    AppError::not_found(
                        "PARTNER_INSTITUTION_UNKNOWN",
                        "Lembaga ini tidak termasuk izin aplikasi.",
                    )
                }),
            None if self.institutions.len() == 1 => Ok(&self.institutions[0]),
            None => Err(AppError::bad_request(
                "PARTNER_INSTITUTION_REQUIRED",
                "Tambahkan ?institution=<kode>. Daftar kode ada di /partner/institutions.",
            )),
        }
    }

    /// Data of a module that is switched off is not handed out either.
    async fn open(
        &self,
        state: &AppState,
        scope: &str,
        module: &str,
        code: Option<&str>,
    ) -> Result<Uuid, AppError> {
        self.require(scope)?;
        let institution = self.institution(code)?;
        let enabled = state
            .modules
            .enabled_ids(ScopeType::Institution, institution.id)
            .await?;
        if !enabled.iter().any(|id| id == module) {
            return Err(AppError::forbidden(
                "MODULE_NOT_ENABLED",
                None,
                "Modul data ini tidak aktif di lembaga tersebut.",
            ));
        }
        Ok(institution.id)
    }

    async fn record(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        institution_id: Uuid,
        what: &str,
        count: usize,
    ) -> Result<(), AppError> {
        AuditRecorder::record(
            tx,
            AuditEntry {
                actor_user_id: None,
                foundation_id: None,
                institution_id: Some(institution_id),
                entity_table: "core_license_status",
                entity_id: institution_id,
                action: "PARTNER_DATA_READ",
                before_state: None,
                after_state: Some(json!({
                    "app": self.app,
                    "permission_id": self.permission_id,
                    "data": what,
                    "rows": count,
                })),
                ip_address: self.client_ip.as_deref(),
            },
        )
        .await?;
        Ok(())
    }

    async fn rows(
        &self,
        state: &AppState,
        institution_id: Uuid,
        what: &str,
        sql: &str,
        page: &KeysetQuery,
        date: Option<NaiveDate>,
    ) -> Result<Json<PaginatedResponse<Value>>, AppError> {
        let limit = page.clamped_limit();
        let mut tx = begin_system_tx(&state.pool).await?;
        let rows: Vec<Value> = sqlx::query_scalar(sql)
            .bind(institution_id)
            .bind(page.cursor)
            .bind(limit + 1)
            .bind(date)
            .fetch_all(&mut *tx)
            .await?;
        self.record(&mut tx, institution_id, what, rows.len())
            .await?;
        tx.commit().await?;
        Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
            row["id"]
                .as_str()
                .and_then(|id| id.parse().ok())
                .unwrap_or_default()
        })))
    }
}

#[derive(Debug, Deserialize)]
pub struct PartnerQuery {
    pub institution: Option<String>,
    /// Attendance only; today when empty.
    pub date: Option<NaiveDate>,
}

/// Which institutions the key covers; their profile only with `institution_profile`.
pub async fn institutions(partner: Partner) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    let profile = partner.require("institution_profile").is_ok();
    Ok(Json(ApiResponse::new(
        partner
            .institutions
            .iter()
            .map(|item| {
                let mut row = json!({ "code": item.code, "name": item.name });
                if profile {
                    row["npsn"] = json!(item.npsn);
                    row["category"] = json!(item.category);
                }
                row
            })
            .collect(),
    )))
}

pub async fn students(
    State(state): State<AppState>,
    partner: Partner,
    Query(query): Query<PartnerQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let id = partner
        .open(
            &state,
            "student_data",
            "students",
            query.institution.as_deref(),
        )
        .await?;
    partner
        .rows(
            &state,
            id,
            "student_data",
            "SELECT jsonb_build_object('id', s.id, 'nis', s.nis, 'nisn', s.nisn,
                    'full_name', s.full_name, 'gender', s.gender, 'grade', s.grade,
                    'study_group', g.name, 'status', s.status)
             FROM m_students.mod_students s
             LEFT JOIN m_academic.edu_study_groups g ON g.id = s.study_group_id
             WHERE s.scope_type = 'INSTITUTION' AND s.scope_id = $1
               AND ($2::uuid IS NULL OR s.id < $2) AND ($4::date IS NULL OR TRUE)
             ORDER BY s.id DESC LIMIT $3",
            &page,
            None,
        )
        .await
}

pub async fn employees(
    State(state): State<AppState>,
    partner: Partner,
    Query(query): Query<PartnerQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let id = partner
        .open(
            &state,
            "staff_data",
            "employees",
            query.institution.as_deref(),
        )
        .await?;
    partner
        .rows(
            &state,
            id,
            "staff_data",
            "SELECT jsonb_build_object('id', e.id, 'nip', e.nip, 'full_name', e.full_name,
                    'position', e.position, 'status', e.status)
             FROM m_employees.mod_employees e
             WHERE e.scope_type = 'INSTITUTION' AND e.scope_id = $1
               AND ($2::uuid IS NULL OR e.id < $2) AND ($4::date IS NULL OR TRUE)
             ORDER BY e.id DESC LIMIT $3",
            &page,
            None,
        )
        .await
}

pub async fn invoices(
    State(state): State<AppState>,
    partner: Partner,
    Query(query): Query<PartnerQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let id = partner
        .open(
            &state,
            "student_invoice",
            "invoicing",
            query.institution.as_deref(),
        )
        .await?;
    partner
        .rows(
            &state,
            id,
            "student_invoice",
            "SELECT jsonb_build_object('id', i.id, 'invoice_number', i.invoice_number,
                    'student_id', i.student_id, 'title', i.title, 'total_minor', i.total_minor,
                    'paid_minor', i.paid_minor, 'status', i.status, 'due_on', i.due_on,
                    'created_at', i.created_at)
             FROM m_invoicing.mod_invoices i
             WHERE i.scope_type = 'INSTITUTION' AND i.scope_id = $1
               AND ($2::uuid IS NULL OR i.id < $2) AND ($4::date IS NULL OR TRUE)
             ORDER BY i.id DESC LIMIT $3",
            &page,
            None,
        )
        .await
}

pub async fn attendance(
    State(state): State<AppState>,
    partner: Partner,
    Query(query): Query<PartnerQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let id = partner
        .open(
            &state,
            "attendance",
            "attendance",
            query.institution.as_deref(),
        )
        .await?;
    partner
        .rows(
            &state,
            id,
            "attendance",
            "SELECT jsonb_build_object('id', a.id, 'date', a.attendance_date,
                    'person_type', a.person_type,
                    CASE a.person_type WHEN 'STUDENT' THEN 'student_id' ELSE 'employee_id' END,
                    a.person_id, 'status', a.status, 'method', a.method,
                    'check_in', a.check_in, 'check_out', a.check_out)
             FROM m_attendance.mod_attendance a
             WHERE a.scope_type = 'INSTITUTION' AND a.scope_id = $1 AND a.attendance_date = $4
               AND ($2::uuid IS NULL OR a.id < $2)
             ORDER BY a.id DESC LIMIT $3",
            &page,
            Some(query.date.unwrap_or_else(crate::input::today)),
        )
        .await
}

pub async fn student_photo(
    State(state): State<AppState>,
    partner: Partner,
    Path(student_id): Path<Uuid>,
    Query(query): Query<PartnerQuery>,
) -> Result<Response, AppError> {
    let institution_id = partner
        .open(
            &state,
            "student_photo",
            "students",
            query.institution.as_deref(),
        )
        .await?;
    let missing = || AppError::not_found("PHOTO_NOT_FOUND", "Siswa ini belum punya foto.");
    let mut tx = begin_system_tx(&state.pool).await?;
    let file_key: String = sqlx::query_scalar(
        "SELECT d.file_key FROM m_students.mod_students s
         JOIN core_person_documents d
           ON d.person_id = s.person_id AND d.kind = 'PHOTO' AND d.status <> 'REJECTED'
          AND d.scope_type = 'INSTITUTION' AND d.scope_id = s.scope_id
         WHERE s.id = $1 AND s.scope_type = 'INSTITUTION' AND s.scope_id = $2
         ORDER BY d.updated_at DESC LIMIT 1",
    )
    .bind(student_id)
    .bind(institution_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(missing)?;
    partner
        .record(&mut tx, institution_id, "student_photo", 1)
        .await?;
    tx.commit().await?;
    let file_id = crate::files::parse_file_ref(&file_key).ok_or_else(missing)?;
    let (bytes, mime, _) = crate::files::read_private_file_bytes(&state, file_id).await?;
    let mut response = bytes.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&mime)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn partner(scopes: &[&str], codes: &[&str]) -> Partner {
        Partner {
            app: "Kantin".into(),
            permission_id: None,
            scopes: scopes.iter().map(|scope| scope.to_string()).collect(),
            institutions: codes
                .iter()
                .map(|code| Institution {
                    id: Uuid::now_v7(),
                    code: code.to_string(),
                    name: code.to_string(),
                    npsn: None,
                    category: "FORMAL".into(),
                })
                .collect(),
            client_ip: None,
        }
    }

    #[test]
    fn a_key_reads_only_what_was_granted() {
        let app = partner(&["student_data"], &["SMP"]);
        assert!(app.require("student_data").is_ok());
        assert!(app.require("staff_data").is_err());
    }

    #[test]
    fn several_institutions_need_a_code() {
        let one = partner(&[], &["SMP"]);
        assert_eq!(one.institution(None).unwrap().code, "SMP");
        assert!(one.institution(Some("SMA")).is_err());
        let two = partner(&[], &["SMP", "SMA"]);
        assert!(two.institution(None).is_err());
        assert_eq!(two.institution(Some("sma")).unwrap().code, "SMA");
    }
}
