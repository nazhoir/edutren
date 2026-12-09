//! Logika bridge Neo Feeder / EMIS Pendis: resolusi UUID lokal ke UUID PDDIKTI,
//! pre-flight sebelum push, dan klasifikasi error respons feeder. Transport HTTP
//! dan kredensial ada di deployment (lihat docs/07-deployment).

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mapping<'a> {
    pub local_uuid: &'a str,
    pub pddikti_uuid: &'a str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RowError {
    pub row: usize,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeederError {
    pub code: String,
    pub message: String,
}

pub fn resolve<'a>(mappings: &'a [Mapping<'a>], local_uuid: &str) -> Option<&'a str> {
    mappings
        .iter()
        .find(|mapping| mapping.local_uuid == local_uuid)
        .map(|mapping| mapping.pddikti_uuid)
}

/// Baris wajib berupa objek dengan `local_uuid` yang sudah punya pemetaan.
pub fn preflight(mappings: &[Mapping<'_>], rows: &[Value]) -> Vec<RowError> {
    let mut errors = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let Some(local_uuid) = row.get("local_uuid").and_then(Value::as_str) else {
            errors.push(RowError {
                row: index + 1,
                message: "local_uuid wajib ada.".to_string(),
            });
            continue;
        };
        if resolve(mappings, local_uuid).is_none() {
            errors.push(RowError {
                row: index + 1,
                message: format!("Pemetaan untuk {local_uuid} belum ada."),
            });
        }
    }
    errors
}

/// Feeder mengembalikan `ERROR|kode|pesan` per baris; baris lain diabaikan.
pub fn parse_errors(body: &str) -> Vec<FeederError> {
    body.lines()
        .filter_map(|line| {
            let mut parts = line.trim().splitn(3, '|');
            let tag = parts.next()?.trim();
            if !tag.eq_ignore_ascii_case("ERROR") {
                return None;
            }
            let code = parts.next()?.trim();
            let message = parts.next()?.trim();
            Some(FeederError {
                code: code.to_string(),
                message: message.to_string(),
            })
        })
        .collect()
}

pub fn retryable(code: &str) -> bool {
    let code = code.trim().to_ascii_uppercase();
    code == "TIMEOUT" || code == "RATE_LIMIT" || code.starts_with('5')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn mappings() -> Vec<Mapping<'static>> {
        vec![Mapping {
            local_uuid: "l-1",
            pddikti_uuid: "p-1",
        }]
    }

    #[test]
    fn resolves_known_mappings_only() {
        let mappings = mappings();
        assert_eq!(resolve(&mappings, "l-1"), Some("p-1"));
        assert_eq!(resolve(&mappings, "l-2"), None);
    }

    #[test]
    fn preflights_missing_mappings() {
        let mappings = mappings();
        let rows = vec![
            json!({ "local_uuid": "l-1" }),
            json!({ "local_uuid": "l-2" }),
            json!({}),
        ];
        let errors = preflight(&mappings, &rows);
        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0].row, 2);
        assert_eq!(errors[1].row, 3);
    }

    #[test]
    fn parses_and_classifies_feeder_errors() {
        let errors =
            parse_errors("INFO|ok|done\nERROR|TIMEOUT|Feeder lambat\nERROR|500|Server error");
        assert_eq!(errors.len(), 2);
        assert!(retryable(&errors[0].code));
        assert!(retryable(&errors[1].code));
        assert!(!retryable("VALIDATION"));
        assert!(parse_errors("").is_empty());
    }
}
