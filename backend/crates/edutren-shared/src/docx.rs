//! Real OOXML (`.docx`) writer for letters using `zip` (zero extra dependencies).
//!
//! Embeds page dimensions/margins, running header/footer (`word/header1.xml`,
//! `word/footer1.xml` with Word `PAGE`/`NUMPAGES` fields), letterhead text and raster
//! images (logo / banner), metadata table, recipient block, body paragraphs with explicit
//! page breaks, multi-signer blocks with signature/stamp images, and a real scannable
//! QR code PNG.

use std::io::{Cursor, Write};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{AppError, png_qr::encode_qr_png};

#[derive(Debug, Clone)]
pub struct DocxImage {
    /// Raw PNG (`image/png`) or JPEG (`image/jpeg`) bytes.
    pub bytes: Vec<u8>,
    /// File extension without dot: `"png"` or `"jpeg"`.
    pub ext: String,
    pub width_mm: f64,
    pub height_mm: f64,
}

#[derive(Debug, Clone)]
pub struct DocxSigner {
    pub opening_phrase: Option<String>,
    pub role_title: String,
    pub full_name: String,
    pub identity_label: Option<String>,
    pub identity_number: Option<String>,
    pub rank_title: Option<String>,
    pub extra_info: Option<String>,
    pub signature_image: Option<DocxImage>,
    pub stamp_image: Option<DocxImage>,
}

#[derive(Debug, Clone)]
pub struct DocxLetterSpec {
    pub width_mm: f64,
    pub height_mm: f64,
    pub margin_top_mm: f64,
    pub margin_right_mm: f64,
    pub margin_bottom_mm: f64,
    pub margin_left_mm: f64,
    pub font_family: String,
    pub font_size_pt: f64,
    pub letterhead_lines: Vec<String>,
    pub letterhead_logo: Option<DocxImage>,
    pub letterhead_banner: Option<DocxImage>,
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
    /// Body paragraphs; `"[PAGE_BREAK]"` inserts a real OOXML page break.
    pub body_paragraphs: Vec<String>,
    pub signers: Vec<DocxSigner>,
    pub verification_url: Option<String>,
    pub qr_size_mm: f64,
    pub qr_error_correction: String,
    pub qr_color: String,
    pub qr_label: Option<String>,
}

struct MediaCollector {
    items: Vec<(String, String, Vec<u8>)>, // (rel_id, media_filename, bytes)
}

impl MediaCollector {
    fn new() -> Self {
        Self { items: Vec::new() }
    }

    fn add(&mut self, img: &DocxImage) -> String {
        let idx = self.items.len() + 1;
        let rel_id = format!("rImg{idx}");
        let ext = if img.ext == "jpeg" || img.ext == "jpg" {
            "jpeg"
        } else {
            "png"
        };
        let filename = format!("image{idx}.{ext}");
        self.items
            .push((rel_id.clone(), filename, img.bytes.clone()));
        rel_id
    }

    fn rels_xml(&self) -> String {
        let mut out = String::new();
        for (rel_id, filename, _) in &self.items {
            out.push_str(&format!(
                r#"<Relationship Id="{rel_id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/{filename}"/>"#
            ));
        }
        out
    }
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn mm_to_twips(mm: f64) -> i64 {
    (mm * 56.6929133858).round() as i64
}

fn mm_to_emu(mm: f64) -> i64 {
    (mm * 36_000.0).round() as i64
}

fn parse_hex_rgb(hex: &str) -> (u8, u8, u8) {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        )
    {
        return (r, g, b);
    }
    (0, 0, 0)
}

fn paragraph_xml(
    text: &str,
    bold: bool,
    align: &str,
    size_half_pt: i64,
    space_after: i64,
) -> String {
    let b = if bold { "<w:b/>" } else { "" };
    format!(
        r#"<w:p><w:pPr><w:jc w:val="{align}"/><w:spacing w:after="{space_after}"/></w:pPr><w:r><w:rPr>{b}<w:sz w:val="{size_half_pt}"/><w:szCs w:val="{size_half_pt}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        xml_escape(text)
    )
}

fn inline_image_xml(
    rel_id: &str,
    doc_pr_id: usize,
    name: &str,
    width_mm: f64,
    height_mm: f64,
) -> String {
    let cx = mm_to_emu(width_mm.clamp(6.0, 200.0));
    let cy = mm_to_emu(height_mm.clamp(6.0, 120.0));
    let safe_name = xml_escape(name);
    format!(
        r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{cx}" cy="{cy}"/><wp:docPr id="{doc_pr_id}" name="{safe_name}"/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="{doc_pr_id}" name="{safe_name}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{rel_id}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
    )
}

/// Builds a valid `.docx` archive in memory with headers, footers, page numbers,
/// embedded letterhead/signature/stamp images, and a scannable QR code PNG.
pub fn build_letter_docx(spec: &DocxLetterSpec) -> Result<Vec<u8>, AppError> {
    let mut buf = Cursor::new(Vec::new());
    let mut zip = ZipWriter::new(&mut buf);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut media = MediaCollector::new();
    let mut img_seq = 1usize;

    let font_half_pt = (spec.font_size_pt * 2.0).round().clamp(16.0, 36.0) as i64;
    let w_twips = mm_to_twips(spec.width_mm.clamp(100.0, 600.0));
    let h_twips = mm_to_twips(spec.height_mm.clamp(100.0, 600.0));
    let mt = mm_to_twips(spec.margin_top_mm.clamp(0.0, 60.0));
    let mr = mm_to_twips(spec.margin_right_mm.clamp(0.0, 60.0));
    let mb = mm_to_twips(spec.margin_bottom_mm.clamp(0.0, 60.0));
    let ml = mm_to_twips(spec.margin_left_mm.clamp(0.0, 60.0));

    let mut body = String::new();

    // Letterhead banner (IMAGE mode) or logo + lines (MANUAL mode)
    if let Some(banner) = &spec.letterhead_banner {
        let rid = media.add(banner);
        let run = inline_image_xml(&rid, img_seq, "KopSurat", banner.width_mm, banner.height_mm);
        img_seq += 1;
        body.push_str(&format!(
            r#"<w:p><w:pPr><w:jc w:val="center"/><w:spacing w:after="160"/></w:pPr>{run}</w:p>"#
        ));
    } else if spec.letterhead_logo.is_some() || !spec.letterhead_lines.is_empty() {
        if let Some(logo) = &spec.letterhead_logo {
            let rid = media.add(logo);
            let run = inline_image_xml(&rid, img_seq, "Logo", logo.width_mm, logo.height_mm);
            img_seq += 1;
            body.push_str(
                r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/><w:tblBorders><w:top w:val="none"/><w:left w:val="none"/><w:bottom w:val="none"/><w:right w:val="none"/><w:insideH w:val="none"/><w:insideV w:val="none"/></w:tblBorders></w:tblPr><w:tr>"#,
            );
            body.push_str(&format!(
                r#"<w:tc><w:tcPr><w:tcW w:w="1500" w:type="dxa"/></w:tcPr><w:p><w:pPr><w:jc w:val="center"/></w:pPr>{run}</w:p></w:tc><w:tc>"#
            ));
            for (i, line) in spec.letterhead_lines.iter().enumerate() {
                let sz = if i == 0 {
                    font_half_pt + 6
                } else if i == 1 {
                    font_half_pt + 2
                } else {
                    font_half_pt - 2
                };
                body.push_str(&paragraph_xml(line, i < 2, "center", sz.max(16), 30));
            }
            body.push_str("</w:tc></w:tr></w:tbl>");
        } else {
            for (i, line) in spec.letterhead_lines.iter().enumerate() {
                let sz = if i == 0 {
                    font_half_pt + 6
                } else if i == 1 {
                    font_half_pt + 2
                } else {
                    font_half_pt - 2
                };
                body.push_str(&paragraph_xml(line, i < 2, "center", sz.max(16), 40));
            }
        }
        body.push_str(
            r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="double" w:sz="8" w:space="4" w:color="000000"/></w:pBdr><w:spacing w:after="200"/></w:pPr></w:p>"#,
        );
    }

    let date_line = match spec
        .place
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(p) => format!("{p}, {}", spec.letter_date),
        None => spec.letter_date.clone(),
    };
    body.push_str(&paragraph_xml(
        &date_line,
        false,
        "right",
        font_half_pt,
        120,
    ));

    // Metadata table (Nomor, Lampiran, Perihal)
    body.push_str(
        r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/><w:tblBorders><w:top w:val="none"/><w:left w:val="none"/><w:bottom w:val="none"/><w:right w:val="none"/><w:insideH w:val="none"/><w:insideV w:val="none"/></w:tblBorders></w:tblPr>"#,
    );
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
    for (k, v, bold) in meta_rows {
        let bv = if bold { "<w:b/>" } else { "" };
        body.push_str(&format!(
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="1600" w:type="dxa"/></w:tcPr><w:p><w:r><w:rPr><w:sz w:val="{font_half_pt}"/></w:rPr><w:t>{k}</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="280" w:type="dxa"/></w:tcPr><w:p><w:r><w:rPr><w:sz w:val="{font_half_pt}"/></w:rPr><w:t>:</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:rPr>{bv}<w:sz w:val="{font_half_pt}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r></w:p></w:tc></w:tr>"#,
            xml_escape(v)
        ));
    }
    body.push_str("</w:tbl>");
    body.push_str(&paragraph_xml("", false, "left", font_half_pt, 120));

    if let Some(rec) = spec
        .recipient
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        body.push_str(&paragraph_xml(
            &format!("Yth. {rec}"),
            false,
            "left",
            font_half_pt,
            20,
        ));
        if let Some(role) = spec
            .recipient_role
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            body.push_str(&paragraph_xml(role, false, "left", font_half_pt, 20));
        }
        if let Some(addr) = spec
            .recipient_address
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            body.push_str(&paragraph_xml(addr, false, "left", font_half_pt, 120));
        } else {
            body.push_str(&paragraph_xml(
                "di Tempat",
                false,
                "left",
                font_half_pt,
                120,
            ));
        }
    }

    for para in &spec.body_paragraphs {
        if para.trim() == "[PAGE_BREAK]" {
            body.push_str(r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#);
        } else {
            body.push_str(&paragraph_xml(para, false, "both", font_half_pt, 120));
        }
    }

    if !spec.signers.is_empty() {
        body.push_str(&paragraph_xml("", false, "left", font_half_pt, 200));
        body.push_str(
            r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/><w:tblBorders><w:top w:val="none"/><w:left w:val="none"/><w:bottom w:val="none"/><w:right w:val="none"/><w:insideH w:val="none"/><w:insideV w:val="none"/></w:tblBorders></w:tblPr><w:tr><w:trPr><w:cantSplit/></w:trPr>"#,
        );
        for signer in &spec.signers {
            body.push_str("<w:tc>");
            if let Some(op) = signer
                .opening_phrase
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                body.push_str(&paragraph_xml(op, false, "center", font_half_pt, 20));
            }
            body.push_str(&paragraph_xml(
                &signer.role_title,
                false,
                "center",
                font_half_pt,
                80,
            ));
            if signer.stamp_image.is_some() || signer.signature_image.is_some() {
                let mut runs = String::new();
                if let Some(stp) = &signer.stamp_image {
                    let rid = media.add(stp);
                    runs.push_str(&inline_image_xml(
                        &rid,
                        img_seq,
                        "Stempel",
                        stp.width_mm,
                        stp.height_mm,
                    ));
                    img_seq += 1;
                }
                if let Some(sig) = &signer.signature_image {
                    let rid = media.add(sig);
                    runs.push_str(&inline_image_xml(
                        &rid,
                        img_seq,
                        "TTD",
                        sig.width_mm,
                        sig.height_mm,
                    ));
                    img_seq += 1;
                }
                body.push_str(&format!(
                    r#"<w:p><w:pPr><w:jc w:val="center"/><w:spacing w:after="40"/></w:pPr>{runs}</w:p>"#
                ));
            } else {
                body.push_str(&paragraph_xml("", false, "center", font_half_pt, 520));
            }
            body.push_str(&format!(
                r#"<w:p><w:pPr><w:jc w:val="center"/><w:spacing w:after="20"/></w:pPr><w:r><w:rPr><w:b/><w:u w:val="single"/><w:sz w:val="{font_half_pt}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
                xml_escape(&signer.full_name)
            ));
            if let Some(rank) = signer
                .rank_title
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                body.push_str(&paragraph_xml(
                    rank,
                    false,
                    "center",
                    (font_half_pt - 2).max(16),
                    20,
                ));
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
                body.push_str(&paragraph_xml(
                    &format!("{lbl}. {id_num}"),
                    false,
                    "center",
                    (font_half_pt - 2).max(16),
                    20,
                ));
            }
            if let Some(extra) = signer
                .extra_info
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                body.push_str(&paragraph_xml(
                    extra,
                    false,
                    "center",
                    (font_half_pt - 4).max(14),
                    20,
                ));
            }
            body.push_str("</w:tc>");
        }
        body.push_str("</w:tr></w:tbl>");
    }

    // Scannable QR PNG embedded right in the document
    if let Some(url) = spec
        .verification_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let fg = parse_hex_rgb(&spec.qr_color);
        let qr_bytes = encode_qr_png(url, &spec.qr_error_correction, 4, 2, fg)?;
        let sz = spec.qr_size_mm.clamp(16.0, 50.0);
        let qr_img = DocxImage {
            bytes: qr_bytes,
            ext: "png".into(),
            width_mm: sz,
            height_mm: sz,
        };
        let rid = media.add(&qr_img);
        let qr_run = inline_image_xml(&rid, img_seq, "QRVerifikasi", sz, sz);
        body.push_str(&paragraph_xml("", false, "left", font_half_pt, 120));
        body.push_str(&format!(
            r#"<w:p><w:pPr><w:jc w:val="left"/><w:spacing w:after="40"/></w:pPr>{qr_run}</w:p>"#
        ));
        if let Some(lbl) = spec
            .qr_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            body.push_str(&paragraph_xml(
                lbl,
                true,
                "left",
                (font_half_pt - 4).max(14),
                20,
            ));
        }
        body.push_str(&paragraph_xml(
            &format!("Verifikasi: {url}"),
            false,
            "left",
            (font_half_pt - 6).max(12),
            40,
        ));
    }

    let document_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <w:body>
    {body}
    <w:sectPr>
      <w:headerReference w:type="default" r:id="rHdr1"/>
      <w:footerReference w:type="default" r:id="rFtr1"/>
      <w:pgSz w:w="{w_twips}" w:h="{h_twips}"/>
      <w:pgMar w:top="{mt}" w:right="{mr}" w:bottom="{mb}" w:left="{ml}" w:header="708" w:footer="708" w:gutter="0"/>
    </w:sectPr>
  </w:body>
</w:document>"#
    );

    let header_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{}</w:hdr>"#,
        spec.header_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|h| paragraph_xml(h, false, "center", 16, 40))
            .unwrap_or_else(|| r#"<w:p/>"#.to_string())
    );

    let footer_body = {
        let mut inner = String::new();
        if let Some(f) = spec
            .footer_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            inner.push_str(&format!(
                r#"<w:r><w:rPr><w:sz w:val="16"/><w:color w:val="4B5563"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#,
                xml_escape(f)
            ));
        }
        if spec.show_page_numbers {
            if !inner.is_empty() {
                inner.push_str(r#"<w:r><w:rPr><w:sz w:val="16"/><w:color w:val="4B5563"/></w:rPr><w:t xml:space="preserve">  |  </w:t></w:r>"#);
            }
            inner.push_str(
                r#"<w:r><w:rPr><w:sz w:val="16"/><w:color w:val="4B5563"/></w:rPr><w:t xml:space="preserve">Halaman </w:t></w:r><w:r><w:fldSimple w:instr="PAGE"/></w:r><w:r><w:rPr><w:sz w:val="16"/><w:color w:val="4B5563"/></w:rPr><w:t xml:space="preserve"> dari </w:t></w:r><w:r><w:fldSimple w:instr="NUMPAGES"/></w:r>"#,
            );
        }
        format!(r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>{inner}</w:p>"#)
    };
    let footer_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{footer_body}</w:ftr>"#
    );

    let font_escaped = xml_escape(&spec.font_family);
    let styles_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:docDefaults>
    <w:rPrDefault>
      <w:rPr>
        <w:rFonts w:ascii="{font_escaped}" w:hAnsi="{font_escaped}" w:cs="{font_escaped}"/>
        <w:sz w:val="{font_half_pt}"/>
        <w:szCs w:val="{font_half_pt}"/>
      </w:rPr>
    </w:rPrDefault>
  </w:docDefaults>
</w:styles>"#
    );

    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="png" ContentType="image/png"/>
  <Default Extension="jpeg" ContentType="image/jpeg"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
  <Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/>
  <Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/>
</Types>"#;

    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

    let doc_rels = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
  <Relationship Id="rHdr1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/>
  <Relationship Id="rFtr1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/>
  {}
</Relationships>"#,
        media.rels_xml()
    );

    let entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", rels.as_bytes()),
        ("word/document.xml", document_xml.as_bytes()),
        ("word/styles.xml", styles_xml.as_bytes()),
        ("word/header1.xml", header_xml.as_bytes()),
        ("word/footer1.xml", footer_xml.as_bytes()),
        ("word/_rels/document.xml.rels", doc_rels.as_bytes()),
    ];

    for (name, content) in entries {
        zip.start_file(name, opts)
            .map_err(|e| AppError::Internal(format!("DOCX start_file failed: {e}")))?;
        zip.write_all(content)
            .map_err(|e| AppError::Internal(format!("DOCX write failed: {e}")))?;
    }
    for (_, filename, bytes) in &media.items {
        zip.start_file(format!("word/media/{filename}"), opts)
            .map_err(|e| AppError::Internal(format!("DOCX media start_file failed: {e}")))?;
        zip.write_all(bytes)
            .map_err(|e| AppError::Internal(format!("DOCX media write failed: {e}")))?;
    }
    zip.finish()
        .map_err(|e| AppError::Internal(format!("DOCX finish failed: {e}")))?;
    Ok(buf.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_docx_with_header_footer_page_break_and_embedded_qr_png() {
        let spec = DocxLetterSpec {
            width_mm: 210.0,
            height_mm: 297.0,
            margin_top_mm: 20.0,
            margin_right_mm: 20.0,
            margin_bottom_mm: 20.0,
            margin_left_mm: 25.0,
            font_family: "Times New Roman".into(),
            font_size_pt: 12.0,
            letterhead_lines: vec!["YAYASAN EDUTREN".into(), "Jl. Pendidikan No. 1".into()],
            letterhead_logo: None,
            letterhead_banner: None,
            header_text: Some("Dokumen Resmi".into()),
            footer_text: Some("Arsip Yayasan".into()),
            show_page_numbers: true,
            place: Some("Jakarta".into()),
            letter_date: "21 Desember 2026".into(),
            letter_number: "015/ORG/UND/XII/2026".into(),
            attachment: Some("1 berkas".into()),
            subject: "Undangan Rapat".into(),
            recipient: Some("Bapak/Ibu Guru".into()),
            recipient_role: Some("Wali Kelas".into()),
            recipient_address: None,
            body_paragraphs: vec![
                "Dengan hormat,".into(),
                "[PAGE_BREAK]".into(),
                "Halaman kedua & <penting>.".into(),
            ],
            signers: vec![DocxSigner {
                opening_phrase: Some("Hormat kami,".into()),
                role_title: "Kepala Sekolah".into(),
                full_name: "Dr. Budi Santoso".into(),
                identity_label: Some("NIP".into()),
                identity_number: Some("198001012005011001".into()),
                rank_title: Some("Pembina".into()),
                extra_info: None,
                signature_image: None,
                stamp_image: None,
            }],
            verification_url: Some("https://app.example/verify/token/abc".into()),
            qr_size_mm: 24.0,
            qr_error_correction: "M".into(),
            qr_color: "#0B6B4E".into(),
            qr_label: Some("Pindai untuk verifikasi".into()),
        };
        let bytes = build_letter_docx(&spec).expect("docx should build");
        assert!(bytes.starts_with(b"PK\x03\x04"));
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).expect("valid zip");
        assert!(archive.by_name("word/document.xml").is_ok());
        assert!(archive.by_name("word/header1.xml").is_ok());
        assert!(archive.by_name("word/footer1.xml").is_ok());
        assert!(archive.by_name("word/media/image1.png").is_ok());
        assert!(archive.by_name("[Content_Types].xml").is_ok());
    }
}
