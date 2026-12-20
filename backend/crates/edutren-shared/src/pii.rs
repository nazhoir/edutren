//! F1.06: masker data pribadi (UU PDP) untuk daftar, ekspor, dan log.
//!
//! Aturan bersama: daftar dan ekspor menampilkan bentuk masker; nilai penuh hanya
//! untuk pemegang izin tulis modul pemilik data, dan setiap tampilan penuh satu
//! rekaman dicatat sebagai audit `PII_VIEWED` (lihat `docs/07-deployment/kebijakan-data-pribadi.md`).

/// Aksi audit untuk tampilan penuh data pribadi satu rekaman.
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

/// NIK/KK/NISN: sisakan 4 digit terakhir.
pub fn mask_nik(value: &str) -> String {
    keep_last(value, 4)
}

/// Nomor telepon: sisakan 4 digit terakhir.
pub fn mask_phone(value: &str) -> String {
    keep_last(value, 4)
}

/// Email: sisakan huruf pertama dan domain.
pub fn mask_email(value: &str) -> String {
    match value.trim().split_once('@') {
        Some((local, domain)) if !local.is_empty() && !domain.is_empty() => {
            let first = local.chars().next().unwrap_or('*');
            format!("{first}***@{domain}")
        }
        _ => "****".to_string(),
    }
}

/// Alamat dan teks bebas sensitif (catatan kesehatan/BK): disembunyikan seluruhnya.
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
