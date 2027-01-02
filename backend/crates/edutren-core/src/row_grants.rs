//! Who besides the admin may use the generic path, table by table.
//!
//! The admin (`MANAGE`) reads and corrects every table of [`crate::generic_crud`]. Without a grant
//! here everyone else is refused, even the people the record belongs to: a librarian could add a
//! book but not fix its title, and a treasurer saw a journal without its lines. A grant asks for
//! the permission that already opens the parent record or adds the row, never for less.
//!
//! `gen_ui_capabilities.py` reads [`ROW_GRANTS`], so the screens show the same buttons.
use edutren_shared::AppError;

use crate::{
    middleware::AuthContext,
    permissions::{
        Permission, auth_grants, is_portal_context, require_academic_office, require_permission,
    },
};

pub struct RowGrant {
    pub module: &'static str,
    pub tables: &'static [&'static str],
    /// One of these reads the rows.
    pub read: &'static [Permission],
    /// One of these adds, changes, and deletes them; empty leaves that to the admin.
    pub write: &'static [Permission],
    /// Only the academic office writes, although teachers hold the permission too.
    pub office: bool,
}

pub const ROW_GRANTS: &[RowGrant] = &[
    RowGrant {
        module: "academic",
        tables: &[
            "cur_curricula",
            "edu_calendar_events",
            "edu_grade_levels",
            "edu_rooms",
            "edu_specializations",
            "edu_study_groups",
            "edu_subjects",
            "edu_teaching_assignments",
            "pt_ceremonies",
            "pt_class_offerings",
            "pt_concentrations",
            "pt_courses",
            "pt_faculties",
            "pt_kkn_batches",
            "pt_kkn_groups",
            "pt_krs_entries",
            "pt_mbkm_rpl_conversions",
            "pt_study_programs",
            "pt_theses",
            "pt_yudisium_graduations",
            "rpt_templates",
        ],
        read: &[Permission::AcademicRead],
        write: &[Permission::AcademicWrite],
        office: true,
    },
    RowGrant {
        module: "academic",
        tables: &["edu_promotion_batches", "edu_promotion_items"],
        read: &[Permission::AcademicRead],
        write: &[Permission::AcademicWrite],
        office: true,
    },
    RowGrant {
        module: "academic",
        tables: &[
            "edu_schedule_substitutions",
            "edu_study_group_memberships",
            "edu_teaching_group_members",
            "pt_krs_items",
        ],
        read: &[Permission::AcademicRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "academic",
        tables: &["rpt_dispensations"],
        read: &[Permission::TeachingRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "accounting",
        tables: &["mod_accounts", "mod_budgets"],
        read: &[Permission::FinanceRead],
        write: &[Permission::FinanceWrite],
        office: false,
    },
    RowGrant {
        module: "accounting",
        tables: &["mod_journal_lines"],
        read: &[Permission::FinanceRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "alumni",
        tables: &["alm_alumni", "alm_posts"],
        read: &[Permission::AcademicRead],
        write: &[Permission::AcademicWrite],
        office: true,
    },
    RowGrant {
        module: "appraisals",
        tables: &["mod_appraisal_cycles", "mod_appraisals"],
        read: &[Permission::HrRead],
        write: &[Permission::HrWrite],
        office: false,
    },
    RowGrant {
        module: "assets",
        tables: &["mod_asset_loans", "mod_asset_tickets"],
        read: &[Permission::AssetManage, Permission::FinanceRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "assets",
        tables: &["mod_assets"],
        read: &[Permission::AssetManage, Permission::FinanceRead],
        write: &[Permission::AssetManage],
        office: false,
    },
    RowGrant {
        module: "blog",
        tables: &["cms_blog_categories", "cms_blog_posts"],
        read: &[Permission::ContentPublish],
        write: &[Permission::ContentPublish],
        office: false,
    },
    RowGrant {
        module: "boarding",
        tables: &[
            "edu_dorm_placements",
            "edu_dormitories",
            "edu_health_visits",
            "edu_leave_permits",
            "pst_halaqahs",
            "pst_kitabs",
            "pst_visits",
        ],
        read: &[Permission::AcademicRead],
        write: &[Permission::AcademicWrite],
        office: false,
    },
    RowGrant {
        module: "cbt",
        tables: &["cbt_proctor_reports"],
        read: &[Permission::TeachingRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "cbt",
        tables: &["cbt_question_banks"],
        read: &[Permission::AcademicRead],
        write: &[Permission::TeachingWrite],
        office: false,
    },
    RowGrant {
        module: "cooperative",
        tables: &["kop_members"],
        read: &[Permission::StoreManage, Permission::FinanceRead],
        write: &[Permission::StoreManage],
        office: false,
    },
    // Cases and their sessions belong to one counselor; `mod-counseling` decides about those.
    RowGrant {
        module: "counseling",
        tables: &["bk_home_visits", "bk_programs"],
        read: &[Permission::CounselingRead],
        write: &[Permission::CounselingWrite],
        office: false,
    },
    RowGrant {
        module: "courses",
        tables: &[
            "crs_assessments",
            "crs_batches",
            "crs_competency_units",
            "crs_enrollments",
            "crs_placements",
            "crs_programs",
        ],
        read: &[Permission::AcademicRead],
        write: &[Permission::AcademicWrite],
        office: true,
    },
    RowGrant {
        module: "courses",
        tables: &["crs_ratings"],
        read: &[Permission::AcademicRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "elearning",
        tables: &[
            "lms_assignments",
            "lms_class_announcements",
            "lms_courses",
            "lms_lessons",
            "lms_quizzes",
        ],
        read: &[Permission::AcademicRead],
        write: &[Permission::AcademicWrite],
        office: false,
    },
    RowGrant {
        module: "elearning",
        tables: &["lms_enrollments"],
        read: &[Permission::AcademicRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "employees",
        tables: &[
            "hr_position_assignments",
            "hr_positions",
            "mod_employee_educations",
        ],
        read: &[Permission::HrRead],
        write: &[Permission::HrWrite],
        office: false,
    },
    RowGrant {
        module: "evote",
        tables: &["saf_evote_candidates"],
        read: &[Permission::AcademicRead],
        write: &[Permission::AcademicWrite],
        office: true,
    },
    RowGrant {
        module: "evote",
        tables: &["saf_evote_voter_roll"],
        read: &[Permission::AcademicRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "front_office",
        tables: &["fo_visitors"],
        read: &[Permission::LetterProcess],
        write: &[Permission::LetterProcess],
        office: false,
    },
    RowGrant {
        module: "guest_house",
        tables: &["gst_bookings", "gst_rooms"],
        read: &[Permission::AssetManage, Permission::FinanceRead],
        write: &[Permission::AssetManage],
        office: false,
    },
    RowGrant {
        module: "industry",
        tables: &["ind_bkk_jobs", "ind_partners_dudi", "ind_pkl_placements"],
        read: &[Permission::AcademicRead],
        write: &[Permission::AcademicWrite],
        office: true,
    },
    RowGrant {
        module: "industry",
        tables: &["ind_pkl_daily_journals"],
        read: &[Permission::AcademicRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "invoicing",
        tables: &[
            "mod_invoice_adjustments",
            "mod_invoice_ledgers",
            "mod_invoice_payment_charges",
            "mod_payment_accounts",
            "mod_payment_confirmations",
        ],
        read: &[Permission::FinanceRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "journal",
        tables: &["jrn_issues", "jrn_journals"],
        read: &[Permission::AcademicRead],
        write: &[Permission::AcademicWrite],
        office: true,
    },
    RowGrant {
        module: "library",
        tables: &["lib_book_copies", "lib_ebook_read_logs"],
        read: &[Permission::AcademicRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "library",
        tables: &["lib_catalog_books", "lib_ebooks"],
        read: &[Permission::AcademicRead],
        write: &[Permission::AcademicWrite],
        office: false,
    },
    RowGrant {
        module: "parent_shop",
        tables: &["shp_products"],
        read: &[Permission::StoreSell, Permission::StoreManage],
        write: &[Permission::StoreManage],
        office: false,
    },
    RowGrant {
        module: "pos",
        tables: &["mod_pos_sale_items"],
        read: &[
            Permission::StoreSell,
            Permission::StoreManage,
            Permission::FinanceRead,
        ],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "pos",
        tables: &["pos_consignment_dues"],
        read: &[Permission::StoreManage, Permission::FinanceRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "pos",
        tables: &["pos_outlets", "pos_products"],
        read: &[Permission::StoreSell, Permission::StoreManage],
        write: &[Permission::StoreManage],
        office: false,
    },
    RowGrant {
        module: "quality_assurance",
        tables: &["qa_lkps_snapshots"],
        read: &[Permission::AcademicRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "quality_assurance",
        tables: &[
            "qa_ami_cycles",
            "qa_ami_findings",
            "qa_rtm_minutes",
            "qa_spme_accreditations",
            "qa_spmi_standards",
        ],
        read: &[Permission::AcademicRead],
        write: &[Permission::AcademicWrite],
        office: true,
    },
    RowGrant {
        module: "recruitment",
        tables: &["mod_applicants"],
        read: &[Permission::HrRead],
        write: &[Permission::HrWrite],
        office: false,
    },
    RowGrant {
        module: "student_affairs",
        tables: &["saf_extracurricular_members"],
        read: &[Permission::AcademicRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "student_affairs",
        tables: &["saf_extracurriculars", "saf_student_orgs"],
        read: &[Permission::AcademicRead],
        write: &[Permission::AcademicWrite],
        office: true,
    },
    RowGrant {
        module: "students",
        tables: &["ppdb_waves"],
        read: &[Permission::AcademicRead],
        write: &[Permission::AcademicWrite],
        office: true,
    },
    RowGrant {
        module: "time_off",
        tables: &["mod_substitute_triggers"],
        read: &[Permission::AcademicRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "transport",
        tables: &["trn_passengers", "trn_routes", "trn_vehicles"],
        read: &[Permission::AssetManage],
        write: &[Permission::AssetManage],
        office: false,
    },
    RowGrant {
        module: "wallet",
        tables: &[
            "mod_savings",
            "mod_wallet_mandates",
            "mod_wallet_transactions",
        ],
        read: &[Permission::FinanceRead],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "website",
        tables: &["cms_page_blocks"],
        read: &[Permission::ContentPublish],
        write: &[],
        office: false,
    },
    RowGrant {
        module: "website",
        tables: &["cms_pages"],
        read: &[Permission::ContentPublish],
        write: &[Permission::ContentPublish],
        office: false,
    },
    RowGrant {
        module: "ziswaf",
        tables: &["zis_programs"],
        read: &[Permission::FinanceRead],
        write: &[Permission::FinanceWrite],
        office: false,
    },
];

fn grant_of(module: &str, table: &str) -> Option<&'static RowGrant> {
    ROW_GRANTS
        .iter()
        .find(|grant| grant.module == module && grant.tables.contains(&table))
}

/// Refuse the request unless the admin or a role of the table's [`RowGrant`] makes it.
pub fn require_row_permission(
    auth: &AuthContext,
    module: &str,
    table: &str,
    write: bool,
) -> Result<(), AppError> {
    let granted = |permissions: &[Permission]| {
        !is_portal_context(auth) && permissions.iter().any(|one| auth_grants(auth, *one))
    };
    if !auth.is_superadmin
        && !granted(&[Permission::Manage])
        && let Some(grant) = grant_of(module, table)
        && granted(if write { grant.write } else { grant.read })
    {
        return if write && grant.office {
            require_academic_office(auth)
        } else {
            Ok(())
        };
    }
    require_permission(auth, Permission::Manage)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn a_table_is_granted_once_and_writers_may_read() {
        let mut seen = HashSet::new();
        for grant in ROW_GRANTS {
            assert!(!grant.read.is_empty(), "{:?}", grant.tables);
            for table in grant.tables {
                assert!(seen.insert((grant.module, *table)), "{table} twice");
            }
            // The office flag says who writes, so it means nothing without a write permission.
            assert!(
                !grant.office || !grant.write.is_empty(),
                "{:?}",
                grant.tables
            );
        }
    }
}
