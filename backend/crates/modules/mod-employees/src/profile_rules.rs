//! Values of an employee profile that follow from other data, so nobody types them twice:
//! the workforce category follows the GTK type, and the Satminkal follows the workspace.

use edutren_core::middleware::AuthContext;
use edutren_shared::{AppError, FieldError};
use sqlx::PgConnection;
use uuid::Uuid;

/// `GURU` is a `PENDIDIK`, `TENDIK` is a `TENAGA_KEPENDIDIKAN`.
pub fn category_of(gtk_type: &str) -> Option<String> {
    match gtk_type.trim().to_ascii_uppercase().as_str() {
        "GURU" => Some("PENDIDIK".to_string()),
        "TENDIK" => Some("TENAGA_KEPENDIDIKAN".to_string()),
        _ => None,
    }
}

pub fn gtk_type_of(category: &str) -> Option<String> {
    match category.trim().to_ascii_uppercase().as_str() {
        "PENDIDIK" => Some("GURU".to_string()),
        "TENAGA_KEPENDIDIKAN" => Some("TENDIK".to_string()),
        _ => None,
    }
}

/// Fills the missing half of the pair; a known GTK type decides the category.
pub fn pair_category(gtk_type: &mut Option<String>, category: &mut Option<String>) {
    if let Some(value) = gtk_type.as_deref().and_then(category_of) {
        *category = Some(value);
    } else if gtk_type
        .as_deref()
        .is_none_or(|value| value.trim().is_empty())
    {
        *gtk_type = category.as_deref().and_then(gtk_type_of);
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Satminkal {
    pub kind: Option<String>,
    pub id: Option<Uuid>,
    pub name: Option<String>,
}

fn refuse(code: &'static str, field: &str, issue: &str) -> AppError {
    AppError::validation(
        code,
        None,
        issue,
        vec![FieldError {
            field: field.to_string(),
            issue: issue.to_string(),
        }],
    )
}

/// The home unit of an employee. Only an outside employer is typed by hand; an institution comes
/// from the workspace (or is picked by its id in the Foundation workspace) and its name is read
/// from the database. A Foundation is not a Satminkal.
pub async fn resolve_satminkal(
    conn: &mut PgConnection,
    auth: &AuthContext,
    asked: Satminkal,
) -> Result<Satminkal, AppError> {
    let kind = asked
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_uppercase);
    match kind.as_deref() {
        Some("EXTERNAL") => {
            let name = crate::cleaned(asked.name.as_deref()).ok_or_else(|| {
                refuse(
                    "SATMINKAL_NAME_REQUIRED",
                    "satminkal_name",
                    "Nama instansi wajib diisi untuk Satminkal eksternal.",
                )
            })?;
            return Ok(Satminkal {
                kind,
                id: None,
                name: Some(name),
            });
        }
        Some("INSTITUTION") | None => {}
        Some(_) => {
            return Err(refuse(
                "INVALID_SATMINKAL_TYPE",
                "satminkal_type",
                "Jenis Satminkal adalah lembaga atau instansi eksternal.",
            ));
        }
    }
    let Some(id) = asked.id.or(auth.institution_id) else {
        if kind.is_some() {
            return Err(refuse(
                "SATMINKAL_REQUIRED",
                "satminkal_id",
                "Pilih lembaga Satminkal.",
            ));
        }
        return Ok(Satminkal::default());
    };
    // An institution workspace names itself or one of its own units; the Foundation workspace
    // names any of its institutions or their units.
    let name: Option<String> = sqlx::query_scalar(
        "SELECT name FROM core_institutions
         WHERE id = $1 AND deleted_at IS NULL
           AND CASE WHEN $2::uuid IS NULL THEN foundation_id = $3 ELSE id = $2 END
         UNION ALL
         SELECT name FROM core_org_units
         WHERE id = $1 AND foundation_id = $3 AND kind <> 'YAYASAN'
           AND ($2::uuid IS NULL OR institution_id = $2)
         LIMIT 1",
    )
    .bind(id)
    .bind(auth.institution_id)
    .bind(auth.foundation_id)
    .fetch_optional(conn)
    .await?;
    let name = name.ok_or_else(|| {
        refuse(
            "SATMINKAL_NOT_FOUND",
            "satminkal_id",
            "Lembaga Satminkal tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    Ok(Satminkal {
        kind: Some("INSTITUTION".to_string()),
        id: Some(id),
        name: Some(name),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_category_follows_the_gtk_type() {
        for (gtk, category, wanted) in [
            (
                Some("guru"),
                Some("TENAGA_KEPENDIDIKAN"),
                (Some("guru"), Some("PENDIDIK")),
            ),
            (
                Some("TENDIK"),
                None,
                (Some("TENDIK"), Some("TENAGA_KEPENDIDIKAN")),
            ),
            (None, Some("PENDIDIK"), (Some("GURU"), Some("PENDIDIK"))),
            (None, None, (None, None)),
        ] {
            let mut gtk = gtk.map(String::from);
            let mut category = category.map(String::from);
            pair_category(&mut gtk, &mut category);
            assert_eq!((gtk.as_deref(), category.as_deref()), wanted);
        }
    }
}
