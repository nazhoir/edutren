//! Modul "faset": fitur yang sejak awal ada di dalam modul induk lalu dijadikan
//! modul sendiri (mis. Tahfidz di dalam Boarding).
//!
//! Faset punya kode modul, manifest, dan menu sendiri, tetapi tabelnya tetap di
//! skema induk dan rutenya tetap dilayani crate induk. Supaya modul ini benar-benar
//! bisa dipasang/dicopot terpisah, gateway memeriksa dua hal:
//!
//! - rute: permintaan ke `/{prefix induk}/.../{segmen}` butuh faset aktif
//!   (`module_guard`, lihat [`facet_for_path`]);
//! - jalur generik `/rows/{induk}/{tabel}`: tabel milik faset butuh faset aktif
//!   ([`facet_for_table`]).
//!
//! Saat modul induk dipasang, fasetnya ikut terpasang (registri modul), dan
//! migrasi `20261210000099_module_facets.sql` mengaktifkan faset di ruang kerja
//! yang induknya sudah aktif, sehingga perilaku lama tidak berubah.

use crate::modules::ModuleCode;

#[derive(Debug, Clone, Copy)]
pub struct Facet {
    pub code: ModuleCode,
    /// Modul induk yang crate-nya melayani rute faset.
    pub host: ModuleCode,
    /// Pasangan (prefix rute induk di bawah `/api/v1`, segmen jalur).
    pub routes: &'static [(&'static str, &'static str)],
    /// Tabel induk yang datanya milik faset.
    pub tables: &'static [&'static str],
}

pub const FACETS: &[Facet] = &[
    Facet {
        code: ModuleCode::Timetable,
        host: ModuleCode::Academic,
        routes: &[("academic", "schedules")],
        tables: &[
            "edu_schedules",
            "edu_schedule_substitutions",
            "edu_time_slots",
        ],
    },
    Facet {
        code: ModuleCode::ReportCards,
        host: ModuleCode::Academic,
        routes: &[("academic", "report-cards"), ("academic", "report-periods")],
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
            ("higher_ed", "student-semesters"),
        ],
        tables: &[
            "pt_krs_entries",
            "pt_krs_items",
            "pt_grades",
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
        routes: &[("boarding", "tahfidz"), ("boarding", "halaqahs")],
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
        code: ModuleCode::Discipline,
        host: ModuleCode::StudentAffairs,
        routes: &[
            ("student_affairs", "discipline-points"),
            ("student_affairs", "warning-letters"),
        ],
        tables: &["saf_discipline_points", "saf_warning_letters"],
    },
    Facet {
        code: ModuleCode::Payments,
        host: ModuleCode::Invoicing,
        routes: &[
            ("invoicing", "payment-channels"),
            ("invoicing", "gateway-charge"),
        ],
        tables: &["mod_invoice_payment_charges"],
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
    // Kartu, PIN, dan batas belanja harian sudah ada di dompet (`mod_wallets`);
    // facet ini hanya memisahkan izinnya, tanpa tabel sendiri.
    Facet {
        code: ModuleCode::CashlessCard,
        host: ModuleCode::Wallet,
        routes: &[("wallet", "limit"), ("wallet", "pin")],
        tables: &[],
    },
];

/// Faset dari sebuah kode modul.
pub fn facet(code: ModuleCode) -> Option<&'static Facet> {
    FACETS.iter().find(|facet| facet.code == code)
}

/// Faset milik modul induk.
pub fn facets_of(host: ModuleCode) -> impl Iterator<Item = &'static Facet> {
    FACETS.iter().filter(move |facet| facet.host == host)
}

/// Faset yang wajib aktif untuk jalur ini, bila ada.
///
/// `path` boleh jalur lengkap (`/api/v1/boarding/tahfidz`), jalur portal
/// (`/api/v1/portal/boarding/visits`), atau jalur tanpa `/api/v1`. Segmen
/// dicocokkan sesudah prefix induk dan di posisi mana pun, karena sebagian rute
/// faset berada di bawah id (`/invoicing/{id}/gateway-charge`). Id berbentuk
/// UUID, jadi tidak bisa bertabrakan dengan nama segmen.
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

/// Faset pemilik tabel induk, bila ada.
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
        // `/academic/grades` (nilai sekolah) bukan KHS perguruan tinggi.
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
