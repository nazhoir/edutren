//! K-61: basic academic data is set by the Foundation.
//!
//! Institutions under a Foundation only read the academic years, semesters,
//! subjects, grade levels, specializations, curricula, and academic calendar
//! created by the Foundation. Standalone institutions still write their own basic data.
//!
//! This rule is applied at two doors: the `mod-academic` write endpoints and the generic
//! `/rows` path (an important addition, because some basic data tables can indeed
//! be written through that path).

use edutren_shared::AppError;

use crate::middleware::AuthContext;

/// Basic academic data tables under the Foundation's authority (`module`, `table`).
pub const FOUNDATION_BASIC_TABLES: &[(&str, &str)] = &[
    ("academic", "edu_academic_years"),
    ("academic", "edu_academic_periods"),
    ("academic", "edu_subjects"),
    ("academic", "edu_grade_levels"),
    ("academic", "edu_specializations"),
    ("academic", "edu_calendar_events"),
    ("academic", "cur_curricula"),
];

pub fn is_foundation_basic_table(module: &str, table: &str) -> bool {
    FOUNDATION_BASIC_TABLES
        .iter()
        .any(|(code, name)| *code == module && *name == table)
}

/// Reject writes to basic academic data from institutions linked to a Foundation.
///
/// Foundations, standalone institutions, and non-basic-data tables are not affected.
pub fn ensure_foundation_basic_writable(
    auth: &AuthContext,
    module: &str,
    table: &str,
) -> Result<(), AppError> {
    if !is_foundation_basic_table(module, table) || !auth.is_foundation_managed_institution() {
        return Ok(());
    }
    Err(AppError::forbidden(
        "ACADEMIC_BASIC_DATA_MANAGED_BY_FOUNDATION",
        None,
        "Data dasar akademik (tahun ajaran, semester, mata pelajaran, tingkat, peminatan, kurikulum, kalender) dikelola Yayasan. Lembaga hanya dapat membaca dan memakainya; hubungi admin Yayasan untuk perubahan.",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::middleware::{ClientPlatform, ContextScopeType};
    use uuid::Uuid;

    fn context(foundation: Option<Uuid>, institution: Option<Uuid>) -> AuthContext {
        AuthContext {
            user_id: Uuid::now_v7(),
            ctx_type: institution
                .map(|_| ContextScopeType::Institution)
                .or_else(|| foundation.map(|_| ContextScopeType::Foundation)),
            ctx_id: institution.or(foundation),
            foundation_id: foundation,
            institution_id: institution,
            role_code: Some("INSTITUTION_ADMIN".into()),
            permissions: Some(vec!["ACADEMIC_WRITE".into()]),
            is_superadmin: false,
            token_version: 0,
            client_platform: ClientPlatform::Web,
            brand_app_id: None,
            client_ip: None,
            user_agent: None,
        }
    }

    #[test]
    fn managed_institution_cannot_write_basic_data() {
        let auth = context(Some(Uuid::now_v7()), Some(Uuid::now_v7()));
        let err = ensure_foundation_basic_writable(&auth, "academic", "edu_academic_years")
            .expect_err("lembaga turunan yayasan harus ditolak");
        let AppError::Forbidden { code, .. } = err else {
            panic!("kode galat harus Forbidden");
        };
        assert_eq!(code, "ACADEMIC_BASIC_DATA_MANAGED_BY_FOUNDATION");
        // Operational screens (rooms) may still be written by the foundation's institutions.
        assert!(ensure_foundation_basic_writable(&auth, "academic", "edu_rooms").is_ok());
    }

    #[test]
    fn standalone_institution_and_foundation_can_write_basic_data() {
        let standalone = context(None, Some(Uuid::now_v7()));
        let foundation = context(Some(Uuid::now_v7()), None);
        for auth in [standalone, foundation] {
            assert!(
                ensure_foundation_basic_writable(&auth, "academic", "edu_academic_periods").is_ok()
            );
        }
    }

    #[test]
    fn only_basic_tables_are_listed() {
        assert!(is_foundation_basic_table("academic", "edu_subjects"));
        assert!(!is_foundation_basic_table("academic", "edu_rooms"));
        assert!(!is_foundation_basic_table("students", "mod_students"));
    }
}
