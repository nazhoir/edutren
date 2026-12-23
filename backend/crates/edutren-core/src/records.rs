//! Rows that a module's own staff add, change, and delete.
//!
//! The generic path (`/api/v1/rows`) is for managers. Tables filled by teachers, counselors,
//! boarding staff, or shop staff have endpoints in their module, with that module's permission
//! and rules. This is what those endpoints share: the workspace of the token, "Akses fitur",
//! database errors turned into messages, and the audit log.
use std::collections::HashMap;

use axum::Json;
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, ListQuery, PaginatedResponse,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

use crate::{
    db::begin_tenant_tx,
    generic_crud::{
        enforce_feature_override, map_db_error, plain_identifier, qualified_table, scoped_page,
    },
    middleware::AuthContext,
    rbac::FeatureAction,
    state::AppState,
    write_audit::is_bodyless,
};

/// A table with `scope_type`/`scope_id` columns that its module writes through its own endpoints.
///
/// The endpoint checks the permission and the values first. Column names come from the fields of
/// the struct it hands over, never from the client.
#[derive(Debug, Clone, Copy)]
pub struct Records {
    /// Module whose schema holds the table (`m_<module>`).
    pub module: &'static str,
    pub table: &'static str,
    /// The table has an `updated_at` column.
    pub stamped: bool,
    /// What to say when a unique index refuses the row; empty when the table has none.
    pub duplicate: &'static str,
}

impl Records {
    /// One page of rows; `only` narrows it to rows that point at these records.
    pub async fn list(
        &self,
        state: &AppState,
        auth: &AuthContext,
        query: &ListQuery,
        only: &[(&'static str, Option<Uuid>)],
    ) -> Result<Json<PaginatedResponse<Value>>, AppError> {
        self.allow(state, auth, FeatureAction::View).await?;
        let only: Vec<(&'static str, Uuid)> = only
            .iter()
            .filter_map(|(column, id)| id.map(|id| (*column, id)))
            .collect();
        scoped_page(state, auth, self.module, self.table, query, &only)
            .await
            .map(Json)
    }

    pub async fn show(
        &self,
        state: &AppState,
        auth: &AuthContext,
        id: Uuid,
    ) -> Result<Json<ApiResponse<Value>>, AppError> {
        self.allow(state, auth, FeatureAction::View).await?;
        let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
        let row = self.read(&mut tx, auth, id, "").await?;
        tx.commit().await?;
        Ok(Json(ApiResponse::new(row)))
    }

    /// Start a write that "Akses fitur" allows for the caller's role.
    pub async fn begin<'a>(
        &self,
        state: &'a AppState,
        auth: &AuthContext,
        action: FeatureAction,
    ) -> Result<Transaction<'a, Postgres>, AppError> {
        self.allow(state, auth, action).await?;
        begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await
    }

    /// Start one save that adds, changes, or removes many rows at once.
    pub async fn begin_sheet<'a>(
        &self,
        state: &'a AppState,
        auth: &AuthContext,
        sets: bool,
        removes: bool,
    ) -> Result<Transaction<'a, Postgres>, AppError> {
        if sets {
            self.allow(state, auth, FeatureAction::Create).await?;
            self.allow(state, auth, FeatureAction::Edit).await?;
        }
        if removes {
            self.allow(state, auth, FeatureAction::Delete).await?;
        }
        begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await
    }

    fn write_error(&self, error: &sqlx::Error, values: &Map<String, Value>) -> AppError {
        match error {
            sqlx::Error::Database(db)
                if db.code().as_deref() == Some("23505") && !self.duplicate.is_empty() =>
            {
                AppError::conflict("DUPLICATE_VALUE", None, self.duplicate)
            }
            _ => map_db_error(error, values),
        }
    }

    async fn allow(
        &self,
        state: &AppState,
        auth: &AuthContext,
        action: FeatureAction,
    ) -> Result<(), AppError> {
        enforce_feature_override(state, auth, self.module, self.table, action).await
    }

    /// The row as it is now, held until the transaction ends.
    pub async fn lock(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
        id: Uuid,
    ) -> Result<Value, AppError> {
        self.read(tx, auth, id, "FOR UPDATE").await
    }

    async fn read(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
        id: Uuid,
        held: &str,
    ) -> Result<Value, AppError> {
        let (scope_type, scope_id) = auth.active_module_scope()?;
        let sql = format!(
            "SELECT to_jsonb(t) AS row FROM {} t
             WHERE t.id = $1 AND t.scope_type = $2 AND t.scope_id = $3 {held}",
            qualified_table(self.module, self.table)
        );
        sqlx::query(&sql)
            .bind(id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .fetch_optional(&mut **tx)
            .await?
            .map(|row| row.get("row"))
            .ok_or_else(|| {
                AppError::not_found(
                    "ROW_NOT_FOUND",
                    "Data tidak ditemukan pada ruang kerja ini.",
                )
            })
    }

    pub async fn insert(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
        values: &impl Serialize,
    ) -> Result<Value, AppError> {
        let (scope_type, scope_id) = auth.active_module_scope()?;
        let values = columns(values)?;
        let table = qualified_table(self.module, self.table);
        let names: Vec<&str> = values.keys().map(String::as_str).collect();
        let sql = format!(
            "INSERT INTO {table} AS t (id, scope_type, scope_id, {})
             SELECT $1, $2, $3, {} FROM jsonb_populate_record(NULL::{table}, $4) v
             RETURNING to_jsonb(t) AS row",
            names.join(", "),
            names
                .iter()
                .map(|name| format!("v.{name}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let id = Uuid::now_v7();
        let after: Value = sqlx::query(&sql)
            .bind(id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .bind(Value::Object(values.clone()))
            .fetch_one(&mut **tx)
            .await
            .map_err(|error| self.write_error(&error, &values))?
            .get("row");
        self.audit(tx, auth, "CREATED", None, Some(&after)).await?;
        Ok(after)
    }

    /// Change a row that [`Self::lock`] returned.
    pub async fn update(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
        before: &Value,
        values: &impl Serialize,
    ) -> Result<Value, AppError> {
        let (scope_type, scope_id) = auth.active_module_scope()?;
        let values = columns(values)?;
        let table = qualified_table(self.module, self.table);
        let mut changes: Vec<String> = values
            .keys()
            .map(|name| format!("{name} = v.{name}"))
            .collect();
        if self.stamped {
            changes.push("updated_at = NOW()".to_string());
        }
        let sql = format!(
            "UPDATE {table} t SET {} FROM jsonb_populate_record(NULL::{table}, $4) v
             WHERE t.id = $1 AND t.scope_type = $2 AND t.scope_id = $3
             RETURNING to_jsonb(t) AS row",
            changes.join(", ")
        );
        let after: Value = sqlx::query(&sql)
            .bind(id_of(before))
            .bind(scope_type.as_str())
            .bind(scope_id)
            .bind(Value::Object(values.clone()))
            .fetch_one(&mut **tx)
            .await
            .map_err(|error| self.write_error(&error, &values))?
            .get("row");
        self.audit(tx, auth, "UPDATED", Some(before), Some(&after))
            .await?;
        Ok(after)
    }

    /// Delete a row that [`Self::lock`] returned.
    pub async fn delete(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
        before: &Value,
    ) -> Result<(), AppError> {
        let (scope_type, scope_id) = auth.active_module_scope()?;
        let deleted = sqlx::query(&format!(
            "DELETE FROM {} WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
            qualified_table(self.module, self.table)
        ))
        .bind(id_of(before))
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut **tx)
        .await;
        match deleted {
            Err(sqlx::Error::Database(db)) if db.code().as_deref() == Some("23503") => {
                return Err(AppError::conflict(
                    "ROW_IN_USE",
                    None,
                    "Data ini masih dipakai data lain, jadi tidak dapat dihapus.",
                ));
            }
            other => other?,
        };
        self.audit(tx, auth, "DELETED", Some(before), None).await
    }

    async fn audit(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
        action: &'static str,
        before: Option<&Value>,
        after: Option<&Value>,
    ) -> Result<(), AppError> {
        // Counseling notes are not copied to the audit log (K-19): who and when is enough.
        let copied = |row: Option<&Value>| row.filter(|_| !is_bodyless(self.module)).cloned();
        AuditRecorder::record(
            tx,
            AuditEntry {
                actor_user_id: Some(auth.user_id),
                foundation_id: auth.foundation_id,
                institution_id: auth.institution_id,
                entity_table: self.table,
                entity_id: before.or(after).map(id_of).unwrap_or_default(),
                action,
                before_state: copied(before),
                after_state: copied(after),
                ip_address: auth.client_ip.as_deref(),
            },
        )
        .await?;
        Ok(())
    }
}

/// The struct's fields as column values.
fn columns(values: &impl Serialize) -> Result<Map<String, Value>, AppError> {
    match serde_json::to_value(values) {
        Ok(Value::Object(map))
            if !map.is_empty() && map.keys().all(|name| plain_identifier(name)) =>
        {
            Ok(map)
        }
        _ => Err(AppError::Internal(
            "record values must be a struct with column names".to_string(),
        )),
    }
}

pub fn id_of(row: &Value) -> Uuid {
    uuid_in(row, "id").unwrap_or_default()
}

/// An id column of a row that [`Records`] returned.
pub fn uuid_in(row: &Value, column: &str) -> Option<Uuid> {
    row[column].as_str()?.parse().ok()
}

/// The text of a column of a row that [`Records`] returned; empty when it is not set.
pub fn text_in<'a>(row: &'a Value, column: &str) -> &'a str {
    row[column].as_str().unwrap_or_default()
}

/// Refuse a change when the row's status is not one of `allowed`.
pub fn require_status(row: &Value, allowed: &[&str], message: &str) -> Result<(), AppError> {
    if allowed.contains(&text_in(row, "status")) {
        return Ok(());
    }
    Err(AppError::conflict("STATUS_FINAL", None, message))
}

/// `deleted: true`, the reply of every delete.
pub fn deleted() -> Json<ApiResponse<Value>> {
    Json(ApiResponse::new(serde_json::json!({ "deleted": true })))
}

/// Pupils one save of a sheet may carry; more than any class or session has.
const MAX_MARKS: usize = 500;

/// A whole class or session on one screen: every pupil with the mark they have, if any.
#[derive(Debug, Serialize)]
pub struct Sheet {
    pub title: String,
    pub students: Vec<SheetRow>,
}

#[derive(Debug, Serialize)]
pub struct SheetRow {
    pub student_id: Uuid,
    pub full_name: String,
    pub nis: Option<String>,
    pub mark: Option<String>,
    pub note: Option<String>,
}

/// One changed line of a sheet; without a `mark` the pupil's record is removed.
#[derive(Debug, Deserialize)]
pub struct Mark {
    pub student_id: Uuid,
    pub mark: Option<String>,
    pub note: Option<String>,
}

/// Marks and notes by pupil.
pub type Marks = HashMap<Uuid, (String, Option<String>)>;

impl Sheet {
    pub fn new(
        title: String,
        mut students: Vec<(Uuid, String, Option<String>)>,
        mut marks: Marks,
    ) -> Self {
        students.sort_by_cached_key(|(id, name, _)| (name.to_lowercase(), *id));
        Self {
            title,
            students: students
                .into_iter()
                .map(|(student_id, full_name, nis)| {
                    let (mark, note) = marks
                        .remove(&student_id)
                        .map_or((None, None), |(mark, note)| (Some(mark), note));
                    SheetRow {
                        student_id,
                        full_name,
                        nis,
                        mark,
                        note,
                    }
                })
                .collect(),
        }
    }
}

/// A saved sheet, checked: who gets which mark, and whose record goes.
#[derive(Debug, Default)]
pub struct MarkChanges {
    pub ids: Vec<Uuid>,
    pub student_ids: Vec<Uuid>,
    pub marks: Vec<String>,
    pub notes: Vec<Option<String>>,
    pub removed: Vec<Uuid>,
}

/// Whether a save sets marks and whether it removes any, for [`Records::begin_sheet`].
pub fn sheet_actions(marks: &[Mark]) -> (bool, bool) {
    let sets = |line: &Mark| line.mark.as_deref().is_some_and(|m| !m.trim().is_empty());
    (marks.iter().any(sets), !marks.iter().all(sets))
}

/// Every pupil must be on the sheet and carry a known mark; the message names the pupil.
pub fn checked_marks(
    sheet: &Sheet,
    marks: &[Mark],
    known: &[&'static str],
    max_note: usize,
) -> Result<MarkChanges, AppError> {
    if marks.is_empty() || marks.len() > MAX_MARKS {
        return Err(crate::input::field_error(
            "marks",
            "SHEET_SIZE_INVALID",
            format!("Kirim 1 sampai {MAX_MARKS} siswa dalam satu kali simpan."),
        ));
    }
    let on_sheet: HashMap<Uuid, &SheetRow> = sheet
        .students
        .iter()
        .map(|row| (row.student_id, row))
        .collect();
    let mut changes = MarkChanges::default();
    for line in marks {
        let Some(pupil) = on_sheet.get(&line.student_id) else {
            return Err(crate::input::field_error(
                "marks",
                "SHEET_STUDENT_UNKNOWN",
                "Ada siswa yang tidak lagi terdaftar di sini. Muat ulang daftar, lalu simpan lagi.",
            ));
        };
        if changes.student_ids.contains(&line.student_id)
            || changes.removed.contains(&line.student_id)
        {
            return Err(crate::input::field_error(
                "marks",
                "SHEET_STUDENT_TWICE",
                format!("{} dikirim dua kali.", pupil.full_name),
            ));
        }
        let Some(mark) = line.mark.as_deref().filter(|mark| !mark.trim().is_empty()) else {
            changes.removed.push(line.student_id);
            continue;
        };
        let mark = crate::input::one_of(mark, "marks", known).map_err(|_| {
            crate::input::field_error(
                "marks",
                "VALUE_UNKNOWN",
                format!("Isian {} tidak dikenal.", pupil.full_name),
            )
        })?;
        changes.ids.push(Uuid::now_v7());
        changes.student_ids.push(line.student_id);
        changes.marks.push(mark.to_string());
        changes.notes.push(crate::input::optional_text(
            line.note.as_deref(),
            "marks",
            max_note,
        )?);
    }
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet() -> Sheet {
        let pupil = Uuid::from_u128(1);
        Sheet::new(
            "VII A".to_string(),
            vec![
                (pupil, "Ani".to_string(), None),
                (Uuid::from_u128(2), "Budi".to_string(), None),
            ],
            Marks::from([(pupil, ("BAIK".to_string(), None))]),
        )
    }

    fn mark(student: u128, mark: Option<&str>) -> Mark {
        Mark {
            student_id: Uuid::from_u128(student),
            mark: mark.map(str::to_string),
            note: None,
        }
    }

    #[test]
    fn a_sheet_lists_everyone_and_keeps_the_marks_that_exist() {
        let sheet = sheet();
        assert_eq!(sheet.students[0].mark.as_deref(), Some("BAIK"));
        assert_eq!(sheet.students[1].mark, None);
    }

    #[test]
    fn saved_marks_are_split_into_set_and_removed() {
        let changes = checked_marks(
            &sheet(),
            &[mark(1, None), mark(2, Some("cukup"))],
            &["BAIK", "CUKUP"],
            100,
        )
        .unwrap();
        assert_eq!(changes.removed, [Uuid::from_u128(1)]);
        assert_eq!(changes.marks, ["CUKUP"]);
    }

    #[test]
    fn strangers_unknown_marks_and_repeats_are_refused() {
        for marks in [
            vec![],
            vec![mark(9, Some("BAIK"))],
            vec![mark(1, Some("HEBAT"))],
            vec![mark(1, Some("BAIK")), mark(1, None)],
        ] {
            assert!(checked_marks(&sheet(), &marks, &["BAIK"], 100).is_err());
        }
    }

    #[test]
    fn a_row_with_another_status_is_final() {
        let row = serde_json::json!({ "status": "RECEIVED" });
        assert!(require_status(&row, &["RECEIVED"], "").is_ok());
        assert!(require_status(&row, &["DRAFT"], "Sudah diterima.").is_err());
    }
}
