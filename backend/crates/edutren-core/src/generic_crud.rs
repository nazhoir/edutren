//! Generic PATCH/DELETE for master data across modules.
//!
//! Previously only two entities had an update endpoint; the UI then showed
//! Edit/Delete buttons for 138 other views that ended in 404. This module provides one
//! safe path:
//! - `Manage` guard, or the permission that `row_grants` lists for the table (guardian/student
//!   contexts are rejected first),
//! - `PATCH` only changes columns on the allowlist generated from the migrations
//!   (`writable_columns.rs`), so workflow status, balances, and secrets cannot be overwritten,
//! - the row must be in the token's scope (`scope_type`, `scope_id` from the JWT, not the body),
//! - rich values reject unknown keys for columns that are not objects (anti mass-assignment),
//! - `DELETE` rejects rows still referenced by other tables (409, suggest archiving),
//! - every write runs in a tenant transaction and leaves a domain audit entry,
//! - when `mod_approval_policies` requires approval for that action, the change
//!   is **held** as an approval request with a `202` reply (`stage_change`),
//!   then applied once approved (`apply_staged_change`).
use std::collections::BTreeMap;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError, KeysetPageMeta, PaginatedResponse,
};
use serde_json::{Map, Value, json};
use sqlx::Row;
use uuid::Uuid;

use crate::{
    db::begin_tenant_tx,
    foundation_basic::{
        INHERITED_SCOPE_FILTER, VISIBLE_SUBJECT_FILTER, ensure_foundation_basic_writable,
        is_foundation_basic_table,
    },
    middleware::{AuthContext, RouteAudience, authorize_module},
    rbac::{FeatureAction, check_feature_override},
    registry::ScopeType,
    row_grants::require_row_permission,
    row_references::{self, Writer},
    state::AppState,
    writable_columns::writable_columns,
};

/// Tables that may be written through this generic path (master data, not final transactions).
const UPDATABLE_TABLES: &[(&str, &str)] = &[
    ("academic", "edu_subjects"),
    ("academic", "edu_rooms"),
    ("academic", "edu_grade_levels"),
    ("academic", "edu_specializations"),
    ("academic", "edu_study_groups"),
    ("academic", "edu_schedules"),
    ("academic", "edu_teaching_assignments"),
    ("academic", "edu_teaching_group_members"),
    ("academic", "edu_calendar_events"),
    ("academic", "cur_curricula"),
    ("academic", "rpt_report_periods"),
    ("academic", "rpt_templates"),
    ("academic", "pt_faculties"),
    ("academic", "pt_study_programs"),
    ("academic", "pt_concentrations"),
    ("academic", "pt_theses"),
    ("academic", "pt_kkn_batches"),
    ("academic", "pt_kkn_groups"),
    ("academic", "pt_ceremonies"),
    ("students", "ppdb_waves"),
    ("employees", "hr_positions"),
    ("employees", "hr_position_assignments"),
    ("assets", "mod_assets"),
    ("inventory", "mod_inventory_warehouses"),
    ("appraisals", "mod_appraisal_cycles"),
    ("recruitment", "mod_applicants"),
    ("library", "lib_catalog_books"),
    ("library", "lib_ebooks"),
    ("cbt", "cbt_question_banks"),
    ("website", "cms_websites"),
    ("blog", "cms_blog_posts"),
    ("blog", "cms_blog_categories"),
    ("boarding", "edu_dormitories"),
    ("boarding", "pst_halaqahs"),
    ("boarding", "pst_kitabs"),
    ("counseling", "bk_cases"),
    ("counseling", "bk_sessions"),
    ("counseling", "bk_home_visits"),
    ("counseling", "bk_programs"),
    ("counseling", "bk_requests"),
    ("industry", "ind_partners_dudi"),
    ("industry", "ind_pkl_placements"),
    ("industry", "ind_bkk_jobs"),
    ("discipline", "saf_discipline_points"),
    ("discipline", "saf_warning_letters"),
    ("student_affairs", "saf_extracurriculars"),
    ("student_affairs", "saf_student_orgs"),
    ("courses", "crs_programs"),
    ("courses", "crs_batches"),
    ("courses", "crs_enrollments"),
    ("courses", "crs_sessions"),
    ("courses", "crs_assessments"),
    ("courses", "crs_placements"),
    ("quality_assurance", "qa_spmi_standards"),
    ("quality_assurance", "qa_ami_cycles"),
    ("quality_assurance", "qa_ami_findings"),
    ("quality_assurance", "qa_rtm_minutes"),
    ("quality_assurance", "qa_spme_accreditations"),
    ("lppm_activities", "lppm_grants"),
    ("lppm_activities", "lppm_outputs_hki"),
    ("lppm_activities", "lppm_campus_activities"),
    ("journal", "jrn_submissions"),
    ("journal", "jrn_journals"),
    ("journal", "jrn_issues"),
    ("repository", "repo_items"),
    ("pddikti_connector", "pddikti_sync_configs"),
    ("pddikti_connector", "pddikti_entity_mappings"),
    ("attendance", "mod_attendance"),
    ("expenses", "mod_expense_claims"),
    ("letters", "mod_letters"),
    ("letters", "ltr_templates"),
    ("pos", "pos_outlets"),
    ("pos", "pos_products"),
    ("pos", "pos_categories"),
    ("pos", "pos_suppliers"),
    ("time_off", "mod_leave_requests"),
    ("assets", "mod_asset_tickets"),
    ("assets", "mod_asset_loans"),
    ("boarding", "edu_dorm_placements"),
    ("boarding", "edu_leave_permits"),
    ("boarding", "edu_health_visits"),
    ("elearning", "lms_courses"),
    ("elearning", "lms_lessons"),
    ("elearning", "lms_assignments"),
    ("elearning", "lms_quizzes"),
    ("elearning", "lms_class_announcements"),
    ("academic", "edu_promotion_batches"),
    ("academic", "edu_promotion_items"),
    ("academic", "rpt_cards"),
    ("academic", "pt_bap_logs"),
    ("academic", "pt_krs_entries"),
    ("academic", "pt_yudisium_graduations"),
    ("academic", "pt_mbkm_rpl_conversions"),
    ("accounting", "mod_accounts"),
    ("accounting", "mod_budgets"),
    ("approvals", "mod_approval_categories"),
    ("pos", "pos_shifts"),
    ("appraisals", "mod_appraisals"),
    ("lppm_activities", "lppm_bkd_summaries"),
    ("academic", "pt_courses"),
    ("academic", "pt_class_offerings"),
    ("academic", "edu_time_slots"),
    ("courses", "crs_competency_units"),
    ("boarding", "pst_visits"),
    ("id_cards", "mod_id_card_templates"),
    ("website", "cms_pages"),
    ("employees", "mod_employee_educations"),
    // 63 modules: master data of the new modules (edit/delete through the admin generic path).
    ("alumni", "alm_alumni"),
    ("alumni", "alm_posts"),
    ("ziswaf", "zis_programs"),
    ("cooperative", "kop_members"),
    ("parent_shop", "shp_products"),
    ("guest_house", "gst_rooms"),
    ("guest_house", "gst_bookings"),
    ("kiosk", "ksk_devices"),
    ("evote", "saf_evote_candidates"),
    ("transport", "trn_vehicles"),
    ("transport", "trn_routes"),
    ("transport", "trn_passengers"),
    ("front_office", "fo_visitors"),
    ("obe", "obe_outcomes"),
    ("obe", "obe_attainments"),
    ("whatsapp", "wa_templates"),
];

/// Tables whose rows are only created by a module action, because that action checks more than
/// the columns do. The generic path still edits and deletes them.
const NOT_CREATABLE: &[(&str, &str)] = &[
    // `POST /assets/{id}/loans` refuses an asset that was written off.
    ("assets", "mod_asset_loans"),
    // `POST /assets/{id}/tickets` also marks the asset as damaged.
    ("assets", "mod_asset_tickets"),
    // `PUT /academic/teaching-assignments/{id}/members` sets the whole group at once.
    ("academic", "edu_teaching_group_members"),
    // `POST /academic/promotions/{id}/fill` adds the students with their results.
    ("academic", "edu_promotion_items"),
    // `POST /elearning/courses/{id}/quizzes` opens the exam session the quiz runs in.
    ("elearning", "lms_quizzes"),
    // `POST /evote/elections/{id}/candidates` numbers them and stops once voting has begun.
    ("evote", "saf_evote_candidates"),
    // `POST /courses/enrollments` keeps the quota of the batch and bills the fee of the program.
    ("courses", "crs_enrollments"),
];

/// Columns that become final: (table, columns, SQL condition on `t`, message once it is false).
///
/// `gen_ui_capabilities.py` reads the `t.status IN (...)` conditions so the form can lock those
/// fields up front; the other conditions only show their message after saving.
const EDITABLE_WHILE: &[(&str, &[&str], &str, &str)] = &[
    (
        "edu_promotion_batches",
        &["academic_year_to", "kind", "period_from_id"],
        "t.status NOT IN ('APPLIED')",
        "Proses yang sudah diterapkan tidak bisa diubah lagi.",
    ),
    (
        "edu_promotion_items",
        &["decision", "to_group_name"],
        "EXISTS (SELECT 1 FROM m_academic.edu_promotion_batches b \
         WHERE b.id = t.batch_id AND b.status <> 'APPLIED')",
        "Keputusan tidak bisa diubah karena prosesnya sudah diterapkan.",
    ),
    (
        "edu_leave_permits",
        &["starts_at", "ends_at"],
        "t.status IN ('REQUESTED')",
        "Waktu izin hanya bisa diubah selama izin belum diputuskan.",
    ),
    (
        "saf_evote_candidates",
        &["description", "election_id", "name", "position"],
        "EXISTS (SELECT 1 FROM m_evote.saf_evote_elections e \
         WHERE e.id = t.election_id AND e.status = 'DRAFT')",
        "Calon tidak bisa diubah setelah pemilihan dibuka.",
    ),
    (
        "lms_quizzes",
        &[
            "bank_id",
            "cbt_session_id",
            "duration_minutes",
            "question_count",
        ],
        "FALSE",
        "Soal dan waktu kuis diatur saat kuis dibuat. Ubah waktunya di Ujian CBT.",
    ),
    (
        "lms_assignments",
        &["max_score"],
        "NOT EXISTS (SELECT 1 FROM m_elearning.lms_submissions s \
         WHERE s.assignment_id = t.id AND s.score IS NOT NULL)",
        "Nilai maksimal tidak bisa diubah karena sudah ada tugas yang dinilai.",
    ),
    (
        "lppm_campus_activities",
        &["budget"],
        "t.status IN ('PROPOSED')",
        "Anggaran hanya bisa diubah selama kegiatan belum disetujui.",
    ),
    (
        "lppm_grants",
        &["budget"],
        "t.status IN ('PROPOSED', 'REVIEWED')",
        "Anggaran hanya bisa diubah selama hibah belum diputuskan.",
    ),
    (
        "mod_appraisals",
        &["kpi_score"],
        "t.status IN ('DRAFT', 'SUBMITTED')",
        "Skor tidak bisa diubah karena penilaian sudah final.",
    ),
    (
        "pt_class_offerings",
        &["course_id", "period_id"],
        "NOT EXISTS (SELECT 1 FROM m_academic.pt_krs_items i WHERE i.offering_id = t.id)",
        "Mata kuliah dan semester kelas ini tidak bisa diubah karena sudah ada pesertanya.",
    ),
    (
        "pt_krs_entries",
        &["student_id", "study_program_id", "period_id", "semester"],
        "t.status IN ('DRAFT', 'REJECTED')",
        "KRS yang sudah diajukan tidak bisa diubah. Kembalikan ke draf dulu.",
    ),
    (
        "pt_krs_entries",
        &["student_id", "study_program_id", "period_id"],
        "NOT EXISTS (SELECT 1 FROM m_academic.pt_krs_items i WHERE i.krs_id = t.id)",
        "Mahasiswa, program studi, dan semester tidak bisa diubah selama KRS memuat kelas. Lepas dulu kelasnya.",
    ),
    (
        "pt_mbkm_rpl_conversions",
        &["sks"],
        "t.status IN ('PROPOSED')",
        "SKS hanya bisa diubah selama konversi belum diputuskan.",
    ),
];

/// Rows that may only be deleted while a condition on `t` holds: (table, SQL condition, message).
/// Deleting any later would leave its consequences behind: a posted claim, a student who moved on.
///
/// `gen_ui_capabilities.py` reads the `t.status IN (...)` conditions for the delete button.
const DELETABLE_WHILE: &[(&str, &str, &str)] = &[
    (
        "saf_evote_candidates",
        "EXISTS (SELECT 1 FROM m_evote.saf_evote_elections e \
         WHERE e.id = t.election_id AND e.status = 'DRAFT')",
        "Calon tidak bisa dihapus setelah pemilihan dibuka.",
    ),
    (
        "lms_quizzes",
        "t.cbt_session_id IS NULL",
        "Hapus kuis lewat tombol Hapus kuis agar ujiannya ikut dihapus.",
    ),
    (
        "edu_promotion_batches",
        "t.status IN ('DRAFT', 'SUBMITTED', 'APPROVED', 'REJECTED')",
        "Proses yang sudah diterapkan tidak dapat dihapus.",
    ),
    (
        "edu_promotion_items",
        "EXISTS (SELECT 1 FROM m_academic.edu_promotion_batches b \
         WHERE b.id = t.batch_id AND b.status <> 'APPLIED')",
        "Peserta tidak bisa dihapus karena prosesnya sudah diterapkan.",
    ),
    (
        "gst_bookings",
        "t.status IN ('BOOKED', 'CHECKED_OUT', 'CANCELLED')",
        "Tamu masih menginap. Catat keluar dulu.",
    ),
    (
        "mod_appraisals",
        "t.status IN ('DRAFT', 'SUBMITTED')",
        "Penilaian yang sudah final tidak dapat dihapus.",
    ),
    (
        "mod_asset_loans",
        "t.status IN ('RETURNED')",
        "Aset masih dipinjam. Catat pengembaliannya dulu.",
    ),
    (
        "mod_asset_tickets",
        "t.status IN ('CLOSED')",
        "Selesaikan tiketnya dulu agar status aset ikut kembali.",
    ),
    (
        "mod_expense_claims",
        "t.status IN ('REJECTED', 'CANCELLED')",
        "Hanya klaim yang ditolak atau dibatalkan yang dapat dihapus.",
    ),
    (
        "mod_leave_requests",
        "t.status IN ('REJECTED', 'CANCELLED')",
        "Hanya cuti yang ditolak atau dibatalkan yang dapat dihapus.",
    ),
    (
        "mod_letters",
        "t.status IN ('DRAFT')",
        "Hanya draf yang dapat dihapus. Surat lain dibatalkan atau dicabut.",
    ),
    (
        "pt_krs_entries",
        "t.status IN ('DRAFT', 'REJECTED')",
        "KRS yang sudah diajukan tidak dapat dihapus. Kembalikan ke draf dulu.",
    ),
    (
        "pt_mbkm_rpl_conversions",
        "t.status IN ('PROPOSED', 'REJECTED')",
        "Konversi yang sudah disetujui tidak dapat dihapus karena ikut dihitung di IPK.",
    ),
    (
        "rpt_cards",
        "t.status IN ('DRAFT')",
        "Rapor yang sudah terbit tidak dapat dihapus.",
    ),
];

/// Condition, message, and sent values of every guard on `table` that `payload` touches.
fn final_columns_guards(
    table: &str,
    payload: &Value,
) -> Vec<(&'static str, &'static str, serde_json::Map<String, Value>)> {
    EDITABLE_WHILE
        .iter()
        .filter(|(name, ..)| *name == table)
        .filter_map(|(_, columns, condition, message)| {
            let sent: serde_json::Map<String, Value> = columns
                .iter()
                .filter_map(|column| Some((column.to_string(), payload.get(*column)?.clone())))
                .collect();
            (!sent.is_empty()).then_some((*condition, *message, sent))
        })
        .collect()
}

/// Refuse the change when it gives a column that is already final on this row another value. A
/// form sends every field, so a value that stays the same is no change.
async fn ensure_not_final(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    module: &str,
    table: &str,
    id: Uuid,
    payload: &Value,
) -> Result<(), AppError> {
    for (condition, message, sent) in final_columns_guards(table, payload) {
        // `FOR UPDATE` keeps the status still until the caller's own UPDATE commits.
        let open: Option<bool> = sqlx::query_scalar(&format!(
            "SELECT ({condition}) OR to_jsonb(t) @> $2 FROM {} t WHERE t.id = $1 FOR UPDATE",
            qualified_table(module, table)
        ))
        .bind(id)
        .bind(Value::Object(sent))
        .fetch_optional(&mut **tx)
        .await?;
        if open == Some(false) {
            return Err(AppError::conflict("COLUMN_FINAL", None, message));
        }
    }
    Ok(())
}

/// Does this row have `archived_at`? (old tables may not)
async fn has_archive_column(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>) -> bool {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns
                        WHERE table_schema = ANY(current_schemas(false)) AND column_name = 'archived_at')",
    )
    .fetch_one(&mut **tx)
    .await
    .unwrap_or(false)
}

/// Does the table use tenant scope columns (`scope_type`/`scope_id`)?
async fn has_scope_column(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    table: &str,
) -> Result<bool, AppError> {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns
                        WHERE table_schema = ANY(current_schemas(false)) AND table_name = $1
                          AND column_name = 'scope_id')",
    )
    .bind(table)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from)
}

/// Child tables without `scope_type`/`scope_id` columns: (table, FK column, parent table in the same
/// module). Their rows belong to one workspace only through the parent, so scope limiting
/// is done with `EXISTS` on the parent (RLS still limits the tenant).
const CHILD_TABLES: &[(&str, &str, &str)] = &[
    ("mod_journal_lines", "journal_id", "mod_journals"),
    ("mod_appraisals", "cycle_id", "mod_appraisal_cycles"),
    (
        "mod_approval_steps",
        "category_id",
        "mod_approval_categories",
    ),
    ("mod_asset_loans", "asset_id", "mod_assets"),
    ("mod_asset_tickets", "asset_id", "mod_assets"),
    ("cbt_attempt_answers", "attempt_id", "cbt_student_attempts"),
    ("bk_case_access", "case_id", "bk_cases"),
    ("mod_inventory_stock", "item_id", "mod_inventory_items"),
    ("mod_invoice_adjustments", "invoice_id", "mod_invoices"),
    ("mod_invoice_ledgers", "invoice_id", "mod_invoices"),
    ("mod_invoice_payments", "invoice_id", "mod_invoices"),
    ("mod_pos_sale_items", "sale_id", "mod_pos_sales"),
    ("mod_savings", "wallet_id", "mod_wallets"),
    ("mod_wallet_mandates", "wallet_id", "mod_wallets"),
    ("mod_wallet_transactions", "wallet_id", "mod_wallets"),
];

/// FK column and parent table of a child table without scope columns.
pub(crate) fn parent_of(table: &str) -> Option<(&'static str, &'static str)> {
    CHILD_TABLES
        .iter()
        .find(|(name, _, _)| *name == table)
        .map(|(_, fk, parent)| (*fk, *parent))
}

/// Scope predicate for one row of table `t`: its own scope columns, or `EXISTS` on its parent for
/// child tables. `type_ph`/`id_ph` are the scope_type/scope_id placeholders (`$1`, `$2`, ...).
async fn scope_condition(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    module: &str,
    table: &str,
    type_ph: &str,
    id_ph: &str,
) -> Result<String, AppError> {
    if has_scope_column(tx, table).await? {
        return Ok(format!("t.scope_type = {type_ph} AND t.scope_id = {id_ph}"));
    }
    if let Some((fk, parent)) = parent_of(table) {
        return Ok(format!(
            "EXISTS (SELECT 1 FROM m_{module}.{parent} p \
             WHERE p.id = t.{fk} AND p.scope_type = {type_ph} AND p.scope_id = {id_ph})"
        ));
    }
    not_scoped_error(table)
}

/// Ensure the parent referenced by a child's input is in the token's scope (no cross-workspace access).
async fn assert_parent_in_scope(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    module: &str,
    table: &str,
    values: &Map<String, Value>,
    scope_type: &str,
    scope_id: Uuid,
    required: bool,
) -> Result<(), AppError> {
    let Some((fk, parent)) = parent_of(table) else {
        return Ok(());
    };
    let Some(raw) = values.get(fk) else {
        if required {
            return Err(AppError::validation(
                "PARENT_REQUIRED",
                None,
                "Data induk wajib dipilih.",
                vec![FieldError {
                    field: fk.to_string(),
                    issue: "Wajib diisi.".to_string(),
                }],
            ));
        }
        return Ok(());
    };
    let parent_id = raw.as_str().and_then(|text| Uuid::parse_str(text).ok());
    let found = match parent_id {
        Some(parent_id) => {
            sqlx::query_scalar::<_, bool>(&format!(
                "SELECT EXISTS (SELECT 1 FROM m_{module}.{parent} \
                 WHERE id = $1 AND scope_type = $2 AND scope_id = $3)"
            ))
            .bind(parent_id)
            .bind(scope_type)
            .bind(scope_id)
            .fetch_one(&mut **tx)
            .await?
        }
        None => false,
    };
    if found {
        Ok(())
    } else {
        Err(AppError::validation(
            "REFERENCE_NOT_FOUND",
            None,
            "Salah satu rujukan tidak ditemukan pada lembaga ini.",
            vec![FieldError {
                field: fk.to_string(),
                issue: "Rujukan tidak ditemukan.".to_string(),
            }],
        ))
    }
}

fn writer(auth: &AuthContext) -> Result<Writer, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    Ok(Writer {
        scope_type,
        scope_id,
        foundation_id: auth.foundation_id,
        user_id: auth.user_id,
    })
}

/// Workspace that owns the rows of a module. Wallets belong to the Foundation, because every
/// institution below it uses the same ones (K-108).
fn owner_scope(auth: &AuthContext, module: &str) -> Result<(ScopeType, Uuid), AppError> {
    if module == "wallet" {
        auth.shared_scope()
    } else {
        auth.active_module_scope()
    }
}

/// Column name from a JSON key: simple identifiers only.
fn safe_identifier(key: &str, allowed: &[&str]) -> Result<(), AppError> {
    if allowed.contains(&key) {
        Ok(())
    } else {
        Err(AppError::validation(
            "COLUMN_NOT_WRITABLE",
            None,
            format!("Kolom '{key}' tidak dapat diubah dari layar ini."),
            vec![FieldError {
                field: key.to_string(),
                issue: "Kolom tidak termasuk daftar yang boleh diubah.".to_string(),
            }],
        ))
    }
}

/// Build the ordered SET clause and the matching values for `sqlx::query`.
fn build_assignments(
    payload: &Value,
    allowed: &[&str],
) -> Result<(String, Map<String, Value>), AppError> {
    let object = payload.as_object().ok_or_else(|| {
        AppError::bad_request("INVALID_PAYLOAD", "Isian harus berupa objek JSON.")
    })?;
    let mut assignments = Vec::new();
    let mut values = Map::new();
    for (key, value) in object {
        safe_identifier(key, allowed)?;
        assignments.push(format!("{key} = ${}", assignments.len() + 4));
        values.insert(key.clone(), value.clone());
    }
    Ok((assignments.join(", "), values))
}

/// Child/transaction tables that may be **read** through the generic path but may not be changed
/// or deleted there.
///
/// These rows are records derived from their module's own actions: bill payments,
/// journal lines, wallet transactions, exam answers, session attendance. Changing them through a generic
/// PATCH would break balances and the audit trail, so edits/deletes stay with module actions.
const READ_ONLY_TABLES: &[(&str, &str)] = &[
    ("counseling", "bk_anecdotal_notes"),
    ("counseling", "bk_behavior_contracts"),
    ("counseling", "bk_case_access"),
    ("counseling", "bk_classical_services"),
    ("counseling", "bk_referrals"),
    ("cbt", "cbt_anti_cheat_events"),
    ("cbt", "cbt_attempt_answers"),
    ("cbt", "cbt_proctor_reports"),
    ("website", "cms_page_blocks"),
    ("courses", "crs_ratings"),
    ("courses", "crs_session_attendance"),
    ("academic", "edu_schedule_substitutions"),
    ("academic", "edu_study_group_memberships"),
    ("academic", "grd_remedial_logs"),
    // Written by the teacher of the subject only; the rules are set by the admin.
    ("academic", "grd_components"),
    ("academic", "grd_scores"),
    ("academic", "grd_learning_objectives"),
    ("academic", "grd_assessment_rules"),
    ("employees", "hr_transfers"),
    ("industry", "ind_pkl_daily_journals"),
    ("journal", "jrn_peer_reviews"),
    // Written by their own endpoints, which check the target school and the letter.
    ("students", "stu_transfers"),
    ("library", "lib_book_copies"),
    ("library", "lib_ebook_read_logs"),
    ("elearning", "lms_enrollments"),
    ("approvals", "mod_approval_steps"),
    ("invoicing", "mod_invoice_adjustments"),
    ("invoicing", "mod_invoice_ledgers"),
    ("invoicing", "mod_invoice_payments"),
    ("invoicing", "mod_invoice_payment_charges"),
    // `/invoicing/payment-accounts` keeps the numbers clean and refuses to delete a used account;
    // confirmations come from the portal and are decided by the treasurer.
    ("invoicing", "mod_payment_accounts"),
    ("invoicing", "mod_payment_confirmations"),
    ("accounting", "mod_journal_lines"),
    ("pos", "mod_pos_sale_items"),
    ("time_off", "mod_substitute_triggers"),
    ("wallet", "mod_wallet_mandates"),
    ("wallet", "mod_wallet_transactions"),
    ("pos", "pos_consignment_dues"),
    ("pos", "pos_consignment_payouts"),
    ("pos", "pos_purchase_items"),
    ("pos", "pos_purchases"),
    ("pos", "pos_stock_moves"),
    ("boarding", "pst_halaqah_members"),
    ("boarding", "pst_kitab_progress"),
    ("boarding", "pst_room_inspections"),
    ("boarding", "pst_tahfidz_exams"),
    ("academic", "pt_academic_leaves"),
    ("academic", "pt_krs_items"),
    // `/higher_ed/prior-courses` counts the IPK again after every change.
    ("academic", "pt_prior_courses"),
    ("academic", "pt_tracer_studies"),
    ("quality_assurance", "qa_lkps_snapshots"),
    ("academic", "rpt_cocurricular"),
    ("academic", "rpt_dispensations"),
    ("academic", "rpt_extracurricular_grades"),
    // Picked by the coach of the activity.
    ("student_affairs", "saf_extracurricular_members"),
    ("evote", "saf_evote_voter_roll"),
    // K-64: GTK/student identities have validated module endpoints
    // (`PATCH /employees/{id}`, `/students/{id}`, `POST .../status`). The generic
    // path used to bypass BR-HR-01/BR-STU-01 and allowed NIK, person_id,
    // and status to be overwritten directly, so edits/deletes no longer go through `/rows`.
    ("employees", "mod_employees"),
    // K-66: the appointment letter registry, status history, and staffing classification masters
    // are guarded by module validation (issuer, transitions, revocation). The generic path
    // may only read; edits/deletes go through `mod-employees` actions.
    ("employees", "hr_employment_status_history"),
    ("employees", "hr_employment_statuses"),
    ("employees", "hr_functional_roles"),
    ("employees", "hr_sk_documents"),
    ("students", "mod_students"),
    // K-53 P2-2: tables whose module handlers guard money/status/number invariants.
    // Read-only through `/rows`; edits/deletes go through module actions so validation is not skipped.
    ("academic", "edu_academic_periods"),
    ("academic", "edu_academic_years"),
    ("invoicing", "mod_invoices"),
    ("wallet", "mod_wallets"),
    ("inventory", "mod_inventory_items"),
    ("inventory", "mod_inventory_stock"),
    ("id_cards", "mod_id_cards"),
    ("evote", "saf_evote_elections"),
    ("payroll", "mod_payroll_runs"),
    ("cbt", "cbt_exam_sessions"),
    ("library", "lib_circulations"),
    ("time_off", "mod_time_off_balances"),
    ("wallet", "mod_savings"),
    // 63 modules: money books, orders, and integration settings are only changed through
    // module actions that guard their balances, stock, and invariants. `oapi_webhooks` is intentionally
    // not here because it holds the signing secret hash.
    ("installments", "ins_plans"),
    ("installments", "ins_schedules"),
    ("ziswaf", "zis_receipts"),
    ("ziswaf", "zis_distributions"),
    ("cooperative", "kop_savings"),
    ("cooperative", "kop_loans"),
    ("parent_shop", "shp_orders"),
    ("parent_shop", "shp_order_items"),
    ("transport", "trn_boardings"),
    ("obe", "obe_course_maps"),
    ("open_api", "oapi_deliveries"),
    ("dapodik_emis", "dpd_settings"),
    ("whatsapp", "wa_settings"),
    ("ai_assistant", "ai_settings"),
];

/// Map `module/table` -> table name. The read list = write list + child tables.
fn table_of(module: &str, view_table: &str) -> Result<&'static str, AppError> {
    UPDATABLE_TABLES
        .iter()
        .chain(READ_ONLY_TABLES)
        .find(|(code, name)| *code == module && *name == view_table)
        .map(|(_, name)| *name)
        .ok_or_else(|| {
            AppError::not_found(
                "TABLE_NOT_UPDATABLE",
                "Tabel ini tidak punya jalur baca generik; gunakan endpoint modulnya.",
            )
        })
}

/// Only tables in [`UPDATABLE_TABLES`] may be changed/deleted.
fn writable_table_of(module: &str, view_table: &str) -> Result<&'static str, AppError> {
    UPDATABLE_TABLES
        .iter()
        .find(|(code, name)| *code == module && *name == view_table)
        .map(|(_, name)| *name)
        .ok_or_else(|| {
            AppError::not_found(
                "TABLE_NOT_UPDATABLE",
                "Tabel ini hanya bisa dibaca lewat jalur generik; ubah atau hapus lewat aksi modulnya.",
            )
        })
}

/// Tables in [`NOT_CREATABLE`] only get rows through their module action.
fn creatable_table_of(module: &str, view_table: &str) -> Result<&'static str, AppError> {
    let table = writable_table_of(module, view_table)?;
    if NOT_CREATABLE.contains(&(module, table)) {
        return Err(AppError::not_found(
            "TABLE_NOT_CREATABLE",
            "Baris tabel ini hanya bisa ditambah lewat aksi modulnya.",
        ));
    }
    Ok(table)
}

/// Table name qualified with the module schema (`m_<module>.<table>`).
pub(crate) fn qualified_table(module: &str, table: &str) -> String {
    format!("m_{module}.{table}")
}

/// GET/POST/PATCH/DELETE `/{module}/{table}` dan GET/PATCH/DELETE `/{module}/{table}/{id}`.
pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/{module}/{table}",
            get(list_rows_generic)
                .post(create_row_generic)
                .patch(update_row_generic)
                .delete(delete_row_generic),
        )
        .route(
            "/{module}/{table}/{id}",
            get(get_row_generic)
                .patch(update_row_generic)
                .delete(delete_row_generic),
        )
        .route(
            "/{module}/{table}/{id}/status",
            post(crate::status_steps::set_row_status),
        )
}

/// The module, workspace, and feature checks of an edit, for `status_steps`.
pub(crate) async fn authorize_status_change(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    table: &str,
) -> Result<(), AppError> {
    authorize_table_module(state, auth, module, table, Method::PATCH).await?;
    enforce_feature_override(state, auth, module, table, FeatureAction::Edit).await?;
    ensure_foundation_basic_writable(auth, module, table)
}

/// Reject the action when the role has a `core_role_feature_grants` override set to `false`.
///
/// Without an override row, the decision falls back to the role permission (`require_permission`), so
/// roles that have not been configured behave as before.
pub(crate) async fn enforce_feature_override(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    table: &str,
    action: FeatureAction,
) -> Result<(), AppError> {
    if auth.is_superadmin {
        return Ok(());
    }
    let Some(role_code) = auth.role_code.as_deref() else {
        return Ok(());
    };
    let key = feature_key(module, table);
    let (scope_type, scope_id) = owner_scope(auth, module)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let verdict = check_feature_override(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        role_code,
        &key,
        action,
    )
    .await?;
    tx.commit().await?;
    if verdict == Some(false) {
        let label = match action {
            FeatureAction::View => "melihat",
            FeatureAction::Create => "menambah",
            FeatureAction::Edit => "mengubah",
            FeatureAction::Delete => "menghapus",
        };
        return Err(AppError::forbidden(
            "FEATURE_FORBIDDEN",
            Some("FR-CORE-01"),
            format!(
                "Peran Anda tidak diizinkan {label} data pada layar {key}. Hubungi admin untuk mengubah Akses fitur."
            ),
        ));
    }
    Ok(())
}

/// The module that owns the path must be active, and when its table belongs to a facet module (a parent
/// feature split into its own module, `edutren_shared::facets`), that facet too.
async fn authorize_table_module(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    table: &str,
    method: Method,
) -> Result<(), AppError> {
    authorize_module(state, auth, RouteAudience::Staff, module).await?;
    let path = format!("rows/{module}/{table}");
    crate::foundation_policy::authorize(auth, module, &method, &path)?;
    if let Some(facet) = edutren_shared::facets::facet_for_table(module, table) {
        authorize_module(state, auth, RouteAudience::Staff, facet.as_str()).await?;
        crate::foundation_policy::authorize(auth, facet.as_str(), &method, &path)?;
    }
    Ok(())
}

/// `POST /api/v1/rows/{module}/{table}`: add a row in the token's scope.
///
/// Only allowlisted columns are accepted — same as PATCH. Scope, status, money, and
/// secrets cannot be set by the client; `id` is generated by the server so UUIDv7 stays time-ordered.
async fn create_row_generic(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((module, table)): Path<(String, String)>,
    Json(payload): Json<Value>,
) -> Result<Response, AppError> {
    require_row_permission(&auth, &module, &table, true)?;
    // The module must be active in this workspace (NFR-SEC-02). Without this the generic path
    // becomes a back door into module tables that have not been enabled.
    authorize_table_module(&state, &auth, &module, &table, Method::POST).await?;
    enforce_feature_override(&state, &auth, &module, &table, FeatureAction::Create).await?;
    let table_name = creatable_table_of(&module, &table)?;
    ensure_foundation_basic_writable(&auth, &module, table_name)?;
    let allowed = writable_columns(table_name).ok_or_else(|| {
        AppError::not_found(
            "TABLE_NOT_UPDATABLE",
            "Tabel ini tidak punya daftar kolom tambah.",
        )
    })?;
    // `build_assignments` also validates every key against the allowlist and
    // returns the values in the same order as the INSERT columns.
    let (_, values) = build_assignments(&payload, allowed)?;
    let id = Uuid::now_v7();
    if let Some(staged) =
        stage_change(&state, &auth, &module, &table, id, "create", &payload).await?
    {
        return Ok(staged);
    }
    let after = create_impl(&state, &auth, &module, &table, id, values).await?;
    Ok(Json(ApiResponse::new(after)).into_response())
}

/// INSERT core: id + scope from the token, values from the allowlist.
async fn create_impl(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    table: &str,
    id: Uuid,
    values: Map<String, Value>,
) -> Result<Value, AppError> {
    let table_name = creatable_table_of(module, table)?;
    let qualified = qualified_table(module, table_name);
    let (scope_type, scope_id) = owner_scope(auth, module)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let scoped = has_scope_column(&mut tx, table_name).await?;
    if !scoped && parent_of(table_name).is_none() {
        not_scoped_error(table_name)?;
    }
    if !scoped {
        // Child table: no scope columns; its parent must exist in the token's scope.
        assert_parent_in_scope(
            &mut tx,
            module,
            table_name,
            &values,
            scope_type.as_str(),
            scope_id,
            true,
        )
        .await?;
    }
    row_references::ensure_visible(&mut tx, &qualified, writer(auth)?, &values, None).await?;
    let mut columns = vec!["id".to_string()];
    let mut placeholders = vec!["$1".to_string()];
    if scoped {
        columns.push("scope_type".to_string());
        columns.push("scope_id".to_string());
        placeholders.push("$2".to_string());
        placeholders.push("$3".to_string());
    }
    let types = column_types(&mut tx, table_name, &values).await?;
    for (key, _) in &values {
        columns.push(key.clone());
        let index = placeholders.len() + 1;
        let data_type = types.get(key).map(String::as_str).unwrap_or("text");
        placeholders.push(format!("${index}::text::{data_type}"));
    }
    let sql = format!(
        "INSERT INTO {qualified} ({}) VALUES ({})",
        columns.join(", "),
        placeholders.join(", ")
    );
    // `$1` id, `$2` scope_type, `$3` scope_id; input values start at `$4` (same as PATCH,
    // so the order of `values` from `build_assignments` applies directly).
    let mut statement = sqlx::query(&sql).bind(id);
    if scoped {
        statement = statement.bind(scope_type.as_str()).bind(scope_id);
    }
    for (key, value) in &values {
        let data_type = types.get(key).map(String::as_str).unwrap_or("text");
        statement = bind_as_text(statement, value, data_type);
    }
    statement
        .execute(&mut *tx)
        .await
        .map_err(|e| map_db_error(&e, &values))?;

    let condition = scope_condition(&mut tx, module, table_name, "$2", "$3").await?;
    let after = fetch_row(
        &mut tx,
        &qualified,
        id,
        scope_type.as_str(),
        scope_id,
        &condition,
    )
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: table_name,
            entity_id: id,
            action: "CREATED",
            before_state: None,
            after_state: after.clone(),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(after.unwrap_or(Value::Null))
}

/// Columns that may be used for text search & sorting.
///
/// `q`, `sort`, and filters only accept column names from the table's own schema
/// (not free identifiers), so there is no way to inject SQL through parameters.
async fn text_columns(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    table: &str,
) -> Result<Vec<String>, AppError> {
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name FROM information_schema.columns
         WHERE table_schema = ANY(current_schemas(false)) AND table_name = $1
           AND data_type IN ('character varying', 'text', 'character')
         ORDER BY ordinal_position",
    )
    .bind(table)
    .fetch_all(&mut **tx)
    .await?;
    Ok(columns)
}

async fn sortable_column(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    table: &str,
    column: &str,
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns
                        WHERE table_schema = ANY(current_schemas(false)) AND table_name = $1 AND column_name = $2)",
    )
    .bind(table)
    .bind(column)
    .fetch_one(&mut **tx)
    .await?)
}

/// Column type (`data_type` from information_schema) for each input key.
///
/// Used when building `$n::text::<type>`: the type name comes from the catalog, not
/// from the client, so there is no way to inject SQL through column names.
async fn column_types(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    table: &str,
    values: &Map<String, Value>,
) -> Result<BTreeMap<String, String>, AppError> {
    let names: Vec<&String> = values.keys().collect();
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT column_name, data_type FROM information_schema.columns
         WHERE table_schema = ANY(current_schemas(false)) AND table_name = $1 AND column_name = ANY($2)",
    )
    .bind(table)
    .bind(&names)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Bind one input value as text so the `::<type>` in SQL converts it.
///
/// JSON values are sent as is only for `json`/`jsonb` columns; other columns use the
/// text representation (objects/arrays are serialized), so text columns do not store
/// JSON quotes.
fn bind_as_text<'q>(
    query: sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments>,
    value: &'q Value,
    data_type: &str,
) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {
    match value {
        Value::Null => query.bind(None::<String>),
        Value::String(text) => query.bind(text.clone()),
        other if matches!(data_type, "json" | "jsonb") => query.bind(other.to_string()),
        other => query.bind(match other {
            Value::Bool(flag) => flag.to_string(),
            Value::Number(number) => number.to_string(),
            _ => other.to_string(),
        }),
    }
}

/// `GET /api/v1/rows/{module}/{table}`: list rows of one scope with `q`, `sort`,
/// `dir`, `limit`, `cursor`, and any column filter (values compared as text).
async fn list_rows_generic(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((module, table)): Path<(String, String)>,
    Query(query): Query<edutren_shared::ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_row_permission(&auth, &module, &table, false)?;
    // The module must be active in this workspace (NFR-SEC-02). Without this the generic path
    // becomes a back door into module tables that have not been enabled.
    authorize_table_module(&state, &auth, &module, &table, Method::GET).await?;
    enforce_feature_override(&state, &auth, &module, &table, FeatureAction::View).await?;
    let table_name = match table_of(&module, &table) {
        Ok(name) => name,
        Err(err) => {
            // `.pmod` package: read-only access to the tables its manifest declares.
            if !package_table_declared(&state, &module, &table).await? {
                return Err(err);
            }
            let rows = list_package_rows(&state, &auth, &module, &table, &query).await?;
            // Package table: one page, no cursor (see the limits in the F4.01 document).
            return Ok(Json(PaginatedResponse {
                data: rows,
                meta: KeysetPageMeta {
                    limit: query.clamped_limit(),
                    next_cursor: None,
                    has_more: false,
                    total: None,
                },
            }));
        }
    };
    scoped_page(&state, &auth, &module, table_name, &query, &[])
        .await
        .map(Json)
}

/// One page of a table in the caller's workspace, with `q`, `sort`, `dir`, `limit`, and `cursor`.
///
/// `only` narrows the page to rows with these ids in the named columns, e.g. one parent record.
/// The caller has checked the permission.
pub(crate) async fn scoped_page(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    table_name: &'static str,
    query: &edutren_shared::ListQuery,
    only: &[(&'static str, Uuid)],
) -> Result<PaginatedResponse<Value>, AppError> {
    let qualified = qualified_table(module, table_name);
    let (scope_type, scope_id) = owner_scope(auth, module)?;
    let limit = query.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // Base predicate: one workspace (through the scope columns or the parent), not archived.
    let mut conditions = vec![scope_condition(&mut tx, module, table_name, "$1", "$2").await?];
    let mut binds: Vec<String> = Vec::new();
    for (column, id) in only {
        binds.push(id.to_string());
        conditions.push(format!("t.{column} = ${}::text::uuid", binds.len() + 2));
    }
    if has_archive_column(&mut tx).await {
        conditions.push("archived_at IS NULL".to_string());
    }

    if let Some(needle) = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        let searchable = text_columns(&mut tx, table_name).await?;
        if !searchable.is_empty() {
            binds.push(format!("%{needle}%"));
            let placeholder = binds.len() + 2;
            let ors: Vec<String> = searchable
                .iter()
                .map(|column| format!("{column}::text ILIKE ${placeholder}"))
                .collect();
            conditions.push(format!("({})", ors.join(" OR ")));
        }
    }

    let sort = query
        .sort
        .as_deref()
        .filter(|column| !column.is_empty())
        .unwrap_or("id");
    // Composite key tables (e.g. `bk_case_access`) have no `id` column: order by the row's physical position.
    let has_id = sortable_column(&mut tx, table_name, "id").await?;
    let sort = if sort == "id" && !has_id {
        "ctid"
    } else {
        sort
    };
    if sort != "id" && sort != "ctid" && !sortable_column(&mut tx, table_name, sort).await? {
        return Err(AppError::bad_request(
            "SORT_INVALID",
            format!("Kolom urut '{sort}' tidak ada pada tabel ini."),
        ));
    }
    let direction = if query.is_desc() { "DESC" } else { "ASC" };
    // Keyset `(sort, id)`: cursor = id of the last row of the previous page. Tables without
    // an `id` column (ordered by `ctid`) have no cursor and are returned as one page.
    let keyset = has_id && sort != "ctid";
    let order = if !keyset {
        format!("t.{sort} {direction}")
    } else if sort == "id" {
        format!("t.id {direction}")
    } else {
        format!("t.{sort} {direction}, t.id {direction}")
    };
    let mut cursor_bind: Option<Uuid> = None;
    if let (true, Some(cursor)) = (keyset, query.cursor) {
        let op = if query.is_desc() { "<" } else { ">" };
        let placeholder = binds.len() + 3;
        conditions.push(if sort == "id" {
            format!("t.id {op} ${placeholder}")
        } else {
            format!(
                "(t.{sort}, t.id) {op} (SELECT {sort}, id FROM {qualified} WHERE id = ${placeholder})"
            )
        });
        cursor_bind = Some(cursor);
    }
    let limit_placeholder = binds.len() + 3 + usize::from(cursor_bind.is_some());
    // Fetch one extra row to decide `has_more` on the keyset page.
    let fetch = if keyset { limit + 1 } else { limit };

    let sql = format!(
        "SELECT to_jsonb(t) AS row FROM {qualified} t
         WHERE {}
         ORDER BY {order} LIMIT ${limit_placeholder}",
        conditions.join(" AND ")
    );
    let mut statement = sqlx::query(&sql).bind(scope_type.as_str()).bind(scope_id);
    for value in &binds {
        // Plain text: `Value` is bound as jsonb and PostgreSQL rejects `text ILIKE jsonb`.
        statement = statement.bind(value.as_str());
    }
    if let Some(cursor) = cursor_bind {
        statement = statement.bind(cursor);
    }
    let mut rows: Vec<Value> = statement
        .bind(fetch)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(|row| row.get::<Value, _>("row"))
        .collect();
    tx.commit().await?;
    if !keyset {
        return Ok(PaginatedResponse {
            data: rows,
            meta: KeysetPageMeta {
                limit,
                next_cursor: None,
                has_more: false,
                total: None,
            },
        });
    }
    let has_more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    let next_cursor = if has_more {
        rows.last()
            .and_then(|row| row["id"].as_str())
            .and_then(|id| Uuid::parse_str(id).ok())
    } else {
        None
    };
    Ok(PaginatedResponse {
        data: rows,
        meta: KeysetPageMeta {
            limit,
            next_cursor,
            has_more,
            total: None,
        },
    })
}

/// Simple SQL identifier (lowercase letters, digits, underscores) for names from the manifest.
pub(crate) fn plain_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && value.len() <= 63
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// `.pmod` package tables (not built-in modules) declared in the catalog manifest's
/// `data.tables`. Audit 1797561512 Phase 3: generic pages for package modules.
async fn package_table_declared(
    state: &AppState,
    module: &str,
    table: &str,
) -> Result<bool, AppError> {
    if edutren_shared::ModuleCode::parse(module).is_some()
        || !plain_identifier(module)
        || !plain_identifier(table)
    {
        return Ok(false);
    }
    Ok(state.modules.catalog().await?.iter().any(|manifest| {
        manifest.id == module && manifest.data.tables.iter().any(|t| t.name == table)
    }))
}

/// List package table rows of one scope. Columns are checked in the `m_<module>` schema
/// (the package schema is not always on the `search_path`); tables without scope columns are rejected.
async fn list_package_rows(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    table: &str,
    query: &edutren_shared::ListQuery,
) -> Result<Vec<Value>, AppError> {
    let schema = format!("m_{module}");
    let (scope_type, scope_id) = owner_scope(auth, module)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let columns: Vec<(String, String)> = sqlx::query_as(
        "SELECT column_name, data_type FROM information_schema.columns
         WHERE table_schema = $1 AND table_name = $2 ORDER BY ordinal_position",
    )
    .bind(&schema)
    .bind(table)
    .fetch_all(&mut *tx)
    .await?;
    let has = |name: &str| columns.iter().any(|(column, _)| column == name);
    if !has("scope_type") || !has("scope_id") {
        not_scoped_error(table)?;
    }
    let mut conditions = vec!["scope_type = $1".to_string(), "scope_id = $2".to_string()];
    let mut binds: Vec<String> = Vec::new();
    if has("archived_at") {
        conditions.push("archived_at IS NULL".to_string());
    }
    if let Some(needle) = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        let searchable: Vec<&str> = columns
            .iter()
            .filter(|(column, kind)| {
                plain_identifier(column)
                    && matches!(kind.as_str(), "character varying" | "text" | "character")
            })
            .map(|(column, _)| column.as_str())
            .collect();
        if !searchable.is_empty() {
            binds.push(format!("%{needle}%"));
            let placeholder = binds.len() + 2;
            let ors: Vec<String> = searchable
                .iter()
                .map(|column| format!("\"{column}\"::text ILIKE ${placeholder}"))
                .collect();
            conditions.push(format!("({})", ors.join(" OR ")));
        }
    }
    let sort = query
        .sort
        .as_deref()
        .filter(|column| !column.is_empty())
        .unwrap_or("id");
    if !plain_identifier(sort) || !has(sort) {
        return Err(AppError::bad_request(
            "SORT_INVALID",
            format!("Kolom urut '{sort}' tidak ada pada tabel ini."),
        ));
    }
    let direction = if query.is_desc() { "DESC" } else { "ASC" };
    let sql = format!(
        "SELECT to_jsonb(t) AS row FROM \"{schema}\".\"{table}\" t
         WHERE {}
         ORDER BY \"{sort}\" {direction} LIMIT ${}",
        conditions.join(" AND "),
        binds.len() + 3
    );
    let mut statement = sqlx::query(&sql).bind(scope_type.as_str()).bind(scope_id);
    for value in &binds {
        statement = statement.bind(value.as_str());
    }
    let rows = statement
        .bind(query.clamped_limit())
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(|row| row.get::<Value, _>("row"))
        .collect();
    tx.commit().await?;
    Ok(rows)
}

/// `GET /api/v1/rows/{module}/{table}/{id}`: one row in the token's scope.
async fn get_row_generic(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((module, table, id)): Path<(String, String, Uuid)>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_row_permission(&auth, &module, &table, false)?;
    // The module must be active in this workspace (NFR-SEC-02). Without this the generic path
    // becomes a back door into module tables that have not been enabled.
    authorize_table_module(&state, &auth, &module, &table, Method::GET).await?;
    enforce_feature_override(&state, &auth, &module, &table, FeatureAction::View).await?;
    let table_name = table_of(&module, &table)?;
    let qualified = qualified_table(&module, table_name);
    let (scope_type, scope_id) = owner_scope(&auth, &module)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = if is_foundation_basic_table(&module, table_name) {
        // The lists of these tables include the Foundation's rows, so opening one works too.
        let visible = if table_name == "edu_subjects" {
            VISIBLE_SUBJECT_FILTER
        } else {
            INHERITED_SCOPE_FILTER
        };
        sqlx::query_scalar::<_, Value>(&format!(
            "SELECT to_jsonb({table_name}) FROM {qualified} WHERE {visible} AND id = $4"
        ))
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(auth.foundation_id)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
    } else {
        let condition = scope_condition(&mut tx, &module, table_name, "$2", "$3").await?;
        fetch_row(
            &mut tx,
            &qualified,
            id,
            scope_type.as_str(),
            scope_id,
            &condition,
        )
        .await?
    }
    .ok_or_else(|| {
        AppError::not_found(
            "ROW_NOT_FOUND",
            "Data tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// `PATCH /api/v1/{module}/{table}/{id}`: change allowlisted columns on a row of one scope.
async fn update_row_generic(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((module, table, id)): Path<(String, String, Uuid)>,
    Json(payload): Json<Value>,
) -> Result<Response, AppError> {
    require_row_permission(&auth, &module, &table, true)?;
    // The module must be active in this workspace (NFR-SEC-02). Without this the generic path
    // becomes a back door into module tables that have not been enabled.
    authorize_table_module(&state, &auth, &module, &table, Method::PATCH).await?;
    enforce_feature_override(&state, &auth, &module, &table, FeatureAction::Edit).await?;
    let table_name = writable_table_of(&module, &table)?;
    ensure_foundation_basic_writable(&auth, &module, table_name)?;
    if !final_columns_guards(table_name, &payload).is_empty() {
        // Checked before the change is held too, so nobody approves a change that cannot apply.
        let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
        ensure_not_final(&mut tx, &module, table_name, id, &payload).await?;
        tx.commit().await?;
    }
    if let Some(staged) = stage_change(&state, &auth, &module, &table, id, "edit", &payload).await?
    {
        return Ok(staged.into_response());
    }
    update_impl(&state, &auth, &module, &table, id, payload)
        .await
        .map(|body| Json(body).into_response())
}

async fn update_impl(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    table: &str,
    id: Uuid,
    payload: Value,
) -> Result<ApiResponse<Value>, AppError> {
    let table_name = writable_table_of(module, table)?;
    let qualified = qualified_table(module, table_name);
    let allowed = writable_columns(table_name).ok_or_else(|| {
        AppError::not_found(
            "TABLE_NOT_UPDATABLE",
            "Tabel ini tidak punya daftar kolom ubah.",
        )
    })?;
    let (assignments, values) = build_assignments(&payload, allowed)?;
    if assignments.is_empty() {
        return Err(AppError::bad_request(
            "EMPTY_UPDATE",
            "Tidak ada kolom yang dikirim untuk diubah.",
        ));
    }
    let (scope_type, scope_id) = owner_scope(auth, module)?;

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let types = column_types(&mut tx, table_name, &values).await?;
    let condition = scope_condition(&mut tx, module, table_name, "$2", "$3").await?;
    // Child table: moving a row to another parent is only allowed to a parent in the same scope.
    assert_parent_in_scope(
        &mut tx,
        module,
        table_name,
        &values,
        scope_type.as_str(),
        scope_id,
        false,
    )
    .await?;
    let before = fetch_row(
        &mut tx,
        &qualified,
        id,
        scope_type.as_str(),
        scope_id,
        &condition,
    )
    .await?;
    let Some(before) = before else {
        return Err(AppError::not_found(
            "ROW_NOT_FOUND",
            "Data tidak ditemukan pada ruang kerja ini.",
        ));
    };
    ensure_not_final(&mut tx, module, table_name, id, &payload).await?;
    row_references::ensure_visible(&mut tx, &qualified, writer(auth)?, &values, Some(&before))
        .await?;

    let mut sql = {
        // Every value is sent as text and then cast to its column type.
        let positioned = assignments
            .split(", ")
            .enumerate()
            .map(|(index, part)| {
                let column = part.split(" = ").next().unwrap_or_default();
                let data_type = types.get(column).map(String::as_str).unwrap_or("text");
                let placeholder = index + 4;
                format!("{column} = ${placeholder}::text::{data_type}")
            })
            .collect::<Vec<_>>()
            .join(", ");
        format!("UPDATE {qualified} t SET {positioned} WHERE t.id = $1 AND {condition}")
    };
    if has_archive_column(&mut tx).await {
        sql.push_str(" AND archived_at IS NULL");
    }
    let mut query = sqlx::query(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id);
    for (key, value) in &values {
        let data_type = types.get(key).map(String::as_str).unwrap_or("text");
        query = bind_as_text(query, value, data_type);
    }
    query
        .execute(&mut *tx)
        .await
        .map_err(|e| map_db_error(&e, &values))?;

    let after = fetch_row(
        &mut tx,
        &qualified,
        id,
        scope_type.as_str(),
        scope_id,
        &condition,
    )
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: table_name,
            entity_id: id,
            action: "UPDATED",
            before_state: Some(before),
            after_state: after.clone(),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::new(after.unwrap_or(Value::Null)))
}

/// `DELETE /api/v1/{module}/{table}/{id}`: delete a row of one scope when it is not referenced.
async fn delete_row_generic(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((module, table, id)): Path<(String, String, Uuid)>,
) -> Result<Response, AppError> {
    require_row_permission(&auth, &module, &table, true)?;
    // The module must be active in this workspace (NFR-SEC-02). Without this the generic path
    // becomes a back door into module tables that have not been enabled.
    authorize_table_module(&state, &auth, &module, &table, Method::DELETE).await?;
    enforce_feature_override(&state, &auth, &module, &table, FeatureAction::Delete).await?;
    let table_name = writable_table_of(&module, &table)?;
    ensure_foundation_basic_writable(&auth, &module, table_name)?;
    if let Some(staged) =
        stage_change(&state, &auth, &module, &table, id, "delete", &Value::Null).await?
    {
        return Ok(staged);
    }
    delete_impl(&state, &auth, &module, &table, id).await?;
    Ok(Json(ApiResponse::new(json!({ "deleted": true }))).into_response())
}

/// DELETE core: reject rows that are still referenced (409), audit `DELETED`.
async fn delete_impl(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    table: &str,
    id: Uuid,
) -> Result<(), AppError> {
    let table_name = writable_table_of(module, table)?;
    let qualified = qualified_table(module, table_name);
    let (scope_type, scope_id) = owner_scope(auth, module)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let condition = scope_condition(&mut tx, module, table_name, "$2", "$3").await?;
    let before = fetch_row(
        &mut tx,
        &qualified,
        id,
        scope_type.as_str(),
        scope_id,
        &condition,
    )
    .await?;
    let Some(before) = before else {
        return Err(AppError::not_found(
            "ROW_NOT_FOUND",
            "Data tidak ditemukan pada ruang kerja ini.",
        ));
    };
    if let Some((_, open, message)) = DELETABLE_WHILE
        .iter()
        .find(|(name, ..)| *name == table_name)
    {
        let may: Option<bool> = sqlx::query_scalar(&format!(
            "SELECT {open} FROM {qualified} t WHERE t.id = $1 FOR UPDATE"
        ))
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        if may == Some(false) {
            return Err(AppError::conflict("ROW_FINAL", None, *message));
        }
    }
    // Deleting a parent row still referenced by children would violate an FK; catch it as 409.
    let deleted = sqlx::query(&format!(
        "DELETE FROM {qualified} t WHERE t.id = $1 AND {condition}"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await;
    match deleted {
        Ok(result) if result.rows_affected() == 0 => {
            return Err(AppError::not_found(
                "ROW_NOT_FOUND",
                "Data tidak ditemukan.",
            ));
        }
        Ok(_) => {}
        Err(sqlx::Error::Database(db)) if db.code().as_deref() == Some("23503") => {
            return Err(AppError::conflict(
                "ROW_IN_USE",
                None,
                "Data ini masih dipakai baris lain; arsipkan atau nonaktifkan, jangan dihapus.",
            ));
        }
        Err(err) => return Err(err.into()),
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: table_name,
            entity_id: id,
            action: "DELETED",
            before_state: Some(before),
            after_state: None,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn fetch_row(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    table: &str,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
    condition: &str,
) -> Result<Option<Value>, AppError> {
    // `condition` uses `$2` (scope_type) and `$3` (scope_id) on alias `t`.
    let sql = format!("SELECT to_jsonb(t) AS row FROM {table} t WHERE t.id = $1 AND {condition}");
    let row = sqlx::query(&sql)
        .bind(id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(row.map(|r| r.get::<Value, _>("row")))
}

/// Tables that do not use scope columns: reject with a clear message (not broken SQL).
fn not_scoped_error(table: &str) -> Result<String, AppError> {
    Err(AppError::conflict(
        "TABLE_SCOPE_UNSUPPORTED",
        None,
        format!(
            "Tabel '{table}' memakai kolom tenant klasik; ubah lewat endpoint modulnya, bukan jalur generik."
        ),
    ))
}

/// Turn a DB error into a field message the UI can show.
pub(crate) fn map_db_error(error: &sqlx::Error, values: &Map<String, Value>) -> AppError {
    if let sqlx::Error::Database(db) = error {
        match db.code().as_deref() {
            Some("23505") => {
                return AppError::conflict(
                    "DUPLICATE_VALUE",
                    None,
                    "Nilai unik sudah dipakai baris lain pada lembaga ini.",
                );
            }
            Some("23P01") => {
                return AppError::conflict("SCHEDULE_OR_GROUP_CONFLICT", None, db.message());
            }
            Some("23503") => {
                return AppError::validation(
                    "REFERENCE_NOT_FOUND",
                    None,
                    "Salah satu rujukan tidak ditemukan pada lembaga ini.",
                    values
                        .keys()
                        .filter(|key| key.ends_with("_id"))
                        .map(|key| FieldError {
                            field: key.clone(),
                            issue: "Rujukan tidak ditemukan.".to_string(),
                        })
                        .collect(),
                );
            }
            Some("23502") => {
                let field = db
                    .try_downcast_ref::<sqlx::postgres::PgDatabaseError>()
                    .and_then(|pg| pg.column())
                    .unwrap_or_default();
                return AppError::validation(
                    "VALUE_REQUIRED",
                    None,
                    "Masih ada kolom wajib yang kosong.",
                    vec![FieldError {
                        field: field.to_string(),
                        issue: "Wajib diisi.".to_string(),
                    }],
                );
            }
            // A number out of range, or text that is not a number, date, or time.
            Some("22003" | "22007" | "22008" | "22P02") => {
                return AppError::validation(
                    "VALUE_FORMAT_INVALID",
                    None,
                    "Format angka, tanggal, atau jam tidak sesuai.",
                    Vec::new(),
                );
            }
            Some("23514") => {
                return AppError::validation(
                    "CHECK_VIOLATED",
                    None,
                    "Nilai tidak memenuhi aturan kolom (mis. status atau angka di luar batas).",
                    Vec::new(),
                );
            }
            _ => {}
        }
    }
    AppError::Database(sqlx::Error::Protocol(error.to_string()))
}

/// Tables supported by the generic path (used by tests and documentation).
pub fn supported_tables() -> Vec<(&'static str, &'static str)> {
    UPDATABLE_TABLES.to_vec()
}

/// Approval policy key for one generic table (`module/table`), the same as the
/// `feature_key` used by the seed (`students/mod_students`).
pub fn feature_key(module: &str, table: &str) -> String {
    format!("{module}/{table}")
}

/// Hold a change as an approval request when the policy requires it.
///
/// Returns `Some(202)` when the change is held; `None` means the caller must
/// run it directly. The request is written to `mod_approval_requests` (the `approvals`
/// table) and its creation event is queued to the outbox so the approval module knows
/// there is a new request. The original payload is stored in the `payload` column to be applied
/// after the final decision.
async fn stage_change(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    table: &str,
    entity_id: Uuid,
    action: &str,
    payload: &Value,
) -> Result<Option<Response>, AppError> {
    let table_name = writable_table_of(module, table)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let Some(roles) = crate::rbac::matching_approval_policy(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        &feature_key(module, table),
        action,
    )
    .await?
    else {
        return Ok(None);
    };
    // Checked before the change is held, so nobody approves a change that cannot apply.
    if let Some(values) = payload.as_object() {
        let qualified = qualified_table(module, table_name);
        let condition = scope_condition(&mut tx, module, table_name, "$2", "$3").await?;
        let before = fetch_row(
            &mut tx,
            &qualified,
            entity_id,
            scope_type.as_str(),
            scope_id,
            &condition,
        )
        .await?;
        row_references::ensure_visible(&mut tx, &qualified, writer(auth)?, values, before.as_ref())
            .await?;
    }

    let request_id = Uuid::now_v7();
    let stage = action.to_string();
    // The module's default category is needed so the step flow runs like the
    // `POST /approvals` path; without a category, one step with the policy role.
    let category_id = crate::rbac::ensure_approval_category(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        module,
        &roles,
    )
    .await?;
    sqlx::query(
        r#"
        INSERT INTO m_approvals.mod_approval_requests
            (id, scope_type, scope_id, module_code, entity_id, stage, requester_id,
             category_id, current_step, feature_key, action, payload)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 1, $9, $10, $11)
        "#,
    )
    .bind(request_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(module)
    .bind(entity_id)
    .bind(&stage)
    .bind(auth.user_id)
    .bind(category_id)
    .bind(feature_key(module, table))
    .bind(action)
    .bind(json!({ "table": table_name, "values": payload }))
    .execute(&mut *tx)
    .await
    .map_err(|error| match &error {
        // The same change is still awaiting a decision: do not create a duplicate queue entry.
        sqlx::Error::Database(db) if db.code().as_deref() == Some("23505") => AppError::conflict(
            "APPROVAL_ALREADY_PENDING",
            None,
            "Perubahan ini sudah diajukan dan menunggu persetujuan.",
        ),
        _ => AppError::from(error),
    })?;
    // First-stage approvers receive a notification, the same as the
    // `POST /approvals` path. Without this, held CRUD changes never
    // tell anyone that a request is waiting.
    let approver_role: Option<String> = sqlx::query_scalar(
        "SELECT approver_role FROM m_approvals.mod_approval_steps
         WHERE category_id = $1 ORDER BY step_order LIMIT 1",
    )
    .bind(category_id)
    .fetch_optional(&mut *tx)
    .await?;
    let mut vars = serde_json::Map::new();
    vars.insert(
        "stage".into(),
        serde_json::json!(crate::notifications::stage_label(action)),
    );
    vars.insert(
        "module".into(),
        serde_json::json!(crate::notifications::module_label(module)),
    );
    crate::notifications::publish(
        state,
        &mut tx,
        crate::notifications::NotifyEvent {
            scope_type,
            scope_id,
            user_id: None,
            role_code: Some(approver_role.as_deref().unwrap_or("INSTITUTION_ADMIN")),
            audience: "admin",
            kind: "ACTION",
            event_code: "approval.request.created",
            link: Some(&format!("/modules/approvals/inbox/{request_id}")),
            dedupe_key: Some(&format!("approval-created:{request_id}")),
            vars,
        },
    )
    .await?;
    // No outbox event: the payload is stored in the request row and applied
    // directly by `mod_approvals` on the final decision (not by a module worker).
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: table_name,
            entity_id,
            action: "APPROVAL_REQUESTED",
            before_state: None,
            after_state: Some(json!({ "action": action, "request_id": request_id })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    let body = ApiResponse::new(json!({
        "pending": true,
        "message": "Perubahan diajukan dan menunggu persetujuan.",
        "request": {
            "id": request_id,
            "module_code": module,
            "entity_id": entity_id,
            "action": action,
            "stage": stage,
            "status": "PENDING",
            "approver_roles": roles,
        },
    }));
    Ok(Some((StatusCode::ACCEPTED, Json(body)).into_response()))
}

/// Apply a previously held change (`202`) after the request is approved.
///
/// Called by the `approvals` module with the original actor's tenant context. Only
/// `create`/`edit`/`delete` are accepted; the column allowlist still applies.
pub async fn apply_staged_change(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    table: &str,
    action: &str,
    entity_id: Uuid,
    payload: &Value,
) -> Result<bool, AppError> {
    let values = payload
        .get("values")
        .cloned()
        .unwrap_or_else(|| payload.clone());
    match action {
        "create" => {
            let table_name = writable_table_of(module, table)?;
            let allowed = writable_columns(table_name).ok_or_else(|| {
                AppError::not_found(
                    "TABLE_NOT_UPDATABLE",
                    "Tabel ini tidak punya daftar kolom tambah.",
                )
            })?;
            let (_, values) = build_assignments(&values, allowed)?;
            create_impl(state, auth, module, table, entity_id, values).await?;
            Ok(true)
        }
        "edit" => {
            update_impl(state, auth, module, table, entity_id, values).await?;
            Ok(true)
        }
        "delete" => {
            delete_impl(state, auth, module, table, entity_id).await?;
            Ok(true)
        }
        other => Err(AppError::bad_request(
            "UNKNOWN_ACTION",
            format!("Aksi '{other}' tidak dikenal untuk jalur generik."),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_columns_outside_allowlist() {
        let allowed = writable_columns("mod_students").expect("mod_students terdaftar");
        assert!(safe_identifier("status", allowed).is_err());
        assert!(safe_identifier("balance_minor", allowed).is_err());
        assert!(safe_identifier("full_name", allowed).is_ok());
    }

    #[test]
    fn builds_positional_assignments() {
        let payload = json!({ "full_name": "Ahmad", "nis": "123" });
        let allowed = writable_columns("mod_students").unwrap();
        let (sql, values) = build_assignments(&payload, allowed).unwrap();
        assert!(sql.contains("full_name = $4"));
        assert!(sql.contains("nis = $5"));
        assert_eq!(values.len(), 2);
    }

    #[test]
    fn create_binds_scope_before_payload_values() {
        // POST: `$1` id, `$2` scope_type, `$3` scope_id, then input values from `$4`.
        // This order must match `values` so columns are not swapped.
        let payload = json!({ "full_name": "Ahmad", "nis": "123" });
        let allowed = writable_columns("mod_students").unwrap();
        let (sql, values) = build_assignments(&payload, allowed).unwrap();
        assert!(sql.contains("full_name = $4"));
        assert_eq!(
            values.keys().cloned().collect::<Vec<_>>(),
            vec!["full_name".to_string(), "nis".to_string()]
        );
    }

    #[test]
    fn create_rejects_scope_and_money_columns() {
        let allowed = writable_columns("mod_students").unwrap();
        for forbidden in ["scope_id", "scope_type", "status", "created_at"] {
            assert!(
                safe_identifier(forbidden, allowed).is_err(),
                "{forbidden} tidak boleh datang dari klien saat tambah"
            );
        }
    }

    #[test]
    fn invariant_tables_are_not_writable_generically() {
        // K-53 P2-2: money/status/number tables that module handlers also UPDATE must not
        // have a second generic write path (balances, bills, stock, document numbers).
        for (module, table) in [
            ("academic", "edu_academic_periods"),
            ("academic", "edu_academic_years"),
            ("invoicing", "mod_invoices"),
            ("wallet", "mod_wallets"),
            ("wallet", "mod_savings"),
            ("inventory", "mod_inventory_items"),
            ("inventory", "mod_inventory_stock"),
            ("id_cards", "mod_id_cards"),
            ("evote", "saf_evote_elections"),
            ("payroll", "mod_payroll_runs"),
            ("cbt", "cbt_exam_sessions"),
            ("library", "lib_circulations"),
            ("time_off", "mod_time_off_balances"),
        ] {
            assert!(
                writable_table_of(module, table).is_err(),
                "{table} tidak boleh bisa diubah lewat /rows generik"
            );
            assert!(
                table_of(module, table).is_ok(),
                "{table} tetap bisa dibaca lewat /rows generik"
            );
        }
    }

    #[test]
    fn money_and_quota_columns_are_removed_from_allowlist() {
        // K-53 P2-2: money/quota/balance columns without the `_minor` suffix are rejected too.
        // K-78 lists the typed values that are allowed again.
        let removed = [
            ("crs_assessments", "score"),
            ("lib_circulations", "fine_amount"),
            ("mod_expense_claims", "amount_minor"),
            ("mod_inventory_stock", "quantity"),
            ("mod_time_off_balances", "quota_days"),
            ("mod_time_off_balances", "used_days"),
            ("mod_wallets", "balance_minor"),
            ("pos_shifts", "expected_cash_minor"),
            ("pt_krs_entries", "total_sks"),
            ("edu_academic_periods", "is_active"),
        ];
        for (table, column) in removed {
            assert!(
                writable_columns(table).is_none_or(|columns| !columns.contains(&column)),
                "{table}.{column} tidak boleh ada di allowlist PATCH generik"
            );
        }
    }

    #[test]
    fn read_only_tables_are_not_writable() {
        // Child/transaction rows (ledger, payments, exam answers) may only be read through the
        // generic path; writing there must be rejected before touching the database.
        for (module, table) in READ_ONLY_TABLES {
            assert!(
                writable_table_of(module, table).is_err(),
                "{table} seharusnya tidak bisa diubah lewat jalur generik"
            );
            assert!(
                table_of(module, table).is_ok(),
                "{table} seharusnya tetap bisa dibaca lewat jalur generik"
            );
        }
    }

    #[test]
    fn every_generic_table_has_allowlist() {
        for (_, table) in UPDATABLE_TABLES {
            assert!(
                writable_columns(table).is_some_and(|columns| !columns.is_empty()),
                "tabel {table} tidak punya daftar kolom ubah"
            );
        }
    }

    #[test]
    fn money_and_status_columns_are_not_writable() {
        // K-78: prices and plans someone types. Anything a handler totals or settles stays out.
        let typed = [
            ("crs_programs", "fee_minor"),
            ("gst_rooms", "rate_minor"),
            ("mod_assets", "purchase_minor"),
            ("mod_budgets", "amount_minor"),
            ("pos_products", "cost_minor"),
            ("pos_products", "price_minor"),
            ("ppdb_waves", "form_fee_minor"),
            ("shp_products", "price_minor"),
            ("zis_programs", "target_minor"),
        ];
        for (_, table) in UPDATABLE_TABLES {
            for column in writable_columns(table).unwrap() {
                assert!(
                    !column.ends_with("_minor") || typed.contains(&(*table, *column)),
                    "{table}.{column} tidak boleh diubah lewat PATCH generik"
                );
                assert_ne!(*column, "status", "{table}.status harus lewat aksi");
            }
        }
    }

    #[test]
    fn final_columns_are_writable_and_guarded() {
        for (table, columns, _, _) in EDITABLE_WHILE {
            let allowed = writable_columns(table).expect("tabel terdaftar");
            for column in *columns {
                assert!(allowed.contains(column), "{table}.{column} tidak terdaftar");
                let payload = json!({ *column: 1 });
                assert!(!final_columns_guards(table, &payload).is_empty());
            }
        }
        // Editing another column of the same row is not affected by the guard.
        assert!(final_columns_guards("lppm_grants", &json!({ "title": "x" })).is_empty());
    }

    #[test]
    fn module_created_tables_refuse_generic_post() {
        for (module, table) in NOT_CREATABLE {
            assert!(creatable_table_of(module, table).is_err(), "{table}");
            assert!(writable_table_of(module, table).is_ok(), "{table}");
        }
        assert!(creatable_table_of("academic", "edu_rooms").is_ok());
    }
}
