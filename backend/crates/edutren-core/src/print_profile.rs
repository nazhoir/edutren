//! Print profile: letterhead (kop), paper size, margins, and font for every printed
//! administrative document (letters, report cards, ID card sheets, receipts).
//!
//! Stored in `core_settings` under the whitelisted key `print_profile` and written
//! through `PUT /api/v1/settings/print_profile` (admin, `MANAGE`). Every signed-in
//! member of the workspace reads it through `GET /api/v1/print-profile`, because
//! teachers and staff print documents too. The profile holds no personal data: only
//! the institution's letterhead text, optional logos, and layout choices.
use axum::{Json, Router, extract::State, routing::get};
use base64::Engine;
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{middleware::AuthContext, state::AppState};

pub const SETTING_KEY: &str = "print_profile";

/// Paper sizes offered in the UI (F4 is the 215 x 330 mm folio common in Indonesia,
/// CR80 is the 85.6 x 53.98 mm ISO/IEC 7810 ID card standard).
pub const PAPERS: &[&str] = &["A4", "F4", "LETTER", "LEGAL", "A5", "CR80"];
/// Fonts offered in the UI. The web app maps each key to an installed or bundled
/// font family; keys stay stable even if the bundled fallback changes.
pub const FONTS: &[&str] = &[
    "times_new_roman",
    "arial",
    "bookman_old_style",
    "cambria",
    "plus_jakarta_sans",
    "sora",
];
/// Document kinds that can override the base layout.
pub const DOCUMENT_KINDS: &[&str] = &[
    "letters",
    "report_cards",
    "id_cards",
    "certificates",
    "receipts",
    "general",
];
const MAX_LOGO_BYTES: usize = 256 * 1024;
const MAX_LINES: usize = 6;
const MAX_LINE_CHARS: usize = 160;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Margins {
    top: f64,
    right: f64,
    bottom: f64,
    left: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LetterheadLine {
    text: String,
    #[serde(default)]
    size: Option<String>,
    #[serde(default)]
    bold: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Letterhead {
    enabled: bool,
    #[serde(default)]
    logo: Option<String>,
    #[serde(default)]
    logo_right: Option<String>,
    #[serde(default)]
    lines: Vec<LetterheadLine>,
    #[serde(default)]
    align: Option<String>,
    #[serde(default)]
    rule: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    #[serde(default)]
    paper: Option<String>,
    #[serde(default)]
    orientation: Option<String>,
    #[serde(default)]
    margin_mm: Option<Margins>,
    #[serde(default)]
    font_family: Option<String>,
    #[serde(default)]
    font_size_pt: Option<f64>,
    #[serde(default)]
    line_height: Option<f64>,
    // Only its type is checked; the web app reads the value.
    #[serde(default)]
    #[allow(dead_code)]
    letterhead_enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    paper: String,
    orientation: String,
    margin_mm: Margins,
    font_family: String,
    font_size_pt: f64,
    line_height: f64,
    letterhead: Letterhead,
    #[serde(default)]
    place: Option<String>,
    #[serde(default)]
    overrides: std::collections::BTreeMap<String, Layout>,
}

fn invalid(message: impl Into<String>) -> AppError {
    AppError::bad_request("SETTING_INVALID_VALUE", message)
}

fn one_of(value: &str, allowed: &[&str], field: &str) -> Result<(), AppError> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(invalid(format!("Nilai `{field}` tidak dikenal.")))
    }
}

fn check_margins(margins: &Margins) -> Result<(), AppError> {
    for value in [margins.top, margins.right, margins.bottom, margins.left] {
        if !(0.0..=50.0).contains(&value) {
            return Err(invalid("Margin cetak harus 0 sampai 50 mm."));
        }
    }
    Ok(())
}

fn check_layout(layout: &Layout) -> Result<(), AppError> {
    if let Some(paper) = &layout.paper {
        one_of(paper, PAPERS, "paper")?;
    }
    if let Some(orientation) = &layout.orientation {
        one_of(orientation, &["portrait", "landscape"], "orientation")?;
    }
    if let Some(margins) = &layout.margin_mm {
        check_margins(margins)?;
    }
    if let Some(font) = &layout.font_family {
        one_of(font, FONTS, "font_family")?;
    }
    if let Some(size) = layout.font_size_pt
        && !(6.0..=16.0).contains(&size)
    {
        return Err(invalid("Ukuran huruf harus 6 sampai 16 pt."));
    }
    if let Some(height) = layout.line_height
        && !(1.0..=2.5).contains(&height)
    {
        return Err(invalid("Jarak baris harus 1 sampai 2,5."));
    }
    Ok(())
}

/// A logo is a small raster image as a data URL. SVG is refused because it can
/// carry script; the upload is checked for type, encoding, and size.
fn check_logo(logo: &str) -> Result<(), AppError> {
    let Some((head, data)) = logo.split_once(',') else {
        return Err(invalid("Logo kop harus berupa gambar PNG, JPG, atau WebP."));
    };
    let allowed = [
        "data:image/png;base64",
        "data:image/jpeg;base64",
        "data:image/webp;base64",
    ];
    if !allowed.contains(&head) {
        return Err(invalid("Logo kop harus berupa gambar PNG, JPG, atau WebP."));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| invalid("Berkas logo kop rusak."))?;
    if bytes.len() > MAX_LOGO_BYTES {
        return Err(invalid("Logo kop maksimal 256 KB."));
    }
    Ok(())
}

/// Validate a print profile before it is stored.
pub fn validate(value: &Value) -> Result<(), AppError> {
    let profile: Profile = serde_json::from_value(value.clone())
        .map_err(|_| invalid("Format pengaturan cetak tidak dikenali."))?;
    one_of(&profile.paper, PAPERS, "paper")?;
    one_of(
        &profile.orientation,
        &["portrait", "landscape"],
        "orientation",
    )?;
    check_margins(&profile.margin_mm)?;
    one_of(&profile.font_family, FONTS, "font_family")?;
    if !(8.0..=16.0).contains(&profile.font_size_pt) {
        return Err(invalid("Ukuran huruf harus 8 sampai 16 pt."));
    }
    if !(1.0..=2.5).contains(&profile.line_height) {
        return Err(invalid("Jarak baris harus 1 sampai 2,5."));
    }
    let head = &profile.letterhead;
    if head.lines.len() > MAX_LINES {
        return Err(invalid("Kop surat maksimal 6 baris."));
    }
    for line in &head.lines {
        if line.text.chars().count() > MAX_LINE_CHARS {
            return Err(invalid("Satu baris kop maksimal 160 karakter."));
        }
        if let Some(size) = &line.size {
            one_of(size, &["xl", "lg", "md", "sm"], "size")?;
        }
        let _ = line.bold;
    }
    if let Some(align) = &head.align {
        one_of(align, &["center", "left"], "align")?;
    }
    if let Some(rule) = &head.rule {
        one_of(rule, &["double", "single", "thick_thin", "none"], "rule")?;
    }
    for logo in [&head.logo, &head.logo_right].into_iter().flatten() {
        check_logo(logo)?;
    }
    if let Some(place) = &profile.place
        && place.chars().count() > 80
    {
        return Err(invalid("Nama tempat maksimal 80 karakter."));
    }
    let _ = head.enabled;
    for (kind, layout) in &profile.overrides {
        one_of(kind, DOCUMENT_KINDS, "overrides")?;
        check_layout(layout)?;
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct PrintProfileDto {
    /// `null` until an admin saves one; the web app then uses its defaults.
    pub value: Option<Value>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/", get(get_profile))
}

/// Print profile of the active workspace, for every signed-in member.
#[utoipa::path(
    get,
    path = "/api/v1/print-profile",
    tag = "settings",
    responses((status = 200, description = "Print profile of the active workspace"))
)]
pub async fn get_profile(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<PrintProfileDto>>, AppError> {
    let value = crate::settings::read_value(&state, &auth, SETTING_KEY).await?;
    Ok(Json(ApiResponse::new(PrintProfileDto { value })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Value {
        json!({
            "paper": "F4",
            "orientation": "portrait",
            "margin_mm": {"top": 20, "right": 20, "bottom": 20, "left": 25},
            "font_family": "times_new_roman",
            "font_size_pt": 12,
            "line_height": 1.5,
            "place": "Jombang",
            "letterhead": {
                "enabled": true,
                "logo": "data:image/png;base64,iVBORw0KGgo=",
                "lines": [
                    {"text": "YAYASAN CONTOH", "size": "md", "bold": true},
                    {"text": "MA CONTOH", "size": "lg", "bold": true},
                    {"text": "Jl. Contoh No. 1", "size": "sm"}
                ],
                "align": "center",
                "rule": "thick_thin"
            },
            "overrides": {"report_cards": {"paper": "A4", "font_family": "arial"}}
        })
    }

    #[test]
    fn accepts_complete_profile() {
        validate(&sample()).expect("valid profile");
    }

    #[test]
    fn rejects_unknown_paper_font_and_fields() {
        let mut bad = sample();
        bad["paper"] = json!("B5");
        assert!(validate(&bad).is_err());
        let mut bad = sample();
        bad["font_family"] = json!("comic_sans");
        assert!(validate(&bad).is_err());
        let mut bad = sample();
        bad["script"] = json!("x");
        assert!(validate(&bad).is_err());
        let mut bad = sample();
        bad["overrides"] = json!({"unknown_doc": {}});
        assert!(validate(&bad).is_err());
    }

    #[test]
    fn rejects_svg_and_oversized_logo() {
        let mut bad = sample();
        bad["letterhead"]["logo"] = json!("data:image/svg+xml;base64,PHN2Zz4=");
        assert!(validate(&bad).is_err());
        let big = base64::engine::general_purpose::STANDARD.encode(vec![0u8; MAX_LOGO_BYTES + 1]);
        let mut bad = sample();
        bad["letterhead"]["logo"] = json!(format!("data:image/png;base64,{big}"));
        assert!(validate(&bad).is_err());
    }

    #[test]
    fn rejects_out_of_range_numbers() {
        let mut bad = sample();
        bad["margin_mm"]["left"] = json!(80);
        assert!(validate(&bad).is_err());
        let mut bad = sample();
        bad["font_size_pt"] = json!(30);
        assert!(validate(&bad).is_err());
    }
}
