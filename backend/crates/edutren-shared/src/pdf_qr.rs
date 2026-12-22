use std::io::{Cursor, Write};

use flate2::{Compression, write::ZlibEncoder};
use qrcode::{EcLevel, QrCode, types::Color};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::AppError;

/// Decoded letterhead image ready to embed as a PDF 1.4 image XObject.
#[derive(Debug, Clone)]
pub enum PdfLetterheadImage {
    /// Raw JPEG stream embedded with `/Filter /DCTDecode`.
    Jpeg { bytes: Vec<u8> },
    /// Flattened RGB24 pixel buffer compressed with zlib for `/Filter /FlateDecode`.
    RgbFlate {
        width: u32,
        height: u32,
        zlib_bytes: Vec<u8>,
    },
}

/// Decodes a PNG image (including palette, grayscale, or alpha channels) into a
/// white-composited RGB24 zlib stream suitable for embedding in PDF 1.4.
pub fn decode_png_to_pdf_rgb(bytes: &[u8]) -> Option<PdfLetterheadImage> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let buf_size = reader.output_buffer_size()?;
    if buf_size > 32 * 1024 * 1024 {
        return None;
    }
    let mut buf = vec![0u8; buf_size];
    let info = reader.next_frame(&mut buf).ok()?;
    let pixels = &buf[..info.buffer_size()];
    let w = info.width;
    let h = info.height;
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    let expected_px = (w as usize).checked_mul(h as usize)?;
    let mut rgb = Vec::with_capacity(expected_px * 3);
    match info.color_type {
        png::ColorType::Rgb => {
            if pixels.len() < expected_px * 3 {
                return None;
            }
            rgb.extend_from_slice(&pixels[..expected_px * 3]);
        }
        png::ColorType::Rgba => {
            if pixels.len() < expected_px * 4 {
                return None;
            }
            for chunk in pixels[..expected_px * 4].as_chunks::<4>().0 {
                let a = chunk[3] as u16;
                let inv = 255 - a;
                rgb.push(((chunk[0] as u16 * a + 255 * inv + 127) / 255) as u8);
                rgb.push(((chunk[1] as u16 * a + 255 * inv + 127) / 255) as u8);
                rgb.push(((chunk[2] as u16 * a + 255 * inv + 127) / 255) as u8);
            }
        }
        png::ColorType::Grayscale => {
            if pixels.len() < expected_px {
                return None;
            }
            for &g in &pixels[..expected_px] {
                rgb.extend_from_slice(&[g, g, g]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            if pixels.len() < expected_px * 2 {
                return None;
            }
            for chunk in pixels[..expected_px * 2].as_chunks::<2>().0 {
                let a = chunk[1] as u16;
                let inv = 255 - a;
                let v = ((chunk[0] as u16 * a + 255 * inv + 127) / 255) as u8;
                rgb.extend_from_slice(&[v, v, v]);
            }
        }
        png::ColorType::Indexed => return None,
    }
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&rgb).ok()?;
    let zlib_bytes = encoder.finish().ok()?;
    Some(PdfLetterheadImage::RgbFlate {
        width: w,
        height: h,
        zlib_bytes,
    })
}

/// One signer block rendered on a letter PDF.
#[derive(Debug, Clone)]
pub struct LetterPdfSigner {
    pub opening_phrase: Option<String>,
    pub role_title: String,
    pub full_name: String,
    pub identity_label: Option<String>,
    pub identity_number: Option<String>,
    pub rank_title: Option<String>,
    pub extra_info: Option<String>,
    /// `left`, `center`, or `right` (used when stacked or single).
    pub align: Option<String>,
}

/// Optional QR verification block on a letter PDF.
#[derive(Debug, Clone)]
pub struct LetterPdfQrConfig {
    pub show: bool,
    pub size_mm: f64,
    /// `left`, `center`, or `right`.
    pub position: String,
    /// When `true`, place QR at `(x_mm, y_mm)` from top-left of the page content area.
    pub free_position: bool,
    pub x_mm: Option<f64>,
    pub y_mm: Option<f64>,
    /// `L`, `M`, `Q`, or `H`.
    pub error_correction: String,
    /// Hex color like `#0B6B4E` or `#000000`.
    pub color: String,
    pub label: Option<String>,
}

impl Default for LetterPdfQrConfig {
    fn default() -> Self {
        Self {
            show: true,
            size_mm: 24.0,
            position: "left".into(),
            free_position: false,
            x_mm: None,
            y_mm: None,
            error_correction: "M".into(),
            color: "#000000".into(),
            label: Some("Pindai untuk verifikasi".into()),
        }
    }
}

/// Full layout specification for multi-page letter PDF generation.
#[derive(Debug, Clone)]
pub struct LetterPdfSpec {
    pub width_mm: f64,
    pub height_mm: f64,
    pub margin_top_mm: f64,
    pub margin_right_mm: f64,
    pub margin_bottom_mm: f64,
    pub margin_left_mm: f64,
    /// `times_new_roman`, `cambria`, `bookman_old_style` select Times-Roman; others Helvetica.
    pub font_family: String,
    pub font_size_pt: f64,
    pub line_height: f64,
    /// Optional JPEG or flattened PNG letterhead logo/banner embedded as PDF XObject.
    pub letterhead_image: Option<PdfLetterheadImage>,
    /// When `true`, render `letterhead_image` as a full-width banner kop instead of a small side logo.
    pub letterhead_is_banner: bool,
    pub letterhead_width_mm: Option<f64>,
    pub letterhead_height_mm: Option<f64>,
    pub letterhead_lines: Vec<(String, f64, bool)>,
    pub letterhead_align: String,
    pub letterhead_color: String,
    /// `double`, `single`, `thick_thin`, or `none`.
    pub rule_style: String,
    pub rule_thickness_mm: f64,
    pub rule_color: String,
    pub header_text: Option<String>,
    pub footer_text: Option<String>,
    pub show_page_numbers: bool,
    pub place: Option<String>,
    pub letter_date: String,
    pub letter_number: String,
    pub attachment: Option<String>,
    pub subject: String,
    pub recipient: Option<String>,
    pub recipient_role: Option<String>,
    pub recipient_address: Option<String>,
    /// Pre-wrapped body lines. The sentinel `[PAGE_BREAK]` forces a new page.
    pub body_lines: Vec<String>,
    pub signers: Vec<LetterPdfSigner>,
    /// `side_by_side` or `stacked`.
    pub signer_layout: String,
    pub qr: LetterPdfQrConfig,
    pub sha256_hex: Option<String>,
    pub verification_url: Option<String>,
}

/// Builds signed PDF documents with an embedded verification QR (mod-sign, mod-letters).
pub struct DocumentPdfQrEngine;

impl DocumentPdfQrEngine {
    pub fn sha256_hex(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        format!("{:x}", hasher.finalize())
    }

    pub fn verification_url(base_url: &str, document_id: Uuid, sha256_hex: &str) -> String {
        format!(
            "{}/verify/{}?sha256={}",
            base_url.trim_end_matches('/'),
            document_id,
            sha256_hex
        )
    }

    /// Returns a minimal PDF 1.4 document. The QR is drawn as vector rectangles so no image crate is needed.
    pub fn build_pdf(
        title: &str,
        lines: &[&str],
        sha256_hex: &str,
        verification_url: &str,
    ) -> Result<Vec<u8>, AppError> {
        let qr = QrCode::new(verification_url)
            .map_err(|e| AppError::Internal(format!("QR encode failed: {e}")))?;

        let mut content = String::new();
        content.push_str("0 0 0 rg\n");
        content.push_str(&format!(
            "BT /F1 18 Tf 56 790 Td ({}) Tj ET\n",
            escape_pdf_text(title)
        ));

        let mut y = 756;
        for line in lines {
            content.push_str(&format!(
                "BT /F1 12 Tf 56 {y} Td ({}) Tj ET\n",
                escape_pdf_text(line)
            ));
            y -= 20;
        }

        content.push_str(&format!(
            "BT /F1 10 Tf 56 {y} Td (SHA-256: {}) Tj ET\n",
            escape_pdf_text(sha256_hex)
        ));
        content.push_str(&format!(
            "BT /F1 8 Tf 56 {} Td ({}) Tj ET\n",
            y - 20,
            escape_pdf_text(verification_url)
        ));

        let width = qr.width();
        let scale = (480.0 / width as f64).floor().max(1.0);
        for (row, modules) in qr.to_colors().chunks(width).enumerate() {
            for (col, color) in modules.iter().enumerate() {
                if *color == Color::Dark {
                    let x = 56.0 + col as f64 * scale;
                    let y = 320.0 - row as f64 * scale;
                    content.push_str(&format!("{x:.2} {y:.2} {scale:.2} {scale:.2} re f\n"));
                }
            }
        }

        let stream = {
            let mut bytes = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
            bytes.extend_from_slice(content.as_bytes());
            bytes.extend_from_slice(b"\nendstream");
            bytes
        };

        let objects: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_vec(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            stream,
        ];

        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::with_capacity(objects.len());
        for (index, object) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
            pdf.extend_from_slice(object);
            pdf.extend_from_slice(b"\nendobj\n");
        }

        let xref_offset = pdf.len();
        pdf.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        pdf.extend_from_slice(b"0000000000 65535 f \n");
        for offset in offsets {
            pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
                objects.len() + 1,
                xref_offset
            )
            .as_bytes(),
        );

        Ok(pdf)
    }

    /// Generates a structured multi-page PDF 1.4 letter with letterhead, divider rule,
    /// running header/footer, page numbers, explicit `[PAGE_BREAK]` support, multi-signer
    /// blocks (never split across pages), and customizable vector QR code.
    pub fn build_letter_pdf(spec: &LetterPdfSpec) -> Result<Vec<u8>, AppError> {
        let pt = |mm: f64| mm * 2.834645669;
        let page_w = pt(spec.width_mm.clamp(100.0, 600.0));
        let page_h = pt(spec.height_mm.clamp(100.0, 600.0));
        let ml = pt(spec.margin_left_mm.clamp(5.0, 60.0));
        let mr = pt(spec.margin_right_mm.clamp(5.0, 60.0));
        let mt = pt(spec.margin_top_mm.clamp(5.0, 60.0));
        let mb = pt(spec.margin_bottom_mm.clamp(5.0, 60.0));
        let content_w = (page_w - ml - mr).max(120.0);
        let body_fs = spec.font_size_pt.clamp(7.0, 18.0);
        let line_step = (body_fs * spec.line_height.clamp(1.0, 2.5)).max(9.0);
        let char_w = body_fs * 0.50;
        let max_chars = ((content_w / char_w).floor() as usize).max(20);

        let has_header = spec
            .header_text
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
        let has_footer = spec
            .footer_text
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
        let header_y = (page_h - (mt * 0.55).max(11.0)).min(page_h - 11.0);
        let footer_y = (mb * 0.5).max(10.0);
        let y_start = if has_header {
            (page_h - mt - 18.0).min(header_y - 12.0)
        } else {
            page_h - mt
        };
        let y_min = if has_footer || spec.show_page_numbers {
            (mb + 20.0).max(footer_y + 16.0)
        } else {
            mb
        };

        let mut pages: Vec<String> = vec![String::new()];
        let mut y = y_start;

        let new_page = |pages: &mut Vec<String>, y: &mut f64| {
            pages.push(String::new());
            *y = y_start;
        };

        let draw_text = |buf: &mut String,
                         font: &str,
                         size: f64,
                         x: f64,
                         yy: f64,
                         text: &str,
                         rgb: (f64, f64, f64)| {
            buf.push_str(&format!(
                "{:.3} {:.3} {:.3} rg\nBT /{font} {size:.2} Tf {x:.2} {yy:.2} Td ({}) Tj ET\n",
                rgb.0,
                rgb.1,
                rgb.2,
                escape_pdf_text(text)
            ));
        };

        let approx_width = |text: &str, size: f64, bold: bool| {
            let factor = if bold { 0.55 } else { 0.50 };
            text.chars().count() as f64 * size * factor
        };

        // Optional embedded JPEG/PNG letterhead image on page 1
        let image_info = spec.letterhead_image.as_ref().and_then(|img| match img {
            PdfLetterheadImage::Jpeg { bytes } => {
                parse_jpeg_dims(bytes).map(|(w, h)| (w as u32, h as u32, bytes.as_slice(), true))
            }
            PdfLetterheadImage::RgbFlate {
                width,
                height,
                zlib_bytes,
            } => Some((*width, *height, zlib_bytes.as_slice(), false)),
        });
        let draw_rule = |buf: &mut String, yy: f64| {
            if spec.rule_style == "none" {
                return 0.0;
            }
            let (rr, rg, rb) = parse_hex_rgb(&spec.rule_color);
            let thick = pt(spec.rule_thickness_mm.clamp(0.2, 4.0));
            buf.push_str(&format!("{rr:.3} {rg:.3} {rb:.3} RG\n"));
            match spec.rule_style.as_str() {
                "single" => {
                    buf.push_str(&format!(
                        "{thick:.2} w {ml:.2} {yy:.2} m {:.2} {yy:.2} l S\n",
                        ml + content_w
                    ));
                }
                "thick_thin" => {
                    buf.push_str(&format!(
                        "{:.2} w {ml:.2} {yy:.2} m {:.2} {yy:.2} l S\n",
                        thick * 1.5,
                        ml + content_w
                    ));
                    buf.push_str(&format!(
                        "{:.2} w {ml:.2} {:.2} m {:.2} {:.2} l S\n",
                        (thick * 0.5).max(0.5),
                        yy - thick * 1.8 - 1.5,
                        ml + content_w,
                        yy - thick * 1.8 - 1.5
                    ));
                }
                _ => {
                    buf.push_str(&format!(
                        "{:.2} w {ml:.2} {yy:.2} m {:.2} {yy:.2} l S\n",
                        thick.max(0.75),
                        ml + content_w
                    ));
                    buf.push_str(&format!(
                        "{:.2} w {ml:.2} {:.2} m {:.2} {:.2} l S\n",
                        thick.max(0.75),
                        yy - 3.0,
                        ml + content_w,
                        yy - 3.0
                    ));
                }
            }
            16.0
        };
        let mut logo_bottom_y = y;
        let mut drew_banner = false;
        if let Some((_, jw, jh)) = image_info.map(|(w, h, _, _)| ((), w, h)) {
            if spec.letterhead_is_banner {
                let target_w = spec
                    .letterhead_width_mm
                    .map(|mm| pt(mm.clamp(50.0, 300.0)).min(content_w))
                    .unwrap_or(content_w);
                let natural_h = target_w * jh as f64 / jw.max(1) as f64;
                let max_h = spec
                    .letterhead_height_mm
                    .map(|mm| pt(mm.clamp(10.0, 100.0)))
                    .unwrap_or(pt(45.0));
                let draw_h = natural_h.min(max_h);
                let draw_w = if natural_h > max_h {
                    draw_h * jw.max(1) as f64 / jh.max(1) as f64
                } else {
                    target_w
                };
                let img_x = ml + ((content_w - draw_w) / 2.0).max(0.0);
                let img_y = y - draw_h;
                pages[0].push_str(&format!(
                    "q {draw_w:.2} 0 0 {draw_h:.2} {img_x:.2} {img_y:.2} cm /Im0 Do Q\n"
                ));
                y = img_y - 4.0;
                logo_bottom_y = img_y;
                drew_banner = true;
            } else {
                let draw_w = (content_w * 0.22).min(64.0);
                let draw_h = (draw_w * jh as f64 / jw.max(1) as f64).min(56.0);
                let img_y = y - draw_h;
                pages[0].push_str(&format!(
                    "q {draw_w:.2} 0 0 {draw_h:.2} {ml:.2} {img_y:.2} cm /Im0 Do Q\n"
                ));
                logo_bottom_y = img_y;
                if spec.letterhead_lines.is_empty() {
                    y = img_y - 6.0;
                }
            }
        }

        // 1. Letterhead on page 1
        if !spec.letterhead_lines.is_empty() && !drew_banner {
            let head_rgb = parse_hex_rgb(&spec.letterhead_color);
            for (text, size, bold) in &spec.letterhead_lines {
                let font = if *bold { "F2" } else { "F1" };
                let step = (*size * 1.25).max(10.0);
                let tw = approx_width(text, *size, *bold);
                let x = if spec.letterhead_align == "left" {
                    ml
                } else {
                    ml + ((content_w - tw) / 2.0).max(0.0)
                };
                draw_text(&mut pages[0], font, *size, x, y - *size, text, head_rgb);
                y -= step;
            }
            y = y.min(logo_bottom_y) - 4.0;
            y -= draw_rule(&mut pages[0], y);
        } else if drew_banner || image_info.is_some() {
            y -= draw_rule(&mut pages[0], y);
        }

        let black = (0.0, 0.0, 0.0);
        // 2. Place + date right-aligned
        let date_line = match spec
            .place
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(p) => format!("{p}, {}", spec.letter_date),
            None => spec.letter_date.clone(),
        };
        let dw = approx_width(&date_line, body_fs, false);
        draw_text(
            pages.last_mut().unwrap(),
            "F1",
            body_fs,
            ml + (content_w - dw).max(0.0),
            y - body_fs,
            &date_line,
            black,
        );
        y -= line_step * 1.4;

        // 3. Metadata rows (Nomor, Lampiran, Perihal)
        let meta_rows = [
            ("Nomor", spec.letter_number.as_str(), false),
            (
                "Lampiran",
                spec.attachment
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("-"),
                false,
            ),
            ("Perihal", spec.subject.as_str(), true),
        ];
        let val_x = ml + 82.0;
        let val_chars = (((content_w - 82.0) / char_w).floor() as usize).max(16);
        for (label, val, bold) in meta_rows {
            let wrapped = wrap_single_line(val, val_chars);
            for (i, seg) in wrapped.into_iter().enumerate() {
                if y - line_step < y_min {
                    new_page(&mut pages, &mut y);
                }
                let buf = pages.last_mut().unwrap();
                if i == 0 {
                    draw_text(buf, "F1", body_fs, ml, y - body_fs, label, black);
                    draw_text(buf, "F1", body_fs, ml + 72.0, y - body_fs, ":", black);
                }
                draw_text(
                    buf,
                    if bold { "F2" } else { "F1" },
                    body_fs,
                    val_x,
                    y - body_fs,
                    &seg,
                    black,
                );
                y -= line_step;
            }
        }
        y -= line_step * 0.6;

        // 4. Recipient block
        if let Some(rec) = spec
            .recipient
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let mut rec_lines = vec![format!("Yth. {rec}")];
            if let Some(role) = spec
                .recipient_role
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                rec_lines.push(role.to_string());
            }
            if let Some(addr) = spec
                .recipient_address
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                rec_lines.extend(wrap_single_line(addr, max_chars));
            } else {
                rec_lines.push("di Tempat".to_string());
            }
            for rline in rec_lines {
                if y - line_step < y_min {
                    new_page(&mut pages, &mut y);
                }
                draw_text(
                    pages.last_mut().unwrap(),
                    "F1",
                    body_fs,
                    ml,
                    y - body_fs,
                    &rline,
                    black,
                );
                y -= line_step;
            }
            y -= line_step * 0.7;
        }

        // 5. Body lines with explicit [PAGE_BREAK] support
        for raw_line in &spec.body_lines {
            if raw_line.trim() == "[PAGE_BREAK]" {
                new_page(&mut pages, &mut y);
                continue;
            }
            if raw_line.is_empty() {
                y -= line_step * 0.7;
                if y < y_min {
                    new_page(&mut pages, &mut y);
                }
                continue;
            }
            for seg in wrap_single_line(raw_line, max_chars) {
                if y - line_step < y_min {
                    new_page(&mut pages, &mut y);
                }
                draw_text(
                    pages.last_mut().unwrap(),
                    "F1",
                    body_fs,
                    ml,
                    y - body_fs,
                    &seg,
                    black,
                );
                y -= line_step;
            }
        }

        // 6. Signer blocks (break-inside: avoid)
        if !spec.signers.is_empty() {
            y -= line_step * 1.4;
            let block_h = line_step * 6.5;
            if spec.signer_layout == "stacked" {
                for signer in &spec.signers {
                    if y - block_h < y_min {
                        new_page(&mut pages, &mut y);
                    }
                    let col_w = content_w * 0.45;
                    let col_x = match signer.align.as_deref().unwrap_or("right") {
                        "left" => ml,
                        "center" => ml + (content_w - col_w) / 2.0,
                        _ => ml + content_w - col_w,
                    };
                    draw_signer_block(
                        pages.last_mut().unwrap(),
                        signer,
                        col_x,
                        col_w,
                        y,
                        body_fs,
                        line_step,
                    );
                    y -= block_h + line_step * 0.5;
                }
            } else {
                // side-by-side rows of up to 3 signers per row
                for row in spec.signers.chunks(3) {
                    if y - block_h < y_min {
                        new_page(&mut pages, &mut y);
                    }
                    let count = row.len();
                    let col_w = content_w / count as f64;
                    for (i, signer) in row.iter().enumerate() {
                        let col_x = if count == 1 {
                            match signer.align.as_deref().unwrap_or("right") {
                                "left" => ml,
                                "center" => ml + (content_w - content_w * 0.45) / 2.0,
                                _ => ml + content_w - content_w * 0.45,
                            }
                        } else {
                            ml + i as f64 * col_w
                        };
                        let w = if count == 1 { content_w * 0.45 } else { col_w };
                        draw_signer_block(
                            pages.last_mut().unwrap(),
                            signer,
                            col_x,
                            w,
                            y,
                            body_fs,
                            line_step,
                        );
                    }
                    y -= block_h;
                }
            }
        }

        // 7. QR Verification Block
        if spec.qr.show
            && let Some(url) = spec
                .verification_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            let ec = match spec.qr.error_correction.to_ascii_uppercase().as_str() {
                "L" => EcLevel::L,
                "Q" => EcLevel::Q,
                "H" => EcLevel::H,
                _ => EcLevel::M,
            };
            let qr = QrCode::with_error_correction_level(url, ec)
                .map_err(|e| AppError::Internal(format!("QR encode failed: {e}")))?;
            let qr_pt = pt(spec.qr.size_mm.clamp(14.0, 55.0));
            let (target_page, qr_x, qr_top) = if spec.qr.free_position
                && let (Some(x_mm), Some(y_mm)) = (spec.qr.x_mm, spec.qr.y_mm)
            {
                let max_x = (page_w - mr - qr_pt).max(ml);
                let x = (ml + pt(x_mm.max(0.0))).clamp(ml, max_x);
                let max_top = y_start;
                let min_top = (y_min + qr_pt).min(max_top);
                let top = (y_start - pt(y_mm.max(0.0))).clamp(min_top, max_top);
                (0usize, x, top)
            } else {
                let needed = qr_pt + 30.0;
                if y - needed < y_min {
                    new_page(&mut pages, &mut y);
                }
                let x = match spec.qr.position.as_str() {
                    "center" => ml + (content_w - qr_pt) / 2.0,
                    "right" => ml + content_w - qr_pt,
                    _ => ml,
                };
                (pages.len() - 1, x, y - 6.0)
            };
            let width = qr.width();
            let scale = qr_pt / width as f64;
            let (qr_r, qr_g, qr_b) = parse_hex_rgb(&spec.qr.color);
            let buf = &mut pages[target_page];
            buf.push_str(&format!("{qr_r:.3} {qr_g:.3} {qr_b:.3} rg\n"));
            for (r, modules) in qr.to_colors().chunks(width).enumerate() {
                for (c, color) in modules.iter().enumerate() {
                    if *color == Color::Dark {
                        let rx = qr_x + c as f64 * scale;
                        let ry = qr_top - (r + 1) as f64 * scale;
                        buf.push_str(&format!("{rx:.2} {ry:.2} {scale:.2} {scale:.2} re f\n"));
                    }
                }
            }
            let mut label_y = qr_top - qr_pt - 9.0;
            if let Some(lbl) = spec
                .qr
                .label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                draw_text(buf, "F2", 7.0, qr_x, label_y, lbl, black);
                label_y -= 8.5;
            }
            if let Some(hash) = spec.sha256_hex.as_deref().filter(|s| !s.is_empty()) {
                let short_hash: String = hash.chars().take(16).collect();
                draw_text(
                    buf,
                    "F1",
                    6.0,
                    qr_x,
                    label_y,
                    &format!("SHA-256: {short_hash}..."),
                    (0.35, 0.35, 0.35),
                );
            }
        }

        // 8. Stamp running header, footer, and page numbers onto every page
        let total = pages.len();
        let gray = (0.35, 0.35, 0.35);
        let fit_text = |raw: &str, size: f64, max_w: f64| -> String {
            let clean = raw.split_whitespace().collect::<Vec<_>>().join(" ");
            if approx_width(&clean, size, false) <= max_w {
                return clean;
            }
            let max_chars = ((max_w / (size * 0.50)).floor() as usize).max(4);
            if clean.chars().count() <= max_chars {
                clean
            } else {
                let mut s: String = clean.chars().take(max_chars.saturating_sub(3)).collect();
                s.push_str("...");
                s
            }
        };
        for (idx, buf) in pages.iter_mut().enumerate() {
            if let Some(hdr) = spec
                .header_text
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let fitted = fit_text(hdr, 8.0, content_w);
                let tw = approx_width(&fitted, 8.0, false);
                draw_text(
                    buf,
                    "F1",
                    8.0,
                    ml + ((content_w - tw) / 2.0).max(0.0),
                    header_y,
                    &fitted,
                    gray,
                );
                buf.push_str(&format!(
                    "0.82 0.85 0.88 RG 0.4 w {ml:.2} {:.2} m {:.2} {:.2} l S\n",
                    header_y - 4.0,
                    ml + content_w,
                    header_y - 4.0
                ));
            }
            let pn_text = spec
                .show_page_numbers
                .then(|| format!("Halaman {} dari {total}", idx + 1));
            let pn_w = pn_text
                .as_deref()
                .map(|p| approx_width(p, 8.0, false))
                .unwrap_or(0.0);
            let ftr_opt = spec
                .footer_text
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if ftr_opt.is_some() || pn_text.is_some() {
                buf.push_str(&format!(
                    "0.82 0.85 0.88 RG 0.4 w {ml:.2} {:.2} m {:.2} {:.2} l S\n",
                    footer_y + 10.0,
                    ml + content_w,
                    footer_y + 10.0
                ));
            }
            if let Some(ftr) = ftr_opt {
                let avail_w = if pn_text.is_some() {
                    (content_w - pn_w - 12.0).max(40.0)
                } else {
                    content_w
                };
                let fitted = fit_text(ftr, 8.0, avail_w);
                draw_text(buf, "F1", 8.0, ml, footer_y, &fitted, gray);
            }
            if let Some(pn) = pn_text {
                draw_text(
                    buf,
                    "F1",
                    8.0,
                    ml + (content_w - pn_w).max(0.0),
                    footer_y,
                    &pn,
                    gray,
                );
            }
        }

        // Assemble multi-page PDF 1.4 objects
        // obj 1: Catalog, obj 2: Pages, obj 3: F1 regular, obj 4: F2 bold
        let is_serif = matches!(
            spec.font_family.as_str(),
            "times_new_roman" | "cambria" | "bookman_old_style" | "Times New Roman" | "Cambria"
        );
        let (f1, f2) = if is_serif {
            ("Times-Roman", "Times-Bold")
        } else {
            ("Helvetica", "Helvetica-Bold")
        };
        let mut objects: Vec<Vec<u8>> = Vec::with_capacity(5 + pages.len() * 2);
        objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
        let kids: Vec<String> = (0..pages.len())
            .map(|i| format!("{} 0 R", 5 + i * 2))
            .collect();
        objects.push(
            format!(
                "<< /Type /Pages /Kids [{}] /Count {} >>",
                kids.join(" "),
                pages.len()
            )
            .into_bytes(),
        );
        objects.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{f1} >>").into_bytes());
        objects.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{f2} >>").into_bytes());

        let img_obj_num = image_info.map(|_| 5 + pages.len() * 2);
        for (i, content) in pages.iter().enumerate() {
            let content_obj_num = 6 + i * 2;
            let xobj = if i == 0
                && let Some(inum) = img_obj_num
            {
                format!(" /XObject << /Im0 {inum} 0 R >>")
            } else {
                String::new()
            };
            objects.push(
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >>{xobj} >> /Contents {content_obj_num} 0 R >>"
                )
                .into_bytes(),
            );
            let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
            stream.extend_from_slice(content.as_bytes());
            stream.extend_from_slice(b"\nendstream");
            objects.push(stream);
        }
        if let Some((jw, jh, img_bytes, is_jpeg)) = image_info {
            let filter = if is_jpeg {
                "/DCTDecode"
            } else {
                "/FlateDecode"
            };
            let mut img_obj = format!(
                "<< /Type /XObject /Subtype /Image /Width {jw} /Height {jh} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter {filter} /Length {} >>\nstream\n",
                img_bytes.len()
            )
            .into_bytes();
            img_obj.extend_from_slice(img_bytes);
            img_obj.extend_from_slice(b"\nendstream");
            objects.push(img_obj);
        }

        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::with_capacity(objects.len());
        for (index, object) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
            pdf.extend_from_slice(object);
            pdf.extend_from_slice(b"\nendobj\n");
        }
        let xref_offset = pdf.len();
        pdf.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        pdf.extend_from_slice(b"0000000000 65535 f \n");
        for offset in offsets {
            pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
                objects.len() + 1,
                xref_offset
            )
            .as_bytes(),
        );
        Ok(pdf)
    }
}

fn parse_hex_rgb(hex: &str) -> (f64, f64, f64) {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        )
    {
        return (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
    }
    (0.0, 0.0, 0.0)
}

fn wrap_single_line(raw: &str, max_chars: usize) -> Vec<String> {
    let words: Vec<&str> = raw.split_whitespace().collect();
    if words.is_empty() {
        return vec![String::new()];
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in words {
        if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > max_chars {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn draw_signer_block(
    buf: &mut String,
    signer: &LetterPdfSigner,
    col_x: f64,
    col_w: f64,
    top_y: f64,
    fs: f64,
    line_step: f64,
) {
    let center_line = |buf: &mut String, font: &str, size: f64, yy: f64, text: &str| {
        let factor = if font == "F2" { 0.55 } else { 0.50 };
        let tw = text.chars().count() as f64 * size * factor;
        let x = col_x + ((col_w - tw) / 2.0).max(0.0);
        buf.push_str(&format!(
            "0 0 0 rg\nBT /{font} {size:.2} Tf {x:.2} {yy:.2} Td ({}) Tj ET\n",
            escape_pdf_text(text)
        ));
        (x, tw)
    };
    let mut yy = top_y - fs;
    if let Some(op) = signer
        .opening_phrase
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        center_line(buf, "F1", fs, yy, op);
        yy -= line_step;
    }
    center_line(buf, "F1", fs, yy, &signer.role_title);
    yy -= line_step * 3.1;
    let (nx, nw) = center_line(buf, "F2", fs, yy, &signer.full_name);
    buf.push_str(&format!(
        "0 0 0 RG 0.7 w {nx:.2} {:.2} m {:.2} {:.2} l S\n",
        yy - 1.5,
        nx + nw,
        yy - 1.5
    ));
    yy -= line_step * 0.9;
    let small = (fs - 1.5).max(7.0);
    if let Some(rank) = signer
        .rank_title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        center_line(buf, "F1", small, yy, rank);
        yy -= small * 1.25;
    }
    if let Some(id_num) = signer
        .identity_number
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let lbl = signer
            .identity_label
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("NIP");
        center_line(buf, "F1", small, yy, &format!("{lbl}. {id_num}"));
        yy -= small * 1.25;
    }
    if let Some(extra) = signer
        .extra_info
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        center_line(buf, "F1", (small - 0.5).max(6.5), yy, extra);
    }
}

/// Turns a letter body (plain text or the sanitized HTML written by the web letter editor)
/// into wrapped plain-text lines for the minimal PDF. Tags are dropped, block tags become
/// line breaks and the common entities are decoded.
pub fn body_text_lines(content: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let mut text = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(at) = rest.find('<') {
        text.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        // Only `<name ...>` or `</name>` closed before the next `<` or line break is a
        // tag; anything else (e.g. "Nilai < 75") is text and stays.
        let starts_like_tag = after
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '/');
        let close = after.find(['>', '<', '\n']);
        let Some(end) = close.filter(|&i| starts_like_tag && after.as_bytes()[i] == b'>') else {
            text.push('<');
            rest = after;
            continue;
        };
        let tag = &after[..end];
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        if matches!(
            name.as_str(),
            "br" | "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "ul" | "ol" | "table"
        ) {
            text.push('\n');
        } else if matches!(name.as_str(), "td" | "th") {
            text.push(' ');
        }
        rest = &after[end + 1..];
    }
    text.push_str(rest);
    let text = text
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");

    let mut lines = Vec::new();
    for raw in text.lines() {
        let words: Vec<&str> = raw.split_whitespace().collect();
        if words.is_empty() {
            if lines.last().is_some_and(|l: &String| !l.is_empty()) {
                lines.push(String::new());
            }
            continue;
        }
        let mut current = String::new();
        for word in words {
            if !current.is_empty() && current.chars().count() + 1 + word.chars().count() > max_chars
            {
                lines.push(std::mem::take(&mut current));
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
        lines.push(current);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            last.push_str(" ...");
        }
    }
    lines
}

fn parse_jpeg_dims(bytes: &[u8]) -> Option<(u16, u16)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut i = 2;
    while i + 9 < bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = bytes[i + 1];
        if matches!(marker, 0xC0..=0xC2) {
            let h = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]);
            let w = u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]);
            return (w > 0 && h > 0).then_some((w, h));
        }
        if matches!(marker, 0xD8 | 0xD9 | 0x01) {
            i += 2;
            continue;
        }
        let seg_len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        if seg_len < 2 {
            return None;
        }
        i += 2 + seg_len;
    }
    None
}

fn escape_pdf_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\u{2013}' | '\u{2014}' => out.push('-'),
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201C}' | '\u{201D}' => out.push('"'),
            '\u{2022}' => out.push('*'),
            '\u{2026}' => out.push_str("..."),
            '\u{00A0}' => out.push(' '),
            other if other.is_ascii() => out.push(other),
            _ => out.push(' '),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_text_lines_strips_html_and_wraps() {
        let lines = body_text_lines(
            "<p>Dengan hormat,</p><p>Kami &amp; panitia <b>mengundang</b> Bapak/Ibu hadir.</p>",
            20,
            10,
        );
        assert_eq!(
            lines,
            vec![
                "Dengan hormat,",
                "",
                "Kami & panitia",
                "mengundang Bapak/Ibu",
                "hadir."
            ]
        );
        assert_eq!(
            body_text_lines("Nilai < 75 dan a<b <b>tebal</b> 3 <", 80, 5),
            vec!["Nilai < 75 dan a<b tebal 3 <"]
        );
        let plain = body_text_lines("baris satu\nbaris dua", 80, 1);
        assert_eq!(plain, vec!["baris satu ..."]);
    }

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            DocumentPdfQrEngine::sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn builds_pdf_with_hash_and_qr_modules() {
        let hash = DocumentPdfQrEngine::sha256_hex(b"dokumen");
        let url =
            DocumentPdfQrEngine::verification_url("https://edutren.id/", Uuid::now_v7(), &hash);
        let pdf = DocumentPdfQrEngine::build_pdf("Surat Keterangan", &["Diterbitkan"], &hash, &url)
            .expect("PDF should build");
        let text = String::from_utf8_lossy(&pdf);

        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("%%EOF"));
        assert!(text.contains(&format!("SHA-256: {hash}")));
        assert!(text.contains(" re f\n"));
        assert!(text.contains(url.trim_end_matches('/')));
    }

    #[test]
    fn xref_offset_points_to_xref_table() {
        let pdf = DocumentPdfQrEngine::build_pdf("Surat", &[], "abc", "https://edutren.id/v/1")
            .expect("PDF should build");
        let text = String::from_utf8_lossy(&pdf);
        let offset: usize = text
            .split("startxref\n")
            .nth(1)
            .and_then(|rest| rest.lines().next())
            .and_then(|value| value.parse().ok())
            .expect("startxref must be numeric");
        assert!(pdf[offset..].starts_with(b"xref"));
    }

    #[test]
    fn builds_multipage_letter_pdf_with_signers_and_qr() {
        let mut body_lines = vec!["Paragraf pembuka surat.".to_string()];
        body_lines.push("[PAGE_BREAK]".to_string());
        body_lines.push("Isi halaman kedua.".to_string());
        let spec = LetterPdfSpec {
            width_mm: 210.0,
            height_mm: 297.0,
            margin_top_mm: 20.0,
            margin_right_mm: 20.0,
            margin_bottom_mm: 20.0,
            margin_left_mm: 25.0,
            font_family: "times_new_roman".into(),
            font_size_pt: 11.0,
            line_height: 1.4,
            letterhead_image: None,
            letterhead_is_banner: false,
            letterhead_width_mm: None,
            letterhead_height_mm: None,
            letterhead_lines: vec![
                ("YAYASAN EDUTREN".into(), 14.0, true),
                ("Jl. Pendidikan No. 1".into(), 9.0, false),
            ],
            letterhead_align: "center".into(),
            letterhead_color: "#0B6B4E".into(),
            rule_style: "thick_thin".into(),
            rule_thickness_mm: 0.8,
            rule_color: "#0B6B4E".into(),
            header_text: Some("Dokumen Resmi".into()),
            footer_text: Some("Arsip Yayasan".into()),
            show_page_numbers: true,
            place: Some("Jakarta".into()),
            letter_date: "21 Desember 2026".into(),
            letter_number: "015/HUMAS/UND/XII/2026".into(),
            attachment: Some("1 berkas".into()),
            subject: "Undangan Rapat".into(),
            recipient: Some("Bapak/Ibu Guru".into()),
            recipient_role: None,
            recipient_address: None,
            body_lines,
            signers: vec![
                LetterPdfSigner {
                    opening_phrase: Some("Mengetahui,".into()),
                    role_title: "Ketua Yayasan".into(),
                    full_name: "H. Ahmad".into(),
                    identity_label: Some("NIY".into()),
                    identity_number: Some("12345".into()),
                    rank_title: None,
                    extra_info: None,
                    align: Some("left".into()),
                },
                LetterPdfSigner {
                    opening_phrase: Some("Hormat kami,".into()),
                    role_title: "Sekretaris".into(),
                    full_name: "Siti Aminah".into(),
                    identity_label: Some("NIP".into()),
                    identity_number: Some("67890".into()),
                    rank_title: None,
                    extra_info: None,
                    align: Some("right".into()),
                },
            ],
            signer_layout: "side_by_side".into(),
            qr: LetterPdfQrConfig {
                show: true,
                size_mm: 24.0,
                position: "left".into(),
                free_position: false,
                x_mm: None,
                y_mm: None,
                error_correction: "H".into(),
                color: "#0B6B4E".into(),
                label: Some("Pindai verifikasi".into()),
            },
            sha256_hex: Some("abcdef1234567890".into()),
            verification_url: Some("https://edutren.id/verify/token/xyz".into()),
        };
        let pdf = DocumentPdfQrEngine::build_letter_pdf(&spec).expect("letter PDF should build");
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/Count 2"));
        assert!(text.contains("Dokumen Resmi"));
        assert!(text.contains("Arsip Yayasan"));
        assert!(text.contains("Halaman 1 dari 2"));
        assert!(text.contains("Halaman 2 dari 2"));
        assert!(text.contains("Pindai verifikasi"));
        assert!(text.contains("re f\n"));
        let offset: usize = text
            .split("startxref\n")
            .nth(1)
            .and_then(|rest| rest.lines().next())
            .and_then(|value| value.parse().ok())
            .expect("startxref must be numeric");
        assert!(pdf[offset..].starts_with(b"xref"));
    }

    #[test]
    fn embeds_png_banner_and_clamps_header_footer_with_small_margins() {
        let png = crate::encode_rgb_png(2, 2, &[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255])
            .expect("sample png");
        let img = decode_png_to_pdf_rgb(&png).expect("png decode");
        let spec = LetterPdfSpec {
            width_mm: 210.0,
            height_mm: 297.0,
            margin_top_mm: 0.0,
            margin_right_mm: 15.0,
            margin_bottom_mm: 0.0,
            margin_left_mm: 15.0,
            font_family: "arial".into(),
            font_size_pt: 11.0,
            line_height: 1.4,
            letterhead_image: Some(img),
            letterhead_is_banner: true,
            letterhead_width_mm: Some(180.0),
            letterhead_height_mm: Some(30.0),
            letterhead_lines: vec![],
            letterhead_align: "center".into(),
            letterhead_color: "#000000".into(),
            rule_style: "double".into(),
            rule_thickness_mm: 0.6,
            rule_color: "#000000".into(),
            header_text: Some("Header Atas Resmi".into()),
            footer_text: Some(
                "Footer panjang sekali yang harus dipotong rapi agar tidak bertumpuk dengan nomor halaman".into(),
            ),
            show_page_numbers: true,
            place: Some("Bandung".into()),
            letter_date: "22 Desember 2026".into(),
            letter_number: "001/TEST/2026".into(),
            attachment: None,
            subject: "Uji Kop PNG".into(),
            recipient: None,
            recipient_role: None,
            recipient_address: None,
            body_lines: vec!["Isi uji.".into()],
            signers: vec![],
            signer_layout: "side_by_side".into(),
            qr: LetterPdfQrConfig::default(),
            sha256_hex: None,
            verification_url: None,
        };
        let pdf = DocumentPdfQrEngine::build_letter_pdf(&spec).expect("PDF builds");
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Filter /FlateDecode"));
        assert!(text.contains("Header Atas Resmi"));
        assert!(text.contains("Footer panjang sekali"));
        assert!(text.contains("Halaman 1 dari 1"));
    }
}
