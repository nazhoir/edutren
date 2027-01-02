//! "Facet" modules: features that were originally inside a parent module and then became
//! modules of their own (e.g. Tahfidz inside Boarding).
//!
//! A facet has its own module code, manifest, and menu, but its tables stay in the
//! parent schema and its routes are still served by the parent crate. So that these modules can really
//! be installed/uninstalled separately, the gateway checks two things:
//!
//! - routes: a request to `/{parent prefix}/.../{segment}` needs the facet to be active
//!   (`module_guard`, see [`facet_for_path`]);
//! - the generic path `/rows/{parent}/{table}`: tables owned by the facet need the facet to be active
//!   ([`facet_for_table`]).
//!
//! When the parent module is installed, its facets are installed along with it (module registry), and
//! migration `20261210000099_module_facets.sql` enables facets in workspaces
//! whose parent is already active, so old behavior does not change.

use crate::modules::ModuleCode;

#[derive(Debug, Clone, Copy)]
pub struct Facet {
    pub code: ModuleCode,
    /// The parent module whose crate serves the facet's routes.
    pub host: ModuleCode,
    /// Pairs of (parent route prefix under `/api/v1`, path segment).
    pub routes: &'static [(&'static str, &'static str)],
    /// Parent tables whose data belongs to the facet.
    pub tables: &'static [&'static str],
}

pub const FACETS: &[Facet] = &[
    Facet {
        code: ModuleCode::Timetable,
        host: ModuleCode::Academic,
        routes: &[("academic", "schedules"), ("academic", "timetable")],
        tables: &[
            "edu_schedules",
            "edu_schedule_substitutions",
            "edu_time_slots",
            "edu_timetable_settings",
        ],
    },
    Facet {
        code: ModuleCode::ReportCards,
        host: ModuleCode::Academic,
        routes: &[
            ("academic", "report-cards"),
            ("academic", "report-periods"),
            ("academic", "cocurricular"),
            ("academic", "extracurricular-grades"),
        ],
        tables: &[
            "rpt_cards",
            "rpt_cocurricular",
            "rpt_dispensations",
            "rpt_extracurricular_grades",
            "rpt_report_periods",
            "rpt_templates",
        ],
    },
    Facet {
        code: ModuleCode::CourseRegistration,
        host: ModuleCode::Academic,
        routes: &[
            ("academic", "krs"),
            ("higher_ed", "krs"),
            ("higher_ed", "grades"),
            ("higher_ed", "prior-courses"),
            ("higher_ed", "student-semesters"),
        ],
        tables: &[
            "pt_krs_entries",
            "pt_krs_items",
            "pt_grades",
            "pt_prior_courses",
            "pt_student_semesters",
        ],
    },
    Facet {
        code: ModuleCode::Thesis,
        host: ModuleCode::Academic,
        routes: &[
            ("higher_ed", "theses"),
            ("higher_ed", "yudisium"),
            ("higher_ed", "ceremonies"),
        ],
        tables: &["pt_theses", "pt_yudisium_graduations", "pt_ceremonies"],
    },
    Facet {
        code: ModuleCode::Admissions,
        host: ModuleCode::Students,
        routes: &[
            ("students", "ppdb-waves"),
            ("students", "ppdb-applications"),
        ],
        tables: &["ppdb_applications", "ppdb_waves"],
    },
    Facet {
        code: ModuleCode::Tahfidz,
        host: ModuleCode::Boarding,
        routes: &[
            ("boarding", "tahfidz"),
            ("boarding", "tahfidz-exams"),
            ("boarding", "halaqahs"),
            ("boarding", "halaqah-members"),
        ],
        tables: &[
            "edu_tahfidz_logs",
            "pst_tahfidz_exams",
            "pst_halaqahs",
            "pst_halaqah_members",
        ],
    },
    Facet {
        code: ModuleCode::Permits,
        host: ModuleCode::Boarding,
        routes: &[("boarding", "leave-permits"), ("boarding", "visits")],
        tables: &["edu_leave_permits", "pst_visits"],
    },
    Facet {
        code: ModuleCode::Health,
        host: ModuleCode::Boarding,
        routes: &[("boarding", "health-visits")],
        tables: &["edu_health_visits"],
    },
    Facet {
        code: ModuleCode::Payments,
        host: ModuleCode::Invoicing,
        routes: &[
            ("invoicing", "payment-channels"),
            ("invoicing", "gateway-charge"),
            ("invoicing", "gateways"),
            ("invoicing", "online-channels"),
            ("invoicing", "online-payments"),
            ("invoicing", "payment-accounts"),
            ("invoicing", "transfers"),
            ("invoicing", "transfer-proof"),
        ],
        tables: &[
            "mod_invoice_payment_charges",
            "mod_payment_accounts",
            "mod_payment_channels",
            "mod_payment_confirmations",
            "mod_payment_gateways",
        ],
    },
    Facet {
        code: ModuleCode::QuestionBank,
        host: ModuleCode::Cbt,
        routes: &[("cbt", "banks")],
        tables: &["cbt_question_banks", "cbt_questions"],
    },
    Facet {
        code: ModuleCode::LecturerWorkload,
        host: ModuleCode::LppmActivities,
        routes: &[("lppm", "bkd")],
        tables: &["lppm_bkd_summaries"],
    },
    // Cards, PINs, and daily spending limits already exist in the wallet (`mod_wallets`);
    // this facet only separates their permission, without tables of its own.
    Facet {
        code: ModuleCode::CashlessCard,
        host: ModuleCode::Wallet,
        routes: &[("wallet", "limit"), ("wallet", "pin")],
        tables: &[],
    },
];

/// The facet for a module code.
pub fn facet(code: ModuleCode) -> Option<&'static Facet> {
    FACETS.iter().find(|facet| facet.code == code)
}

/// Facets of a parent module.
pub fn facets_of(host: ModuleCode) -> impl Iterator<Item = &'static Facet> {
    FACETS.iter().filter(move |facet| facet.host == host)
}

/// The facet that must be active for this path, if any.
///
/// `path` may be a full path (`/api/v1/boarding/tahfidz`), a portal path
/// (`/api/v1/portal/boarding/visits`), or a path without `/api/v1`. Segments
/// are matched after the parent prefix and at any position, because some facet
/// routes sit under an id (`/invoicing/{id}/gateway-charge`). Ids are
/// UUIDs, so they cannot collide with segment names.
pub fn facet_for_path(host: ModuleCode, path: &str) -> Option<ModuleCode> {
    let rest = path.trim_start_matches('/');
    let rest = rest.strip_prefix("api/v1/").unwrap_or(rest);
    let rest = rest.strip_prefix("portal/").unwrap_or(rest);
    let mut segments = rest.split('/').filter(|segment| !segment.is_empty());
    let prefix = segments.next()?;
    let tail: Vec<&str> = segments.collect();
    facets_of(host)
        .find(|facet| {
            facet
                .routes
                .iter()
                .any(|(route_prefix, segment)| *route_prefix == prefix && tail.contains(segment))
        })
        .map(|facet| facet.code)
}

/// The facet that owns a parent table, if any.
pub fn facet_for_table(host: &str, table: &str) -> Option<ModuleCode> {
    FACETS
        .iter()
        .find(|facet| facet.host.as_str() == host && facet.tables.contains(&table))
        .map(|facet| facet.code)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::module_routes::MODULE_ROUTES;

    #[test]
    fn card_controls_belong_to_cashless_card() {
        use ModuleCode::{CashlessCard, Wallet};
        let id = "01940000-0000-7000-8000-000000000001";
        assert_eq!(
            facet_for_path(Wallet, &format!("/api/v1/wallet/{id}/limit")),
            Some(CashlessCard)
        );
        assert_eq!(
            facet_for_path(Wallet, &format!("/api/v1/wallet/{id}/pin")),
            Some(CashlessCard)
        );
        assert_eq!(
            facet_for_path(Wallet, &format!("/api/v1/wallet/{id}/topup")),
            None
        );
        assert_eq!(facet_for_table("wallet", "mod_wallets"), None);
    }

    #[test]
    fn facets_depend_on_their_host() {
        for facet in FACETS {
            assert!(
                facet.code.depends_on().contains(&facet.host),
                "{} harus bergantung pada {}",
                facet.code.as_str(),
                facet.host.as_str()
            );
        }
    }

    #[test]
    fn facet_prefixes_are_guarded_by_the_host() {
        for facet in FACETS {
            for (prefix, _) in facet.routes {
                let route = MODULE_ROUTES
                    .iter()
                    .find(|route| route.prefix == *prefix && route.guard.is_some())
                    .unwrap_or_else(|| panic!("prefix {prefix} tidak dikenal"));
                assert_eq!(route.guard, Some(facet.host), "prefix {prefix}");
            }
        }
    }

    #[test]
    fn facet_tables_have_one_owner() {
        let mut seen = HashSet::new();
        for facet in FACETS {
            for table in facet.tables {
                assert!(seen.insert(*table), "tabel ganda: {table}");
            }
        }
    }

    #[test]
    fn paths_match_facets() {
        use ModuleCode::*;
        assert_eq!(
            facet_for_path(Boarding, "/api/v1/boarding/tahfidz"),
            Some(Tahfidz)
        );
        assert_eq!(
            facet_for_path(Boarding, "/api/v1/portal/boarding/visits"),
            Some(Permits)
        );
        assert_eq!(
            facet_for_path(Boarding, "/api/v1/boarding/dormitories"),
            None
        );
        assert_eq!(
            facet_for_path(
                Invoicing,
                "/api/v1/invoicing/0190a8a0-0000-7000-8000-000000000000/gateway-charge"
            ),
            Some(Payments)
        );
        assert_eq!(
            facet_for_path(
                Invoicing,
                "/api/v1/invoicing/0190a8a0-0000-7000-8000-000000000000/pay"
            ),
            None
        );
        // `/academic/grades` (school grades) is not a higher education KHS.
        assert_eq!(facet_for_path(Academic, "/api/v1/academic/grades"), None);
        assert_eq!(
            facet_for_path(Academic, "/api/v1/higher_ed/grades"),
            Some(CourseRegistration)
        );
        assert_eq!(
            facet_for_path(Academic, "/higher_ed/theses/x/stage"),
            Some(Thesis)
        );
    }

    #[test]
    fn tables_match_facets() {
        assert_eq!(
            facet_for_table("boarding", "pst_halaqahs"),
            Some(ModuleCode::Tahfidz)
        );
        assert_eq!(facet_for_table("boarding", "edu_dormitories"), None);
        assert_eq!(facet_for_table("academic", "pst_halaqahs"), None);
    }
}
