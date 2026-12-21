use crate::modules::ModuleCode;

/// Peta rute modul ke layanan (binary) pemiliknya.
///
/// Dipakai dua sisi sekaligus: `edutren-server` menyusun proxy per prefix saat
/// mode sidecar, dan `edutren-module-host` memasang router yang sama di proses
/// modul. Satu sumber supaya prefix, guard, dan nama binary tidak bisa berbeda.
#[derive(Debug, Clone, Copy)]
pub struct ModuleRoute {
    /// Prefix di bawah `/api/v1` (atau `/api/v1/public` untuk rute publik).
    pub prefix: &'static str,
    /// Nama crate/binary layanan, mis. `mod-academic`.
    pub service: &'static str,
    /// Modul yang harus aktif; `None` berarti rute publik tanpa guard.
    pub guard: Option<ModuleCode>,
    /// Rute mutasi yang butuh `Idempotency-Key`.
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

/// Seluruh layanan modul, urutannya menentukan offset port sidecar.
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
    // Modul baru 63 modul: satu crate melayani beberapa modul kecil (seperti
    // `mod-qa` dan `mod-website`). Ditambah di akhir agar offset port lama tetap.
    "mod-services",
    "mod-integrations",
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
    // Modul PT memakai guard modul akademik karena tabelnya bergantung pada
    // akademik; tidak ada ModuleCode tersendiri untuk prefix ini.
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
    public("websites", "mod-website"),
    public("repository", "mod-repository"),
    // Verifikasi dokumen bertanda tangan dari QR (`/verify/{id}`), tanpa login.
    public("verify", "mod-sign"),
    // Halaman publik `/journals` (Fase 4 audit navigasi).
    public("journals", "mod-journal"),
];

/// Modul yang dilayani sebuah layanan (satu binary bisa memuat beberapa modul).
pub fn service_modules(service: &str) -> Vec<ModuleCode> {
    MODULE_ROUTES
        .iter()
        .filter(|route| route.service == service)
        .filter_map(|route| route.guard)
        .collect()
}

/// Nama tampilan layanan: nama modul pertamanya, atau nama binary bila publik.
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
        // Faset dilayani rute modul induknya (lihat `crate::facets`).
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
