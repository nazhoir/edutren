//! PATCH/DELETE generik untuk data master lintas modul.
//!
//! Sebelumnya hanya dua entitas yang punya endpoint ubah; UI lalu menampilkan tombol
//! Ubah/Hapus untuk 138 tampilan lain yang berakhir 404. Modul ini menyediakan satu
//! jalur aman:
//! - guard `Manage` (staf/admin saja; konteks wali/siswa ditolak lebih dulu),
//! - `PATCH` hanya mengubah kolom pada allowlist yang dibangkitkan dari migrasi
//!   (`writable_columns.rs`), sehingga status alur, uang, dan rahasia tidak bisa ditimpa,
//! - baris wajib berada pada scope token (`scope_type`, `scope_id` dari JWT, bukan body),
//! - tarif kaya menolak kunci asing kolom yang bukan objek (anti mass-assignment),
//! - `DELETE` menolak baris yang masih dirujuk tabel lain (409, sarankan arsip),
//! - setiap tulis berjalan di transaksi tenant dan meninggalkan audit domain,
//! - bila `mod_approval_policies` menuntut persetujuan untuk aksi itu, perubahan
//!   **ditahan** menjadi permintaan approval dan balasan `202` (`stage_change`),
//!   lalu diterapkan setelah disetujui (`apply_staged_change`).
use std::collections::BTreeMap;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError, KeysetPageMeta, PaginatedResponse,
};
use serde_json::{Map, Value, json};
use sqlx::Row;
use uuid::Uuid;

use crate::{
    db::begin_tenant_tx,
    foundation_basic::ensure_foundation_basic_writable,
    middleware::{AuthContext, RouteAudience, authorize_module},
    permissions::{Permission, require_permission},
    rbac::{FeatureAction, check_feature_override},
    state::AppState,
    writable_columns::writable_columns,
};

/// Tabel yang boleh ditulis lewat jalur generik ini (data master, bukan transaksi final).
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
    ("academic", "grd_components"),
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
    ("students", "stu_transfers"),
    ("employees", "hr_positions"),
    ("employees", "hr_position_assignments"),
    ("employees", "hr_transfers"),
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
    ("student_affairs", "saf_discipline_points"),
    ("student_affairs", "saf_warning_letters"),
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
    ("academic", "grd_scores"),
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
    ("academic", "grd_learning_objectives"),
    ("courses", "crs_competency_units"),
    ("boarding", "pst_visits"),
    ("id_cards", "mod_id_card_templates"),
    ("website", "cms_pages"),
    ("employees", "mod_employee_educations"),
    // 63 modul: data master modul baru (ubah/hapus lewat jalur generik admin).
    ("alumni", "alm_alumni"),
    ("alumni", "alm_posts"),
    ("ziswaf", "zis_programs"),
    ("cooperative", "kop_members"),
    ("parent_shop", "shp_products"),
    ("guest_house", "gst_rooms"),
    ("guest_house", "gst_bookings"),
    ("kiosk", "ksk_devices"),
    ("transport", "trn_vehicles"),
    ("transport", "trn_routes"),
    ("transport", "trn_passengers"),
    ("front_office", "fo_visitors"),
    ("obe", "obe_outcomes"),
    ("obe", "obe_attainments"),
    ("whatsapp", "wa_templates"),
];

/// Baris ini punya `archived_at`? (tabel lama belum tentu)
async fn has_archive_column(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>) -> bool {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns
                        WHERE table_schema = ANY(current_schemas(false)) AND column_name = 'archived_at')",
    )
    .fetch_one(&mut **tx)
    .await
    .unwrap_or(false)
}

/// Apakah tabel memakai kolom scope tenant (`scope_type`/`scope_id`)?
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

/// Tabel anak tanpa kolom `scope_type`/`scope_id`: (tabel, kolom FK, tabel induk pada modul
/// yang sama). Barisnya hanya milik satu ruang kerja lewat induknya, jadi pembatasan scope
/// dilakukan dengan `EXISTS` ke induk (RLS tetap membatasi tenant).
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

fn child_of(table: &str) -> Option<(&'static str, &'static str)> {
    CHILD_TABLES
        .iter()
        .find(|(name, _, _)| *name == table)
        .map(|(_, fk, parent)| (*fk, *parent))
}

/// Predikat scope satu baris tabel `t`: kolom scope sendiri, atau `EXISTS` ke induknya untuk
/// tabel anak. `type_ph`/`id_ph` adalah placeholder (`$1`, `$2`, ...) scope_type/scope_id.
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
    if let Some((fk, parent)) = child_of(table) {
        return Ok(format!(
            "EXISTS (SELECT 1 FROM m_{module}.{parent} p \
             WHERE p.id = t.{fk} AND p.scope_type = {type_ph} AND p.scope_id = {id_ph})"
        ));
    }
    not_scoped_error(table)
}

/// Pastikan induk yang dirujuk isian anak berada pada scope token (anti lintas ruang kerja).
async fn assert_parent_in_scope(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    module: &str,
    table: &str,
    values: &Map<String, Value>,
    scope_type: &str,
    scope_id: Uuid,
    required: bool,
) -> Result<(), AppError> {
    let Some((fk, parent)) = child_of(table) else {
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

/// Nama kolom dari kunci JSON: hanya identifier sederhana.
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

/// Bangun klausa SET berurutan dan nilai yang sesuai untuk `sqlx::query`.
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

/// Tabel anak/transaksi yang boleh **dibaca** lewat jalur generik tetapi tidak boleh diubah
/// atau dihapus di sana.
///
/// Baris-baris ini adalah catatan turunan dari aksi modulnya sendiri: pembayaran tagihan,
/// baris jurnal, transaksi dompet, jawaban ujian, presensi sesi. Mengubahnya lewat PATCH
/// generik akan merusak saldo dan jejak audit, jadi ubah/hapus tetap lewat aksi modul.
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
    ("academic", "edu_promotion_items"),
    ("academic", "edu_schedule_substitutions"),
    ("academic", "edu_study_group_memberships"),
    ("academic", "grd_remedial_logs"),
    ("industry", "ind_pkl_daily_journals"),
    ("journal", "jrn_peer_reviews"),
    ("library", "lib_book_copies"),
    ("library", "lib_ebook_read_logs"),
    ("elearning", "lms_enrollments"),
    ("approvals", "mod_approval_steps"),
    ("invoicing", "mod_invoice_adjustments"),
    ("invoicing", "mod_invoice_ledgers"),
    ("invoicing", "mod_invoice_payments"),
    ("invoicing", "mod_invoice_payment_charges"),
    ("accounting", "mod_journal_lines"),
    ("pos", "mod_pos_sale_items"),
    ("time_off", "mod_substitute_triggers"),
    ("wallet", "mod_wallet_mandates"),
    ("wallet", "mod_wallet_transactions"),
    ("pos", "pos_purchase_items"),
    ("pos", "pos_purchases"),
    ("pos", "pos_stock_moves"),
    ("boarding", "pst_halaqah_members"),
    ("boarding", "pst_kitab_progress"),
    ("boarding", "pst_room_inspections"),
    ("boarding", "pst_tahfidz_exams"),
    ("academic", "pt_academic_leaves"),
    ("academic", "pt_krs_items"),
    ("academic", "pt_tracer_studies"),
    ("quality_assurance", "qa_lkps_snapshots"),
    ("academic", "rpt_cocurricular"),
    ("academic", "rpt_dispensations"),
    ("academic", "rpt_extracurricular_grades"),
    ("evote", "saf_evote_voter_roll"),
    // K-64: identitas GTK/peserta didik punya endpoint modul ber-validasi
    // (`PATCH /employees/{id}`, `/students/{id}`, `POST .../status`). Jalur
    // generik dulu melewati BR-HR-01/BR-STU-01 dan mengizinkan NIK, person_id,
    // serta status ditimpa langsung, jadi ubah/hapus tidak lagi lewat `/rows`.
    ("employees", "mod_employees"),
    // K-66: registri SK, histori status, dan master klasifikasi kepegawaian
    // dijaga validasi modul (penerbit, transisi, pencabutan). Jalur generik
    // hanya boleh membaca; ubah/hapus lewat aksi `mod-employees`.
    ("employees", "hr_employment_status_history"),
    ("employees", "hr_employment_statuses"),
    ("employees", "hr_functional_roles"),
    ("employees", "hr_sk_documents"),
    ("students", "mod_students"),
    // K-53 P2-2: tabel yang handler modulnya menjaga invarian uang/status/nomor.
    // Hanya baca lewat `/rows`; ubah/hapus lewat aksi modul agar validasi tidak terlewati.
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
    // 63 modul: buku uang, pesanan, dan pengaturan integrasi hanya diubah lewat
    // aksi modul yang menjaga saldo, stok, dan invariannya. `oapi_webhooks` sengaja
    // tidak ada di sini karena memuat hash rahasia penanda tangan.
    ("installments", "ins_plans"),
    ("installments", "ins_schedules"),
    ("cashless_card", "csl_cards"),
    ("cashless_card", "csl_transactions"),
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

/// Peta `module/table` -> nama tabel. Daftar baca = tulis + tabel anak.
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

/// Hanya tabel pada [`UPDATABLE_TABLES`] yang boleh diubah/dihapus.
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

/// Nama tabel berkualifikasi skema modul (`m_<modul>.<tabel>`).
fn qualified_table(module: &str, table: &str) -> String {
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
}

/// Tolak aksi bila peran punya override `core_role_feature_grants` bernilai `false`.
///
/// Tanpa baris override, keputusan jatuh ke izin peran (`require_permission`), sehingga
/// peran yang belum diatur tetap berperilaku seperti sebelumnya.
async fn enforce_feature_override(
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
    let (scope_type, scope_id) = auth.active_module_scope()?;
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

/// Modul pemilik jalur harus aktif, dan bila tabelnya milik modul faset (fitur
/// induk yang dijadikan modul sendiri, `edutren_shared::facets`), faset itu juga.
async fn authorize_table_module(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    table: &str,
) -> Result<(), AppError> {
    authorize_module(state, auth, RouteAudience::Staff, module).await?;
    if let Some(facet) = edutren_shared::facets::facet_for_table(module, table) {
        authorize_module(state, auth, RouteAudience::Staff, facet.as_str()).await?;
    }
    Ok(())
}

/// `POST /api/v1/rows/{module}/{table}`: tambah baris pada scope token.
///
/// Hanya kolom pada allowlist yang diterima — sama seperti PATCH. Scope, status, uang, dan
/// rahasia tidak bisa diisi klien; `id` dibuat server agar UUIDv7 tetap berurutan waktu.
async fn create_row_generic(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((module, table)): Path<(String, String)>,
    Json(payload): Json<Value>,
) -> Result<Response, AppError> {
    require_permission(&auth, Permission::Manage)?;
    // Modul harus aktif pada ruang kerja ini (NFR-SEC-02). Tanpa ini jalur generik
    // menjadi pintu belakang ke tabel modul yang belum diaktifkan.
    authorize_table_module(&state, &auth, &module, &table).await?;
    enforce_feature_override(&state, &auth, &module, &table, FeatureAction::Create).await?;
    let table_name = writable_table_of(&module, &table)?;
    ensure_foundation_basic_writable(&auth, &module, table_name)?;
    let allowed = writable_columns(table_name).ok_or_else(|| {
        AppError::not_found(
            "TABLE_NOT_UPDATABLE",
            "Tabel ini tidak punya daftar kolom tambah.",
        )
    })?;
    // `build_assignments` sekaligus memvalidasi setiap kunci terhadap allowlist dan
    // mengembalikan nilai dalam urutan yang sama dengan kolom INSERT.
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

/// Inti INSERT: id + scope dari token, nilai dari allowlist.
async fn create_impl(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    table: &str,
    id: Uuid,
    values: Map<String, Value>,
) -> Result<Value, AppError> {
    let table_name = writable_table_of(module, table)?;
    let qualified = qualified_table(module, table_name);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let scoped = has_scope_column(&mut tx, table_name).await?;
    if !scoped && child_of(table_name).is_none() {
        not_scoped_error(table_name)?;
    }
    if !scoped {
        // Tabel anak: tidak punya kolom scope; induknya wajib ada pada scope token.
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
    // `$1` id, `$2` scope_type, `$3` scope_id; nilai isian mulai `$4` (sama dengan PATCH,
    // sehingga urutan `values` dari `build_assignments` berlaku langsung).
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

/// Kolom yang boleh dipakai untuk pencarian teks & pengurutan.
///
/// `q`, `sort`, dan filter hanya menerima nama kolom dari skema tabel itu sendiri
/// (bukan identifier bebas), sehingga tidak ada jalan menyisipkan SQL lewat parameter.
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

/// Tipe kolom (`data_type` information_schema) untuk setiap kunci isian.
///
/// Dipakai saat membangun `$n::text::<tipe>`: nama tipe berasal dari katalog, bukan
/// dari klien, sehingga tidak ada jalan menyisipkan SQL lewat nama kolom.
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

/// Bind satu nilai isian sebagai teks agar `::<tipe>` di SQL yang mengubahnya.
///
/// Nilai JSON dikirim apa adanya hanya untuk kolom `json`/`jsonb`; kolom lain memakai
/// representasi teks (objek/array di-serialisasi), sehingga kolom teks tidak menyimpan
/// tanda kutip JSON.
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

/// `GET /api/v1/rows/{module}/{table}`: daftar baris satu scope dengan `q`, `sort`,
/// `dir`, `limit`, `cursor`, dan filter kolom apa pun (nilai dibandingkan sebagai teks).
async fn list_rows_generic(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((module, table)): Path<(String, String)>,
    Query(query): Query<edutren_shared::ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    // Modul harus aktif pada ruang kerja ini (NFR-SEC-02). Tanpa ini jalur generik
    // menjadi pintu belakang ke tabel modul yang belum diaktifkan.
    authorize_table_module(&state, &auth, &module, &table).await?;
    enforce_feature_override(&state, &auth, &module, &table, FeatureAction::View).await?;
    let table_name = match table_of(&module, &table) {
        Ok(name) => name,
        Err(err) => {
            // Paket `.pmod`: baca-saja tabel yang dideklarasikan manifestnya.
            if !package_table_declared(&state, &module, &table).await? {
                return Err(err);
            }
            let rows = list_package_rows(&state, &auth, &module, &table, &query).await?;
            // Tabel paket: satu halaman, tanpa cursor (lihat batas di dokumen F4.01).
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
    let qualified = qualified_table(&module, table_name);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = query.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // Predikat dasar: satu ruang kerja (lewat kolom scope atau induknya), belum diarsipkan.
    let mut conditions = vec![scope_condition(&mut tx, &module, table_name, "$1", "$2").await?];
    let mut binds: Vec<String> = Vec::new();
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
    // Tabel kunci komposit (mis. `bk_case_access`) tak punya kolom `id`: urut menurut posisi fisik baris.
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
    // Keyset `(sort, id)`: cursor = id baris terakhir halaman sebelumnya. Tabel tanpa
    // kolom `id` (urut `ctid`) tidak punya cursor dan dikembalikan sebagai satu halaman.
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
    // Ambil satu baris ekstra untuk menentukan `has_more` pada halaman keyset.
    let fetch = if keyset { limit + 1 } else { limit };

    let sql = format!(
        "SELECT to_jsonb(t) AS row FROM {qualified} t
         WHERE {}
         ORDER BY {order} LIMIT ${limit_placeholder}",
        conditions.join(" AND ")
    );
    let mut statement = sqlx::query(&sql).bind(scope_type.as_str()).bind(scope_id);
    for value in &binds {
        // Teks biasa: `Value` di-bind sebagai jsonb dan `text ILIKE jsonb` ditolak PostgreSQL.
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
        return Ok(Json(PaginatedResponse {
            data: rows,
            meta: KeysetPageMeta {
                limit,
                next_cursor: None,
                has_more: false,
                total: None,
            },
        }));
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
    Ok(Json(PaginatedResponse {
        data: rows,
        meta: KeysetPageMeta {
            limit,
            next_cursor,
            has_more,
            total: None,
        },
    }))
}

/// Identifier SQL sederhana (huruf kecil, angka, garis bawah) untuk nama dari manifest.
fn plain_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && value.len() <= 63
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Tabel paket `.pmod` (bukan modul bawaan) yang dideklarasikan `data.tables`
/// manifest katalog. Audit 1797561512 Fase 3: halaman generik modul paket.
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

/// Daftar baris tabel paket satu scope. Kolom diperiksa pada skema `m_<modul>`
/// (skema paket tidak selalu ada di `search_path`); tabel tanpa kolom scope ditolak.
async fn list_package_rows(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    table: &str,
    query: &edutren_shared::ListQuery,
) -> Result<Vec<Value>, AppError> {
    let schema = format!("m_{module}");
    let (scope_type, scope_id) = auth.active_module_scope()?;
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

/// `GET /api/v1/rows/{module}/{table}/{id}`: satu baris pada scope token.
async fn get_row_generic(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((module, table, id)): Path<(String, String, Uuid)>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    // Modul harus aktif pada ruang kerja ini (NFR-SEC-02). Tanpa ini jalur generik
    // menjadi pintu belakang ke tabel modul yang belum diaktifkan.
    authorize_table_module(&state, &auth, &module, &table).await?;
    enforce_feature_override(&state, &auth, &module, &table, FeatureAction::View).await?;
    let table_name = table_of(&module, &table)?;
    let qualified = qualified_table(&module, table_name);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let condition = scope_condition(&mut tx, &module, table_name, "$2", "$3").await?;
    let row = fetch_row(
        &mut tx,
        &qualified,
        id,
        scope_type.as_str(),
        scope_id,
        &condition,
    )
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ROW_NOT_FOUND",
            "Data tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// `PATCH /api/v1/{module}/{table}/{id}`: ubah kolom allowlist pada baris satu scope.
async fn update_row_generic(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((module, table, id)): Path<(String, String, Uuid)>,
    Json(payload): Json<Value>,
) -> Result<Response, AppError> {
    require_permission(&auth, Permission::Manage)?;
    // Modul harus aktif pada ruang kerja ini (NFR-SEC-02). Tanpa ini jalur generik
    // menjadi pintu belakang ke tabel modul yang belum diaktifkan.
    authorize_table_module(&state, &auth, &module, &table).await?;
    enforce_feature_override(&state, &auth, &module, &table, FeatureAction::Edit).await?;
    let table_name = writable_table_of(&module, &table)?;
    ensure_foundation_basic_writable(&auth, &module, table_name)?;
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
    let (scope_type, scope_id) = auth.active_module_scope()?;

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let types = column_types(&mut tx, table_name, &values).await?;
    let condition = scope_condition(&mut tx, module, table_name, "$2", "$3").await?;
    // Tabel anak: memindah baris ke induk lain hanya boleh ke induk pada scope yang sama.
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

    let mut sql = {
        // Setiap nilai dikirim sebagai teks lalu di-cast ke tipe kolomnya.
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

/// `DELETE /api/v1/{module}/{table}/{id}`: hapus baris satu scope bila tidak dirujuk.
async fn delete_row_generic(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((module, table, id)): Path<(String, String, Uuid)>,
) -> Result<Response, AppError> {
    require_permission(&auth, Permission::Manage)?;
    // Modul harus aktif pada ruang kerja ini (NFR-SEC-02). Tanpa ini jalur generik
    // menjadi pintu belakang ke tabel modul yang belum diaktifkan.
    authorize_table_module(&state, &auth, &module, &table).await?;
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

/// Inti DELETE: tolak baris yang masih dirujuk (409), audit `DELETED`.
async fn delete_impl(
    state: &AppState,
    auth: &AuthContext,
    module: &str,
    table: &str,
    id: Uuid,
) -> Result<(), AppError> {
    let table_name = writable_table_of(module, table)?;
    let qualified = qualified_table(module, table_name);
    let (scope_type, scope_id) = auth.active_module_scope()?;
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
    // Penghapusan baris induk yang masih dirujuk anak akan melanggar FK; tangkap sebagai 409.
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
    // `condition` memakai `$2` (scope_type) dan `$3` (scope_id) pada alias `t`.
    let sql = format!("SELECT to_jsonb(t) AS row FROM {table} t WHERE t.id = $1 AND {condition}");
    let row = sqlx::query(&sql)
        .bind(id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(row.map(|r| r.get::<Value, _>("row")))
}

/// Tabel yang tidak memakai kolom scope: tolak dengan pesan jelas (bukan SQL rusak).
fn not_scoped_error(table: &str) -> Result<String, AppError> {
    Err(AppError::conflict(
        "TABLE_SCOPE_UNSUPPORTED",
        None,
        format!(
            "Tabel '{table}' memakai kolom tenant klasik; ubah lewat endpoint modulnya, bukan jalur generik."
        ),
    ))
}

/// Ubah galat DB menjadi pesan lapangan yang bisa ditampilkan UI.
fn map_db_error(error: &sqlx::Error, values: &Map<String, Value>) -> AppError {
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

/// Tabel yang didukung jalur generik (dipakai uji dan dokumentasi).
pub fn supported_tables() -> Vec<(&'static str, &'static str)> {
    UPDATABLE_TABLES.to_vec()
}

/// Peta modul -> tabel, untuk memeriksa duplikasi saat startup.
pub fn by_module() -> BTreeMap<&'static str, Vec<&'static str>> {
    let mut out: BTreeMap<&'static str, Vec<&'static str>> = BTreeMap::new();
    for (module, table) in UPDATABLE_TABLES {
        out.entry(module).or_default().push(table);
    }
    out
}

/// Kunci kebijakan approval untuk satu tabel generik (`modul/tabel`), sama dengan
/// `feature_key` yang dipakai seed (`students/mod_students`).
pub fn feature_key(module: &str, table: &str) -> String {
    format!("{module}/{table}")
}

/// Tahan perubahan sebagai permintaan approval bila kebijakan menuntutnya.
///
/// Mengembalikan `Some(202)` saat perubahan ditahan; `None` berarti pemanggil harus
/// menjalankannya langsung. Permintaan ditulis di `mod_approval_requests` (tabel
/// `approvals`) dan event pembuatannya diantrekan ke outbox agar modul approval tahu
/// ada permintaan baru. Payload asli disimpan di kolom `payload` untuk diterapkan
/// setelah keputusan final.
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

    let request_id = Uuid::now_v7();
    let stage = action.to_string();
    // Kategori default modul dibutuhkan agar alur langkah berjalan seperti jalur
    // `POST /approvals`; tanpa kategori, satu langkah dengan peran kebijakan.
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
        // Perubahan yang sama masih menunggu keputusan: jangan buat antrean ganda.
        sqlx::Error::Database(db) if db.code().as_deref() == Some("23505") => AppError::conflict(
            "APPROVAL_ALREADY_PENDING",
            None,
            "Perubahan ini sudah diajukan dan menunggu persetujuan.",
        ),
        _ => AppError::from(error),
    })?;
    // Penyetuju tahap pertama menerima notifikasi, sama seperti jalur
    // `POST /approvals`. Tanpa ini perubahan CRUD yang ditahan tidak pernah
    // memberi tahu siapa pun bahwa ada permintaan menunggu.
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
    // Tidak ada event outbox: payload tersimpan di baris permintaan dan diterapkan
    // langsung oleh `mod_approvals` saat keputusan final (bukan oleh worker modul).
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

/// Terapkan perubahan yang sebelumnya ditahan (`202`) setelah permintaan disetujui.
///
/// Dipanggil modul `approvals` dengan konteks tenant pelaku aslinya. Hanya
/// `create`/`edit`/`delete` yang diterima; allowlist kolom tetap berlaku.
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
        // POST: `$1` id, `$2` scope_type, `$3` scope_id, lalu nilai isian dari `$4`.
        // Urutan ini harus sama dengan `values` agar kolom tidak tertukar.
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
        // K-53 P2-2: tabel uang/status/nomor yang juga di-UPDATE handler modul tidak
        // boleh punya jalur tulis generik kedua (saldo, tagihan, stok, nomor dokumen).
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
        // K-53 P2-2: kolom uang/kuota/saldo tanpa akhiran `_minor` ikut ditolak.
        let removed = [
            ("lib_circulations", "fine_amount"),
            ("lppm_grants", "budget"),
            ("lppm_campus_activities", "budget"),
            ("mod_inventory_stock", "quantity"),
            ("mod_time_off_balances", "quota_days"),
            ("mod_time_off_balances", "used_days"),
            ("pt_krs_entries", "total_sks"),
            ("pt_mbkm_rpl_conversions", "sks"),
            ("qa_spme_accreditations", "score"),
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
        // Baris anak/transaksi (ledger, pembayaran, jawaban ujian) hanya boleh dibaca lewat
        // jalur generik; menulis di sana harus ditolak sebelum menyentuh database.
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
        for (_, table) in UPDATABLE_TABLES {
            for column in writable_columns(table).unwrap() {
                assert!(
                    !column.ends_with("_minor"),
                    "{table}.{column} tidak boleh diubah lewat PATCH generik"
                );
                assert_ne!(*column, "status", "{table}.status harus lewat aksi");
            }
        }
    }
}
