//! Module dependency resolver.
//!
//! Pure functions without a database: the registry calls them with the manifest catalog
//! and the list of installed modules. Covers `requires` (with version ranges),
//! `recommends`, `conflicts`, `provides/requires` capabilities, prerequisites that
//! may be met by the foundation (`inheritable`), cycle detection, and
//! install/uninstall plans as a list of steps with displayable reasons.
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    pub module: String,
    pub version: Option<String>,
    pub inheritable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityNeed {
    pub capability: String,
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleSpec {
    pub id: String,
    pub version: String,
    pub requires: Vec<Dependency>,
    pub recommends: Vec<String>,
    pub conflicts: Vec<String>,
    pub provides: Vec<String>,
    pub needs: Vec<CapabilityNeed>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledModule {
    pub id: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolveProblem {
    UnknownModule(String),
    Cycle(Vec<String>),
    Conflict {
        module: String,
        with: String,
    },
    MissingDependency {
        module: String,
        requires: String,
    },
    MissingCapability {
        module: String,
        capability: String,
    },
    VersionMismatch {
        module: String,
        required: String,
        actual: String,
    },
    DependentActive {
        module: String,
        requires: String,
    },
}

impl ResolveProblem {
    pub const fn code(&self) -> &'static str {
        match self {
            Self::UnknownModule(_) => "MODULE_NOT_FOUND",
            Self::Cycle(_) => "MODULE_CYCLE",
            Self::Conflict { .. } => "MODULE_CONFLICT",
            Self::MissingDependency { .. } => "MODULE_DEPENDENCY_MISSING",
            Self::MissingCapability { .. } => "MODULE_CAPABILITY_MISSING",
            Self::VersionMismatch { .. } => "MODULE_VERSION_INCOMPATIBLE",
            Self::DependentActive { .. } => "MODULE_DEPENDENT_ACTIVE",
        }
    }

    /// Display-ready message for admins (used by the API and the UI preview).
    pub fn message(&self) -> String {
        match self {
            Self::UnknownModule(module) => format!("Modul '{module}' tidak ada di katalog."),
            Self::Cycle(path) => {
                format!("Dependensi melingkar: {}.", path.join(" -> "))
            }
            Self::Conflict { module, with } => {
                format!("Modul '{module}' tidak boleh dipasang bersama '{with}'.")
            }
            Self::MissingDependency { module, requires } => {
                format!("Modul '{module}' membutuhkan '{requires}' yang tidak ada di katalog.")
            }
            Self::MissingCapability { module, capability } => format!(
                "Modul '{module}' membutuhkan layanan '{capability}', tetapi belum ada modul yang menyediakannya."
            ),
            Self::VersionMismatch {
                module,
                required,
                actual,
            } => format!("Versi modul '{module}' {actual} tidak memenuhi kebutuhan '{required}'."),
            Self::DependentActive { module, requires } => format!(
                "Modul '{requires}' masih dibutuhkan '{module}' yang aktif. Copot '{module}' lebih dulu."
            ),
        }
    }
}

/// Install plan: `steps` are already ordered (prerequisites first).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstallPlan {
    pub steps: Vec<String>,
    pub recommended: Vec<String>,
    /// Optional capabilities without a provider yet; related features are hidden.
    pub unavailable_optional: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DisablePlan {
    pub soft_dependents: Vec<String>,
}

struct Resolver<'a> {
    specs: BTreeMap<&'a str, &'a ModuleSpec>,
    local: BTreeMap<&'a str, &'a InstalledModule>,
    inherited: BTreeMap<&'a str, &'a InstalledModule>,
    planned: Vec<String>,
    state: BTreeMap<String, u8>,
    problems: Vec<ResolveProblem>,
}

impl<'a> Resolver<'a> {
    fn installed_anywhere(&self, id: &str) -> bool {
        self.local.contains_key(id) || self.inherited.contains_key(id)
    }

    fn visit(&mut self, id: &str, stack: &mut Vec<String>) {
        match self.state.get(id) {
            Some(2) => return,
            Some(1) => {
                let start = stack.iter().position(|node| node == id).unwrap_or(0);
                let mut path = stack[start..].to_vec();
                path.push(id.to_string());
                self.problems.push(ResolveProblem::Cycle(path));
                return;
            }
            _ => {}
        }
        let Some(spec) = self.specs.get(id).copied() else {
            self.problems
                .push(ResolveProblem::UnknownModule(id.to_string()));
            return;
        };
        self.state.insert(id.to_string(), 1);
        stack.push(id.to_string());
        let requires = spec.requires.clone();
        for dep in &requires {
            if let Some(installed) = self.local.get(dep.module.as_str()) {
                self.check_version(&dep.module, dep.version.as_deref(), &installed.version);
                continue;
            }
            if dep.inheritable
                && let Some(installed) = self.inherited.get(dep.module.as_str())
            {
                self.check_version(&dep.module, dep.version.as_deref(), &installed.version);
                continue;
            }
            if self.specs.contains_key(dep.module.as_str()) {
                let required = dep.version.as_deref();
                let available = self
                    .specs
                    .get(dep.module.as_str())
                    .map(|spec| spec.version.clone());
                if let Some(available) = available {
                    self.check_version(&dep.module, required, &available);
                }
                self.visit(&dep.module, stack);
            } else {
                self.problems.push(ResolveProblem::MissingDependency {
                    module: id.to_string(),
                    requires: dep.module.clone(),
                });
            }
        }
        stack.pop();
        self.state.insert(id.to_string(), 2);
        self.planned.push(id.to_string());
    }

    fn check_version(&mut self, module: &str, required: Option<&str>, actual: &str) {
        let Some(required) = required.filter(|value| !value.trim().is_empty()) else {
            return;
        };
        if !version_satisfies(actual, required) {
            self.problems.push(ResolveProblem::VersionMismatch {
                module: module.to_string(),
                required: required.to_string(),
                actual: actual.to_string(),
            });
        }
    }
}

pub fn resolve_install(
    target: &str,
    catalog: &[ModuleSpec],
    local: &[InstalledModule],
    inherited: &[InstalledModule],
) -> Result<InstallPlan, Vec<ResolveProblem>> {
    let specs: BTreeMap<&str, &ModuleSpec> = catalog
        .iter()
        .map(|spec| (spec.id.as_str(), spec))
        .collect();
    if !specs.contains_key(target) {
        return Err(vec![ResolveProblem::UnknownModule(target.to_string())]);
    }
    let mut resolver = Resolver {
        specs,
        local: local.iter().map(|m| (m.id.as_str(), m)).collect(),
        inherited: inherited.iter().map(|m| (m.id.as_str(), m)).collect(),
        planned: Vec::new(),
        state: BTreeMap::new(),
        problems: Vec::new(),
    };
    resolver.visit(target, &mut Vec::new());

    check_conflicts(&mut resolver);
    let unavailable_optional = check_capabilities(&mut resolver);
    let mut recommended = Vec::new();
    for id in &resolver.planned {
        if let Some(spec) = resolver.specs.get(id.as_str()) {
            for candidate in &spec.recommends {
                if !resolver.installed_anywhere(candidate)
                    && !resolver.planned.iter().any(|planned| planned == candidate)
                    && !recommended.contains(candidate)
                {
                    recommended.push(candidate.clone());
                }
            }
        }
    }
    dedupe(&mut resolver.problems);
    if !resolver.problems.is_empty() {
        return Err(resolver.problems);
    }
    Ok(InstallPlan {
        steps: resolver.planned,
        recommended,
        unavailable_optional,
    })
}

fn check_conflicts(resolver: &mut Resolver<'_>) {
    let mut problems = Vec::new();
    for id in &resolver.planned {
        let Some(spec) = resolver.specs.get(id.as_str()).copied() else {
            continue;
        };
        for other in &spec.conflicts {
            if resolver.local.contains_key(other.as_str())
                || resolver.planned.iter().any(|planned| planned == other)
            {
                problems.push(ResolveProblem::Conflict {
                    module: id.clone(),
                    with: other.clone(),
                });
            }
        }
        for (other_id, other) in &resolver.specs {
            if *other_id != id.as_str()
                && other.conflicts.iter().any(|conflict| conflict == id)
                && (resolver.local.contains_key(other_id)
                    || resolver.planned.iter().any(|planned| planned == other_id))
            {
                problems.push(ResolveProblem::Conflict {
                    module: id.clone(),
                    with: (*other_id).to_string(),
                });
            }
        }
    }
    resolver.problems.extend(problems);
}

fn check_capabilities(resolver: &mut Resolver<'_>) -> Vec<String> {
    let mut providers: Vec<String> = Vec::new();
    for id in resolver.local.keys().chain(resolver.inherited.keys()) {
        if let Some(spec) = resolver.specs.get(*id) {
            providers.extend(spec.provides.iter().cloned());
        }
    }
    for id in &resolver.planned {
        if let Some(spec) = resolver.specs.get(id.as_str()) {
            providers.extend(spec.provides.iter().cloned());
        }
    }
    let mut unavailable = Vec::new();
    let mut missing = Vec::new();
    for id in &resolver.planned {
        let Some(spec) = resolver.specs.get(id.as_str()).copied() else {
            continue;
        };
        for need in &spec.needs {
            if providers.contains(&need.capability) {
                continue;
            }
            if need.optional {
                if !unavailable.contains(&need.capability) {
                    unavailable.push(need.capability.clone());
                }
            } else {
                missing.push(ResolveProblem::MissingCapability {
                    module: id.clone(),
                    capability: need.capability.clone(),
                });
            }
        }
    }
    resolver.problems.extend(missing);
    unavailable
}

/// Uninstall plan: fails when an active module needs the target.
pub fn resolve_disable(
    target: &str,
    catalog: &[ModuleSpec],
    local: &[InstalledModule],
) -> Result<DisablePlan, Vec<ResolveProblem>> {
    let specs: BTreeMap<&str, &ModuleSpec> = catalog
        .iter()
        .map(|spec| (spec.id.as_str(), spec))
        .collect();
    let mut hard = Vec::new();
    let mut soft = Vec::new();
    for module in local.iter().filter(|module| module.id != target) {
        let Some(spec) = specs.get(module.id.as_str()) else {
            continue;
        };
        if spec.requires.iter().any(|dep| dep.module == target) {
            hard.push(module.id.clone());
        } else if spec.recommends.iter().any(|dep| dep == target) {
            soft.push(module.id.clone());
        }
    }
    if hard.is_empty() {
        return Ok(DisablePlan {
            soft_dependents: soft,
        });
    }
    Err(hard
        .into_iter()
        .map(|module| ResolveProblem::DependentActive {
            module,
            requires: target.to_string(),
        })
        .collect())
}

fn dedupe(problems: &mut Vec<ResolveProblem>) {
    problems.sort_by_key(|problem| format!("{problem:?}"));
    problems.dedup();
}

type Version = (u64, u64, u64);

fn parse_version(value: &str) -> Option<Version> {
    let value = value.trim().trim_start_matches('v');
    let mut parts = value.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    if parts.any(|part| !part.is_empty()) {
        return None;
    }
    Some((major, minor, patch))
}

/// Supported ranges: empty/`*`, exact, `^`, `~`, `>=`, `>`, `<=`, `<`, `=`.
/// Dependencies only name Edutren module versions (no prerelease/build).
pub fn version_satisfies(version: &str, requirement: &str) -> bool {
    let requirement = requirement.trim();
    if requirement.is_empty() || requirement == "*" {
        return true;
    }
    let Some(actual) = parse_version(version) else {
        return false;
    };
    let (operator, rest) = if let Some(rest) = requirement.strip_prefix(">=") {
        (">=", rest)
    } else if let Some(rest) = requirement.strip_prefix("<=") {
        ("<=", rest)
    } else if let Some(rest) = requirement.strip_prefix('>') {
        (">", rest)
    } else if let Some(rest) = requirement.strip_prefix('<') {
        ("<", rest)
    } else if let Some(rest) = requirement.strip_prefix('^') {
        ("^", rest)
    } else if let Some(rest) = requirement.strip_prefix('~') {
        ("~", rest)
    } else if let Some(rest) = requirement.strip_prefix('=') {
        ("=", rest)
    } else {
        ("=", requirement)
    };
    let Some(required) = parse_version(rest) else {
        return false;
    };
    match operator {
        ">=" => actual >= required,
        "<=" => actual <= required,
        ">" => actual > required,
        "<" => actual < required,
        "~" => actual >= required && actual.0 == required.0 && actual.1 == required.1,
        "^" if required.0 > 0 => actual >= required && actual.0 == required.0,
        "^" if required.1 > 0 => actual >= required && actual.0 == 0 && actual.1 == required.1,
        "^" => actual == required,
        _ => actual == required,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dep(module: &str) -> Dependency {
        Dependency {
            module: module.to_string(),
            version: None,
            inheritable: false,
        }
    }

    fn spec(id: &str, requires: &[&str]) -> ModuleSpec {
        ModuleSpec {
            id: id.to_string(),
            version: "1.0.0".to_string(),
            requires: requires.iter().map(|module| dep(module)).collect(),
            recommends: Vec::new(),
            conflicts: Vec::new(),
            provides: Vec::new(),
            needs: Vec::new(),
        }
    }

    fn installed(id: &str) -> InstalledModule {
        InstalledModule {
            id: id.to_string(),
            version: "1.0.0".to_string(),
        }
    }

    fn codes(problems: &[ResolveProblem]) -> Vec<&'static str> {
        problems.iter().map(ResolveProblem::code).collect()
    }

    #[test]
    fn installs_prerequisites_first() {
        let catalog = vec![
            spec("pos", &["invoicing", "inventory"]),
            spec("invoicing", &["students"]),
            spec("inventory", &[]),
            spec("students", &[]),
        ];
        let plan = resolve_install("pos", &catalog, &[], &[]).expect("rencana");
        assert_eq!(
            plan.steps,
            vec!["students", "invoicing", "inventory", "pos"]
        );
    }

    #[test]
    fn reports_cycles() {
        let catalog = vec![spec("a", &["b"]), spec("b", &["a"])];
        let problems = resolve_install("a", &catalog, &[], &[]).unwrap_err();
        assert!(codes(&problems).contains(&"MODULE_CYCLE"));
    }

    #[test]
    fn rejects_conflicts() {
        let mut a = spec("a", &[]);
        a.conflicts = vec!["b".to_string()];
        let problems =
            resolve_install("a", &[a, spec("b", &[])], &[installed("b")], &[]).unwrap_err();
        assert_eq!(codes(&problems), vec!["MODULE_CONFLICT"]);
    }

    #[test]
    fn rejects_missing_capability() {
        let mut a = spec("invoicing", &[]);
        a.needs = vec![CapabilityNeed {
            capability: "payments.gateway".to_string(),
            optional: false,
        }];
        let problems = resolve_install("invoicing", &[a], &[], &[]).unwrap_err();
        assert_eq!(codes(&problems), vec!["MODULE_CAPABILITY_MISSING"]);
    }

    #[test]
    fn optional_capability_is_hidden_not_fatal() {
        let mut a = spec("invoicing", &[]);
        a.needs = vec![CapabilityNeed {
            capability: "payments.gateway".to_string(),
            optional: true,
        }];
        let plan = resolve_install("invoicing", &[a], &[], &[]).expect("rencana");
        assert_eq!(plan.unavailable_optional, vec!["payments.gateway"]);
        assert!(plan.steps.contains(&"invoicing".to_string()));
    }

    #[test]
    fn rejects_version_mismatch() {
        let mut a = spec("pos", &["inventory"]);
        a.requires[0].version = Some("^2.0".to_string());
        let problems = resolve_install("pos", &[a, spec("inventory", &[])], &[], &[]).unwrap_err();
        assert_eq!(codes(&problems), vec!["MODULE_VERSION_INCOMPATIBLE"]);
    }

    #[test]
    fn accepts_prerequisite_installed_at_foundation() {
        let mut a = spec("expenses", &[]);
        a.requires = vec![Dependency {
            module: "approvals".to_string(),
            version: None,
            inheritable: true,
        }];
        let plan = resolve_install(
            "expenses",
            &[a, spec("approvals", &[])],
            &[],
            &[installed("approvals")],
        )
        .expect("prasyarat yayasan");
        assert_eq!(plan.steps, vec!["expenses"]);
    }

    #[test]
    fn blocks_disable_while_hard_dependent_active() {
        let catalog = vec![spec("pos", &["inventory"]), spec("inventory", &[])];
        let local = vec![installed("pos"), installed("inventory")];
        let problems = resolve_disable("inventory", &catalog, &local).unwrap_err();
        assert_eq!(codes(&problems), vec!["MODULE_DEPENDENT_ACTIVE"]);
        let plan = resolve_disable("pos", &catalog, &local).expect("tanpa dependen");
        assert!(plan.soft_dependents.is_empty());
    }

    #[test]
    fn parses_semver_ranges() {
        assert!(version_satisfies("1.4.2", "^1.2"));
        assert!(!version_satisfies("2.0.0", "^1.2"));
        assert!(version_satisfies("0.2.9", "^0.2.3"));
        assert!(!version_satisfies("0.3.0", "^0.2.3"));
        assert!(version_satisfies("1.2.3", ">=1.2.3"));
        assert!(!version_satisfies("1.2.3", ">1.2.3"));
        assert!(version_satisfies("1.2.3", "~1.2.0"));
        assert!(version_satisfies("1.2.3", "*"));
        assert!(!version_satisfies("1.2.3", "bukan-versi"));
    }
}
