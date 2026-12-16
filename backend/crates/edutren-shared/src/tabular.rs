/// Formats tabular data for streamed CSV exports used by every module.
pub struct TabularStreamEngine;

impl TabularStreamEngine {
    pub fn csv_line(values: &[String]) -> String {
        values
            .iter()
            .map(|value| Self::escape_csv(value))
            .collect::<Vec<_>>()
            .join(",")
    }

    /// Builds one CSV chunk. Callers write chunks in keyset order to keep memory flat.
    pub fn csv_chunk<I>(headers: &[&str], rows: I) -> String
    where
        I: IntoIterator<Item = Vec<String>>,
    {
        let mut out = String::new();
        out.push_str(&Self::csv_line(
            &headers.iter().map(|h| (*h).to_string()).collect::<Vec<_>>(),
        ));
        out.push('\n');
        for row in rows {
            out.push_str(&Self::csv_line(&row));
            out.push('\n');
        }
        out
    }

    fn escape_csv(value: &str) -> String {
        if value.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", value.replace('"', "\"\""))
        } else {
            value.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_commas_quotes_and_newlines() {
        let row = vec!["SMK, Alhikmah".to_string(), "Catatan \"resmi\"".to_string()];
        assert_eq!(
            TabularStreamEngine::csv_line(&row),
            "\"SMK, Alhikmah\",\"Catatan \"\"resmi\"\"\""
        );
    }

    #[test]
    fn chunk_starts_with_header_and_preserves_row_order() {
        let rows = vec![
            vec!["1".to_string(), "A".to_string()],
            vec!["2".to_string(), "B\nC".to_string()],
        ];
        let csv = TabularStreamEngine::csv_chunk(&["id", "nama"], rows);
        assert_eq!(csv, "id,nama\n1,A\n2,\"B\nC\"\n");
    }
}
