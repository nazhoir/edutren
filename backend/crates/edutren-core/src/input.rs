//! Checks of the plain values a client sends, with the reason shown at the field.
use chrono::{DateTime, Duration, NaiveDate, Utc};
use edutren_shared::{AppError, FieldError};

/// A refused value: the same sentence is the message and the note under the field.
pub fn field_error(
    field: &'static str,
    code: &'static str,
    message: impl Into<String>,
) -> AppError {
    let message = message.into();
    AppError::validation(
        code,
        None,
        message.clone(),
        vec![FieldError {
            field: field.to_string(),
            issue: message,
        }],
    )
}

/// Trimmed text that must be there and fit its column.
pub fn required_text(value: &str, field: &'static str, max: usize) -> Result<String, AppError> {
    optional_text(Some(value), field, max)?
        .ok_or_else(|| field_error(field, "VALUE_REQUIRED", "Isian ini wajib diisi."))
}

/// One of the values a column knows.
pub fn one_of(
    value: &str,
    field: &'static str,
    known: &[&'static str],
) -> Result<&'static str, AppError> {
    let wanted = value.trim().to_ascii_uppercase();
    known
        .iter()
        .copied()
        .find(|item| *item == wanted)
        .ok_or_else(|| field_error(field, "VALUE_UNKNOWN", "Pilih salah satu dari daftar."))
}

/// Today in western Indonesia, for a date the client leaves out.
pub fn today() -> NaiveDate {
    day_of(Utc::now())
}

/// The day in western Indonesia on which something happened.
pub fn day_of(at: DateTime<Utc>) -> NaiveDate {
    (at + Duration::hours(7)).date_naive()
}

/// Refuse a date that no Indonesian time zone has reached yet.
pub fn not_in_future(date: NaiveDate, field: &'static str) -> Result<NaiveDate, AppError> {
    if date > (Utc::now() + Duration::hours(9)).date_naive() {
        return Err(field_error(
            field,
            "DATE_IN_FUTURE",
            "Tanggal ini belum tiba.",
        ));
    }
    Ok(date)
}

/// Trimmed text, `None` when empty; refused when it does not fit its column.
pub fn optional_text(
    value: Option<&str>,
    field: &'static str,
    max: usize,
) -> Result<Option<String>, AppError> {
    let Some(text) = value.map(str::trim).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    if text.chars().count() > max {
        let message = format!("Isian ini paling banyak {max} karakter.");
        return Err(AppError::validation(
            "TEXT_TOO_LONG",
            None,
            message.clone(),
            vec![FieldError {
                field: field.to_string(),
                issue: message,
            }],
        ));
    }
    Ok(Some(text.to_string()))
}

/// The note a person may add to a decision, from a body that may be missing altogether: older
/// clients call these routes without one.
pub fn note_in_body(
    body: &[u8],
    field: &'static str,
    max: usize,
) -> Result<Option<String>, AppError> {
    if body.is_empty() {
        return Ok(None);
    }
    let values: serde_json::Value = serde_json::from_slice(body)
        .map_err(|_| AppError::bad_request("BODY_INVALID", "Isian tidak dapat dibaca."))?;
    optional_text(
        values.get(field).and_then(serde_json::Value::as_str),
        field,
        max,
    )
}

#[cfg(test)]
mod tests {
    use super::{not_in_future, note_in_body, one_of, optional_text, required_text, today};

    #[test]
    fn choices_are_matched_in_any_case_and_unknown_ones_refused() {
        assert_eq!(one_of(" baik ", "predicate", &["BAIK"]).unwrap(), "BAIK");
        assert!(one_of("", "predicate", &["BAIK"]).is_err());
        assert!(required_text("  ", "theme", 10).is_err());
    }

    #[test]
    fn a_date_may_be_today_but_not_later() {
        assert!(not_in_future(today(), "recorded_on").is_ok());
        let later = today() + chrono::Duration::days(2);
        assert!(not_in_future(later, "recorded_on").is_err());
    }

    #[test]
    fn empty_text_is_none_and_long_text_is_refused() {
        assert_eq!(optional_text(Some("  "), "note", 5).unwrap(), None);
        assert_eq!(
            optional_text(Some(" abc "), "note", 5).unwrap().as_deref(),
            Some("abc")
        );
        assert!(optional_text(Some("abcdef"), "note", 5).is_err());
    }

    #[test]
    fn a_note_is_optional_even_without_a_body() {
        assert_eq!(note_in_body(b"", "note", 10).unwrap(), None);
        assert_eq!(note_in_body(b"{}", "note", 10).unwrap(), None);
        assert_eq!(
            note_in_body(br#"{"note":" ya "}"#, "note", 10).unwrap(),
            Some("ya".to_string())
        );
        assert!(note_in_body(br#"{"note":"terlalu panjang"}"#, "note", 10).is_err());
        assert!(note_in_body(b"{", "note", 10).is_err());
    }
}
