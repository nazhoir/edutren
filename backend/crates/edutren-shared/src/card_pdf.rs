//! Server-side multi-card ID Card sheet PDF generator (zero extra dependencies).
//!
//! Draws crisp vector cards on A4/F4/Letter/custom sheets with configurable gap,
//! crop marks, mirrored backs for double-sided printing, holder metadata, vector QR
//! codes (pointing to public verification tokens), and vector Code 128B barcodes.

use qrcode::{EcLevel, QrCode, types::Color};

use crate::AppError;

#[derive(Debug, Clone)]
pub struct CardSheetCard {
    pub holder_name: String,
    pub role_label: String,
    pub number: Option<String>,
    pub unit: Option<String>,
    pub valid_until: Option<String>,
    pub card_uid: Option<String>,
    pub verify_url: String,
}

#[derive(Debug, Clone)]
pub struct CardSheetPdfSpec {
    pub sheet_width_mm: f64,
    pub sheet_height_mm: f64,
    pub margin_mm: f64,
    pub card_width_mm: f64,
    pub card_height_mm: f64,
    pub gap_mm: f64,
    pub cut_marks: bool,
    pub include_back: bool,
    pub institution_name: String,
    pub accent_hex: String,
    pub cards: Vec<CardSheetCard>,
}

const CODE128_PATTERNS: [&str; 107] = [
    "212222", "222122", "222221", "121223", "121322", "131222", "122213", "122312", "132212",
    "221213", "221312", "231212", "112232", "122132", "122231", "113222", "123122", "123221",
    "223211", "221132", "221231", "213212", "223112", "312131", "311222", "321122", "321221",
    "312212", "322112", "322211", "212123", "212321", "232121", "111323", "131123", "131321",
    "112313", "132113", "132311", "211313", "231113", "231311", "112133", "112331", "132131",
    "113123", "113321", "133121", "313121", "211331", "231131", "213113", "213311", "213131",
    "311123", "311321", "331121", "312113", "312311", "332111", "314111", "221411", "431111",
    "111224", "111422", "121124", "121421", "141122", "141221", "112214", "112412", "122114",
    "122411", "142112", "142211", "241211", "221114", "413111", "241112", "134111", "111242",
    "121142", "121241", "114212", "124112", "124211", "411212", "421112", "421211", "212141",
    "214121", "412121", "111143", "111341", "131141", "114113", "114311", "411113", "411311",
    "113141", "114131", "311141", "411131", "211412", "211214", "211232", "2331112",
];

fn encode_code128b(raw: &str) -> Vec<u8> {
    let cleaned: String = raw
        .chars()
        .filter(|c| (' '..='~').contains(c))
        .take(36)
        .collect();
    let text = if cleaned.is_empty() {
        "EDUTREN"
    } else {
        cleaned.as_str()
    };
    let mut codes = vec![104usize]; // Start B
    let mut sum = 104usize;
    for (i, b) in text.bytes().enumerate() {
        let v = (b - 32) as usize;
        codes.push(v);
        sum += v * (i + 1);
    }
    codes.push(sum % 103);
    codes.push(106); // Stop
    let mut bars = Vec::new();
    for code in codes {
        for ch in CODE128_PATTERNS[code].bytes() {
            bars.push(ch - b'0');
        }
    }
    bars
}

fn pdf_esc(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let c = match ch {
            '\u{2013}' | '\u{2014}' => '-',
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201C}' | '\u{201D}' => '"',
            '\u{00A0}' => ' ',
            other if other.is_ascii() => other,
            _ => ' ',
        };
        match c {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            _ => out.push(c),
        }
    }
    out
}

fn hex_rgb(hex: &str) -> (f64, f64, f64) {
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
    (0.043, 0.420, 0.306) // #0B6B4E
}

/// Builds a multi-page PDF 1.4 print sheet of ID cards.
pub fn build_card_sheet_pdf(spec: &CardSheetPdfSpec) -> Result<Vec<u8>, AppError> {
    if spec.cards.is_empty() {
        return Err(AppError::bad_request(
            "CARD_SHEET_EMPTY",
            "Minimal satu kartu diperlukan untuk mencetak lembar PDF.",
        ));
    }
    let pt = |mm: f64| mm * 2.834645669;
    let sw = spec.sheet_width_mm.clamp(100.0, 600.0);
    let sh = spec.sheet_height_mm.clamp(100.0, 600.0);
    let m = spec.margin_mm.clamp(2.0, 40.0);
    let cw = spec.card_width_mm.clamp(30.0, 200.0);
    let ch = spec.card_height_mm.clamp(30.0, 200.0);
    let gap = spec.gap_mm.clamp(0.0, 20.0);
    let content_w = (sw - 2.0 * m).max(cw);
    let content_h = (sh - 2.0 * m).max(ch);
    let cols = (((content_w + gap) / (cw + gap)).floor() as usize).max(1);
    let rows = (((content_h + gap) / (ch + gap)).floor() as usize).max(1);
    let per_page = cols * rows;
    let used_w = cols as f64 * cw + (cols.saturating_sub(1)) as f64 * gap;
    let offset_x = ((content_w - used_w) / 2.0).max(0.0);

    let accent = hex_rgb(&spec.accent_hex);
    let gold = (0.914, 0.635, 0.231); // #E9A23B
    let page_w = pt(sw);
    let page_h = pt(sh);

    let mut pages: Vec<String> = Vec::new();
    for chunk in spec.cards.chunks(per_page) {
        // Front side page
        let mut front = String::new();
        for (i, card) in chunk.iter().enumerate() {
            let row = i / cols;
            let col = i % cols;
            let x_mm = m + offset_x + col as f64 * (cw + gap);
            let y_top_mm = m + row as f64 * (ch + gap);
            let x = pt(x_mm);
            let y_bot = page_h - pt(y_top_mm + ch);
            let w = pt(cw);
            let h = pt(ch);

            // Card border & header band
            front.push_str(&format!(
                "1 1 1 rg {x:.2} {y_bot:.2} {w:.2} {h:.2} re f\n\
                 0.78 0.80 0.79 RG 0.4 w {x:.2} {y_bot:.2} {w:.2} {h:.2} re S\n\
                 {:.3} {:.3} {:.3} rg {x:.2} {:.2} {w:.2} {:.2} re f\n\
                 {:.3} {:.3} {:.3} rg {x:.2} {:.2} {w:.2} {:.2} re f\n",
                accent.0,
                accent.1,
                accent.2,
                y_bot + h - pt(11.0),
                pt(11.0),
                gold.0,
                gold.1,
                gold.2,
                y_bot + h - pt(12.2),
                pt(1.2),
            ));
            // Footer band
            front.push_str(&format!(
                "{:.3} {:.3} {:.3} rg {x:.2} {y_bot:.2} {w:.2} {:.2} re f\n",
                accent.0,
                accent.1,
                accent.2,
                pt(4.5),
            ));
            // Institution & title
            front.push_str(&format!(
                "1 1 1 rg BT /F2 8.0 Tf {:.2} {:.2} Td ({}) Tj ET\n\
                 0.90 0.96 0.93 rg BT /F1 5.5 Tf {:.2} {:.2} Td (KARTU IDENTITAS) Tj ET\n",
                x + pt(3.0),
                y_bot + h - pt(5.5),
                pdf_esc(&spec.institution_name.chars().take(34).collect::<String>()),
                x + pt(3.0),
                y_bot + h - pt(9.0),
            ));
            // Photo placeholder box
            front.push_str(&format!(
                "0.94 0.96 0.95 rg {:.2} {:.2} {:.2} {:.2} re f\n\
                 0.62 0.67 0.64 RG 0.4 w {:.2} {:.2} {:.2} {:.2} re S\n\
                 0.42 0.48 0.45 rg BT /F1 5.5 Tf {:.2} {:.2} Td (FOTO) Tj ET\n",
                x + pt(3.5),
                y_bot + h - pt(38.0),
                pt(17.5),
                pt(22.5),
                x + pt(3.5),
                y_bot + h - pt(38.0),
                pt(17.5),
                pt(22.5),
                x + pt(8.5),
                y_bot + h - pt(27.5),
            ));
            // Holder text fields
            let tx = x + pt(23.5);
            front.push_str(&format!(
                "0.07 0.14 0.11 rg BT /F2 8.2 Tf {tx:.2} {:.2} Td ({}) Tj ET\n",
                y_bot + h - pt(19.5),
                pdf_esc(&card.holder_name.chars().take(26).collect::<String>()),
            ));
            if let Some(num) = card.number.as_deref().filter(|s| !s.is_empty()) {
                front.push_str(&format!(
                    "0.12 0.18 0.16 rg BT /F1 6.5 Tf {tx:.2} {:.2} Td ({}) Tj ET\n",
                    y_bot + h - pt(24.0),
                    pdf_esc(num),
                ));
            }
            if let Some(unit) = card.unit.as_deref().filter(|s| !s.is_empty()) {
                front.push_str(&format!(
                    "0.30 0.36 0.33 rg BT /F1 6.2 Tf {tx:.2} {:.2} Td ({}) Tj ET\n",
                    y_bot + h - pt(28.0),
                    pdf_esc(unit),
                ));
            }
            front.push_str(&format!(
                "{:.3} {:.3} {:.3} rg BT /F2 6.0 Tf {tx:.2} {:.2} Td ({}) Tj ET\n",
                accent.0,
                accent.1,
                accent.2,
                y_bot + h - pt(32.0),
                pdf_esc(&card.role_label),
            ));
            // Vector Code 128B barcode
            let bc_val = card
                .number
                .as_deref()
                .or(card.card_uid.as_deref())
                .unwrap_or("EDUTREN");
            let bars = encode_code128b(bc_val);
            let total_units: u32 = bars.iter().map(|&u| u as u32).sum();
            let bc_w = pt(36.0);
            let bc_h = pt(6.5);
            let unit_w = bc_w / total_units.max(1) as f64;
            let mut bx = x + pt(23.5);
            let by = y_bot + pt(6.2);
            front.push_str("0 0 0 rg\n");
            for (bi, &width_units) in bars.iter().enumerate() {
                let bw = width_units as f64 * unit_w;
                if bi % 2 == 0 {
                    front.push_str(&format!("{bx:.2} {by:.2} {bw:.2} {bc_h:.2} re f\n"));
                }
                bx += bw;
            }
            // Vector QR code
            let qr = QrCode::with_error_correction_level(&card.verify_url, EcLevel::M)
                .map_err(|e| AppError::Internal(format!("QR encode failed: {e}")))?;
            let q_n = qr.width();
            let q_pt = pt(17.5);
            let q_x = x + w - pt(20.5);
            let q_top = y_bot + h - pt(15.5);
            let q_scale = q_pt / q_n as f64;
            front.push_str("0 0 0 rg\n");
            for (r, row_colors) in qr.to_colors().chunks(q_n).enumerate() {
                for (c, color) in row_colors.iter().enumerate() {
                    if *color == Color::Dark {
                        let rx = q_x + c as f64 * q_scale;
                        let ry = q_top - (r + 1) as f64 * q_scale;
                        front
                            .push_str(&format!("{rx:.2} {ry:.2} {q_scale:.2} {q_scale:.2} re f\n"));
                    }
                }
            }
            // Validity line
            let valid_txt = card
                .valid_until
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(|d| format!("Berlaku s.d. {d}"))
                .unwrap_or_else(|| "Berlaku selama aktif".to_string());
            front.push_str(&format!(
                "1 1 1 rg BT /F1 5.0 Tf {:.2} {:.2} Td ({}) Tj ET\n",
                x + pt(3.0),
                y_bot + pt(1.5),
                pdf_esc(&valid_txt),
            ));
            if spec.cut_marks {
                draw_cut_marks(&mut front, x, y_bot, w, h, pt(2.0));
            }
        }
        pages.push(front);

        // Mirrored back side page
        if spec.include_back {
            let mut back = String::new();
            for (i, card) in chunk.iter().enumerate() {
                let row = i / cols;
                let col = cols - 1 - (i % cols); // mirror horizontally for duplex flip
                let x_mm = m + offset_x + col as f64 * (cw + gap);
                let y_top_mm = m + row as f64 * (ch + gap);
                let x = pt(x_mm);
                let y_bot = page_h - pt(y_top_mm + ch);
                let w = pt(cw);
                let h = pt(ch);
                back.push_str(&format!(
                    "1 1 1 rg {x:.2} {y_bot:.2} {w:.2} {h:.2} re f\n\
                     0.78 0.80 0.79 RG 0.4 w {x:.2} {y_bot:.2} {w:.2} {h:.2} re S\n\
                     {:.3} {:.3} {:.3} rg {x:.2} {:.2} {w:.2} {:.2} re f\n\
                     {:.3} {:.3} {:.3} rg {x:.2} {y_bot:.2} {w:.2} {:.2} re f\n",
                    accent.0,
                    accent.1,
                    accent.2,
                    y_bot + h - pt(3.0),
                    pt(3.0),
                    gold.0,
                    gold.1,
                    gold.2,
                    pt(2.5),
                ));
                back.push_str(&format!(
                    "0.07 0.14 0.11 rg BT /F2 7.5 Tf {:.2} {:.2} Td (KETENTUAN KARTU) Tj ET\n\
                     0.20 0.25 0.22 rg BT /F1 5.5 Tf {:.2} {:.2} Td (1. Kartu milik lembaga dan wajib dibawa saat kegiatan.) Tj ET\n\
                     BT /F1 5.5 Tf {:.2} {:.2} Td (2. Kartu tidak dapat dipindahtangankan.) Tj ET\n\
                     BT /F1 5.5 Tf {:.2} {:.2} Td (3. Bila menemukan kartu ini, kembalikan ke kantor.) Tj ET\n",
                    x + pt(4.0),
                    y_bot + h - pt(9.0),
                    x + pt(4.0),
                    y_bot + h - pt(15.0),
                    x + pt(4.0),
                    y_bot + h - pt(19.0),
                    x + pt(4.0),
                    y_bot + h - pt(23.0),
                ));
                let qr = QrCode::with_error_correction_level(&card.verify_url, EcLevel::M)
                    .map_err(|e| AppError::Internal(format!("QR encode failed: {e}")))?;
                let q_n = qr.width();
                let q_pt = pt(16.0);
                let q_x = x + w - pt(20.0);
                let q_top = y_bot + h - pt(10.0);
                let q_scale = q_pt / q_n as f64;
                back.push_str("0 0 0 rg\n");
                for (r, row_colors) in qr.to_colors().chunks(q_n).enumerate() {
                    for (c, color) in row_colors.iter().enumerate() {
                        if *color == Color::Dark {
                            let rx = q_x + c as f64 * q_scale;
                            let ry = q_top - (r + 1) as f64 * q_scale;
                            back.push_str(&format!(
                                "{rx:.2} {ry:.2} {q_scale:.2} {q_scale:.2} re f\n"
                            ));
                        }
                    }
                }
                if spec.cut_marks {
                    draw_cut_marks(&mut back, x, y_bot, w, h, pt(2.0));
                }
            }
            pages.push(back);
        }
    }

    // Assemble PDF 1.4
    let mut objects: Vec<Vec<u8>> = Vec::with_capacity(4 + pages.len() * 2);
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
    objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec());
    objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_vec());
    for (i, content) in pages.iter().enumerate() {
        let cid = 6 + i * 2;
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {cid} 0 R >>"
            )
            .into_bytes(),
        );
        let mut s = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        s.extend_from_slice(content.as_bytes());
        s.extend_from_slice(b"\nendstream");
        objects.push(s);
    }

    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (i, obj) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend_from_slice(obj);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref_offset = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for off in offsets {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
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

fn draw_cut_marks(buf: &mut String, x: f64, y: f64, w: f64, h: f64, len: f64) {
    let off = 2.0;
    let x1 = x - off - len;
    let x2 = x - off;
    let x3 = x + w + off;
    let x4 = x + w + off + len;
    let y1 = y - off - len;
    let y2 = y - off;
    let y3 = y + h + off;
    let y4 = y + h + off + len;
    let xr = x + w;
    let yt = y + h;
    buf.push_str(&format!(
        "0 0 0 RG 0.3 w \
         {x1:.2} {y:.2} m {x2:.2} {y:.2} l S \
         {x:.2} {y1:.2} m {x:.2} {y2:.2} l S \
         {x3:.2} {y:.2} m {x4:.2} {y:.2} l S \
         {xr:.2} {y1:.2} m {xr:.2} {y2:.2} l S \
         {x1:.2} {yt:.2} m {x2:.2} {yt:.2} l S \
         {x:.2} {y3:.2} m {x:.2} {y4:.2} l S \
         {x3:.2} {yt:.2} m {x4:.2} {yt:.2} l S \
         {xr:.2} {y3:.2} m {xr:.2} {y4:.2} l S\n"
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_duplex_card_sheet_pdf_with_qr_and_barcode() {
        let spec = CardSheetPdfSpec {
            sheet_width_mm: 210.0,
            sheet_height_mm: 297.0,
            margin_mm: 10.0,
            card_width_mm: 85.6,
            card_height_mm: 54.0,
            gap_mm: 4.0,
            cut_marks: true,
            include_back: true,
            institution_name: "MA Contoh".into(),
            accent_hex: "#0B6B4E".into(),
            cards: vec![CardSheetCard {
                holder_name: "Ahmad Fauzan".into(),
                role_label: "Siswa".into(),
                number: Some("2026070123".into()),
                unit: Some("VII A".into()),
                valid_until: Some("30 Juni 2029".into()),
                card_uid: Some("ABC123".into()),
                verify_url: "https://edutren.id/verify/card/tok123".into(),
            }],
        };
        let pdf = build_card_sheet_pdf(&spec).expect("sheet pdf should build");
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/Count 2"));
        assert!(text.contains("Ahmad Fauzan"));
        assert!(text.contains("KETENTUAN KARTU"));
        let off: usize = text
            .split("startxref\n")
            .nth(1)
            .and_then(|s| s.lines().next())
            .and_then(|s| s.parse().ok())
            .expect("numeric startxref");
        assert!(pdf[off..].starts_with(b"xref"));
    }
}
