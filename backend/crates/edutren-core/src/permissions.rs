//! Model izin (permission) dan pemetaan peran → izin.
//!
//! Satu-satunya sumber pemetaan ada di [`ROLE_GRANTS`]. Tabel kanonik yang sama
//! ditulis di `docs/system-analysis/04-roles-permissions-api.md` §4.0 dan uji
//! `role_grants_match_document` memastikan keduanya tidak menyimpang.

use std::str::FromStr;

use edutren_shared::AppError;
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
    CounselingWrite,
    ContentPublish,
    /// Hanya data milik sendiri (portal wali/siswa).
    PortalSelf,
    /// Aksi swalayan staf maupun portal: mengajukan cuti/klaim, mengikuti ujian,
    /// memilih, mencatat bacaan. Identitas pelaku tetap dari token.
    SelfService,
    /// Memproses persuratan (templat, ajuan, surat masuk/keluar, disposisi).
    LetterProcess,
    /// Transaksi kasir toko/koperasi (terpisah dari keuangan sekolah).
    StoreSell,
    /// Pengelolaan produk, harga, stok, pemasok, dan pembelian toko/koperasi.
    StoreManage,
    /// Pengelolaan aset, tiket perbaikan, peminjaman, dan stok gudang sarpras.
    AssetManage,
    /// Memposting (mengunci) periode gaji.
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
            Permission::SelfService,
        ],
    ),
    (
        "GURU",
        &[
            Permission::AcademicRead,
            Permission::AcademicWrite,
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

/// Kode peran yang punya baris `ROLE_GRANTS` persis (termasuk alias lama seperti
/// `KEPALA`). Peran kustom yang kebetulan mengandung token itu tidak dianggap bawaan.
pub fn role_is_static_token(role_code: &str) -> bool {
    let role = role_code.to_ascii_uppercase();
    ROLE_GRANTS.iter().any(|(token, _)| *token == role)
}

/// Izin yang dibawa katalog statis untuk sebuah peran bawaan.
pub fn static_role_permissions(role_code: &str) -> Vec<String> {
    Permission::ALL
        .iter()
        .filter(|permission| role_grants(Some(role_code), **permission))
        .map(|permission| permission.as_str().to_string())
        .collect()
}

/// Izin efektif permintaan: klaim token menang, katalog statis sebagai cadangan.
///
/// Token membawa hasil resolusi saat login (peran bawaan *atau* kustom pada ruang
/// kerja aktif). `None` hanya terjadi pada token lama/sebelum resolusi, dan saat itu
/// pencocokan statis mempertahankan perilaku sebelumnya.
pub fn auth_grants(auth: &AuthContext, permission: Permission) -> bool {
    match auth.permissions.as_deref() {
        Some(permissions) => permissions
            .iter()
            .any(|granted| granted.eq_ignore_ascii_case(permission.as_str())),
        None => role_grants(auth.role_code.as_deref(), permission),
    }
}

/// Gerbang baca daftar/detail: cukup salah satu izin pada `permissions`.
///
/// Padanan `require_any_permission` untuk GET, dengan dua beda yang disengaja:
/// konteks portal (wali/siswa) tetap ditolak karena data mereka dibaca lewat
/// `/portal/*` dengan penyaringan identitas, dan pesan galatnya menyebut izin baca.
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

/// Konteks wali/siswa hanya boleh `PortalSelf`/`SelfService`; izin staf ditolak lebih dulu.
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

/// Salah satu izin dalam daftar cukup untuk lolos (mis. keputusan cuti: `Approve`
/// atau `HrWrite`).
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
        // Peran kustom: izin datang dari klaim token, bukan dari substring kode.
        auth.permissions = Some(vec!["ACADEMIC_READ".to_string()]);
        assert!(auth_grants(&auth, Permission::AcademicRead));
        assert!(!auth_grants(&auth, Permission::Manage));

        // Token lama tanpa klaim izin jatuh ke katalog statis.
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
