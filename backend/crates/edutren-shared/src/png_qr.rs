//! Zero-dependency PNG encoder (stored-DEFLATE zlib + IEEE CRC32 + Adler-32)
//! used to embed crisp, scannable QR codes inside OOXML `.docx` documents without
//! adding image/compression crates.

use qrcode::{EcLevel, QrCode, types::Color};

use crate::AppError;

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in bytes {
        a = (a + byte as u32) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn write_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(chunk_type);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + (raw.len() / 65_535 + 1) * 5 + 6);
    // Zlib header (CM=8 DEFLATE, CINFO=7 32K window, FCHECK valid -> 0x78 0x01)
    out.extend_from_slice(&[0x78, 0x01]);
    let mut offset = 0;
    let max_block = 65_535;
    loop {
        let remaining = raw.len().saturating_sub(offset);
        let len = remaining.min(max_block);
        let bfinal = u8::from(offset + len >= raw.len());
        out.push(bfinal); // BFINAL | BTYPE=00 (uncompressed)
        let nlen = len as u16;
        out.extend_from_slice(&nlen.to_le_bytes());
        out.extend_from_slice(&(!nlen).to_le_bytes());
        out.extend_from_slice(&raw[offset..offset + len]);
        offset += len;
        if bfinal == 1 {
            break;
        }
    }
    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}

/// Encodes an RGB image buffer (`width * height * 3` bytes) as a valid lossless PNG.
pub fn encode_rgb_png(width: u32, height: u32, rgb: &[u8]) -> Result<Vec<u8>, AppError> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(3))
        .ok_or_else(|| AppError::Internal("PNG dimensions overflow".into()))?;
    if rgb.len() != expected {
        return Err(AppError::Internal("PNG buffer length mismatch".into()));
    }
    let row_bytes = width as usize * 3;
    let mut scanlines = Vec::with_capacity(height as usize * (row_bytes + 1));
    for y in 0..height as usize {
        scanlines.push(0u8); // filter type: None
        let start = y * row_bytes;
        scanlines.extend_from_slice(&rgb[start..start + row_bytes]);
    }
    let idat = zlib_stored(&scanlines);

    let mut png = Vec::with_capacity(idat.len() + 64);
    png.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(2); // color type: RGB
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    write_chunk(&mut png, b"IHDR", &ihdr);
    write_chunk(&mut png, b"IDAT", &idat);
    write_chunk(&mut png, b"IEND", &[]);
    Ok(png)
}

/// Renders a QR code payload as a crisp RGB PNG ready to embed into `.docx`.
pub fn encode_qr_png(
    payload: &str,
    ec_level: &str,
    module_px: u32,
    quiet_modules: u32,
    fg: (u8, u8, u8),
) -> Result<Vec<u8>, AppError> {
    let ec = match ec_level.to_ascii_uppercase().as_str() {
        "L" => EcLevel::L,
        "Q" => EcLevel::Q,
        "H" => EcLevel::H,
        _ => EcLevel::M,
    };
    let qr = QrCode::with_error_correction_level(payload, ec)
        .map_err(|e| AppError::Internal(format!("QR encode failed: {e}")))?;
    let modules = qr.width() as u32;
    let total_modules = modules + quiet_modules * 2;
    let px = module_px.clamp(2, 12);
    let dim = total_modules * px;
    let mut rgb = vec![255u8; (dim as usize) * (dim as usize) * 3];
    let colors = qr.to_colors();
    for mr in 0..modules {
        for mc in 0..modules {
            if colors[(mr * modules + mc) as usize] == Color::Dark {
                let start_y = (mr + quiet_modules) * px;
                let start_x = (mc + quiet_modules) * px;
                for dy in 0..px {
                    for dx in 0..px {
                        let idx = (((start_y + dy) * dim) + (start_x + dx)) as usize * 3;
                        rgb[idx] = fg.0;
                        rgb[idx + 1] = fg.1;
                        rgb[idx + 2] = fg.2;
                    }
                }
            }
        }
    }
    encode_rgb_png(dim, dim, &rgb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_valid_png_qr_signature_and_chunks() {
        let bytes = encode_qr_png(
            "https://edutren.id/verify/token/abc",
            "M",
            4,
            2,
            (11, 107, 78),
        )
        .expect("qr png should encode");
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));
        assert!(bytes.windows(4).any(|w| w == b"IHDR"));
        assert!(bytes.windows(4).any(|w| w == b"IDAT"));
        assert!(bytes.windows(4).any(|w| w == b"IEND"));
    }
}
