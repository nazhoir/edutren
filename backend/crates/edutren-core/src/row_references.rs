//! Rows written through the generic path may only point at rows their workspace can see.
//!
//! A foreign key accepts any existing id, also one of another school, so every changed
//! reference is looked up here first. The target table comes from the database catalog; columns
//! without a foreign key are recognised by name ([`UNCONSTRAINED`]).
use edutren_shared::{AppError, FieldError};
use serde_json::{Map, Value};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use crate::{generic_crud::parent_of, registry::ScopeType};

/// Columns that name another record without a foreign key: (column ending, schema, table).
const UNCONSTRAINED: &[(&str, &str, &str)] = &[
    ("employee_id", "m_employees", "mod_employees"),
    ("student_id", "m_students", "mod_students"),
    ("person_id", "public", "core_persons"),
    ("institution_id", "public", "core_institutions"),
    ("period_id", "m_academic", "edu_academic_periods"),
    ("study_program_id", "m_academic", "pt_study_programs"),
    ("wallet_id", "m_wallet", "mod_wallets"),
    ("user_id", "public", "core_users"),
];

#[derive(Debug, Clone, FromRow)]
struct Target {
    column: String,
    schema: String,
    table: String,
    scoped: bool,
}

/// The workspace that writes the row.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Writer {
    pub scope_type: ScopeType,
    pub scope_id: Uuid,
    pub foundation_id: Option<Uuid>,
    pub user_id: Uuid,
}

/// Rows of the workspace itself or of the Foundation above it, the same as RLS shows.
const VISIBLE: &str = "((t.scope_type = $2 AND t.scope_id = $3)
     OR (t.scope_type = 'FOUNDATION' AND t.scope_id = $4))";

/// Condition for `t.id = $1` to be visible; `$2` scope type, `$3` scope id, `$4` Foundation,
/// `$5` the caller.
fn visible(target: &Target) -> String {
    match target.table.as_str() {
        "core_persons" => "(t.owner_foundation_id = $4
             OR ($2 = 'INSTITUTION' AND t.owner_institution_id = $3)
             OR t.owner_institution_id IN
                (SELECT i.id FROM core_institutions i WHERE i.foundation_id = $4))"
            .to_string(),
        "core_institutions" => {
            "(($2 = 'INSTITUTION' AND t.id = $3) OR t.foundation_id = $4)".to_string()
        }
        "core_users" => "(t.id = $5 OR EXISTS (
                SELECT 1 FROM core_context_memberships m
                WHERE m.user_id = t.id
                  AND (($2 = 'INSTITUTION' AND m.institution_id = $3) OR m.foundation_id = $4)))"
            .to_string(),
        _ if target.scoped => VISIBLE.to_string(),
        table => match parent_of(table) {
            Some((fk, parent)) => format!(
                "EXISTS (SELECT 1 FROM {}.{parent} t WHERE t.id = child.{fk} AND {VISIBLE})",
                target.schema
            ),
            // Tables without an owner, such as national reference lists; RLS still applies.
            None => "TRUE".to_string(),
        },
    }
}

/// Reference columns among `columns`, with the table each one points at.
async fn targets(
    conn: &mut PgConnection,
    qualified: &str,
    columns: &[String],
) -> Result<Vec<Target>, AppError> {
    let mut found: Vec<Target> = sqlx::query_as(
        "SELECT a.attname::text AS column, n.nspname::text AS schema, r.relname::text AS table,
                EXISTS (SELECT 1 FROM pg_attribute s
                        WHERE s.attrelid = r.oid AND s.attname = 'scope_id'
                          AND NOT s.attisdropped) AS scoped
         FROM pg_constraint c
         JOIN pg_attribute a ON a.attrelid = c.conrelid AND a.attnum = c.conkey[1]
         JOIN pg_class r ON r.oid = c.confrelid
         JOIN pg_namespace n ON n.oid = r.relnamespace
         WHERE c.conrelid = to_regclass($1) AND c.contype = 'f'
           AND array_length(c.conkey, 1) = 1 AND a.attname = ANY($2)",
    )
    .bind(qualified)
    .bind(columns)
    .fetch_all(conn)
    .await?;
    for column in columns {
        // `mod_attendance.person_id` holds an employee or a student id, chosen by `person_type`.
        if found.iter().any(|target| target.column == *column)
            || qualified.ends_with(".mod_attendance")
        {
            continue;
        }
        let known = UNCONSTRAINED
            .iter()
            .find(|(name, ..)| column == name || column.ends_with(&format!("_{name}")));
        if let Some((_, schema, table)) = known {
            found.push(Target {
                column: column.clone(),
                schema: (*schema).to_string(),
                table: (*table).to_string(),
                scoped: !table.starts_with("core_"),
            });
        }
    }
    Ok(found)
}

/// Refuse a changed reference to a row this workspace cannot see. References the row already
/// had are left alone, so old rows stay editable.
pub(crate) async fn ensure_visible(
    conn: &mut PgConnection,
    qualified: &str,
    writer: Writer,
    values: &Map<String, Value>,
    before: Option<&Value>,
) -> Result<(), AppError> {
    let changed: Vec<String> = values
        .iter()
        .filter(|(key, value)| {
            !value.is_null() && before.and_then(|row| row.get(key.as_str())) != Some(*value)
        })
        .map(|(key, _)| key.clone())
        .collect();
    if changed.is_empty() {
        return Ok(());
    }
    let foundation_id = match writer.scope_type {
        ScopeType::Foundation => Some(writer.scope_id),
        ScopeType::Institution => writer.foundation_id,
    };
    for target in targets(&mut *conn, qualified, &changed).await? {
        let text = values.get(&target.column).and_then(Value::as_str);
        let id = match text.map(str::trim) {
            // An emptied field; the column itself decides whether it may be empty.
            Some("") => continue,
            Some(text) => Uuid::parse_str(text).ok(),
            None => None,
        };
        let known = match id {
            Some(id) => {
                let alias = if !target.scoped && parent_of(&target.table).is_some() {
                    "child"
                } else {
                    "t"
                };
                let sql = format!(
                    // The first line gives every parameter a type, also the ones a table skips.
                    "WITH writer AS (SELECT $2::text, $3::uuid, $4::uuid, $5::uuid)
                     SELECT EXISTS (SELECT 1 FROM {}.{} {alias} WHERE {alias}.id = $1 AND {})",
                    target.schema,
                    target.table,
                    visible(&target)
                );
                sqlx::query_scalar::<_, bool>(&sql)
                    .bind(id)
                    .bind(writer.scope_type.as_str())
                    .bind(writer.scope_id)
                    .bind(foundation_id)
                    .bind(writer.user_id)
                    .fetch_one(&mut *conn)
                    .await?
            }
            None => false,
        };
        if !known {
            return Err(AppError::validation(
                "REFERENCE_NOT_FOUND",
                None,
                "Salah satu pilihan tidak ditemukan pada ruang kerja ini.",
                vec![FieldError {
                    field: target.column,
                    issue: "Pilih dari daftar yang tersedia.".to_string(),
                }],
            ));
        }
    }
    Ok(())
}
