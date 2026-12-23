//! F1.06: personal data masking (UU PDP) for lists, exports, and logs.
//!
//! Shared rule: lists and exports show the masked form; the full value is only
//! for holders of the data-owning module's write permission, and every full view of one
//! record is recorded as a `PII_VIEWED` audit (see `docs/07-deployment/kebijakan-data-pribadi.md`).

/// Audit action for a full view of one record's personal data.
pub const PII_VIEWED: &str = "PII_VIEWED";

fn keep_last(value: &str, keep: usize) -> String {
    let chars: Vec<char> = value.trim().chars().collect();
    if chars.len() <= keep {
        return "****".to_string();
    }
    format!(
        "****{}",
        chars[chars.len() - keep..].iter().collect::<String>()
    )
}

/// NIK/KK/NISN: keep the last 4 digits.
pub fn mask_nik(value: &str) -> String {
    keep_last(value, 4)
}

/// Phone number: keep the last 4 digits.
pub fn mask_phone(value: &str) -> String {
    keep_last(value, 4)
}

/// Email: keep the first letter and the domain.
pub fn mask_email(value: &str) -> String {
    match value.trim().split_once('@') {
        Some((local, domain)) if !local.is_empty() && !domain.is_empty() => {
            let first = local.chars().next().unwrap_or('*');
            format!("{first}***@{domain}")
        }
        _ => "****".to_string(),
    }
}

/// The first letter of each word, so somebody who knows the name can recognize it.
pub fn mask_name(value: &str) -> String {
    value
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .map(|first| format!("{first}***"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Addresses and sensitive free text (health/counseling notes): hidden entirely.
pub fn mask_text(value: &str) -> String {
    if value.trim().is_empty() {
        String::new()
    } else {
        "••••".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nik_dan_telepon_menyisakan_empat_digit() {
        assert_eq!(mask_nik("3201010101010001"), "****0001");
        assert_eq!(mask_phone(" 081234567890 "), "****7890");
        assert_eq!(mask_nik("123"), "****");
        assert_eq!(mask_nik(""), "****");
    }

    #[test]
    fn email_dan_teks() {
        assert_eq!(mask_email("budi@sekolah.id"), "b***@sekolah.id");
        assert_eq!(mask_email("bukan-email"), "****");
        assert_eq!(mask_email("@x.id"), "****");
        assert_eq!(mask_name("Ahmad  Fauzi"), "A*** F***");
        assert_eq!(mask_name(" "), "");
        assert_eq!(mask_text("Jl. Merdeka 1"), "••••");
        assert_eq!(mask_text("  "), "");
    }

    #[test]
    fn masker_tidak_pernah_memuat_nilai_utuh() {
        for value in ["3201010101010001", "081234567890", "Jl. Mawar 2 RT 1"] {
            assert!(!mask_nik(value).contains(value));
            assert!(!mask_text(value).contains(value));
        }
    }
}
