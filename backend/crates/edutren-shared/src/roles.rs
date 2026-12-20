//! Katalog peran yang dapat diberikan kepada pengguna ruang kerja.
//!
//! Setiap peran terikat pada satu modul. Peran hanya ditawarkan (dan boleh diberikan)
//! bila modulnya aktif di ruang kerja tersebut; peran tanpa modul selalu tersedia.

use std::collections::HashSet;

use serde::Serialize;
use utoipa::ToSchema;

use crate::modules::ModuleCode;

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub struct RoleSpec {
    pub code: &'static str,
    pub label: &'static str,
    /// `None` = peran inti yang selalu tersedia.
    pub module: Option<ModuleCode>,
}

pub const ROLE_SPECS: &[RoleSpec] = &[
    RoleSpec {
        code: "INSTITUTION_ADMIN",
        label: "Admin Lembaga",
        module: None,
    },
    RoleSpec {
        code: "FOUNDATION_ADMIN",
        label: "Admin Yayasan",
        module: None,
    },
    RoleSpec {
        code: "FINANCE",
        label: "Keuangan / Tagihan",
        module: Some(ModuleCode::Invoicing),
    },
    RoleSpec {
        code: "TREASURER",
        label: "Bendahara",
        module: Some(ModuleCode::Accounting),
    },
    RoleSpec {
        code: "CASHIER",
        label: "Kasir Toko",
        module: Some(ModuleCode::Pos),
    },
    RoleSpec {
        code: "STORE_MANAGER",
        label: "Pengelola Toko",
        module: Some(ModuleCode::Pos),
    },
    RoleSpec {
        code: "HR",
        label: "SDM",
        module: Some(ModuleCode::Employees),
    },
    RoleSpec {
        code: "PRINCIPAL",
        label: "Kepala Sekolah",
        module: Some(ModuleCode::Approvals),
    },
    RoleSpec {
        code: "COUNSELOR",
        label: "Guru BK",
        module: Some(ModuleCode::Counseling),
    },
    RoleSpec {
        code: "TEACHER",
        label: "Guru",
        module: Some(ModuleCode::Academic),
    },
    RoleSpec {
        code: "STAFF",
        label: "Staf Tata Usaha",
        module: Some(ModuleCode::Employees),
    },
    RoleSpec {
        code: "OPERATOR",
        label: "Operator Data",
        module: Some(ModuleCode::Students),
    },
    RoleSpec {
        code: "LIBRARIAN",
        label: "Pustakawan",
        module: Some(ModuleCode::Library),
    },
    RoleSpec {
        code: "FACILITY",
        label: "Staf Sarana Prasarana",
        module: Some(ModuleCode::Assets),
    },
    RoleSpec {
        code: "MUSYRIF",
        label: "Musyrif / Pembina Asrama",
        module: Some(ModuleCode::Boarding),
    },
    RoleSpec {
        code: "HEALTH_OFFICER",
        label: "Petugas UKS / Poskestren",
        module: Some(ModuleCode::Boarding),
    },
    RoleSpec {
        code: "HUMAS",
        label: "Humas",
        module: Some(ModuleCode::Website),
    },
    RoleSpec {
        code: "STUDENT",
        label: "Siswa (portal)",
        module: Some(ModuleCode::Students),
    },
    RoleSpec {
        code: "GUARDIAN",
        label: "Wali (portal)",
        module: Some(ModuleCode::Students),
    },
    RoleSpec {
        code: "PPDB_APPLICANT",
        label: "Calon Peserta Didik",
        module: Some(ModuleCode::Students),
    },
];

/// Peran yang tersedia untuk himpunan modul aktif.
pub fn available_roles(active: &HashSet<ModuleCode>) -> Vec<RoleSpec> {
    ROLE_SPECS
        .iter()
        .copied()
        .filter(|spec| spec.module.is_none_or(|module| active.contains(&module)))
        .collect()
}

/// Peran boleh diberikan bila terdaftar di katalog dan modulnya aktif.
pub fn role_is_available(code: &str, active: &HashSet<ModuleCode>) -> bool {
    ROLE_SPECS
        .iter()
        .find(|spec| spec.code == code)
        .is_some_and(|spec| spec.module.is_none_or(|module| active.contains(&module)))
}

/// Peran inti (tanpa modul) yang boleh ditugaskan pada jenis ruang kerja tertentu.
///
/// `/users` hanya menawarkan peran inti + peran kustom: peran milik modul
/// (mis. Guru, Staf Tata Usaha, Keuangan) ditugaskan dari layar modulnya agar
/// katalog pengguna tidak membingungkan dan tidak menimpa aturan modul.
pub fn core_roles_for_scope(scope_type: &str) -> Vec<RoleSpec> {
    ROLE_SPECS
        .iter()
        .copied()
        .filter(|spec| spec.module.is_none() && core_role_scope_matches(spec.code, scope_type))
        .collect()
}

/// Peran inti dibatasi ke ruang kerja yang sama jenisnya: peran Yayasan tidak
/// boleh ditugaskan pada ruang kerja lembaga, dan sebaliknya.
fn core_role_scope_matches(code: &str, scope_type: &str) -> bool {
    match code {
        "FOUNDATION_ADMIN" => scope_type.eq_ignore_ascii_case("FOUNDATION"),
        "INSTITUTION_ADMIN" => scope_type.eq_ignore_ascii_case("INSTITUTION"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_roles_always_available() {
        let none = HashSet::new();
        let codes: Vec<&str> = available_roles(&none).iter().map(|r| r.code).collect();
        assert_eq!(codes, vec!["INSTITUTION_ADMIN", "FOUNDATION_ADMIN"]);
    }

    #[test]
    fn roles_follow_active_modules() {
        let active = HashSet::from([ModuleCode::Academic]);
        assert!(role_is_available("TEACHER", &active));
        assert!(!role_is_available("HR", &active));
        assert!(!role_is_available("TIDAK_ADA", &active));
    }

    #[test]
    fn every_role_code_is_unique() {
        let mut seen = HashSet::new();
        for spec in ROLE_SPECS {
            assert!(seen.insert(spec.code), "duplikat {}", spec.code);
        }
    }

    #[test]
    fn core_roles_follow_workspace_scope() {
        let foundation: Vec<&str> = core_roles_for_scope("FOUNDATION")
            .iter()
            .map(|r| r.code)
            .collect();
        assert_eq!(foundation, vec!["FOUNDATION_ADMIN"]);
        let institution: Vec<&str> = core_roles_for_scope("INSTITUTION")
            .iter()
            .map(|r| r.code)
            .collect();
        assert_eq!(institution, vec!["INSTITUTION_ADMIN"]);
        assert!(core_roles_for_scope("").is_empty());
    }
}
