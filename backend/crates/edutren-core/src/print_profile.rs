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
/// CR80 is the 85.6 x 53.98 mm ISO/IEC 7810 ID card standard, CUSTOM uses mm fields).
pub const PAPERS: &[&str] = &["A4", "F4", "LETTER", "LEGAL", "A5", "CR80", "CUSTOM"];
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
    mode: Option<String>,
    #[serde(default)]
    header_image: Option<String>,
    #[serde(default)]
    header_height_mm: Option<f64>,
    #[serde(default)]
    header_width_mm: Option<f64>,
    #[serde(default)]
    logo: Option<String>,
    #[serde(default)]
    logo_right: Option<String>,
    #[serde(default)]
    logo_size_mm: Option<f64>,
    #[serde(default)]
    logo_align: Option<String>,
    #[serde(default)]
    logo_offset_x_mm: Option<f64>,
    #[serde(default)]
    logo_offset_y_mm: Option<f64>,
    #[serde(default)]
    lines: Vec<LetterheadLine>,
    #[serde(default)]
    align: Option<String>,
    #[serde(default)]
    text_color: Option<String>,
    #[serde(default)]
    line_height: Option<f64>,
    #[serde(default)]
    rule: Option<String>,
    #[serde(default)]
    rule_thickness_mm: Option<f64>,
    #[serde(default)]
    rule_color: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    #[serde(default)]
    paper: Option<String>,
    #[serde(default)]
    custom_width_mm: Option<f64>,
    #[serde(default)]
    custom_height_mm: Option<f64>,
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
    #[serde(default)]
    custom_width_mm: Option<f64>,
    #[serde(default)]
    custom_height_mm: Option<f64>,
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

fn check_hex_color(value: &str, field: &str) -> Result<(), AppError> {
    let clean = value.trim();
    if clean.len() == 7
        && clean.starts_with('#')
        && clean[1..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        Ok(())
    } else {
        Err(invalid(format!(
            "Warna `{field}` harus format hex #RRGGBB."
        )))
    }
}

fn check_custom_dims(w: Option<f64>, h: Option<f64>) -> Result<(), AppError> {
    if let Some(val) = w
        && !(40.0..=600.0).contains(&val)
    {
        return Err(invalid("Lebar kertas kustom harus 40 sampai 600 mm."));
    }
    if let Some(val) = h
        && !(40.0..=600.0).contains(&val)
    {
        return Err(invalid("Tinggi kertas kustom harus 40 sampai 600 mm."));
    }
    Ok(())
}

fn check_layout(layout: &Layout) -> Result<(), AppError> {
    if let Some(paper) = &layout.paper {
        one_of(paper, PAPERS, "paper")?;
    }
    check_custom_dims(layout.custom_width_mm, layout.custom_height_mm)?;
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

/// A logo or letterhead image is a small PNG, JPG, WebP, or sanitized SVG data URL.
/// Magic bytes and SVG safety rules are checked before saving.
fn check_logo(logo: &str, max_bytes: usize) -> Result<(), AppError> {
    let Some((head, data)) = logo.split_once(',') else {
        return Err(invalid("Gambar kop harus berupa PNG, JPG, WebP, atau SVG."));
    };
    let mime = match head {
        "data:image/png;base64" => "image/png",
        "data:image/jpeg;base64" => "image/jpeg",
        "data:image/webp;base64" => "image/webp",
        "data:image/svg+xml;base64" => "image/svg+xml",
        _ => {
            return Err(invalid("Gambar kop harus berupa PNG, JPG, WebP, atau SVG."));
        }
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| invalid("Berkas gambar kop rusak."))?;
    edutren_shared::validate_image_bytes(mime, &bytes, max_bytes)
        .map_err(|e| invalid(e.to_string()))?;
    Ok(())
}

/// Validate a print profile before it is stored.
pub fn validate(value: &Value) -> Result<(), AppError> {
    let profile: Profile = serde_json::from_value(value.clone())
        .map_err(|_| invalid("Format pengaturan cetak tidak dikenali."))?;
    one_of(&profile.paper, PAPERS, "paper")?;
    check_custom_dims(profile.custom_width_mm, profile.custom_height_mm)?;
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
    if let Some(mode) = &head.mode {
        one_of(mode, &["manual", "image", "MANUAL", "IMAGE"], "mode")?;
    }
    if let Some(h) = head.header_height_mm
        && !(10.0..=100.0).contains(&h)
    {
        return Err(invalid("Tinggi kop harus 10 sampai 100 mm."));
    }
    if let Some(w) = head.header_width_mm
        && !(50.0..=300.0).contains(&w)
    {
        return Err(invalid("Lebar kop harus 50 sampai 300 mm."));
    }
    if let Some(sz) = head.logo_size_mm
        && !(8.0..=60.0).contains(&sz)
    {
        return Err(invalid("Ukuran logo harus 8 sampai 60 mm."));
    }
    if let Some(la) = &head.logo_align {
        one_of(la, &["left", "center", "right"], "logo_align")?;
    }
    if let Some(ox) = head.logo_offset_x_mm
        && !(-50.0..=50.0).contains(&ox)
    {
        return Err(invalid("Geser horizontal logo harus -50 sampai 50 mm."));
    }
    if let Some(oy) = head.logo_offset_y_mm
        && !(-30.0..=30.0).contains(&oy)
    {
        return Err(invalid("Geser vertikal logo harus -30 sampai 30 mm."));
    }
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
        one_of(align, &["center", "left", "right"], "align")?;
    }
    if let Some(color) = &head.text_color {
        check_hex_color(color, "text_color")?;
    }
    if let Some(lh) = head.line_height
        && !(1.0..=2.2).contains(&lh)
    {
        return Err(invalid("Jarak baris kop harus 1 sampai 2,2."));
    }
    if let Some(rule) = &head.rule {
        one_of(rule, &["double", "single", "thick_thin", "none"], "rule")?;
    }
    if let Some(rt) = head.rule_thickness_mm
        && !(0.2..=4.0).contains(&rt)
    {
        return Err(invalid("Ketebalan garis kop harus 0,2 sampai 4 mm."));
    }
    if let Some(rc) = &head.rule_color {
        check_hex_color(rc, "rule_color")?;
    }
    for logo in [&head.logo, &head.logo_right].into_iter().flatten() {
        check_logo(logo, MAX_LOGO_BYTES)?;
    }
    if let Some(hdr_img) = &head.header_image {
        check_logo(hdr_img, 512 * 1024)?;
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
                "mode": "manual",
                "logo": "data:image/png;base64,iVBORw0KGgo=",
                "logo_size_mm": 20,
                "text_color": "#111827",
                "rule_color": "#0B6B4E",
                "rule_thickness_mm": 0.8,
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
    fn accepts_safe_svg_and_rejects_unsafe_svg_or_oversized_logo() {
        let safe_svg = base64::engine::general_purpose::STANDARD.encode(
            br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#0b6b4e"/></svg>"##,
        );
        let mut good = sample();
        good["letterhead"]["logo"] = json!(format!("data:image/svg+xml;base64,{safe_svg}"));
        assert!(validate(&good).is_ok());

        let unsafe_svg = base64::engine::general_purpose::STANDARD
            .encode(b"<svg><script>alert(1)</script></svg>");
        let mut bad = sample();
        bad["letterhead"]["logo"] = json!(format!("data:image/svg+xml;base64,{unsafe_svg}"));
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
