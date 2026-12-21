//! Module packages per institution type.
//!
//! Package suggestions during onboarding: the list of modules common for an institution category.
//! Installation still goes through the dependency resolver and the fit engine,
//! so modules that do not apply are skipped automatically.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bundle {
    pub id: &'static str,
    pub category: &'static str,
    pub label: &'static str,
    pub modules: &'static [&'static str],
}

pub const BUNDLES: &[Bundle] = &[
    Bundle {
        id: "formal",
        category: "FORMAL",
        label: "Sekolah Formal",
        modules: &[
            "students",
            "employees",
            "academic",
            "attendance",
            "invoicing",
            "approvals",
            "library",
        ],
    },
    Bundle {
        id: "pesantren",
        category: "PESANTREN",
        label: "Pesantren / Diniyah",
        modules: &[
            "students",
            "employees",
            "academic",
            "attendance",
            "boarding",
            "counseling",
            "invoicing",
            "approvals",
        ],
    },
    Bundle {
        id: "non_formal",
        category: "NON_FORMAL",
        label: "Kursus / PKBM",
        modules: &["students", "courses", "employees", "invoicing", "approvals"],
    },
    Bundle {
        id: "higher_ed",
        category: "HIGHER_ED",
        label: "Perguruan Tinggi / Akademi",
        modules: &[
            "students",
            "employees",
            "academic",
            "student_affairs",
            "pddikti_connector",
            "repository",
            "quality_assurance",
            "lppm_activities",
            "invoicing",
            "approvals",
            "library",
        ],
    },
];

pub fn bundle_for(category: &str) -> Option<&'static Bundle> {
    BUNDLES.iter().find(|bundle| bundle.category == category)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundle_targets_a_known_category_and_module() {
        let known: Vec<&str> = crate::ALL_MODULES
            .iter()
            .map(|code| code.as_str())
            .collect();
        for bundle in BUNDLES {
            assert!(
                matches!(
                    bundle.category,
                    "FORMAL" | "PESANTREN" | "DINIYAH" | "NON_FORMAL" | "HIGHER_ED"
                ),
                "kategori bundle {} tidak dikenal",
                bundle.category
            );
            for module in bundle.modules {
                assert!(
                    known.contains(module),
                    "modul {module} tidak ada di katalog"
                );
            }
        }
    }

    #[test]
    fn formal_bundle_excludes_higher_ed_modules() {
        let bundle = bundle_for("FORMAL").expect("paket formal");
        for module in ["pddikti_connector", "repository", "lppm_activities"] {
            assert!(!bundle.modules.contains(&module));
        }
        assert!(
            bundle_for("HIGHER_ED")
                .expect("paket PT")
                .modules
                .contains(&"pddikti_connector")
        );
    }
}
