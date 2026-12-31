//! Permission model and role → permission mapping.
//!
//! The only source of the mapping is [`ROLE_GRANTS`]. The same canonical table is
//! written in `docs/system-analysis/04-roles-permissions-api.md` §4.0 and the
//! `role_grants_match_document` test ensures the two do not diverge.

use std::str::FromStr;

use edutren_shared::AppError;
use serde::{Deserialize, Serialize};

use crate::middleware::{AuthContext, ContextScopeType};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Permission {
    /// Configuration of modules, users, domains, and binaries (ADMIN).
    Manage,
    /// Decides approvals, official reports (berita acara), or issuance.
    Approve,
    FinanceRead,
    FinanceWrite,
    HrRead,
    HrWrite,
    AcademicRead,
    AcademicWrite,
    /// Reads marks, learning results, and exam answers.
    TeachingRead,
    /// Fills them in: the work of teachers, overseen by heads.
    TeachingWrite,
    CounselingRead,
    CounselingWrite,
    ContentPublish,
    /// Own data only (guardian/student portal).
    PortalSelf,
    /// Self-service actions for staff and portal: request leave/claims, take exams,
    /// vote, record reading. The actor identity still comes from the token.
    SelfService,
    /// Processes correspondence (templates, requests, incoming/outgoing letters, dispositions).
    LetterProcess,
    /// Shop/cooperative cashier transactions (separate from school finance).
    StoreSell,
    /// Manages products, prices, stock, suppliers, and purchasing of the shop/cooperative.
    StoreManage,
    /// Manages assets, repair tickets, loans, and facilities warehouse stock.
    AssetManage,
    /// Posts (locks) payroll periods.
    PayrollPost,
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
        Self::TeachingRead,
        Self::TeachingWrite,
        Self::CounselingRead,
        Self::CounselingWrite,
        Self::ContentPublish,
        Self::PortalSelf,
        Self::SelfService,
        Self::LetterProcess,
        Self::StoreSell,
        Self::StoreManage,
        Self::AssetManage,
        Self::PayrollPost,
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
            Self::TeachingRead => "TEACHING_READ",
            Self::TeachingWrite => "TEACHING_WRITE",
            Self::CounselingRead => "COUNSELING_READ",
            Self::CounselingWrite => "COUNSELING_WRITE",
            Self::ContentPublish => "CONTENT_PUBLISH",
            Self::PortalSelf => "PORTAL_SELF",
            Self::SelfService => "SELF_SERVICE",
            Self::LetterProcess => "LETTER_PROCESS",
            Self::StoreSell => "STORE_SELL",
            Self::StoreManage => "STORE_MANAGE",
            Self::AssetManage => "ASSET_MANAGE",
            Self::PayrollPost => "PAYROLL_POST",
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

/// Role tokens that satisfy each permission. Matching uses `contains` like
/// `require_roles`, so `INSTITUTION_ADMIN` and `FOUNDATION_ADMIN` satisfy `ADMIN`. What a
/// `FOUNDATION_ADMIN` may write in module data is narrowed by [`crate::foundation_policy`].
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
            Permission::TeachingRead,
            Permission::TeachingWrite,
            Permission::CounselingRead,
            Permission::CounselingWrite,
            Permission::ContentPublish,
            Permission::SelfService,
            Permission::LetterProcess,
            Permission::StoreSell,
            Permission::StoreManage,
            Permission::AssetManage,
            Permission::PayrollPost,
        ],
    ),
    (
        "TREASURER",
        &[
            Permission::FinanceRead,
            Permission::FinanceWrite,
            Permission::PayrollPost,
            Permission::SelfService,
        ],
    ),
    (
        "BENDAHARA",
        &[
            Permission::FinanceRead,
            Permission::FinanceWrite,
            Permission::PayrollPost,
            Permission::SelfService,
        ],
    ),
    (
        "FINANCE",
        &[
            Permission::FinanceRead,
            Permission::FinanceWrite,
            Permission::PayrollPost,
            Permission::SelfService,
        ],
    ),
    ("CASHIER", &[Permission::StoreSell, Permission::SelfService]),
    ("KASIR", &[Permission::StoreSell, Permission::SelfService]),
    (
        "STORE_MANAGER",
        &[
            Permission::StoreSell,
            Permission::StoreManage,
            Permission::SelfService,
        ],
    ),
    (
        "HR",
        &[
            Permission::HrRead,
            Permission::HrWrite,
            Permission::LetterProcess,
            Permission::SelfService,
        ],
    ),
    (
        "SDM",
        &[
            Permission::HrRead,
            Permission::HrWrite,
            Permission::LetterProcess,
            Permission::SelfService,
        ],
    ),
    (
        "PRINCIPAL",
        &[
            Permission::Approve,
            Permission::FinanceRead,
            Permission::HrRead,
            Permission::AcademicRead,
            Permission::AcademicWrite,
            Permission::TeachingRead,
            Permission::TeachingWrite,
            Permission::LetterProcess,
            Permission::SelfService,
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
            Permission::TeachingRead,
            Permission::TeachingWrite,
            Permission::LetterProcess,
            Permission::SelfService,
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
            Permission::TeachingRead,
            Permission::TeachingWrite,
            Permission::LetterProcess,
            Permission::SelfService,
        ],
    ),
    (
        "COUNSELOR",
        &[
            Permission::CounselingRead,
            Permission::CounselingWrite,
            Permission::AcademicRead,
            Permission::SelfService,
        ],
    ),
    (
        "BK",
        &[
            Permission::CounselingRead,
            Permission::CounselingWrite,
            Permission::AcademicRead,
            Permission::SelfService,
        ],
    ),
    (
        "TEACHER",
        &[
            Permission::AcademicRead,
            Permission::AcademicWrite,
            Permission::TeachingRead,
            Permission::TeachingWrite,
            Permission::SelfService,
        ],
    ),
    (
        "GURU",
        &[
            Permission::AcademicRead,
            Permission::AcademicWrite,
            Permission::TeachingRead,
            Permission::TeachingWrite,
            Permission::SelfService,
        ],
    ),
    (
        "STAFF",
        &[
            Permission::AcademicRead,
            Permission::AcademicWrite,
            Permission::LetterProcess,
            Permission::SelfService,
        ],
    ),
    (
        "OPERATOR",
        &[
            Permission::AcademicRead,
            Permission::AcademicWrite,
            Permission::HrRead,
            Permission::SelfService,
        ],
    ),
    (
        "LIBRARIAN",
        &[
            Permission::AcademicRead,
            Permission::AcademicWrite,
            Permission::SelfService,
        ],
    ),
    (
        "FACILITY",
        &[Permission::AssetManage, Permission::SelfService],
    ),
    (
        "MUSYRIF",
        &[
            Permission::AcademicRead,
            Permission::AcademicWrite,
            Permission::SelfService,
        ],
    ),
    (
        "HEALTH_OFFICER",
        &[
            Permission::AcademicRead,
            Permission::AcademicWrite,
            Permission::SelfService,
        ],
    ),
    (
        "HUMAS",
        &[Permission::ContentPublish, Permission::SelfService],
    ),
    (
        "PUBLISHER",
        &[Permission::ContentPublish, Permission::SelfService],
    ),
    (
        "GUARDIAN",
        &[Permission::PortalSelf, Permission::SelfService],
    ),
    (
        "STUDENT",
        &[Permission::PortalSelf, Permission::SelfService],
    ),
];

pub fn is_portal_context(auth: &AuthContext) -> bool {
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

/// Role codes that have an exact `ROLE_GRANTS` row (including old aliases such as
/// `KEPALA`). Custom roles that happen to contain that token are not treated as built-in.
pub fn role_is_static_token(role_code: &str) -> bool {
    let role = role_code.to_ascii_uppercase();
    ROLE_GRANTS.iter().any(|(token, _)| *token == role)
}

/// Permissions the static catalog carries for a built-in role.
pub fn static_role_permissions(role_code: &str) -> Vec<String> {
    Permission::ALL
        .iter()
        .filter(|permission| role_grants(Some(role_code), **permission))
        .map(|permission| permission.as_str().to_string())
        .collect()
}

/// Effective request permissions: token claims win, the static catalog is the fallback.
///
/// The token carries the result resolved at login (built-in *or* custom roles in the active
/// workspace). `None` only happens with old/pre-resolution tokens, and in that case
/// static matching keeps the previous behavior.
pub fn auth_grants(auth: &AuthContext, permission: Permission) -> bool {
    match auth.permissions.as_deref() {
        Some(permissions) => permissions
            .iter()
            .any(|granted| granted.eq_ignore_ascii_case(permission.as_str())),
        None => role_grants(auth.role_code.as_deref(), permission),
    }
}

/// Roles that hold `ACADEMIC_WRITE` for grades, attendance, or their own service, not to run the
/// academic office: the timetable, who advises whom, and what a student already passed.
const NOT_THE_OFFICE: [&str; 5] = ["TEACHER", "GURU", "MUSYRIF", "LIBRARIAN", "HEALTH_OFFICER"];

/// May this account run the academic office (admin, head, or administration)?
pub fn runs_academics(auth: &AuthContext) -> bool {
    auth.is_superadmin
        || (auth_grants(auth, Permission::AcademicWrite)
            && !auth
                .role_code
                .as_deref()
                .is_some_and(|role| NOT_THE_OFFICE.contains(&role.to_ascii_uppercase().as_str())))
}

/// Refuse a change that only the academic office makes.
pub fn require_academic_office(auth: &AuthContext) -> Result<(), AppError> {
    if runs_academics(auth) {
        return Ok(());
    }
    Err(AppError::forbidden(
        "ACADEMIC_OFFICE_ONLY",
        Some("FR-CORE-01"),
        "Data ini hanya diubah admin lembaga, kepala, atau tata usaha.",
    ))
}

/// List/detail read gate: any one permission in `permissions` is enough.
///
/// The `require_any_permission` counterpart for GET, with two intentional differences:
/// portal contexts (guardian/student) are still rejected because their data is read through
/// `/portal/*` with identity filtering, and the error message names the read permission.
pub fn require_read_permission(
    auth: &AuthContext,
    permissions: &[Permission],
) -> Result<(), AppError> {
    if auth.is_superadmin {
        return Ok(());
    }
    if is_portal_context(auth) {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Konteks wali atau siswa hanya dapat mengakses data miliknya sendiri lewat portal.",
        ));
    }
    if permissions
        .iter()
        .any(|permission| auth_grants(auth, *permission))
    {
        return Ok(());
    }
    let labels: Vec<&str> = permissions
        .iter()
        .map(|permission| permission.as_str())
        .collect();
    Err(AppError::forbidden(
        "PERMISSION_DENIED",
        Some("FR-CORE-01"),
        format!(
            "Peran Anda tidak memiliki izin baca {}.",
            labels.join(" atau ")
        ),
    ))
}

/// Guardian/student contexts may only use `PortalSelf`/`SelfService`; staff permissions are rejected first.
pub fn require_permission(auth: &AuthContext, permission: Permission) -> Result<(), AppError> {
    if auth.is_superadmin {
        return Ok(());
    }
    if is_portal_context(auth)
        && !matches!(permission, Permission::PortalSelf | Permission::SelfService)
    {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Konteks wali atau siswa hanya dapat mengakses data miliknya sendiri.",
        ));
    }
    if auth_grants(auth, permission) {
        return Ok(());
    }
    Err(AppError::forbidden(
        "PERMISSION_DENIED",
        Some("FR-CORE-01"),
        format!("Peran Anda tidak memiliki izin {}.", permission.as_str()),
    ))
}

/// Any one permission in the list is enough to pass (e.g. a leave decision: `Approve`
/// or `HrWrite`).
pub fn require_any_permission(
    auth: &AuthContext,
    permissions: &[Permission],
) -> Result<(), AppError> {
    if auth.is_superadmin {
        return Ok(());
    }
    if is_portal_context(auth) {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Konteks wali atau siswa hanya dapat mengakses data miliknya sendiri.",
        ));
    }
    if permissions
        .iter()
        .any(|permission| auth_grants(auth, *permission))
    {
        return Ok(());
    }
    Err(AppError::forbidden(
        "PERMISSION_DENIED",
        Some("FR-CORE-01"),
        "Peran Anda tidak memiliki izin untuk aksi ini.",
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
    fn token_permissions_replace_static_grants() {
        let mut auth = crate::middleware::AuthContext::system(
            uuid::Uuid::now_v7(),
            None,
            Some(uuid::Uuid::now_v7()),
        );
        auth.role_code = Some("AUDITOR_INTERNAL".to_string());
        // Custom roles: permissions come from the token claims, not from code substrings.
        auth.permissions = Some(vec!["ACADEMIC_READ".to_string()]);
        assert!(auth_grants(&auth, Permission::AcademicRead));
        assert!(!auth_grants(&auth, Permission::Manage));

        // Old tokens without permission claims fall back to the static catalog.
        auth.role_code = Some("TEACHER".to_string());
        auth.permissions = None;
        assert!(auth_grants(&auth, Permission::AcademicRead));
        assert!(!auth_grants(&auth, Permission::Manage));
    }

    #[test]
    fn static_permissions_cover_custom_role_cardinality() {
        let teacher = static_role_permissions("TEACHER");
        assert!(teacher.contains(&"ACADEMIC_READ".to_string()));
        assert!(!teacher.contains(&"MANAGE".to_string()));
        assert!(static_role_permissions("AUDITOR_INTERNAL").is_empty());
    }

    #[test]
    fn admin_token_matches_composite_roles() {
        assert!(role_grants(Some("INSTITUTION_ADMIN"), Permission::Manage));
        assert!(role_grants(Some("FOUNDATION_ADMIN"), Permission::HrWrite));
        assert!(!role_grants(Some("TEACHER"), Permission::Manage));
    }

    #[test]
    fn any_permission_accepts_hr_or_head() {
        fn staff(role: &str) -> crate::middleware::AuthContext {
            let mut auth = crate::middleware::AuthContext::system(
                uuid::Uuid::now_v7(),
                None,
                Some(uuid::Uuid::now_v7()),
            );
            auth.role_code = Some(role.to_string());
            auth
        }
        let leave = [Permission::Approve, Permission::HrWrite];
        assert!(require_any_permission(&staff("HR"), &leave).is_ok());
        assert!(require_any_permission(&staff("PRINCIPAL"), &leave).is_ok());
        assert!(require_any_permission(&staff("TEACHER"), &leave).is_err());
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
