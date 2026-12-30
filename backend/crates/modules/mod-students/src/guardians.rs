//! Parents and guardians of pupils: the bond (`core_guardianships`) and the person behind it.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::get,
};
use chrono::NaiveDate;
use edutren_core::{
    db::begin_tenant_tx,
    input::optional_text,
    middleware::AuthContext,
    oversight,
    permissions::{Permission, auth_grants, require_permission, require_read_permission},
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError, PaginatedResponse,
};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use crate::some_or_null;

const RELATIONS: [&str; 3] = ["AYAH", "IBU", "WALI"];

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/guardians", get(list).post(create))
        .route("/guardians/{id}", get(get_one).patch(update).delete(remove))
}

#[derive(Debug, Serialize, FromRow)]
pub struct GuardianRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub student_name: String,
    pub guardian_person_id: Uuid,
    pub relation: String,
    pub is_primary: bool,
    pub full_name: String,
    pub nik: String,
    pub birth_date: NaiveDate,
    pub gender: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub occupation: Option<String>,
    pub address_line: Option<String>,
    pub institution_name: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

const COLUMNS: &str = "g.id, s.id AS student_id, s.full_name AS student_name, \
     g.guardian_person_id, g.relation, g.is_primary, p.full_name, p.nik, p.birth_date, \
     p.gender::text AS gender, p.phone, p.email::text AS email, p.occupation, p.address_line, \
     (SELECT i.name FROM core_institutions i WHERE i.id = s.scope_id) AS institution_name, \
     g.created_at";

const SOURCE: &str = "core_guardianships g \
     JOIN core_persons p ON p.id = g.guardian_person_id \
     JOIN m_students.mod_students s ON s.person_id = g.student_person_id";

#[derive(Debug, Default, Deserialize)]
pub struct GuardianListQuery {
    pub cursor: Option<Uuid>,
    pub limit: Option<i64>,
    pub student_id: Option<Uuid>,
    pub institution_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreateGuardianRequest {
    pub student_id: Uuid,
    pub relation: String,
    /// A person already on file; otherwise `nik` finds or creates one.
    pub guardian_person_id: Option<Uuid>,
    pub nik: Option<String>,
    pub full_name: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub gender: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub occupation: Option<String>,
    pub address_line: Option<String>,
    pub is_primary: Option<bool>,
}

/// `PATCH /students/guardians/{id}`: only the fields sent change; `null` clears an optional one.
#[derive(Debug, Deserialize)]
pub struct UpdateGuardianRequest {
    pub relation: Option<String>,
    pub full_name: Option<String>,
    pub birth_date: Option<NaiveDate>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub gender: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub phone: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub email: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub occupation: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub address_line: Option<Option<String>>,
    pub is_primary: Option<bool>,
}

fn invalid(code: &'static str, field: &str, message: &str) -> AppError {
    AppError::validation(
        code,
        None,
        message,
        vec![FieldError {
            field: field.to_string(),
            issue: message.to_string(),
        }],
    )
}

fn relation_of(value: &str) -> Result<String, AppError> {
    let relation = value.trim().to_ascii_uppercase();
    if RELATIONS.contains(&relation.as_str()) {
        return Ok(relation);
    }
    Err(invalid(
        "INVALID_GUARDIAN_RELATION",
        "relation",
        "Hubungan adalah ayah, ibu, atau wali.",
    ))
}

/// A father is a man and a mother is a woman, so only a guardian's gender is asked.
fn gender_of(relation: &str, given: Option<&str>) -> Result<Option<String>, AppError> {
    match relation {
        "AYAH" => return Ok(Some("L".to_string())),
        "IBU" => return Ok(Some("P".to_string())),
        _ => {}
    }
    match given.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(None),
        Some(value) if matches!(value, "L" | "P") => Ok(Some(value.to_string())),
        Some(_) => Err(invalid(
            "INVALID_GENDER",
            "gender",
            "Jenis kelamin diisi L atau P.",
        )),
    }
}

fn email_of(value: Option<&str>) -> Result<Option<String>, AppError> {
    let email = optional_text(value, "email", 200)?;
    if email.as_deref().is_some_and(|email| {
        email
            .split_once('@')
            .is_none_or(|(user, host)| user.is_empty() || !host.contains('.'))
    }) {
        return Err(invalid(
            "INVALID_EMAIL",
            "email",
            "Alamat email tidak valid.",
        ));
    }
    Ok(email)
}

fn mask(auth: &AuthContext, mut row: GuardianRow) -> GuardianRow {
    if !auth_grants(auth, Permission::AcademicWrite)
        || oversight::supervised_foundation(auth).is_some()
    {
        row.nik = edutren_shared::pii::mask_nik(&row.nik);
        row.address_line = row
            .address_line
            .as_deref()
            .map(edutren_shared::pii::mask_text);
    }
    row
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<GuardianListQuery>,
) -> Result<Json<PaginatedResponse<GuardianRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let scope = oversight::read_scope(&state.pool, &auth, page.institution_id).await?;
    let limit = page.limit.unwrap_or(25).clamp(1, 100);
    let mut tx = scope.begin(&state.pool, &auth).await?;
    let rows = sqlx::query_as::<_, GuardianRow>(&format!(
        "SELECT {COLUMNS} FROM {SOURCE}
         WHERE {}
           AND ($4::uuid IS NULL OR s.id = $4)
           AND ($5::uuid IS NULL OR (g.created_at, g.id) <
                (SELECT c.created_at, c.id FROM core_guardianships c WHERE c.id = $5))
         ORDER BY g.created_at DESC, g.id DESC LIMIT $6",
        oversight::scope_filter("s", 3)
    ))
    .bind(scope.scope_type.as_str())
    .bind(scope.own_id)
    .bind(&scope.institutions)
    .bind(page.student_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let rows = rows.into_iter().map(|row| mask(&auth, row)).collect();
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

async fn find(
    conn: &mut PgConnection,
    auth: &AuthContext,
    id: Uuid,
) -> Result<GuardianRow, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query_as::<_, GuardianRow>(&format!(
        "SELECT {COLUMNS} FROM {SOURCE}
         WHERE g.id = $1 AND s.scope_type = $2 AND s.scope_id = $3"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "GUARDIAN_NOT_FOUND",
            "Data orang tua atau wali tidak ditemukan pada ruang kerja ini.",
        )
    })
}

pub async fn get_one(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<GuardianRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = find(&mut tx, &auth, id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(mask(&auth, row))))
}

async fn student_person(
    conn: &mut PgConnection,
    auth: &AuthContext,
    student_id: Uuid,
) -> Result<Uuid, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query_scalar::<_, Option<Uuid>>(
        "SELECT person_id FROM m_students.mod_students
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(conn)
    .await?
    .flatten()
    .ok_or_else(|| {
        AppError::not_found(
            "STUDENT_NOT_FOUND",
            "Siswa tidak ditemukan pada ruang kerja ini.",
        )
    })
}

/// The guardian on file by id or NIK, or a new person. Persons belong to one Foundation or one
/// standalone institution, and a foreign key does not check that.
async fn guardian_person(
    conn: &mut PgConnection,
    auth: &AuthContext,
    req: &CreateGuardianRequest,
    gender: Option<&str>,
) -> Result<Uuid, AppError> {
    const OWNED: &str = "deleted_at IS NULL AND ((owner_foundation_id IS NOT NULL AND owner_foundation_id = $2) \
         OR (owner_institution_id IS NOT NULL AND owner_institution_id = $3))";
    if let Some(id) = req.guardian_person_id {
        let known: bool = sqlx::query_scalar(&format!(
            "SELECT EXISTS (SELECT 1 FROM core_persons WHERE id = $1 AND {OWNED})"
        ))
        .bind(id)
        .bind(auth.foundation_id)
        .bind(auth.institution_id)
        .fetch_one(conn)
        .await?;
        return known.then_some(id).ok_or_else(|| {
            invalid(
                "GUARDIAN_PERSON_NOT_FOUND",
                "guardian_person_id",
                "Orang ini tidak ditemukan pada ruang kerja ini.",
            )
        });
    }
    let nik = req.nik.as_deref().map(str::trim).unwrap_or_default();
    if nik.len() != 16 || !nik.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(AppError::validation(
            "INVALID_NIK",
            Some("BR-STU-01"),
            "Isi NIK orang tua atau wali, 16 digit angka.",
            vec![FieldError {
                field: "nik".to_string(),
                issue: "NIK harus 16 digit angka.".to_string(),
            }],
        ));
    }
    let registered: Option<Uuid> = sqlx::query_scalar(&format!(
        "SELECT id FROM core_persons WHERE nik = $1 AND {OWNED} LIMIT 1"
    ))
    .bind(nik)
    .bind(auth.foundation_id)
    .bind(auth.institution_id)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(id) = registered {
        return Ok(id);
    }
    let full_name = optional_text(req.full_name.as_deref(), "full_name", 200)?;
    let mut missing = Vec::new();
    if full_name.is_none() {
        missing.push(("full_name", "Nama wajib diisi."));
    }
    if req.birth_date.is_none() {
        missing.push(("birth_date", "Tanggal lahir wajib diisi."));
    }
    if !missing.is_empty() {
        return Err(AppError::validation(
            "GUARDIAN_DATA_INCOMPLETE",
            None,
            "NIK ini belum terdaftar. Lengkapi nama dan tanggal lahirnya.",
            missing
                .into_iter()
                .map(|(field, issue)| FieldError {
                    field: field.to_string(),
                    issue: issue.to_string(),
                })
                .collect(),
        ));
    }
    Ok(
        sqlx::query_scalar("SELECT edutren_ensure_person($1, $2, $3, $4, $5, $6, '', $7)")
            .bind(Uuid::now_v7())
            .bind(auth.foundation_id)
            .bind(auth.institution_id)
            .bind(nik)
            .bind(full_name)
            .bind(req.birth_date)
            .bind(gender.unwrap_or_default())
            .fetch_one(conn)
            .await?,
    )
}

/// A pupil has one father, one mother, and one main contact.
async fn ensure_relation_free(
    conn: &mut PgConnection,
    student: Uuid,
    relation: &str,
    except: Option<Uuid>,
) -> Result<(), AppError> {
    if relation == "WALI" {
        return Ok(());
    }
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM core_guardianships
         WHERE student_person_id = $1 AND relation = $2 AND ($3::uuid IS NULL OR id <> $3))",
    )
    .bind(student)
    .bind(relation)
    .bind(except)
    .fetch_one(conn)
    .await?;
    if taken {
        return Err(AppError::conflict(
            "GUARDIAN_RELATION_TAKEN",
            None,
            "Siswa ini sudah punya data ayah atau ibu tersebut. Ubah data yang ada, atau pilih hubungan Wali.",
        ));
    }
    Ok(())
}

async fn make_primary(conn: &mut PgConnection, student: Uuid, id: Uuid) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE core_guardianships SET is_primary = FALSE, updated_at = NOW()
         WHERE student_person_id = $1 AND is_primary AND id <> $2",
    )
    .bind(student)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    sqlx::query("UPDATE core_guardianships SET is_primary = TRUE WHERE id = $1")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

/// Oldest bond becomes the main contact when none is left.
async fn keep_one_primary(conn: &mut PgConnection, student: Uuid) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE core_guardianships SET is_primary = TRUE, updated_at = NOW()
         WHERE id = (SELECT id FROM core_guardianships WHERE student_person_id = $1
                     ORDER BY created_at, id LIMIT 1)
           AND NOT EXISTS (SELECT 1 FROM core_guardianships
                           WHERE student_person_id = $1 AND is_primary)",
    )
    .bind(student)
    .execute(conn)
    .await?;
    Ok(())
}

/// The pupil's own profile repeats the parents' names for DAPODIK/EMIS.
async fn sync_parent_names(conn: &mut PgConnection, student: Uuid) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE core_persons c SET
            father_name = COALESCE((SELECT p.full_name FROM core_guardianships g
                JOIN core_persons p ON p.id = g.guardian_person_id
                WHERE g.student_person_id = c.id AND g.relation = 'AYAH' LIMIT 1), father_name),
            mother_name = COALESCE((SELECT p.full_name FROM core_guardianships g
                JOIN core_persons p ON p.id = g.guardian_person_id
                WHERE g.student_person_id = c.id AND g.relation = 'IBU' LIMIT 1), mother_name),
            updated_at = NOW()
         WHERE c.id = $1",
    )
    .bind(student)
    .execute(conn)
    .await?;
    Ok(())
}

async fn audit(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    action: &'static str,
    id: Uuid,
    before: Option<&GuardianRow>,
    after: Option<&GuardianRow>,
) -> Result<(), AppError> {
    // NIK and address stay out of the trail; the person row holds them.
    let state = |row: &GuardianRow| {
        serde_json::json!({
            "student_id": row.student_id,
            "guardian_person_id": row.guardian_person_id,
            "relation": row.relation,
            "is_primary": row.is_primary,
            "full_name": row.full_name,
        })
    };
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_guardianships",
            entity_id: id,
            action,
            before_state: before.map(state),
            after_state: after.map(state),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateGuardianRequest>,
) -> Result<Json<ApiResponse<GuardianRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let relation = relation_of(&req.relation)?;
    let gender = gender_of(&relation, req.gender.as_deref())?;
    let phone = optional_text(req.phone.as_deref(), "phone", 25)?;
    let email = email_of(req.email.as_deref())?;
    let occupation = optional_text(req.occupation.as_deref(), "occupation", 120)?;
    let address = optional_text(req.address_line.as_deref(), "address_line", 500)?;

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let student = student_person(&mut tx, &auth, req.student_id).await?;
    let person = guardian_person(&mut tx, &auth, &req, gender.as_deref()).await?;
    if person == student {
        return Err(invalid(
            "GUARDIAN_IS_STUDENT",
            "nik",
            "NIK ini milik siswa itu sendiri.",
        ));
    }
    ensure_relation_free(&mut tx, student, &relation, None).await?;
    // Contacts already on file (e.g. from a sibling) stay unless new ones are typed.
    sqlx::query(
        "UPDATE core_persons SET phone = COALESCE($2, phone), email = COALESCE($3, email),
            occupation = COALESCE($4, occupation), address_line = COALESCE($5, address_line),
            gender = COALESCE(gender, $6), updated_at = NOW()
         WHERE id = $1",
    )
    .bind(person)
    .bind(phone)
    .bind(email)
    .bind(occupation)
    .bind(address)
    .bind(gender)
    .execute(&mut *tx)
    .await?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        "INSERT INTO core_guardianships (id, guardian_person_id, student_person_id, relation)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (guardian_person_id, student_person_id) DO NOTHING",
    )
    .bind(id)
    .bind(person)
    .bind(student)
    .bind(&relation)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "GUARDIAN_ALREADY_LINKED",
            None,
            "Orang ini sudah tertaut ke siswa tersebut.",
        ));
    }
    if req.is_primary == Some(true) {
        make_primary(&mut tx, student, id).await?;
    }
    keep_one_primary(&mut tx, student).await?;
    sync_parent_names(&mut tx, student).await?;
    let row = find(&mut tx, &auth, id).await?;
    audit(&mut tx, &auth, "CREATED", id, None, Some(&row)).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn update(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateGuardianRequest>,
) -> Result<Json<ApiResponse<GuardianRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = find(&mut tx, &auth, id).await?;
    let student = student_person(&mut tx, &auth, before.student_id).await?;
    let relation = match req.relation.as_deref() {
        Some(value) => relation_of(value)?,
        None => before.relation.clone(),
    };
    ensure_relation_free(&mut tx, student, &relation, Some(id)).await?;
    let full_name = match req.full_name.as_deref() {
        Some(value) => optional_text(Some(value), "full_name", 200)?
            .ok_or_else(|| invalid("NAME_REQUIRED", "full_name", "Nama wajib diisi."))?,
        None => before.full_name.clone(),
    };
    let birth_date = req.birth_date.unwrap_or(before.birth_date);
    let asked_gender = match &req.gender {
        Some(value) => value.as_deref(),
        None => before.gender.as_deref(),
    };
    let gender = gender_of(&relation, asked_gender)?;
    let phone = match &req.phone {
        Some(value) => optional_text(value.as_deref(), "phone", 25)?,
        None => before.phone.clone(),
    };
    let email = match &req.email {
        Some(value) => email_of(value.as_deref())?,
        None => before.email.clone(),
    };
    let occupation = match &req.occupation {
        Some(value) => optional_text(value.as_deref(), "occupation", 120)?,
        None => before.occupation.clone(),
    };
    let address = match &req.address_line {
        Some(value) => optional_text(value.as_deref(), "address_line", 500)?,
        None => before.address_line.clone(),
    };
    if full_name != before.full_name || birth_date != before.birth_date {
        // The employee or pupil record owns the identity and would overwrite it.
        let elsewhere: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM core_person_roles
             WHERE person_id = $1 AND role IN ('EMPLOYEE', 'STUDENT'))",
        )
        .bind(before.guardian_person_id)
        .fetch_one(&mut *tx)
        .await?;
        if elsewhere {
            return Err(AppError::conflict(
                "GUARDIAN_IDENTITY_OWNED_ELSEWHERE",
                None,
                "Orang ini juga tercatat sebagai pegawai atau peserta didik. Ubah nama dan tanggal lahirnya di data tersebut.",
            ));
        }
    }
    sqlx::query(
        "UPDATE core_persons SET full_name = $2, birth_date = $3, gender = $4, phone = $5,
            email = $6, occupation = $7, address_line = $8, updated_at = NOW()
         WHERE id = $1",
    )
    .bind(before.guardian_person_id)
    .bind(full_name)
    .bind(birth_date)
    .bind(gender)
    .bind(phone)
    .bind(email)
    .bind(occupation)
    .bind(address)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE core_guardianships SET relation = $2, updated_at = NOW() WHERE id = $1")
        .bind(id)
        .bind(&relation)
        .execute(&mut *tx)
        .await?;
    if req.is_primary == Some(true) {
        make_primary(&mut tx, student, id).await?;
    }
    sync_parent_names(&mut tx, student).await?;
    let row = find(&mut tx, &auth, id).await?;
    audit(&mut tx, &auth, "UPDATED", id, Some(&before), Some(&row)).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Removes the bond; the person stays on file for siblings and earlier records.
pub async fn remove(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = find(&mut tx, &auth, id).await?;
    let student = student_person(&mut tx, &auth, before.student_id).await?;
    sqlx::query("DELETE FROM core_guardianships WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    keep_one_primary(&mut tx, student).await?;
    audit(&mut tx, &auth, "DELETED", id, Some(&before), None).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "id": id, "deleted": true }),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parents_have_a_fixed_gender() {
        assert_eq!(gender_of("AYAH", Some("P")).unwrap().as_deref(), Some("L"));
        assert_eq!(gender_of("IBU", None).unwrap().as_deref(), Some("P"));
        assert_eq!(gender_of("WALI", None).unwrap(), None);
        assert!(gender_of("WALI", Some("X")).is_err());
    }

    #[test]
    fn only_known_relations() {
        assert_eq!(relation_of(" ibu ").unwrap(), "IBU");
        assert!(relation_of("PAMAN").is_err());
    }
}
