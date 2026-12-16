//! Kecocokan modul dengan jenis lembaga (T-211/T-281).
//!
//! Fungsi murni: registri mengumpulkan fakta ruang kerja (kategori, jenis,
//! kapabilitas) lalu memanggil `evaluate` dengan `applies_to` dari manifest.
//! Modul yang tidak memenuhi aturan keras tidak dapat dipasang
//! (`MODULE_NOT_APPLICABLE`); yang hanya tidak disarankan tetap tampil dengan
//! label `recommended`/`optional`/`hidden`.
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppliesTo {
    /// `foundation` dan/atau `institution`.
    pub scopes: Vec<String>,
    /// `*` atau daftar kategori lembaga.
    pub categories: Vec<String>,
    pub include_types: Vec<String>,
    pub exclude_types: Vec<String>,
    pub requires_capabilities: Vec<String>,
    /// Kategori -> `required`/`recommended`/`optional`/`hidden`.
    pub fit: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspaceFacts {
    /// `foundation` atau `institution`.
    pub scope: String,
    pub category: Option<String>,
    pub institution_type: Option<String>,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applicability {
    /// `required`, `recommended`, `optional`, atau `hidden`.
    pub fit: String,
    pub installable: bool,
    pub reason: Option<String>,
}

impl Applicability {
    fn blocked(reason: String) -> Self {
        Self {
            fit: "hidden".to_string(),
            installable: false,
            reason: Some(reason),
        }
    }
}

pub fn evaluate(applies_to: &AppliesTo, facts: &WorkspaceFacts) -> Applicability {
    if !applies_to.scopes.is_empty() && !applies_to.scopes.iter().any(|s| s == &facts.scope) {
        return Applicability::blocked(format!(
            "Modul hanya untuk ruang kerja {}.",
            applies_to.scopes.join("/")
        ));
    }

    // Yayasan tidak punya kategori/jenis lembaga; aturan kategori dilewati.
    if facts.scope == "institution" {
        let category = facts.category.as_deref().unwrap_or_default();
        if !applies_to.categories.is_empty()
            && !applies_to
                .categories
                .iter()
                .any(|c| c == "*" || c == category)
        {
            return Applicability::blocked(format!(
                "Modul tidak berlaku untuk lembaga kategori {category}."
            ));
        }
        if let Some(kind) = facts.institution_type.as_deref() {
            if applies_to.exclude_types.iter().any(|t| t == kind) {
                return Applicability::blocked(format!(
                    "Modul tidak berlaku untuk jenis lembaga {kind}."
                ));
            }
            if !applies_to.include_types.is_empty()
                && !applies_to.include_types.iter().any(|t| t == kind)
            {
                return Applicability::blocked(format!(
                    "Modul hanya untuk jenis lembaga {}.",
                    applies_to.include_types.join(", ")
                ));
            }
        }
    }

    let missing: Vec<&str> = applies_to
        .requires_capabilities
        .iter()
        .filter(|need| !facts.capabilities.iter().any(|have| have == *need))
        .map(String::as_str)
        .collect();
    if !missing.is_empty() {
        return Applicability::blocked(format!(
            "Modul membutuhkan kapabilitas lembaga: {}.",
            missing.join(", ")
        ));
    }

    let fit = facts
        .category
        .as_deref()
        .and_then(|category| applies_to.fit.get(category))
        .cloned()
        .unwrap_or_else(|| "optional".to_string());
    Applicability {
        fit,
        installable: true,
        reason: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn applies(categories: &[&str]) -> AppliesTo {
        AppliesTo {
            scopes: vec!["institution".to_string()],
            categories: categories.iter().map(|c| c.to_string()).collect(),
            ..AppliesTo::default()
        }
    }

    fn facts(category: &str) -> WorkspaceFacts {
        WorkspaceFacts {
            scope: "institution".to_string(),
            category: Some(category.to_string()),
            institution_type: None,
            capabilities: Vec::new(),
        }
    }

    #[test]
    fn matrix_rejects_higher_ed_module_at_formal_school() {
        let verdict = evaluate(&applies(&["HIGHER_ED"]), &facts("FORMAL"));
        assert!(!verdict.installable);
        assert_eq!(verdict.fit, "hidden");
        assert!(verdict.reason.unwrap().contains("FORMAL"));
    }

    #[test]
    fn matrix_accepts_higher_ed_module_at_university() {
        let verdict = evaluate(&applies(&["HIGHER_ED"]), &facts("HIGHER_ED"));
        assert!(verdict.installable);
    }

    #[test]
    fn wildcard_module_applies_everywhere() {
        for category in ["FORMAL", "PESANTREN", "DINIYAH", "NON_FORMAL", "HIGHER_ED"] {
            assert!(evaluate(&applies(&["*"]), &facts(category)).installable);
        }
    }

    #[test]
    fn boarding_requires_capability() {
        let mut applies_to = applies(&["*"]);
        applies_to.requires_capabilities = vec!["boarding".to_string()];
        let without = evaluate(&applies_to, &facts("FORMAL"));
        assert!(!without.installable);
        assert!(without.reason.unwrap().contains("boarding"));

        let mut with = facts("FORMAL");
        with.capabilities = vec!["boarding".to_string()];
        assert!(evaluate(&applies_to, &with).installable);
    }

    #[test]
    fn foundation_scope_ignores_category_rules() {
        let mut applies_to = applies(&["HIGHER_ED"]);
        applies_to.scopes = vec!["foundation".to_string(), "institution".to_string()];
        let mut foundation = facts("FORMAL");
        foundation.scope = "foundation".to_string();
        assert!(evaluate(&applies_to, &foundation).installable);
    }

    #[test]
    fn institution_type_include_and_exclude() {
        let mut applies_to = applies(&["*"]);
        applies_to.include_types = vec!["SMK".to_string()];
        let mut smk = facts("FORMAL");
        smk.institution_type = Some("SMK".to_string());
        assert!(evaluate(&applies_to, &smk).installable);
        let mut sd = facts("FORMAL");
        sd.institution_type = Some("SD".to_string());
        assert!(!evaluate(&applies_to, &sd).installable);

        let mut excluded = applies(&["*"]);
        excluded.exclude_types = vec!["PAUD".to_string()];
        let mut paud = facts("FORMAL");
        paud.institution_type = Some("PAUD".to_string());
        assert!(!evaluate(&excluded, &paud).installable);
    }

    #[test]
    fn fit_labels_follow_manifest() {
        let mut applies_to = applies(&["*"]);
        applies_to
            .fit
            .insert("PESANTREN".to_string(), "required".to_string());
        applies_to
            .fit
            .insert("HIGHER_ED".to_string(), "hidden".to_string());
        assert_eq!(evaluate(&applies_to, &facts("PESANTREN")).fit, "required");
        assert_eq!(evaluate(&applies_to, &facts("HIGHER_ED")).fit, "hidden");
        assert_eq!(evaluate(&applies_to, &facts("FORMAL")).fit, "optional");
    }

    #[test]
    fn scope_mismatch_blocks() {
        let mut applies_to = applies(&["*"]);
        applies_to.scopes = vec!["foundation".to_string()];
        assert!(!evaluate(&applies_to, &facts("FORMAL")).installable);
    }
}
