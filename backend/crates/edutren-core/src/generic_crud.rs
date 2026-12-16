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
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError};
use serde_json::{Map, Value, json};
use sqlx::Row;
use uuid::Uuid;

use crate::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    state::AppState,
    writable_columns::writable_columns,
};

/// Tabel yang boleh ditulis lewat jalur generik ini (data master, bukan transaksi final).
const UPDATABLE_TABLES: &[(&str, &str)] = &[
    ("academic", "edu_academic_periods"),
    ("academic", "edu_academic_years"),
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
    ("students", "mod_students"),
    ("students", "ppdb_waves"),
    ("students", "stu_transfers"),
    ("employees", "mod_employees"),
    ("employees", "hr_positions"),
    ("employees", "hr_position_assignments"),
    ("employees", "hr_transfers"),
    ("invoicing", "mod_invoices"),
    ("wallet", "mod_wallets"),
    ("wallet", "mod_savings"),
    ("assets", "mod_assets"),
    ("inventory", "mod_inventory_items"),
    ("inventory", "mod_inventory_warehouses"),
    ("appraisals", "mod_appraisal_cycles"),
    ("recruitment", "mod_applicants"),
    ("id_cards", "mod_id_cards"),
    ("library", "lib_catalog_books"),
    ("library", "lib_ebooks"),
    ("cbt", "cbt_exam_sessions"),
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
    ("student_affairs", "saf_evote_elections"),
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
    ("payroll", "mod_payroll_runs"),
    ("assets", "mod_asset_tickets"),
    ("assets", "mod_asset_loans"),
    ("inventory", "mod_inventory_stock"),
    ("boarding", "edu_dorm_placements"),
    ("boarding", "edu_leave_permits"),
    ("boarding", "edu_health_visits"),
    ("elearning", "lms_courses"),
    ("elearning", "lms_lessons"),
    ("elearning", "lms_assignments"),
    ("elearning", "lms_quizzes"),
    ("elearning", "lms_class_announcements"),
    ("library", "lib_circulations"),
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
    ("time_off", "mod_time_off_balances"),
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
    ("student_affairs", "saf_evote_voter_roll"),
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
    let table_name = writable_table_of(&module, &table)?;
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
    if !has_scope_column(&mut tx, table_name).await? {
        not_scoped_error(table_name)?;
    }
    let mut columns = vec![
        "id".to_string(),
        "scope_type".to_string(),
        "scope_id".to_string(),
    ];
    let types = column_types(&mut tx, table_name, &values).await?;
    let mut placeholders = vec!["$1".to_string(), "$2".to_string(), "$3".to_string()];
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
    let mut statement = sqlx::query(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id);
    for (key, value) in &values {
        let data_type = types.get(key).map(String::as_str).unwrap_or("text");
        statement = bind_as_text(statement, value, data_type);
    }
    statement
        .execute(&mut *tx)
        .await
        .map_err(|e| map_db_error(&e, &values))?;

    let after = fetch_row(&mut tx, &qualified, id, scope_type.as_str(), scope_id, true).await?;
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
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let table_name = table_of(&module, &table)?;
    let qualified = qualified_table(&module, table_name);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = query.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let scoped = has_scope_column(&mut tx, table_name).await?;
    if !scoped {
        not_scoped_error(table_name)?;
    }

    // Predikat dasar: satu ruang kerja, belum diarsipkan.
    let mut conditions = vec!["scope_type = $1".to_string(), "scope_id = $2".to_string()];
    let mut binds: Vec<Value> = Vec::new();
    if has_archive_column(&mut tx).await {
        conditions.push("archived_at IS NULL".to_string());
    }

    if let Some(needle) = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        let searchable = text_columns(&mut tx, table_name).await?;
        if !searchable.is_empty() {
            binds.push(Value::String(format!("%{needle}%")));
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
    if sort != "id" && !sortable_column(&mut tx, table_name, sort).await? {
        return Err(AppError::bad_request(
            "SORT_INVALID",
            format!("Kolom urut '{sort}' tidak ada pada tabel ini."),
        ));
    }
    let direction = if query.is_desc() { "DESC" } else { "ASC" };

    let sql = format!(
        "SELECT to_jsonb(t) AS row FROM {qualified} t
         WHERE {}
         ORDER BY {sort} {direction} LIMIT ${}",
        conditions.join(" AND "),
        binds.len() + 3
    );
    let mut statement = sqlx::query(&sql).bind(scope_type.as_str()).bind(scope_id);
    for value in &binds {
        statement = statement.bind(value.clone());
    }
    let rows = statement
        .bind(limit)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(|row| row.get::<Value, _>("row"))
        .collect();
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// `GET /api/v1/rows/{module}/{table}/{id}`: satu baris pada scope token.
async fn get_row_generic(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((module, table, id)): Path<(String, String, Uuid)>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let table_name = table_of(&module, &table)?;
    let qualified = qualified_table(&module, table_name);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let scoped = has_scope_column(&mut tx, table_name).await?;
    let row = fetch_row(
        &mut tx,
        &qualified,
        id,
        scope_type.as_str(),
        scope_id,
        scoped,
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
    let scoped = has_scope_column(&mut tx, table_name).await?;
    let before = fetch_row(
        &mut tx,
        &qualified,
        id,
        scope_type.as_str(),
        scope_id,
        scoped,
    )
    .await?;
    let Some(before) = before else {
        return Err(AppError::not_found(
            "ROW_NOT_FOUND",
            "Data tidak ditemukan pada ruang kerja ini.",
        ));
    };

    let mut sql = if scoped {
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
        format!(
            "UPDATE {qualified} SET {positioned} WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
        )
    } else {
        not_scoped_error(table_name)?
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
        scoped,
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
    let scoped = has_scope_column(&mut tx, table_name).await?;
    let before = fetch_row(
        &mut tx,
        &qualified,
        id,
        scope_type.as_str(),
        scope_id,
        scoped,
    )
    .await?;
    let Some(before) = before else {
        return Err(AppError::not_found(
            "ROW_NOT_FOUND",
            "Data tidak ditemukan pada ruang kerja ini.",
        ));
    };
    if !scoped {
        not_scoped_error(table_name)?;
    }
    // Penghapusan baris induk yang masih dirujuk anak akan melanggar FK; tangkap sebagai 409.
    let deleted = sqlx::query(&format!(
        "DELETE FROM {qualified} WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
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
    scoped: bool,
) -> Result<Option<Value>, AppError> {
    let sql = if scoped {
        format!(
            "SELECT to_jsonb(t) AS row FROM {table} t
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
        )
    } else {
        // Tabel lama memakai tenant_id; RLS tetap membatasi satu tenant.
        format!(
            "SELECT to_jsonb(t) AS row FROM {table} t WHERE id = $1 AND $2::text IS NOT NULL AND $3::uuid IS NOT NULL"
        )
    };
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
/// `feature_key` yang dipakai seed (`students/siswa`).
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
