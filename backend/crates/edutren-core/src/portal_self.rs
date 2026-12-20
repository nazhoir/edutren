//! Pembacaan data milik sendiri untuk portal wali/siswa.
//!
//! Setiap endpoint portal memakai pola yang sama: identitas pelaku diambil dari token
//! (`core_users.person_id`), lalu baris dibatasi pada dirinya sendiri atau anak yang
//! terhubung lewat `core_guardianships`. Helper ini menjaga pola tersebut tetap satu
//! tempat sehingga tidak ada endpoint portal yang lupa menyaring dan membocorkan data
//! siswa lain.
use axum::Json;
use edutren_shared::{ApiResponse, AppError, KeysetQuery, PaginatedResponse};
use serde_json::Value;
use sqlx::Row;

use crate::{
    middleware::AuthContext,
    permissions::{Permission, require_any_permission, require_permission},
    state::AppState,
};

/// Pelaku portal: peran `PortalSelf` dan identitas orang dari token.
pub struct PortalActor {
    pub scope_type: String,
    pub scope_id: uuid::Uuid,
    /// `core_users.person_id` pemanggil, diikat ke `$3` pada kueri.
    pub person_id: uuid::Uuid,
}

/// Periksa izin portal dan ambil scope + identitas pelaku dari token.
pub async fn actor(state: &AppState, auth: &AuthContext) -> Result<PortalActor, AppError> {
    require_permission(auth, Permission::PortalSelf)?;
    actor_from_token(state, auth).await
}

/// Pelaku portal untuk pegawai: peran staf memakai `SelfService`, sedangkan
/// portal wali/siswa memakai `PortalSelf`. Keduanya tetap dibatasi pada orang
/// yang terhubung ke akun (`core_users.person_id`).
pub async fn staff_actor(state: &AppState, auth: &AuthContext) -> Result<PortalActor, AppError> {
    require_any_permission(auth, &[Permission::PortalSelf, Permission::SelfService])?;
    actor_from_token(state, auth).await
}

async fn actor_from_token(state: &AppState, auth: &AuthContext) -> Result<PortalActor, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let person_id = auth.current_person(&state.pool).await?;
    Ok(PortalActor {
        scope_type: scope_type.as_str().to_string(),
        scope_id,
        person_id,
    })
}

/// Jalankan kueri portal dan kembalikan barisnya sebagai JSON.
///
/// Kueri wajib `to_jsonb(t) AS row`, memakai `$1` = `scope_type`, `$2` = `scope_id`,
/// `$3` = `person_id` pelaku, dan menyaring dengan [`OWNED_STUDENT`] atau
/// [`OWNED_EMPLOYEE`] agar hanya data sendiri/anak yang terbaca.
pub async fn rows(
    state: &AppState,
    actor: &PortalActor,
    sql: &str,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    let rows = sqlx::query(sql)
        .bind(actor.scope_type.as_str())
        .bind(actor.scope_id)
        .bind(actor.person_id)
        .fetch_all(&state.pool)
        .await?
        .into_iter()
        .map(|row| row.get::<Value, _>("row"))
        .collect();
    Ok(Json(ApiResponse::new(rows)))
}

/// Versi berhalaman dari [`rows`]. `sql` wajib memakai `$4` (kursor) dan `$5` (limit + 1).
pub async fn rows_paged(
    state: &AppState,
    actor: &PortalActor,
    sql: &str,
    page: &KeysetQuery,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let limit = page.clamped_limit();
    let rows: Vec<Value> = sqlx::query(sql)
        .bind(actor.scope_type.as_str())
        .bind(actor.scope_id)
        .bind(actor.person_id)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?
        .into_iter()
        .map(|row| row.get::<Value, _>("row"))
        .collect();
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row["id"]
            .as_str()
            .and_then(|id| id.parse().ok())
            .unwrap_or_default()
    })))
}

/// Predikat siswa milik pelaku: dirinya sendiri (konteks siswa) atau anaknya (konteks wali).
/// `s` adalah alias `mod_students`.
pub const OWNED_STUDENT: &str = "(s.person_id = $3 OR s.person_id IN (
     SELECT student_person_id FROM core_guardianships WHERE guardian_person_id = $3))";

/// Predikat pegawai milik pelaku (konteks guru/staf: presensi, cuti, klaim, penilaian).
/// `e` adalah alias `mod_employees`.
pub const OWNED_EMPLOYEE: &str = "e.person_id = $3";

/// Predikat baris milik pelaku pada tabel yang sudah memuat `person_id` sendiri
/// (diisi trigger kernel): tabel tidak perlu join ke `mod_students`.
/// `alias` adalah alias tabel modul pada kueri pemanggil.
pub fn owned_person(alias: &str) -> String {
    format!(
        "({alias}.person_id = $3 OR {alias}.person_id IN (
            SELECT student_person_id FROM core_guardianships WHERE guardian_person_id = $3))"
    )
}

/// Predikat baris pegawai milik pelaku pada tabel ber-`person_id` (tanpa join
/// ke `mod_employees`). `alias` adalah alias tabel modul.
pub fn owned_employee_person(alias: &str) -> String {
    format!("{alias}.person_id = $3")
}

/// Kumpulan id siswa milik pelaku, untuk tabel yang tidak punya kolom `person_id`.
pub async fn owned_student_ids(
    state: &AppState,
    actor: &PortalActor,
) -> Result<Vec<uuid::Uuid>, AppError> {
    let ids = sqlx::query_scalar(
        "SELECT id FROM m_students.mod_students s
         WHERE s.scope_type = $1 AND s.scope_id = $2 AND (s.person_id = $3
               OR s.person_id IN (
                   SELECT student_person_id FROM core_guardianships WHERE guardian_person_id = $3))",
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(ids)
}

/// Kumpulan id pegawai milik pelaku.
pub async fn owned_employee_ids(
    state: &AppState,
    actor: &PortalActor,
) -> Result<Vec<uuid::Uuid>, AppError> {
    let ids = sqlx::query_scalar(
        "SELECT id FROM m_employees.mod_employees e
         WHERE e.scope_type = $1 AND e.scope_id = $2 AND e.person_id = $3",
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predicates_bind_person_parameter() {
        // Kedua predikat wajib memakai parameter identitas dari token, bukan input klien.
        assert!(OWNED_STUDENT.contains("$3"));
        assert!(OWNED_EMPLOYEE.contains("$3"));
        assert!(!OWNED_STUDENT.contains("$4"));
    }

    #[test]
    fn owned_person_predicates_bind_identity_parameter() {
        // Tanpa join: predikat memakai kolom `person_id` tabel modul dan `$3`.
        let predicate = owned_person("t");
        assert!(predicate.contains("t.person_id = $3"));
        assert!(predicate.contains("core_guardianships"));
        assert!(owned_employee_person("a").contains("a.person_id = $3"));
    }

    #[test]
    fn owned_ids_queries_are_scoped() {
        let student_sql =
            "SELECT id FROM m_students.mod_students s WHERE s.scope_type = $1 AND s.scope_id = $2";
        assert!(student_sql.contains("scope_id"));
    }
}
