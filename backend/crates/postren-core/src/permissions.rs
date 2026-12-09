//! Model izin (permission) dan pemetaan peran → izin.
//!
//! Satu-satunya sumber pemetaan ada di [`ROLE_GRANTS`]. Tabel kanonik yang sama
//! ditulis di `docs/system-analysis/04-roles-permissions-api.md` §4.0 dan uji
//! `role_grants_match_document` memastikan keduanya tidak menyimpang.

use std::str::FromStr;

use postren_shared::AppError;
use serde::{Deserialize, Serialize};

use crate::middleware::{AuthContext, ContextScopeType};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Permission {
    /// Konfigurasi modul, pengguna, domain, dan binary (ADMIN).
    Manage,
    /// Memutuskan approval, berita acara, atau penerbitan.
    Approve,
    FinanceRead,
    FinanceWrite,
    HrRead,
    HrWrite,
    AcademicRead,
    AcademicWrite,
    CounselingRead,
    ContentPublish,
    /// Hanya data milik sendiri (portal wali/siswa).
    PortalSelf,
}

impl Permission {
    pub const ALL: &'static [Permission] = &[
        Self::Manage,
        Self::Approve,
        Self::FinanceRead,
        Self::FinanceWrite,
        Self::HrRead,
        Self::HrWrite,
        Self::AcademicRead,
        Self::AcademicWrite,
        Self::CounselingRead,
        Self::ContentPublish,
        Self::PortalSelf,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Manage => "MANAGE",
            Self::Approve => "APPROVE",
            Self::FinanceRead => "FINANCE_READ",
            Self::FinanceWrite => "FINANCE_WRITE",
            Self::HrRead => "HR_READ",
            Self::HrWrite => "HR_WRITE",
            Self::AcademicRead => "ACADEMIC_READ",
            Self::AcademicWrite => "ACADEMIC_WRITE",
            Self::CounselingRead => "COUNSELING_READ",
            Self::ContentPublish => "CONTENT_PUBLISH",
            Self::PortalSelf => "PORTAL_SELF",
        }
    }
}

impl FromStr for Permission {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let normalized = value.trim().to_ascii_uppercase();
        Self::ALL
            .iter()
            .copied()
            .find(|permission| permission.as_str() == normalized)
            .ok_or(())
    }
}

/// Token peran yang memenuhi setiap izin. Pencocokan memakai `contains` seperti
/// `require_roles`, jadi `INSTITUTION_ADMIN` dan `FOUNDATION_ADMIN` memenuhi `ADMIN`.
pub const ROLE_GRANTS: &[(&str, &[Permission])] = &[
    (
        "ADMIN",
        &[
            Permission::Manage,
            Permission::Approve,
            Permission::FinanceRead,
            Permission::FinanceWrite,
            Permission::HrRead,
            Permission::HrWrite,
            Permission::AcademicRead,
            Permission::AcademicWrite,
            Permission::CounselingRead,
            Permission::ContentPublish,
        ],
    ),
    (
        "TREASURER",
        &[Permission::FinanceRead, Permission::FinanceWrite],
    ),
    (
        "BENDAHARA",
        &[Permission::FinanceRead, Permission::FinanceWrite],
    ),
    (
        "FINANCE",
        &[Permission::FinanceRead, Permission::FinanceWrite],
    ),
    (
        "CASHIER",
        &[Permission::FinanceRead, Permission::FinanceWrite],
    ),
    (
        "KASIR",
        &[Permission::FinanceRead, Permission::FinanceWrite],
    ),
    ("HR", &[Permission::HrRead, Permission::HrWrite]),
    ("SDM", &[Permission::HrRead, Permission::HrWrite]),
    (
        "PRINCIPAL",
        &[
            Permission::Approve,
            Permission::FinanceRead,
            Permission::HrRead,
            Permission::AcademicRead,
            Permission::AcademicWrite,
        ],
    ),
    (
        "HEAD",
        &[
            Permission::Approve,
            Permission::FinanceRead,
            Permission::HrRead,
            Permission::AcademicRead,
            Permission::AcademicWrite,
        ],
    ),
    (
        "KEPALA",
        &[
            Permission::Approve,
            Permission::FinanceRead,
            Permission::HrRead,
            Permission::AcademicRead,
            Permission::AcademicWrite,
        ],
    ),
    (
        "COUNSELOR",
        &[Permission::CounselingRead, Permission::AcademicRead],
    ),
    (
        "BK",
        &[Permission::CounselingRead, Permission::AcademicRead],
    ),
    (
        "TEACHER",
        &[Permission::AcademicRead, Permission::AcademicWrite],
    ),
    (
        "GURU",
        &[Permission::AcademicRead, Permission::AcademicWrite],
    ),
    (
        "STAFF",
        &[Permission::AcademicRead, Permission::AcademicWrite],
    ),
    ("HUMAS", &[Permission::ContentPublish]),
    ("PUBLISHER", &[Permission::ContentPublish]),
    ("GUARDIAN", &[Permission::PortalSelf]),
    ("STUDENT", &[Permission::PortalSelf]),
];

fn is_portal_context(auth: &AuthContext) -> bool {
    matches!(
        auth.ctx_type,
        Some(ContextScopeType::Guardian | ContextScopeType::Student)
    )
}

pub fn role_grants(role_code: Option<&str>, permission: Permission) -> bool {
    let role = role_code.unwrap_or_default().to_ascii_uppercase();
    ROLE_GRANTS
        .iter()
        .filter(|(token, _)| role.contains(token))
        .any(|(_, grants)| grants.contains(&permission))
}

/// Konteks wali/siswa hanya boleh `PortalSelf`; semua izin staf ditolak lebih dulu.
pub fn require_permission(auth: &AuthContext, permission: Permission) -> Result<(), AppError> {
    if auth.is_superadmin {
        return Ok(());
    }
    if is_portal_context(auth) && permission != Permission::PortalSelf {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Konteks wali atau siswa hanya dapat mengakses data miliknya sendiri.",
        ));
    }
    if role_grants(auth.role_code.as_deref(), permission) {
        return Ok(());
    }
    Err(AppError::forbidden(
        "PERMISSION_DENIED",
        Some("FR-CORE-01"),
        format!("Peran Anda tidak memiliki izin {}.", permission.as_str()),
    ))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use super::*;
    use crate::middleware::ADMIN_ROLES;

    const DOC: &str = "docs/system-analysis/04-roles-permissions-api.md";

    fn documented_grants() -> Vec<(String, BTreeSet<String>)> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../")
            .join(DOC);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("tidak dapat membaca {}: {error}", path.display()));
        let mut rows = Vec::new();
        let mut in_section = false;
        for line in text.lines() {
            if line.starts_with("### 4.0") {
                in_section = true;
                continue;
            }
            if in_section && line.starts_with("### ") {
                break;
            }
            if !in_section || !line.starts_with('|') {
                continue;
            }
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            if cells.len() < 4 {
                continue;
            }
            let role = cells[1];
            if role == "Role" || role.starts_with('-') {
                continue;
            }
            let grants = cells[2]
                .split(',')
                .map(|item| item.trim().to_string())
                .filter(|item| !item.is_empty())
                .collect();
            rows.push((role.to_string(), grants));
        }
        rows
    }

    fn coded_grants() -> Vec<(String, BTreeSet<String>)> {
        ROLE_GRANTS
            .iter()
            .map(|(role, grants)| {
                (
                    role.to_string(),
                    grants
                        .iter()
                        .map(|permission| permission.as_str().to_string())
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn role_grants_match_document() {
        assert_eq!(
            documented_grants(),
            coded_grants(),
            "tabel §4.0 di {DOC} harus identik dengan ROLE_GRANTS"
        );
    }

    #[test]
    fn every_permission_is_granted_somewhere() {
        for permission in Permission::ALL {
            assert!(
                ROLE_GRANTS
                    .iter()
                    .any(|(_, grants)| grants.contains(permission)),
                "{} tidak diberikan ke peran mana pun",
                permission.as_str()
            );
        }
    }

    #[test]
    fn every_role_token_has_a_row() {
        for token in ADMIN_ROLES {
            assert!(
                ROLE_GRANTS.iter().any(|(role, _)| role == token),
                "token peran {token} tidak punya baris ROLE_GRANTS"
            );
        }
    }

    #[test]
    fn restricted_roles_get_no_permission() {
        for permission in Permission::ALL {
            assert!(!role_grants(Some("PPDB_APPLICANT"), *permission));
        }
    }

    #[test]
    fn admin_token_matches_composite_roles() {
        assert!(role_grants(Some("INSTITUTION_ADMIN"), Permission::Manage));
        assert!(role_grants(Some("FOUNDATION_ADMIN"), Permission::HrWrite));
        assert!(!role_grants(Some("TEACHER"), Permission::Manage));
    }

    #[test]
    fn permission_parses_case_insensitively() {
        assert_eq!(
            Permission::from_str("finance_write"),
            Ok(Permission::FinanceWrite)
        );
        assert!(Permission::from_str("UNKNOWN").is_err());
    }
}
