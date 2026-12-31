//! Who is in which class.
//!
//! `edu_study_group_memberships` is the only record. `mod_students.study_group_id` and `grade`
//! follow it through the trigger `edutren_sync_student_grade`, so the student form and the
//! class page write through the same rules here.
use edutren_shared::AppError;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{people, registry::ScopeType};

/// A class. Before writing, [`lock`] it once, then add students in ascending id order, so two
/// people filling classes at the same time do not wait for each other.
#[derive(Debug, sqlx::FromRow)]
pub struct Class {
    pub id: Uuid,
    pub name: String,
    pub period_id: Uuid,
    /// Home class: a student has at most one per semester.
    pub homeroom: bool,
    pub quota: i32,
}

pub async fn lock(
    tx: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    class_id: Uuid,
) -> Result<Class, AppError> {
    load(tx, scope_type, scope_id, class_id, "FOR UPDATE").await
}

pub async fn find(
    tx: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    class_id: Uuid,
) -> Result<Class, AppError> {
    load(tx, scope_type, scope_id, class_id, "").await
}

async fn load(
    tx: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    class_id: Uuid,
    lock: &'static str,
) -> Result<Class, AppError> {
    sqlx::query_as(&format!(
        "SELECT id, name, period_id, group_type = 'PRIMARY_HOMEROOM' AS homeroom, quota
         FROM m_academic.edu_study_groups
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 {lock}"
    ))
    .bind(class_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(tx)
    .await?
    .ok_or_else(|| AppError::not_found("ACADEMIC_GROUP_NOT_FOUND", "Rombel tidak ditemukan."))
}

/// Add one student. `moving` takes them out of their home class of the same semester first.
pub async fn join(
    tx: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    class: &Class,
    student_id: Uuid,
    moving: bool,
) -> Result<(), AppError> {
    // One home class per semester has to hold when two people place the same student.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(student_id.to_string())
        .execute(&mut *tx)
        .await?;
    if !people::student_in_scope(&mut *tx, scope_type, scope_id, student_id).await? {
        return Err(AppError::not_found(
            "ACADEMIC_STUDENT_NOT_FOUND",
            "Siswa tidak ditemukan pada ruang kerja ini.",
        ));
    }
    if class.homeroom && moving {
        sqlx::query(
            "DELETE FROM m_academic.edu_study_group_memberships
             WHERE student_id = $1 AND primary_period_id = $2 AND study_group_id <> $3
               AND scope_type = $4 AND scope_id = $5",
        )
        .bind(student_id)
        .bind(class.period_id)
        .bind(class.id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    }
    let (members, already_here, taken): (i64, bool, bool) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM m_academic.edu_study_group_memberships
                 WHERE study_group_id = $1),
                EXISTS (SELECT 1 FROM m_academic.edu_study_group_memberships
                        WHERE study_group_id = $1 AND student_id = $2),
                EXISTS (SELECT 1 FROM m_academic.edu_study_group_memberships
                        WHERE student_id = $2 AND primary_period_id = $3 AND $4)",
    )
    .bind(class.id)
    .bind(student_id)
    .bind(class.period_id)
    .bind(class.homeroom)
    .fetch_one(&mut *tx)
    .await?;
    if already_here {
        return Err(AppError::conflict(
            "ACADEMIC_MEMBER_DUPLICATE",
            Some("FR-EDU-04"),
            "Siswa sudah terdaftar di rombel ini.",
        ));
    }
    if taken {
        // Named, because one save can place a whole class.
        let name = people::student_labels(&mut *tx, scope_type, scope_id, &[student_id])
            .await?
            .pop()
            .map_or_else(|| "Siswa".to_string(), |(_, name, _)| name);
        return Err(AppError::conflict(
            "ACADEMIC_HOMEROOM_TAKEN",
            Some("FR-EDU-04"),
            format!("{name} sudah memiliki rombel induk pada semester ini."),
        ));
    }
    if members >= i64::from(class.quota) {
        return Err(AppError::conflict(
            "ACADEMIC_GROUP_QUOTA_FULL",
            Some("FR-EDU-04"),
            format!(
                "{} sudah penuh ({} siswa). Naikkan kuota rombel atau pilih rombel lain.",
                class.name, class.quota
            ),
        ));
    }
    sqlx::query(
        "INSERT INTO m_academic.edu_study_group_memberships
            (id, scope_type, scope_id, study_group_id, student_id, primary_period_id)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(class.id)
    .bind(student_id)
    .bind(class.homeroom.then_some(class.period_id))
    .execute(tx)
    .await?;
    Ok(())
}

/// Remove students from a class; returns how many were in it.
pub async fn leave(
    tx: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    class_id: Uuid,
    student_ids: &[Uuid],
) -> Result<u64, AppError> {
    Ok(sqlx::query(
        "DELETE FROM m_academic.edu_study_group_memberships
         WHERE study_group_id = $1 AND student_id = ANY($2) AND scope_type = $3 AND scope_id = $4",
    )
    .bind(class_id)
    .bind(student_ids)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(tx)
    .await?
    .rows_affected())
}

/// Set the class chosen on the student form; `None` takes the student out of `current`.
pub async fn set_home_class(
    tx: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    student_id: Uuid,
    current: Option<Uuid>,
    chosen: Option<Uuid>,
) -> Result<(), AppError> {
    if current == chosen {
        return Ok(());
    }
    let Some(class_id) = chosen else {
        if let Some(current) = current {
            leave(tx, scope_type, scope_id, current, &[student_id]).await?;
        }
        return Ok(());
    };
    let class = lock(tx, scope_type, scope_id, class_id).await?;
    if !class.homeroom {
        return Err(AppError::validation(
            "STUDENT_CLASS_NOT_HOMEROOM",
            Some("FR-EDU-04"),
            "Pilih rombel induk. Kelas peminatan diatur dari halaman rombelnya.",
            vec![edutren_shared::FieldError {
                field: "study_group_id".to_string(),
                issue: "Bukan rombel induk.".to_string(),
            }],
        ));
    }
    join(tx, scope_type, scope_id, &class, student_id, true).await
}

/// Home class of every student in one semester, for lists that show who sits where.
pub async fn homes(
    conn: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    period_id: Uuid,
) -> Result<Vec<(Uuid, String)>, AppError> {
    Ok(sqlx::query_as(
        "SELECT m.student_id, g.name
         FROM m_academic.edu_study_group_memberships m
         JOIN m_academic.edu_study_groups g ON g.id = m.study_group_id
         WHERE m.scope_type = $1 AND m.scope_id = $2 AND m.primary_period_id = $3",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(period_id)
    .fetch_all(conn)
    .await?)
}
