use qrcode::{QrCode, types::Color};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::AppError;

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
}

fn escape_pdf_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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
            DocumentPdfQrEngine::verification_url("https://postren.id/", Uuid::now_v7(), &hash);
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
        let pdf = DocumentPdfQrEngine::build_pdf("Surat", &[], "abc", "https://postren.id/v/1")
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
}
