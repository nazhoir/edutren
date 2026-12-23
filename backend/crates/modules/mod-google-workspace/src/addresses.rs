//! Email addresses: the pattern an owner chooses and the addresses made from it.

use std::collections::HashSet;

use edutren_shared::AppError;

const TOKENS: [&str; 4] = ["{depan}", "{belakang}", "{nama}", "{nomor}"];
/// Written before a name; an address made from them would be the same for half the staff.
const TITLES: &[&str] = &[
    "dr", "drs", "dra", "ir", "h", "hj", "kh", "k", "prof", "ust", "ustadz", "ustadzah", "ustad",
];

pub fn check_pattern(pattern: &str) -> Result<String, AppError> {
    let pattern = pattern.trim().to_lowercase();
    let rest = TOKENS
        .iter()
        .fold(pattern.clone(), |text, token| text.replace(token, ""));
    let valid = TOKENS.iter().any(|token| pattern.contains(token))
        && pattern.len() <= 80
        && rest
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_'));
    if valid {
        return Ok(pattern);
    }
    Err(AppError::bad_request(
        "GWS_PATTERN_INVALID",
        "Pola alamat memakai {depan}, {belakang}, {nama}, atau {nomor}, ditambah huruf, angka, titik, atau tanda hubung.",
    ))
}

/// Lower-case letters and digits of one word.
fn plain(word: &str) -> String {
    word.to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

/// The words of a name without the titles around it.
fn name_words(full_name: &str) -> Vec<String> {
    let name = full_name.split(',').next().unwrap_or_default();
    let mut words: Vec<String> = name
        .split_whitespace()
        .map(plain)
        .filter(|word| !word.is_empty())
        .collect();
    while words.len() > 1 && TITLES.contains(&words[0].as_str()) {
        words.remove(0);
    }
    words
}

/// The part before the `@`, or `None` when the person has nothing to fill the pattern with.
pub fn local_part(pattern: &str, full_name: &str, number: Option<&str>) -> Option<String> {
    let words = name_words(full_name);
    let first = words.first().cloned().unwrap_or_default();
    let last = if words.len() > 1 {
        words.last().cloned().unwrap_or_default()
    } else {
        String::new()
    };
    let number = number.map(plain).unwrap_or_default();
    if pattern.contains("{nomor}") && number.is_empty() {
        return None;
    }
    let filled = pattern
        .replace("{depan}", &first)
        .replace("{belakang}", &last)
        .replace("{nama}", &words.join("."))
        .replace("{nomor}", &number);
    let mut local = String::new();
    for c in filled.chars() {
        let separator = !c.is_ascii_alphanumeric();
        if separator
            && local
                .chars()
                .last()
                .is_none_or(|p| !p.is_ascii_alphanumeric())
        {
            continue;
        }
        local.push(c);
    }
    let local: String = local.chars().take(60).collect();
    let local = local.trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
    (!local.is_empty()).then(|| local.to_string())
}

/// The first free address: `budi.santoso`, then `budi.santoso2`, and so on. It is taken at once,
/// so two people with the same name in one batch do not get the same address.
pub fn claim_free(local: &str, domain: &str, taken: &mut HashSet<String>) -> String {
    let mut email = format!("{local}@{domain}");
    let mut number = 2;
    while taken.contains(&email) {
        email = format!("{local}{number}@{domain}");
        number += 1;
    }
    taken.insert(email.clone());
    email
}

/// Checks an address typed by a person and returns it in lower case with its domain.
pub fn check_email(raw: &str) -> Result<(String, String), AppError> {
    let email = raw.trim().to_lowercase();
    let invalid = || {
        AppError::bad_request(
            "GWS_EMAIL_INVALID",
            "Alamat email tidak valid. Pakai huruf, angka, titik, atau tanda hubung, misalnya siti.aisyah@sekolah.sch.id.",
        )
    };
    let (local, domain) = email.split_once('@').ok_or_else(invalid)?;
    let clean = !local.is_empty()
        && local.len() <= 64
        && local
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && domain.contains('.');
    if !clean {
        return Err(invalid());
    }
    let domain = domain.to_string();
    Ok((email, domain))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_follow_the_pattern() {
        let make = |pattern: &str, name: &str| local_part(pattern, name, Some("2024.001"));
        assert_eq!(
            make("{depan}.{belakang}", "Dr. H. Ahmad Nur Fauzi, S.Pd., M.Pd.").as_deref(),
            Some("ahmad.fauzi")
        );
        assert_eq!(make("{depan}.{belakang}", "Budi").as_deref(), Some("budi"));
        assert_eq!(
            make("{nama}", "Siti Nu'aima").as_deref(),
            Some("siti.nuaima")
        );
        assert_eq!(
            make("siswa-{nomor}", "Budi").as_deref(),
            Some("siswa-2024001")
        );
        assert_eq!(local_part("{nomor}", "Budi", None), None);
        assert_eq!(local_part("{depan}", "", None), None);
    }

    #[test]
    fn the_same_name_gets_a_number() {
        let mut taken = HashSet::from(["budi@a.id".to_string()]);
        assert_eq!(claim_free("budi", "a.id", &mut taken), "budi2@a.id");
        assert_eq!(claim_free("budi", "a.id", &mut taken), "budi3@a.id");
        assert_eq!(claim_free("budi", "b.id", &mut taken), "budi@b.id");
    }

    #[test]
    fn patterns_and_addresses_are_checked() {
        assert_eq!(
            check_pattern(" {Depan}.{belakang} ").ok().as_deref(),
            Some("{depan}.{belakang}")
        );
        assert!(check_pattern("siswa").is_err());
        assert!(check_pattern("{depan}@x").is_err());
        assert_eq!(
            check_email(" Siti.A@Sekolah.id ").ok(),
            Some(("siti.a@sekolah.id".into(), "sekolah.id".into()))
        );
        for wrong in [
            "siti",
            "a..b@x.id",
            ".a@x.id",
            "a b@x.id",
            "a@x",
            "a+b@x.id",
        ] {
            assert!(check_email(wrong).is_err(), "{wrong}");
        }
    }
}
