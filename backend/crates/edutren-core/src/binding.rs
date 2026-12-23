//! User ↔ person binding.
//!
//! The actor identity on self-service endpoints always comes from the token
//! (`AuthContext::user_id` → `core_users.person_id`), never from the body. The helpers here
//! check whether the person named in the body really belongs to the caller.

use edutren_shared::AppError;
use sqlx::PgPool;
use uuid::Uuid;

use crate::middleware::AuthContext;

/// Two person ids are only considered the same when both are set.
pub fn same_person(actor: Option<Uuid>, target: Option<Uuid>) -> bool {
    actor.is_some() && actor == target
}

impl AuthContext {
    async fn linked_person(&self, pool: &PgPool) -> Result<Option<Uuid>, AppError> {
        Ok(
            sqlx::query_scalar("SELECT person_id FROM core_users WHERE id = $1")
                .bind(self.user_id)
                .fetch_optional(pool)
                .await?
                .flatten(),
        )
    }

    /// The caller's `core_users.person_id`; `PERSON_NOT_LINKED` when not bound yet.
    pub async fn current_person(&self, pool: &PgPool) -> Result<Uuid, AppError> {
        self.linked_person(pool).await?.ok_or_else(|| {
            AppError::forbidden(
                "PERSON_NOT_LINKED",
                None,
                "Akun belum terhubung ke data orang; hubungi admin lembaga.",
            )
        })
    }

    /// Whether `employee_id` (in the active workspace) is the caller's own employee record.
    pub async fn owns_employee(&self, pool: &PgPool, employee_id: Uuid) -> Result<bool, AppError> {
        let (scope_type, scope_id) = self.active_module_scope()?;
        let target: Option<Option<Uuid>> = sqlx::query_scalar(
            "SELECT person_id FROM m_employees.mod_employees
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(employee_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(pool)
        .await?;
        Ok(same_person(
            self.linked_person(pool).await?,
            target.flatten(),
        ))
    }

    /// The caller's own employee record in the active workspace. A form may leave the employee
    /// out; when `asked` names one it must be the caller's (`NOT_YOUR_RECORD`).
    pub async fn own_employee(&self, pool: &PgPool, asked: Option<Uuid>) -> Result<Uuid, AppError> {
        if let Some(employee_id) = asked {
            return if self.owns_employee(pool, employee_id).await? {
                Ok(employee_id)
            } else {
                Err(AppError::forbidden(
                    "NOT_YOUR_RECORD",
                    None,
                    "Pengajuan hanya untuk pegawai milik akun ini.",
                ))
            };
        }
        let (scope_type, scope_id) = self.active_module_scope()?;
        sqlx::query_scalar(
            "SELECT id FROM m_employees.mod_employees
             WHERE person_id = $1 AND scope_type = $2 AND scope_id = $3
             ORDER BY id LIMIT 1",
        )
        .bind(self.current_person(pool).await?)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| {
            AppError::forbidden(
                "EMPLOYEE_NOT_LINKED",
                None,
                "Akun ini belum terhubung ke data pegawai di lembaga ini. Hubungi admin lembaga.",
            )
        })
    }

    /// The caller's employee record in the active workspace, when the account has one.
    pub async fn linked_employee(&self, pool: &PgPool) -> Result<Option<Uuid>, AppError> {
        let (scope_type, scope_id) = self.active_module_scope()?;
        Ok(sqlx::query_scalar(
            "SELECT e.id FROM m_employees.mod_employees e
             JOIN core_users u ON u.person_id = e.person_id
             WHERE u.id = $1 AND e.scope_type = $2 AND e.scope_id = $3
             ORDER BY e.id LIMIT 1",
        )
        .bind(self.user_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(pool)
        .await?)
    }

    /// Whether student `student_id` is a child of the calling guardian.
    pub async fn guardian_of(&self, pool: &PgPool, student_id: Uuid) -> Result<bool, AppError> {
        let (scope_type, scope_id) = self.active_module_scope()?;
        let target: Option<Option<Uuid>> = sqlx::query_scalar(
            "SELECT person_id FROM m_students.mod_students
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(student_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(pool)
        .await?;
        let (Some(guardian), Some(student)) = (self.linked_person(pool).await?, target.flatten())
        else {
            return Ok(false);
        };
        let linked: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM core_guardianships
             WHERE guardian_person_id = $1 AND student_person_id = $2",
        )
        .bind(guardian)
        .bind(student)
        .fetch_optional(pool)
        .await?;
        Ok(linked.is_some())
    }

    /// The caller's `mod_students.id` in the active workspace, from the token only.
    /// `STUDENT_NOT_LINKED` when the account is not linked to any student record.
    pub async fn current_student(&self, pool: &PgPool) -> Result<Uuid, AppError> {
        let (scope_type, scope_id) = self.active_module_scope()?;
        let person = self.current_person(pool).await?;
        let student: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM m_students.mod_students
             WHERE person_id = $1 AND scope_type = $2 AND scope_id = $3
             LIMIT 1",
        )
        .bind(person)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(pool)
        .await?;
        student.ok_or_else(|| {
            AppError::forbidden(
                "STUDENT_NOT_LINKED",
                None,
                "Akun ini bukan siswa pada ruang kerja aktif.",
            )
        })
    }

    /// The caller's `mod_employees.id` in the active workspace, if any.
    pub async fn current_employee(&self, pool: &PgPool) -> Result<Option<Uuid>, AppError> {
        let (scope_type, scope_id) = self.active_module_scope()?;
        let Some(person) = self.linked_person(pool).await? else {
            return Ok(None);
        };
        Ok(sqlx::query_scalar(
            "SELECT id FROM m_employees.mod_employees
             WHERE person_id = $1 AND scope_type = $2 AND scope_id = $3
             LIMIT 1",
        )
        .bind(person)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(pool)
        .await?)
    }

    /// Student self-service action: `student_id` in the body must belong to the caller.
    pub async fn require_self_student(
        &self,
        pool: &PgPool,
        student_id: Uuid,
    ) -> Result<(), AppError> {
        let (scope_type, scope_id) = self.active_module_scope()?;
        let target: Option<Option<Uuid>> = sqlx::query_scalar(
            "SELECT person_id FROM m_students.mod_students
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(student_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(pool)
        .await?;
        let target = target.ok_or_else(|| {
            AppError::not_found(
                "STUDENT_NOT_FOUND",
                "Siswa tidak ditemukan pada ruang kerja ini.",
            )
        })?;
        if same_person(self.linked_person(pool).await?, target) {
            return Ok(());
        }
        Err(AppError::forbidden(
            "NOT_YOUR_RECORD",
            None,
            "Siswa pada permintaan bukan milik akun ini.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlinked_user_never_matches() {
        let a = Uuid::now_v7();
        assert!(same_person(Some(a), Some(a)));
        assert!(!same_person(None, Some(a)));
        assert!(!same_person(None, None));
        assert!(!same_person(Some(a), Some(Uuid::now_v7())));
    }
}
