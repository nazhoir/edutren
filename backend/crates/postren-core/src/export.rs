//! Ekspor CSV untuk daftar data master.
//!
//! Satu tempat untuk: mengambil baris pada scope token, mengubahnya menjadi CSV, dan
//! mengirim sebagai unduhan. Modul hanya menyusun `SELECT` yang ber-scope; kolom
//! sensibel (NIK, uang, rahasia) **tidak** ikut karena modul memilih kolomnya sendiri.
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use postren_shared::AppError;
use sqlx::{Column, Row};

use crate::{middleware::AuthContext, state::AppState};

/// Escape satu nilai CSV (RFC 4180): kutip bila memuat koma, kutip, atau baris baru.
pub fn escape_field(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

/// Susun CSV dari header + baris (kolom diserialkan sebagai teks).
pub fn to_csv(header: &[&str], rows: &[Vec<String>]) -> String {
    let mut out = String::new();
    out.push_str(
        &header
            .iter()
            .map(|h| escape_field(h))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push('\n');
    for row in rows {
        out.push_str(
            &row.iter()
                .map(|cell| escape_field(cell))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
    }
    out
}

/// Jalankan `SELECT` ber-scope lalu kembalikan isi sebagai CSV.
///
/// Kueri wajib memakai `$1` = `scope_type` dan `$2` = `scope_id`; `header` harus sama
/// panjang dengan kolom yang dipilih. Seluruh kolom dikirim sebagai teks agar tipe
/// campuran (tanggal, angka, enum) aman.
pub async fn export_csv(
    state: &AppState,
    auth: &AuthContext,
    filename: &str,
    header: &[&str],
    sql: &str,
) -> Result<Response, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query(sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(&state.pool)
        .await?;

    let columns: Vec<String> = rows
        .first()
        .map(|row| {
            row.columns()
                .iter()
                .map(|column| column.name().to_string())
                .collect()
        })
        .unwrap_or_else(|| header.iter().map(|h| (*h).to_string()).collect());

    let mut body_rows = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut cells = Vec::with_capacity(columns.len());
        for name in &columns {
            let value: Option<String> = row.try_get_unchecked(name.as_str())?;
            cells.push(value.unwrap_or_default());
        }
        body_rows.push(cells);
    }
    let csv = to_csv(header, &body_rows);
    let disposition = format!("attachment; filename=\"{filename}\"");
    let mut response = csv.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    if let Ok(value) = HeaderValue::from_str(&disposition) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_commas_quotes_and_newlines() {
        assert_eq!(escape_field("biasa"), "biasa");
        assert_eq!(escape_field("A, B"), "\"A, B\"");
        assert_eq!(escape_field("kata \"kutip\""), "\"kata \"\"kutip\"\"\"");
        assert_eq!(
            escape_field(
                "baris
baru"
            ),
            "\"baris
baru\""
        );
    }

    #[test]
    fn csv_has_header_then_rows() {
        let csv = to_csv(
            &["nama", "status"],
            &[vec!["Ahmad, S.Pd".to_string(), "ACTIVE".to_string()]],
        );
        assert_eq!(
            csv,
            "nama,status
\"Ahmad, S.Pd\",ACTIVE
"
        );
    }

    #[test]
    fn header_only_when_no_rows() {
        assert_eq!(
            to_csv(&["a", "b"], &[]),
            "a,b
"
        );
    }
}
