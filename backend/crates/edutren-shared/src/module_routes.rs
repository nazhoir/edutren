use crate::modules::ModuleCode;

/// Map of module routes to the service (binary) that owns them.
///
/// Used by both sides at once: `edutren-server` builds a proxy per prefix in
/// sidecar mode, and `edutren-module-host` mounts the same router in the module
/// process. One source so prefixes, guards, and binary names cannot differ.
#[derive(Debug, Clone, Copy)]
pub struct ModuleRoute {
    /// Prefix under `/api/v1` (or `/api/v1/public` for public routes).
    pub prefix: &'static str,
    /// Nama crate/binary layanan, mis. `mod-academic`.
    pub service: &'static str,
    /// The module that must be active; `None` means a public route without a guard.
    pub guard: Option<ModuleCode>,
    /// Mutation routes that need an `Idempotency-Key`.
    pub idempotent: bool,
}

const fn route(
    prefix: &'static str,
    service: &'static str,
    guard: ModuleCode,
    idempotent: bool,
) -> ModuleRoute {
    ModuleRoute {
        prefix,
        service,
        guard: Some(guard),
        idempotent,
    }
}

const fn public(prefix: &'static str, service: &'static str) -> ModuleRoute {
    ModuleRoute {
        prefix,
        service,
        guard: None,
        idempotent: false,
    }
}

/// All module services; their order sets the sidecar port offset.
pub const MODULE_SERVICES: &[&str] = &[
    "mod-academic",
    "mod-accounting",
    "mod-appraisals",
    "mod-approvals",
    "mod-assets",
    "mod-attendance",
    "mod-boarding",
    "mod-courses",
    "mod-cbt",
    "mod-counseling",
    "mod-elearning",
    "mod-employees",
    "mod-expenses",
    "mod-higher-ed",
    "mod-id-cards",
    "mod-industry",
    "mod-inventory",
    "mod-invoicing",
    "mod-journal",
    "mod-letters",
    "mod-library",
    "mod-payroll",
    "mod-pddikti",
    "mod-pos",
    "mod-qa",
    "mod-recruitment",
    "mod-repository",
    "mod-sign",
    "mod-student-affairs",
    "mod-students",
    "mod-teaching-modules",
    "mod-time-off",
    "mod-wallet",
    "mod-website",
    "mod-evote",
    "mod-discipline",
    // New modules from the 63-module set: one crate serves several small modules (like
    // `mod-qa` and `mod-website`). Added at the end so old port offsets stay the same.
    "mod-services",
    "mod-integrations",
    "mod-google-workspace",
];

pub const MODULE_ROUTES: &[ModuleRoute] = &[
    route("approvals", "mod-approvals", ModuleCode::Approvals, false),
    route("sign", "mod-sign", ModuleCode::Sign, false),
    route("letters", "mod-letters", ModuleCode::Letters, false),
    route("employees", "mod-employees", ModuleCode::Employees, false),
    route("students", "mod-students", ModuleCode::Students, false),
    route("attendance", "mod-attendance", ModuleCode::Attendance, true),
    route("invoicing", "mod-invoicing", ModuleCode::Invoicing, true),
    route("id_cards", "mod-id-cards", ModuleCode::IdCards, false),
    route("wallet", "mod-wallet", ModuleCode::Wallet, true),
    route("pos", "mod-pos", ModuleCode::Pos, true),
    route("inventory", "mod-inventory", ModuleCode::Inventory, false),
    route("expenses", "mod-expenses", ModuleCode::Expenses, true),
    route(
        "accounting",
        "mod-accounting",
        ModuleCode::Accounting,
        false,
    ),
    route("assets", "mod-assets", ModuleCode::Assets, false),
    route("time_off", "mod-time-off", ModuleCode::TimeOff, false),
    route("payroll", "mod-payroll", ModuleCode::Payroll, false),
    route(
        "recruitment",
        "mod-recruitment",
        ModuleCode::Recruitment,
        false,
    ),
    route(
        "appraisals",
        "mod-appraisals",
        ModuleCode::Appraisals,
        false,
    ),
    route("academic", "mod-academic", ModuleCode::Academic, false),
    route(
        "teaching_modules",
        "mod-teaching-modules",
        ModuleCode::TeachingModules,
        false,
    ),
    route("elearning", "mod-elearning", ModuleCode::Elearning, false),
    route("cbt", "mod-cbt", ModuleCode::Cbt, false),
    route(
        "counseling",
        "mod-counseling",
        ModuleCode::Counseling,
        false,
    ),
    route(
        "student_affairs",
        "mod-student-affairs",
        ModuleCode::StudentAffairs,
        false,
    ),
    route("evote", "mod-evote", ModuleCode::Evote, false),
    route(
        "discipline",
        "mod-discipline",
        ModuleCode::Discipline,
        false,
    ),
    route("industry", "mod-industry", ModuleCode::Industry, false),
    route("library", "mod-library", ModuleCode::Library, false),
    route("boarding", "mod-boarding", ModuleCode::Boarding, false),
    route("courses", "mod-courses", ModuleCode::Courses, false),
    route("website", "mod-website", ModuleCode::Website, false),
    route("blog", "mod-website", ModuleCode::Blog, false),
    route(
        "pddikti",
        "mod-pddikti",
        ModuleCode::PddiktiConnector,
        false,
    ),
    route(
        "repository",
        "mod-repository",
        ModuleCode::Repository,
        false,
    ),
    route("journal", "mod-journal", ModuleCode::Journal, false),
    route("qa", "mod-qa", ModuleCode::QualityAssurance, false),
    route("lppm", "mod-qa", ModuleCode::LppmActivities, false),
    // Higher education modules use the academic module guard because their tables depend on
    // academics; there is no separate ModuleCode for this prefix.
    route("higher_ed", "mod-higher-ed", ModuleCode::Academic, false),
    route("alumni", "mod-services", ModuleCode::Alumni, false),
    route(
        "installments",
        "mod-services",
        ModuleCode::Installments,
        false,
    ),
    route("ziswaf", "mod-services", ModuleCode::Ziswaf, false),
    route(
        "cooperative",
        "mod-services",
        ModuleCode::Cooperative,
        false,
    ),
    route("parent_shop", "mod-services", ModuleCode::ParentShop, false),
    route("guest_house", "mod-services", ModuleCode::GuestHouse, false),
    route("kiosk", "mod-services", ModuleCode::Kiosk, false),
    route("transport", "mod-services", ModuleCode::Transport, false),
    route(
        "front_office",
        "mod-services",
        ModuleCode::FrontOffice,
        false,
    ),
    route("obe", "mod-services", ModuleCode::Obe, false),
    route("open_api", "mod-services", ModuleCode::OpenApi, false),
    // Integrasi layanan luar: kode dasar (status + konfigurasi), belum memanggil layanan luar.
    route(
        "dapodik_emis",
        "mod-integrations",
        ModuleCode::DapodikEmis,
        false,
    ),
    route("whatsapp", "mod-integrations", ModuleCode::Whatsapp, false),
    route(
        "ai_assistant",
        "mod-integrations",
        ModuleCode::AiAssistant,
        false,
    ),
    route(
        "google_workspace",
        "mod-google-workspace",
        ModuleCode::GoogleWorkspace,
        false,
    ),
    public("websites", "mod-website"),
    public("repository", "mod-repository"),
    // Verification of signed documents from QR codes (`/verify/{id}` and `/verify/token/{token}`), without login.
    public("verify", "mod-sign"),
    // Verification of ID cards from QR codes (`/id-cards/verify/{token}`), without login.
    public("id-cards", "mod-id-cards"),
    // Public `/journals` page (Phase 4 of the navigation audit).
    public("journals", "mod-journal"),
    // Payment provider webhook and receipt verification from QR codes.
    public("payments", "mod-invoicing"),
    public("ppdb", "mod-students"),
    // The self-service kiosk screen; the pairing code of the device stands in for a login.
    public("kiosk", "mod-services"),
];

/// Modules served by a service (one binary can hold several modules).
pub fn service_modules(service: &str) -> Vec<ModuleCode> {
    MODULE_ROUTES
        .iter()
        .filter(|route| route.service == service)
        .filter_map(|route| route.guard)
        .collect()
}

/// Service display name: its first module's name, or the binary name when public.
pub fn service_display_name(service: &str) -> &str {
    service_modules(service)
        .first()
        .map(|module| module.manifest().name)
        .unwrap_or(service)
}

/// Offset port sidecar untuk sebuah layanan (port dasar + offset).
pub fn service_port_offset(service: &str) -> Option<u16> {
    MODULE_SERVICES
        .iter()
        .position(|candidate| *candidate == service)
        .map(|index| index as u16)
}

/// Nama file binary layanan, mis. `edutren-mod-academic`.
pub fn service_binary_name(service: &str) -> String {
    format!("edutren-{service}")
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn services_are_unique_and_have_offsets() {
        let unique: HashSet<_> = MODULE_SERVICES.iter().collect();
        assert_eq!(unique.len(), MODULE_SERVICES.len());
        for (index, service) in MODULE_SERVICES.iter().enumerate() {
            assert_eq!(service_port_offset(service), Some(index as u16));
        }
    }

    #[test]
    fn guarded_prefixes_are_unique() {
        let mut seen = HashSet::new();
        for route in MODULE_ROUTES.iter().filter(|r| r.guard.is_some()) {
            assert!(seen.insert(route.prefix), "prefix ganda: {}", route.prefix);
        }
    }

    #[test]
    fn every_route_points_at_a_known_service() {
        for route in MODULE_ROUTES {
            assert!(
                service_port_offset(route.service).is_some(),
                "layanan tidak dikenal: {}",
                route.service
            );
        }
    }

    #[test]
    fn every_module_code_is_served() {
        // Facets are served by their parent module's routes (see `crate::facets`).
        let served: HashSet<_> = MODULE_ROUTES
            .iter()
            .filter_map(|r| r.guard)
            .chain(crate::facets::FACETS.iter().map(|facet| facet.code))
            .collect();
        for code in crate::modules::ALL_MODULES.iter().copied() {
            assert!(
                served.contains(&code),
                "modul tanpa rute: {}",
                code.as_str()
            );
        }
    }
}
