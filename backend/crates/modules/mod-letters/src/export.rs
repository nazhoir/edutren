//! Letter export (PDF & DOCX), version history (revisions/restore),
//! lifecycle status transitions, revise/duplicate, and draft deletion.

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{StatusCode, header},
    response::Response,
    routing::{delete, get, post},
};
use base64::Engine;
use edutren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{
        Permission, require_any_permission, require_permission, require_read_permission,
    },
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, DocumentPdfQrEngine, DocxImage,
    DocxLetterSpec, DocxSigner, LetterPdfQrConfig, LetterPdfSigner, LetterPdfSpec,
    PdfLetterheadImage, build_letter_docx, decode_png_to_pdf_rgb, pdf_qr::body_text_lines,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

use crate::{LetterRow, fetch_letter};

#[derive(Debug, Serialize, FromRow)]
pub struct RevisionRow {
    pub id: Uuid,
    pub letter_id: Uuid,
    pub version_no: i32,
    pub status: String,
    pub title: String,
    pub body: String,
    pub design_json: Value,
    pub signers_json: Value,
    pub qr_config_json: Value,
    pub change_note: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
pub struct StatusTransitionRequest {
    pub status: String,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ReviseRequest {
    #[serde(default)]
    pub letter_number: Option<String>,
    #[serde(default)]
    pub change_note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BulkGenerateRequest {
    pub template_id: Uuid,
    #[serde(default)]
    pub unit_code: Option<String>,
    #[serde(default)]
    pub letter_date: Option<chrono::NaiveDate>,
    pub recipients: Vec<BulkRecipientItem>,
}

#[derive(Debug, Deserialize)]
pub struct BulkRecipientItem {
    pub name: String,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub subject: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/bulk-generate", post(bulk_generate))
        .route("/export", get(export_register_csv))
        .route("/{id}/pdf", get(download_pdf))
        .route("/{id}/docx", get(download_docx))
        .route("/{id}/revisions", get(list_revisions))
        .route("/{id}/revisions/{rev_id}/restore", post(restore_revision))
        .route("/{id}/status", post(transition_status))
        .route("/{id}/revise", post(revise_letter))
        .route("/{id}/duplicate", post(duplicate_letter))
        .route("/{id}", delete(delete_draft))
}

fn decode_docx_image(data_url: Option<&str>, width_mm: f64, height_mm: f64) -> Option<DocxImage> {
    let raw = data_url?.trim();
    let (head, payload) = raw.split_once(";base64,")?;
    let ext = match head.strip_prefix("data:")? {
        "image/png" => "png",
        "image/jpeg" => "jpeg",
        _ => return None,
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload.trim())
        .ok()?;
    Some(DocxImage {
        bytes,
        ext: ext.to_string(),
        width_mm,
        height_mm,
    })
}

fn decode_pdf_letterhead_image(data_url: Option<&str>) -> Option<PdfLetterheadImage> {
    let raw = data_url?.trim();
    let (head, payload) = raw.split_once(";base64,")?;
    let mime = head.strip_prefix("data:")?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload.trim())
        .ok()?;
    match mime {
        "image/jpeg" | "image/jpg" => Some(PdfLetterheadImage::Jpeg { bytes }),
        "image/png" => decode_png_to_pdf_rgb(&bytes),
        _ => None,
    }
}

fn csv_cell(raw: &str) -> String {
    let safe = if raw.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{raw}")
    } else {
        raw.to_string()
    };
    format!("\"{}\"", safe.replace('"', "\"\""))
}

/// Bulk mail merge: creates numbered draft letters from one template × recipient list.
async fn bulk_generate(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<BulkGenerateRequest>,
) -> Result<Json<ApiResponse<Vec<LetterRow>>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    if req.recipients.is_empty() || req.recipients.len() > 200 {
        return Err(AppError::bad_request(
            "BULK_RECIPIENTS_INVALID",
            "Kirim 1 sampai 200 penerima untuk surat massal.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let tpl = sqlx::query_as::<_, crate::workflows::TemplateRow>(
        "SELECT id, name, category, description, classification_code, body, signer_role,
                requestable, requires_approval, status, is_favorite, is_default, access_role,
                letterhead_id, number_kind,
                COALESCE(design_json, '{}'::jsonb) AS design_json,
                COALESCE(signers_json, '[]'::jsonb) AS signers_json,
                COALESCE(qr_config_json, '{}'::jsonb) AS qr_config_json,
                header_text, footer_text
         FROM m_letters.ltr_templates
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.template_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "LETTER_TEMPLATE_NOT_FOUND",
            "Templat surat tidak ditemukan.",
        )
    })?;

    let mut ids = Vec::with_capacity(req.recipients.len());
    for rec in &req.recipients {
        let name = rec.name.trim();
        if name.is_empty() {
            continue;
        }
        let ctx = edutren_shared::PatternContext {
            classification: Some(&tpl.classification_code),
            unit_code: req.unit_code.as_deref(),
            ..Default::default()
        };
        let num = edutren_shared::numbering::next_number_with_kind(
            &mut tx,
            scope_id,
            auth.foundation_id,
            "LETTER",
            tpl.number_kind.as_deref().or(Some(&tpl.category)),
            &ctx,
        )
        .await?;
        let id = Uuid::now_v7();
        let token = mod_sign::generate_verification_token();
        let title = rec
            .subject
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&tpl.name);
        let body = tpl
            .body
            .replace("{{nama_penerima}}", name)
            .replace("{nama_penerima}", name)
            .replace("{{jabatan_penerima}}", rec.role.as_deref().unwrap_or(""))
            .replace("{jabatan_penerima}", rec.role.as_deref().unwrap_or(""))
            .replace("{{alamat_penerima}}", rec.address.as_deref().unwrap_or(""))
            .replace("{alamat_penerima}", rec.address.as_deref().unwrap_or(""))
            .replace("{{nomor_surat}}", &num)
            .replace("{nomor_surat}", &num);
        sqlx::query(
            "INSERT INTO m_letters.mod_letters
                (id, scope_type, scope_id, letter_number, title, body, created_by, status,
                 template_id, recipient, recipient_role, recipient_address, classification_code,
                 letter_date, letterhead_id, design_json, signers_json, qr_config_json,
                 header_text, footer_text, number_manual, verification_token, version_no)
             VALUES ($1, $2, $3, $4, $5, $6, $7, 'DRAFT',
                     $8, $9, $10, $11, $12,
                     $13, $14, $15, $16, $17,
                     $18, $19, FALSE, $20, 1)",
        )
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(&num)
        .bind(title)
        .bind(&body)
        .bind(auth.user_id)
        .bind(tpl.id)
        .bind(name)
        .bind(rec.role.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .bind(
            rec.address
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        )
        .bind(&tpl.classification_code)
        .bind(req.letter_date)
        .bind(tpl.letterhead_id)
        .bind(&tpl.design_json)
        .bind(&tpl.signers_json)
        .bind(&tpl.qr_config_json)
        .bind(&tpl.header_text)
        .bind(&tpl.footer_text)
        .bind(&token)
        .execute(&mut *tx)
        .await?;
        ids.push(id);
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_letters",
            entity_id: tpl.id,
            action: "LETTER_BULK_GENERATED",
            before_state: None,
            after_state: Some(serde_json::json!({ "count": ids.len() })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    let sql = format!(
        "SELECT {} FROM m_letters.mod_letters
         WHERE scope_type = $1 AND scope_id = $2 AND id = ANY($3)
         ORDER BY created_at DESC",
        crate::LETTER_COLUMNS
    );
    let rows = sqlx::query_as::<_, LetterRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(&ids)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// Exports the outgoing letter register as CSV (neutralizes spreadsheet formula injection).
async fn export_register_csv(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    require_read_permission(&auth, &[Permission::HrRead, Permission::LetterProcess])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {} FROM m_letters.mod_letters
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY created_at DESC LIMIT 2000",
        crate::LETTER_COLUMNS
    );
    let rows = sqlx::query_as::<_, LetterRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(&state.pool)
        .await?;
    let mut csv =
        String::from("Nomor Surat,Perihal,Klasifikasi,Penerima,Tanggal,Status,Versi,Signed\n");
    for r in rows {
        let dt = r
            .letter_date
            .map(|d| d.to_string())
            .unwrap_or_else(|| edutren_core::input::day_of(r.created_at).to_string());
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{}\n",
            csv_cell(&r.letter_number),
            csv_cell(&r.title),
            csv_cell(r.classification_code.as_deref().unwrap_or("")),
            csv_cell(r.recipient.as_deref().unwrap_or("")),
            csv_cell(&dt),
            csv_cell(&r.status),
            r.version_no,
            if r.sign_document_id.is_some() {
                "Ya"
            } else {
                "Tidak"
            },
        ));
    }
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
        .header(
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"register-surat-keluar.csv\"",
        )
        .body(Body::from(csv))
        .expect("CSV response valid"))
}

fn paper_mm(design: &Value) -> (f64, f64) {
    let paper = design
        .get("paper")
        .and_then(Value::as_str)
        .unwrap_or("A4")
        .to_ascii_uppercase();
    let (mut w, mut h) = match paper.as_str() {
        "F4" => (215.0, 330.0),
        "LETTER" => (215.9, 279.4),
        "LEGAL" => (215.9, 355.6),
        "A5" => (148.0, 210.0),
        "CUSTOM" => (
            design
                .get("custom_width_mm")
                .and_then(Value::as_f64)
                .unwrap_or(210.0),
            design
                .get("custom_height_mm")
                .and_then(Value::as_f64)
                .unwrap_or(297.0),
        ),
        _ => (210.0, 297.0),
    };
    if design.get("orientation").and_then(Value::as_str) == Some("landscape") && w < h {
        std::mem::swap(&mut w, &mut h);
    }
    (w, h)
}

fn margins_mm(design: &Value) -> (f64, f64, f64, f64) {
    let m = design.get("margin_mm");
    let get = |k: &str, def: f64| {
        m.and_then(|o| o.get(k))
            .and_then(Value::as_f64)
            .unwrap_or(def)
    };
    (
        get("top", 20.0),
        get("right", 20.0),
        get("bottom", 20.0),
        get("left", 25.0),
    )
}

fn substitute_vars(input: &str, letter: &LetterRow, org_name: &str, first_signer: &str) -> String {
    let date_str = edutren_core::billing::long_date(
        letter
            .letter_date
            .unwrap_or_else(|| edutren_core::input::day_of(letter.created_at)),
    );
    let pairs = [
        ("nama_penerima", letter.recipient.as_deref().unwrap_or("")),
        (
            "jabatan_penerima",
            letter.recipient_role.as_deref().unwrap_or(""),
        ),
        (
            "alamat_penerima",
            letter.recipient_address.as_deref().unwrap_or(""),
        ),
        ("tanggal_surat", date_str.as_str()),
        ("nomor_surat", letter.letter_number.as_str()),
        ("perihal", letter.title.as_str()),
        ("lampiran", letter.attachment.as_deref().unwrap_or("-")),
        (
            "kode_surat",
            letter.classification_code.as_deref().unwrap_or(""),
        ),
        ("nama_organisasi", org_name),
        ("nama_penandatangan", first_signer),
    ];
    let mut out = input.to_string();
    for (k, v) in pairs {
        out = out.replace(&format!("{{{{{k}}}}}"), v);
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

fn extract_signers(signers_json: &Value) -> Vec<LetterPdfSigner> {
    let Some(list) = signers_json.as_array() else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|item| {
            let full_name = item.get("full_name").and_then(Value::as_str)?.trim();
            let role_title = item
                .get("role_title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if full_name.is_empty() && role_title.is_empty() {
                return None;
            }
            Some(LetterPdfSigner {
                opening_phrase: item
                    .get("opening_phrase")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                role_title: role_title.to_string(),
                full_name: full_name.to_string(),
                identity_label: item
                    .get("identity_label")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                identity_number: item
                    .get("identity_number")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                rank_title: item
                    .get("rank_title")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                extra_info: item
                    .get("extra_info")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                align: item
                    .get("align")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            })
        })
        .collect()
}

fn extract_qr_config(qr_json: &Value) -> LetterPdfQrConfig {
    let mut cfg = LetterPdfQrConfig::default();
    if let Some(show) = qr_json.get("show").and_then(Value::as_bool) {
        cfg.show = show;
    }
    if let Some(size) = qr_json.get("size_mm").and_then(Value::as_f64) {
        cfg.size_mm = size;
    }
    if let Some(pos) = qr_json.get("position").and_then(Value::as_str) {
        cfg.position = pos.to_string();
    }
    if let Some(free) = qr_json.get("free_position").and_then(Value::as_bool) {
        cfg.free_position = free;
    }
    if let Some(x) = qr_json.get("x_mm").and_then(Value::as_f64) {
        cfg.x_mm = Some(x);
    }
    if let Some(y) = qr_json.get("y_mm").and_then(Value::as_f64) {
        cfg.y_mm = Some(y);
    }
    if let Some(ec) = qr_json.get("error_correction").and_then(Value::as_str) {
        cfg.error_correction = ec.to_string();
    }
    if let Some(color) = qr_json.get("color").and_then(Value::as_str) {
        cfg.color = color.to_string();
    }
    if let Some(label) = qr_json.get("label").and_then(Value::as_str) {
        cfg.label = Some(label.to_string());
    }
    cfg
}

async fn load_workspace_name(state: &AppState, scope_type: &str, scope_id: Uuid) -> String {
    let sql = if scope_type == "FOUNDATION" {
        "SELECT name FROM core_foundations WHERE id = $1"
    } else {
        "SELECT name FROM core_institutions WHERE id = $1"
    };
    sqlx::query_scalar::<_, String>(sql)
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await
        .ok()
        .flatten()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Edutren".to_string())
}

async fn load_letterhead_config(
    state: &AppState,
    scope_type: &str,
    scope_id: Uuid,
    letterhead_id: Option<Uuid>,
    show_letterhead: bool,
    workspace_name: &str,
) -> Option<Value> {
    if !show_letterhead {
        return None;
    }
    if let Some(id) = letterhead_id
        && let Ok(Some(cfg)) = sqlx::query_scalar::<_, Value>(
            "SELECT config_json FROM m_letters.ltr_letterheads
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await
    {
        return Some(cfg);
    }
    if let Ok(Some(cfg)) = sqlx::query_scalar::<_, Value>(
        "SELECT config_json FROM m_letters.ltr_letterheads
         WHERE scope_type = $1 AND scope_id = $2 AND is_default = TRUE
         LIMIT 1",
    )
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await
    {
        return Some(cfg);
    }
    // Fall back to the workspace print profile configured under /print-settings so
    // PDF/DOCX exports match the web preview even when no ltr_letterheads row exists.
    if let Ok(Some(profile)) = sqlx::query_scalar::<_, Value>(
        "SELECT value FROM core_settings
         WHERE scope_type = $1 AND scope_id = $2 AND setting_key = 'print_profile'",
    )
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await
        && let Some(lh) = profile.get("letterhead").cloned()
    {
        if lh.get("enabled").and_then(Value::as_bool) == Some(false) {
            return None;
        }
        return Some(lh);
    }
    // Match defaultProfile(workspace_name) in the web preview.
    if !workspace_name.trim().is_empty() && workspace_name != "Edutren" {
        return Some(serde_json::json!({
            "enabled": true,
            "mode": "manual",
            "align": "center",
            "rule": "double",
            "lines": [
                { "text": workspace_name.to_uppercase(), "size": "lg", "bold": true }
            ]
        }));
    }
    None
}

fn extract_letterhead_lines(cfg: Option<&Value>) -> Vec<(String, f64, bool)> {
    let Some(lines) = cfg.and_then(|c| c.get("lines")).and_then(Value::as_array) else {
        return Vec::new();
    };
    lines
        .iter()
        .filter_map(|item| {
            let text = item.get("text").and_then(Value::as_str)?.trim();
            if text.is_empty() {
                return None;
            }
            let size = match item.get("size").and_then(Value::as_str) {
                Some("xl") => 16.0,
                Some("lg") => 14.0,
                Some("sm") => 9.0,
                _ => 11.0,
            };
            let bold = item.get("bold").and_then(Value::as_bool).unwrap_or(false);
            Some((text.to_string(), size, bold))
        })
        .collect()
}

pub fn body_lines_with_breaks(raw_html: &str, max_chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    for (idx, chunk) in raw_html
        .split("[PAGE_BREAK]")
        .flat_map(|s| s.split("<!--pagebreak-->"))
        .enumerate()
    {
        if idx > 0 {
            out.push("[PAGE_BREAK]".to_string());
        }
        out.extend(body_text_lines(chunk, max_chars, 600));
    }
    out
}

pub fn public_app_url() -> String {
    std::env::var("PUBLIC_APP_URL")
        .unwrap_or_else(|_| "http://localhost:5173".to_string())
        .trim_end_matches('/')
        .to_string()
}

pub async fn build_pdf_for_letter(
    state: &AppState,
    scope_type: &str,
    scope_id: Uuid,
    letter: &LetterRow,
    verification_url: &str,
    sha256_hex: Option<&str>,
) -> Result<(Vec<u8>, Vec<String>, String), AppError> {
    let show_letterhead = letter
        .design_json
        .get("show_letterhead")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let workspace_name = load_workspace_name(state, scope_type, scope_id).await;
    let lh_cfg = load_letterhead_config(
        state,
        scope_type,
        scope_id,
        letter.letterhead_id,
        show_letterhead,
        &workspace_name,
    )
    .await;
    let lh_lines = extract_letterhead_lines(lh_cfg.as_ref());
    let org_name = lh_lines
        .first()
        .map(|(t, _, _)| t.clone())
        .unwrap_or_else(|| workspace_name.clone());
    let signers = extract_signers(&letter.signers_json);
    let signer_names: Vec<String> = signers.iter().map(|s| s.full_name.clone()).collect();
    let first_signer = signer_names.first().map(String::as_str).unwrap_or("");

    let (width_mm, height_mm) = paper_mm(&letter.design_json);
    let (margin_top_mm, margin_right_mm, margin_bottom_mm, margin_left_mm) =
        margins_mm(&letter.design_json);
    let font_size_pt = letter
        .design_json
        .get("font_size_pt")
        .and_then(Value::as_f64)
        .unwrap_or(11.0);
    let line_height = letter
        .design_json
        .get("line_height")
        .and_then(Value::as_f64)
        .unwrap_or(1.45);
    let place = letter
        .design_json
        .get("place")
        .and_then(Value::as_str)
        .map(str::to_string);
    let signer_layout = letter
        .design_json
        .get("signer_layout")
        .and_then(Value::as_str)
        .unwrap_or("side_by_side")
        .to_string();
    let show_page_numbers = letter
        .design_json
        .get("show_page_numbers")
        .and_then(Value::as_bool)
        .unwrap_or(true);

    let resolved_body = substitute_vars(&letter.body, letter, &org_name, first_signer);
    let content_w_pt = (width_mm - margin_left_mm - margin_right_mm).max(80.0) * 2.834645669;
    let max_chars =
        ((content_w_pt / (font_size_pt.clamp(7.0, 18.0) * 0.50)).floor() as usize).max(24);
    let body_lines = body_lines_with_breaks(&resolved_body, max_chars);
    let letter_date = edutren_core::billing::long_date(
        letter
            .letter_date
            .unwrap_or_else(|| edutren_core::input::day_of(letter.created_at)),
    );

    let lh_align = lh_cfg
        .as_ref()
        .and_then(|c| c.get("align"))
        .and_then(Value::as_str)
        .unwrap_or("center")
        .to_string();
    let lh_color = lh_cfg
        .as_ref()
        .and_then(|c| c.get("text_color"))
        .and_then(Value::as_str)
        .unwrap_or("#000000")
        .to_string();
    let rule_style = lh_cfg
        .as_ref()
        .and_then(|c| c.get("rule"))
        .and_then(Value::as_str)
        .unwrap_or("double")
        .to_string();
    let rule_thickness_mm = lh_cfg
        .as_ref()
        .and_then(|c| c.get("rule_thickness_mm"))
        .and_then(Value::as_f64)
        .unwrap_or(0.6);
    let rule_color = lh_cfg
        .as_ref()
        .and_then(|c| c.get("rule_color"))
        .and_then(Value::as_str)
        .unwrap_or("#000000")
        .to_string();

    let font_family = letter
        .design_json
        .get("font_family")
        .and_then(Value::as_str)
        .unwrap_or("times_new_roman")
        .to_string();
    let letterhead_is_banner = lh_cfg.as_ref().is_some_and(|c| {
        matches!(
            c.get("mode").and_then(Value::as_str),
            Some("image" | "IMAGE")
        ) && c
            .get("header_image")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
    });
    let letterhead_width_mm = lh_cfg
        .as_ref()
        .and_then(|c| c.get("header_width_mm"))
        .and_then(Value::as_f64);
    let letterhead_height_mm = lh_cfg
        .as_ref()
        .and_then(|c| c.get("header_height_mm"))
        .and_then(Value::as_f64);
    let letterhead_image = lh_cfg.as_ref().and_then(|c| {
        if letterhead_is_banner {
            decode_pdf_letterhead_image(c.get("header_image").and_then(Value::as_str))
        } else {
            decode_pdf_letterhead_image(c.get("logo").and_then(Value::as_str)).or_else(|| {
                decode_pdf_letterhead_image(c.get("header_image").and_then(Value::as_str))
            })
        }
    });

    let spec = LetterPdfSpec {
        width_mm,
        height_mm,
        margin_top_mm,
        margin_right_mm,
        margin_bottom_mm,
        margin_left_mm,
        font_family,
        font_size_pt,
        line_height,
        letterhead_image,
        letterhead_is_banner,
        letterhead_width_mm,
        letterhead_height_mm,
        letterhead_lines: lh_lines,
        letterhead_align: lh_align,
        letterhead_color: lh_color,
        rule_style,
        rule_thickness_mm,
        rule_color,
        header_text: letter
            .header_text
            .as_deref()
            .map(|h| substitute_vars(h, letter, &org_name, first_signer)),
        footer_text: letter
            .footer_text
            .as_deref()
            .map(|f| substitute_vars(f, letter, &org_name, first_signer)),
        show_page_numbers,
        place,
        letter_date,
        letter_number: letter.letter_number.clone(),
        attachment: letter.attachment.clone(),
        subject: letter.title.clone(),
        recipient: letter.recipient.clone(),
        recipient_role: letter.recipient_role.clone(),
        recipient_address: letter.recipient_address.clone(),
        body_lines,
        signers,
        signer_layout,
        qr: extract_qr_config(&letter.qr_config_json),
        sha256_hex: sha256_hex.map(str::to_string),
        verification_url: Some(verification_url.to_string()),
    };
    let bytes = DocumentPdfQrEngine::build_letter_pdf(&spec)?;
    Ok((bytes, signer_names, org_name))
}

fn safe_filename(raw: &str, ext: &str) -> String {
    let clean: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = clean.trim_matches('-');
    let stem = if trimmed.is_empty() { "surat" } else { trimmed };
    format!("{stem}.{ext}")
}

async fn download_pdf(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    require_read_permission(&auth, &[Permission::HrRead, Permission::LetterProcess])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let letter = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    // When already signed & sealed, serve the exact immutable PDF bytes from mod-sign
    // so the downloaded PDF always matches the public QR verification hash.
    let pdf = if let Some(sign_doc_id) = letter.sign_document_id {
        mod_sign::sealed_pdf_bytes(&state, scope_type.as_str(), scope_id, sign_doc_id).await?
    } else {
        let token = letter
            .verification_token
            .clone()
            .unwrap_or_else(mod_sign::generate_verification_token);
        let url = mod_sign::token_verification_url(&public_app_url(), &token);
        let hash = DocumentPdfQrEngine::sha256_hex(letter.body.as_bytes());
        build_pdf_for_letter(
            &state,
            scope_type.as_str(),
            scope_id,
            &letter,
            &url,
            Some(&hash),
        )
        .await?
        .0
    };
    let filename = safe_filename(&letter.letter_number, "pdf");
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/pdf")
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{filename}\""),
        )
        .body(Body::from(pdf))
        .expect("PDF response is valid"))
}

async fn download_docx(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    require_read_permission(&auth, &[Permission::HrRead, Permission::LetterProcess])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let letter = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    if letter.sign_document_id.is_some()
        || matches!(letter.status.as_str(), "SIGNED" | "PUBLISHED" | "REVOKED")
    {
        return Err(AppError::conflict(
            "LETTER_DOCX_LOCKED_AFTER_SIGN",
            None,
            "Surat yang sudah diajukan atau ditandatangani tidak dapat diunduh sebagai DOCX. Unduh sebagai PDF.",
        ));
    }
    let show_letterhead = letter
        .design_json
        .get("show_letterhead")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let workspace_name = load_workspace_name(&state, scope_type.as_str(), scope_id).await;
    let lh_cfg = load_letterhead_config(
        &state,
        scope_type.as_str(),
        scope_id,
        letter.letterhead_id,
        show_letterhead,
        &workspace_name,
    )
    .await;
    let lh_lines: Vec<String> = extract_letterhead_lines(lh_cfg.as_ref())
        .into_iter()
        .map(|(t, _, _)| t)
        .collect();
    let org_name = lh_lines
        .first()
        .cloned()
        .unwrap_or_else(|| workspace_name.clone());
    let raw_signers = letter.signers_json.as_array();
    let signers: Vec<DocxSigner> = extract_signers(&letter.signers_json)
        .into_iter()
        .enumerate()
        .map(|(idx, s)| {
            let raw = raw_signers.and_then(|arr| arr.get(idx));
            let sig_h = raw
                .and_then(|v| v.get("signature_height_mm"))
                .and_then(Value::as_f64)
                .unwrap_or(18.0);
            let stp_sz = raw
                .and_then(|v| v.get("stamp_size_mm"))
                .and_then(Value::as_f64)
                .unwrap_or(22.0);
            DocxSigner {
                opening_phrase: s.opening_phrase,
                role_title: s.role_title,
                full_name: s.full_name,
                identity_label: s.identity_label,
                identity_number: s.identity_number,
                rank_title: s.rank_title,
                extra_info: s.extra_info,
                signature_image: decode_docx_image(
                    raw.and_then(|v| v.get("signature_url"))
                        .and_then(Value::as_str),
                    sig_h * 2.1,
                    sig_h,
                ),
                stamp_image: decode_docx_image(
                    raw.and_then(|v| v.get("stamp_url")).and_then(Value::as_str),
                    stp_sz,
                    stp_sz,
                ),
            }
        })
        .collect();
    let first_signer = signers.first().map(|s| s.full_name.as_str()).unwrap_or("");
    let (width_mm, height_mm) = paper_mm(&letter.design_json);
    let (margin_top_mm, margin_right_mm, margin_bottom_mm, margin_left_mm) =
        margins_mm(&letter.design_json);
    let font_family = match letter
        .design_json
        .get("font_family")
        .and_then(Value::as_str)
    {
        Some("arial") => "Arial",
        Some("cambria") => "Cambria",
        Some("bookman_old_style") => "Bookman Old Style",
        Some("plus_jakarta_sans") => "Plus Jakarta Sans",
        _ => "Times New Roman",
    }
    .to_string();
    let font_size_pt = letter
        .design_json
        .get("font_size_pt")
        .and_then(Value::as_f64)
        .unwrap_or(11.0);
    let resolved_body = substitute_vars(&letter.body, &letter, &org_name, first_signer);
    let body_paragraphs = body_lines_with_breaks(&resolved_body, 1000);
    let letter_date = edutren_core::billing::long_date(
        letter
            .letter_date
            .unwrap_or_else(|| edutren_core::input::day_of(letter.created_at)),
    );
    let qr_cfg = extract_qr_config(&letter.qr_config_json);
    let verification_url = qr_cfg.show.then(|| {
        let token = letter
            .verification_token
            .clone()
            .unwrap_or_else(mod_sign::generate_verification_token);
        mod_sign::token_verification_url(&public_app_url(), &token)
    });
    let show_page_numbers = letter
        .design_json
        .get("show_page_numbers")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let letterhead_logo = lh_cfg.as_ref().and_then(|c| {
        let sz = c
            .get("logo_size_mm")
            .and_then(Value::as_f64)
            .unwrap_or(20.0);
        decode_docx_image(c.get("logo").and_then(Value::as_str), sz, sz)
    });
    let letterhead_banner = lh_cfg.as_ref().and_then(|c| {
        if c.get("mode").and_then(Value::as_str) != Some("image")
            && c.get("mode").and_then(Value::as_str) != Some("IMAGE")
        {
            return None;
        }
        let h = c
            .get("header_height_mm")
            .and_then(Value::as_f64)
            .unwrap_or(28.0);
        let w = c
            .get("header_width_mm")
            .and_then(Value::as_f64)
            .unwrap_or((width_mm - margin_left_mm - margin_right_mm).max(80.0));
        decode_docx_image(c.get("header_image").and_then(Value::as_str), w, h)
    });

    let spec = DocxLetterSpec {
        width_mm,
        height_mm,
        margin_top_mm,
        margin_right_mm,
        margin_bottom_mm,
        margin_left_mm,
        font_family,
        font_size_pt,
        letterhead_lines: lh_lines,
        letterhead_logo,
        letterhead_banner,
        header_text: letter
            .header_text
            .as_deref()
            .map(|h| substitute_vars(h, &letter, &org_name, first_signer)),
        footer_text: letter
            .footer_text
            .as_deref()
            .map(|f| substitute_vars(f, &letter, &org_name, first_signer)),
        show_page_numbers,
        place: letter
            .design_json
            .get("place")
            .and_then(Value::as_str)
            .map(str::to_string),
        letter_date,
        letter_number: letter.letter_number.clone(),
        attachment: letter.attachment.clone(),
        subject: letter.title.clone(),
        recipient: letter.recipient.clone(),
        recipient_role: letter.recipient_role.clone(),
        recipient_address: letter.recipient_address.clone(),
        body_paragraphs,
        signers,
        verification_url,
        qr_size_mm: qr_cfg.size_mm,
        qr_error_correction: qr_cfg.error_correction,
        qr_color: qr_cfg.color,
        qr_label: qr_cfg.label,
    };
    let bytes = build_letter_docx(&spec)?;
    let filename = safe_filename(&letter.letter_number, "docx");
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        )
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{filename}\""),
        )
        .body(Body::from(bytes))
        .expect("DOCX response is valid"))
}

// ---------- Version History / Revisions ----------

async fn list_revisions(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<RevisionRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead, Permission::LetterProcess])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, RevisionRow>(
        "SELECT id, letter_id, version_no, status, title, body, design_json,
                signers_json, qr_config_json, change_note, created_by, created_at
         FROM m_letters.ltr_letter_revisions
         WHERE scope_type = $1 AND scope_id = $2 AND letter_id = $3
         ORDER BY version_no DESC",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn restore_revision(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((id, rev_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<LetterRow>>, AppError> {
    require_any_permission(&auth, &[Permission::HrWrite, Permission::LetterProcess])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let letter = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    if letter.status != "DRAFT" || letter.sign_document_id.is_some() {
        return Err(AppError::conflict(
            "LETTER_NOT_EDITABLE",
            None,
            "Hanya surat berstatus draf yang dapat dipulihkan ke versi sebelumnya.",
        ));
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rev = sqlx::query_as::<_, RevisionRow>(
        "SELECT id, letter_id, version_no, status, title, body, design_json,
                signers_json, qr_config_json, change_note, created_by, created_at
         FROM m_letters.ltr_letter_revisions
         WHERE id = $1 AND letter_id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(rev_id)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("REVISION_NOT_FOUND", "Versi surat tidak ditemukan."))?;
    let next_ver = letter.version_no + 1;
    sqlx::query(
        "UPDATE m_letters.mod_letters SET
            title = $1, body = $2, design_json = $3, signers_json = $4, qr_config_json = $5,
            version_no = $6, updated_at = NOW()
         WHERE id = $7 AND scope_type = $8 AND scope_id = $9",
    )
    .bind(&rev.title)
    .bind(&rev.body)
    .bind(&rev.design_json)
    .bind(&rev.signers_json)
    .bind(&rev.qr_config_json)
    .bind(next_ver)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO m_letters.ltr_letter_revisions
            (id, scope_type, scope_id, letter_id, version_no, status, title, body,
             design_json, signers_json, qr_config_json, change_note, created_by)
         VALUES ($1, $2, $3, $4, $5, 'DRAFT', $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(next_ver)
    .bind(&rev.title)
    .bind(&rev.body)
    .bind(&rev.design_json)
    .bind(&rev.signers_json)
    .bind(&rev.qr_config_json)
    .bind(format!("Dipulihkan dari versi {}", rev.version_no))
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_letters",
            entity_id: id,
            action: "LETTER_REVISION_RESTORED",
            before_state: Some(serde_json::json!({ "version_no": letter.version_no })),
            after_state: Some(
                serde_json::json!({ "version_no": next_ver, "restored_from": rev.version_no }),
            ),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    let updated = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    Ok(Json(ApiResponse::new(updated)))
}

// ---------- Lifecycle transitions, Revise, Duplicate, Delete ----------

pub async fn transition_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusTransitionRequest>,
) -> Result<Json<ApiResponse<LetterRow>>, AppError> {
    let target = req.status.trim().to_ascii_uppercase();
    match target.as_str() {
        "APPROVED" | "PUBLISHED" | "REVOKED" => require_permission(&auth, Permission::Approve)?,
        "DRAFT" | "PENDING" | "FINAL" | "CANCELLED" => {
            require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
        }
        _ => {
            return Err(AppError::bad_request(
                "INVALID_STATUS",
                "Status surat tidak dikenali.",
            ));
        }
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let letter = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    let from = letter.status.as_str();

    let allowed = matches!(
        (from, target.as_str()),
        ("DRAFT", "PENDING")
            | ("DRAFT", "FINAL")
            | ("DRAFT", "APPROVED")
            | ("DRAFT", "CANCELLED")
            | ("PENDING", "DRAFT")
            | ("PENDING", "FINAL")
            | ("PENDING", "APPROVED")
            | ("PENDING", "CANCELLED")
            | ("FINAL", "DRAFT")
            | ("FINAL", "APPROVED")
            | ("FINAL", "PUBLISHED")
            | ("FINAL", "CANCELLED")
            | ("APPROVED", "PUBLISHED")
            | ("APPROVED", "CANCELLED")
            | ("SIGNED", "PUBLISHED")
            | ("SIGNED", "REVOKED")
            | ("PUBLISHED", "REVOKED")
    );
    if !allowed {
        return Err(AppError::conflict(
            "INVALID_TRANSITION",
            None,
            format!("Perubahan status dari {from} ke {target} tidak diizinkan."),
        ));
    }
    let reason = req
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if matches!(target.as_str(), "CANCELLED" | "REVOKED") && reason.is_none() {
        return Err(AppError::bad_request(
            "REASON_REQUIRED",
            "Alasan pembatalan atau pencabutan wajib diisi.",
        ));
    }

    if from == "PENDING" && letter.sign_document_id.is_some() && target != "CANCELLED" {
        return Err(AppError::conflict(
            "LETTER_BEING_SIGNED",
            None,
            "Surat ini sedang ditandatangani. Statusnya berubah setelah semua penanda tangan selesai.",
        ));
    }
    if from == "FINAL" && target == "PUBLISHED" && approval_required(&state, &auth, &letter).await?
    {
        return Err(AppError::conflict(
            "LETTER_APPROVAL_REQUIRED",
            None,
            "Surat dari templat ini harus disetujui atau ditandatangani sebelum diterbitkan.",
        ));
    }

    // Enqueue approval request via decoupled ApprovalPort before marking PENDING so a
    // failed queue write never leaves a letter orphaned without an approval task.
    let mut approval_request_id = None;
    if let Some(port) = edutren_core::ports::approval_port() {
        let open_request = open_request(&state, &auth, id).await?;
        if target == "PENDING" {
            if let Some(request) = open_request {
                port.withdraw(&state, &auth, request, "Diajukan ulang dengan isi terbaru.")
                    .await?;
            }
            let title = format!("Surat {}: {}", letter.letter_number, letter.title);
            approval_request_id = Some(
                port.create_request(
                    &state,
                    &auth,
                    "letters",
                    id,
                    "LETTER_APPROVAL",
                    None,
                    &title,
                )
                .await?,
            );
        } else if let (Some(request), "PENDING") = (open_request, from) {
            if target == "APPROVED" {
                // The same decision as in the inbox, with the same rules.
                let outcome = port
                    .decide(&state, &auth, request, "APPROVED", reason)
                    .await?;
                if outcome != "APPROVED" {
                    // The next approver still has to decide.
                    let waiting = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
                    return Ok(Json(ApiResponse::new(waiting)));
                }
            } else {
                port.withdraw(
                    &state,
                    &auth,
                    request,
                    reason.unwrap_or("Pengajuan ditarik dari Studio Surat."),
                )
                .await?;
            }
        }
    }

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "UPDATE m_letters.mod_letters SET
            status = $1,
            approval_request_id = COALESCE($7, approval_request_id),
            published_at = CASE WHEN $1 = 'PUBLISHED' THEN NOW() ELSE published_at END,
            published_by = CASE WHEN $1 = 'PUBLISHED' THEN $2 ELSE published_by END,
            cancelled_at = CASE WHEN $1 IN ('CANCELLED', 'REVOKED') THEN NOW() ELSE cancelled_at END,
            cancelled_by = CASE WHEN $1 IN ('CANCELLED', 'REVOKED') THEN $2 ELSE cancelled_by END,
            cancellation_reason = CASE WHEN $1 IN ('CANCELLED', 'REVOKED') THEN $3 ELSE cancellation_reason END,
            updated_at = NOW()
         WHERE id = $4 AND scope_type = $5 AND scope_id = $6",
    )
    .bind(&target)
    .bind(auth.user_id)
    .bind(reason)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(approval_request_id)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_letters",
            entity_id: id,
            action: "LETTER_STATUS_CHANGED",
            before_state: Some(serde_json::json!({ "status": from })),
            after_state: Some(serde_json::json!({
                "status": target,
                "reason": reason,
                "approval_request_id": approval_request_id,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    let updated = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    Ok(Json(ApiResponse::new(updated)))
}

/// Whether the letter comes from a template whose letters need an official's approval.
async fn approval_required(
    state: &AppState,
    auth: &AuthContext,
    letter: &LetterRow,
) -> Result<bool, AppError> {
    let Some(template_id) = letter.template_id else {
        return Ok(false);
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let required: Option<bool> = sqlx::query_scalar(
        "SELECT requires_approval FROM m_letters.ltr_templates
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(template_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(required.unwrap_or(false))
}

/// The approval request this letter was last sent in with, whatever became of it.
pub(crate) async fn open_request(
    state: &AppState,
    auth: &AuthContext,
    letter_id: Uuid,
) -> Result<Option<Uuid>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let request: Option<Option<Uuid>> = sqlx::query_scalar(
        "SELECT approval_request_id FROM m_letters.mod_letters
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(letter_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(request.flatten())
}

/// Brings a decision from the approval inbox to the letter. A refusal, a request for repair and
/// a request taken back all open the letter for editing again.
pub async fn apply_approval_decision(
    state: &AppState,
    auth: &AuthContext,
    letter_id: Uuid,
    decision: &str,
) -> Result<bool, AppError> {
    let (from, target) = match decision {
        "APPROVED" => ("PENDING", "APPROVED"),
        "REJECTED" | "REVISE" | "CANCELLED" => ("PENDING", "DRAFT"),
        "RESUBMITTED" => ("DRAFT", "PENDING"),
        _ => return Ok(false),
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let changed = sqlx::query(
        "UPDATE m_letters.mod_letters SET status = $4, updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND status = $5
           AND sign_document_id IS NULL",
    )
    .bind(letter_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(target)
    .bind(from)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if changed == 0 {
        return Ok(false);
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_letters",
            entity_id: letter_id,
            action: "APPROVAL_SYNC",
            before_state: Some(serde_json::json!({ "status": from })),
            after_state: Some(serde_json::json!({ "status": target, "decision": decision })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}

async fn clone_letter_internal(
    state: &AppState,
    auth: &AuthContext,
    source_id: Uuid,
    is_revision: bool,
    manual_number: Option<&str>,
    change_note: Option<&str>,
) -> Result<LetterRow, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let source = fetch_letter(state, source_id, scope_type.as_str(), scope_id).await?;
    let new_id = Uuid::now_v7();
    let token = mod_sign::generate_verification_token();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let (letter_number, is_manual) = match manual_number.map(str::trim).filter(|s| !s.is_empty()) {
        Some(custom) => (custom.to_string(), true),
        None => {
            let num = edutren_shared::numbering::next_number_with_kind(
                &mut tx,
                scope_id,
                auth.foundation_id,
                "LETTER",
                source.classification_code.as_deref(),
                &edutren_shared::PatternContext::default(),
            )
            .await?;
            (num, false)
        }
    };
    let next_version = if is_revision {
        source.version_no + 1
    } else {
        1
    };
    let revised_from = is_revision.then_some(source.id);
    let title = if is_revision {
        source.title.clone()
    } else {
        format!("{} (Salinan)", source.title)
    };
    sqlx::query(
        "INSERT INTO m_letters.mod_letters
            (id, scope_type, scope_id, letter_number, title, body, created_by, status,
             template_id, recipient, recipient_role, recipient_address, attachment,
             classification_code, letter_date, letterhead_id, design_json, signers_json,
             qr_config_json, header_text, footer_text, number_manual, verification_token,
             version_no, revised_from_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'DRAFT',
                 $8, $9, $10, $11, $12,
                 $13, $14, $15, $16, $17,
                 $18, $19, $20, $21, $22,
                 $23, $24)",
    )
    .bind(new_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&letter_number)
    .bind(&title)
    .bind(&source.body)
    .bind(auth.user_id)
    .bind(source.template_id)
    .bind(&source.recipient)
    .bind(&source.recipient_role)
    .bind(&source.recipient_address)
    .bind(&source.attachment)
    .bind(&source.classification_code)
    .bind(source.letter_date)
    .bind(source.letterhead_id)
    .bind(&source.design_json)
    .bind(&source.signers_json)
    .bind(&source.qr_config_json)
    .bind(&source.header_text)
    .bind(&source.footer_text)
    .bind(is_manual)
    .bind(&token)
    .bind(next_version)
    .bind(revised_from)
    .execute(&mut *tx)
    .await
    .map_err(|err| match &err {
        sqlx::Error::Database(db) if db.is_unique_violation() => AppError::conflict(
            "LETTER_NUMBER_EXISTS",
            None,
            "Nomor surat sudah digunakan pada ruang kerja ini.",
        ),
        _ => AppError::from(err),
    })?;
    sqlx::query(
        "INSERT INTO m_letters.ltr_letter_revisions
            (id, scope_type, scope_id, letter_id, version_no, status, title, body,
             design_json, signers_json, qr_config_json, change_note, created_by)
         VALUES ($1, $2, $3, $4, $5, 'DRAFT', $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(new_id)
    .bind(next_version)
    .bind(&title)
    .bind(&source.body)
    .bind(&source.design_json)
    .bind(&source.signers_json)
    .bind(&source.qr_config_json)
    .bind(change_note.unwrap_or(if is_revision {
        "Revisi surat baru"
    } else {
        "Duplikasi surat"
    }))
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_letters",
            entity_id: new_id,
            action: if is_revision {
                "LETTER_REVISED"
            } else {
                "LETTER_DUPLICATED"
            },
            before_state: Some(serde_json::json!({ "source_id": source_id })),
            after_state: Some(serde_json::json!({ "letter_number": letter_number })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    fetch_letter(state, new_id, scope_type.as_str(), scope_id).await
}

async fn revise_letter(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ReviseRequest>,
) -> Result<Json<ApiResponse<LetterRow>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let row = clone_letter_internal(
        &state,
        &auth,
        id,
        true,
        req.letter_number.as_deref(),
        req.change_note.as_deref(),
    )
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn duplicate_letter(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<LetterRow>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let row = clone_letter_internal(&state, &auth, id, false, None, None).await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_draft(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let res = sqlx::query(
        "DELETE FROM m_letters.mod_letters
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
           AND status = 'DRAFT' AND sign_document_id IS NULL",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::conflict(
            "LETTER_NOT_DELETABLE",
            None,
            "Hanya surat berstatus draf yang belum ditandatangani yang dapat dihapus.",
        ));
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_letters",
            entity_id: id,
            action: "LETTER_DELETED",
            before_state: None,
            after_state: None,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "deleted": true }),
    )))
}
