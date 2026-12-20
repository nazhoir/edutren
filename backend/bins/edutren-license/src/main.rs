//! Pemeriksa token lisensi Edutren (tanpa basis data, tanpa jaringan).
//!
//! ```text
//! edutren-license verify <token>   # token di argumen (tercatat di riwayat shell)
//! edutren-license verify -         # token dibaca dari stdin (disarankan)
//! ```
//!
//! Kunci publik dan penerbit diambil dari `EDUTREN_LICENSE_PUBLIC_KEY` dan
//! `EDUTREN_LICENSE_ISSUER` (bawaan `edutren-console`). Kode keluar: 0 sah,
//! 1 token ditolak, 2 konfigurasi tidak lengkap.

use std::io::Read;

use edutren_core::license::{DEFAULT_ISSUER, verify_offline};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("verify") => {
            let token = match args.get(1) {
                Some(arg) if arg != "-" => arg.clone(),
                _ => {
                    let mut buffer = String::new();
                    if let Err(err) = std::io::stdin().read_to_string(&mut buffer) {
                        eprintln!("gagal membaca stdin: {err}");
                        std::process::exit(2);
                    }
                    buffer
                }
            };
            match run(&token) {
                Ok(summary) => println!("{summary}"),
                Err(Exit::Invalid(code, message)) => {
                    eprintln!("DITOLAK {code}: {message}");
                    std::process::exit(1);
                }
                Err(Exit::Config(message)) => {
                    eprintln!("KONFIGURASI: {message}");
                    std::process::exit(2);
                }
            }
        }
        _ => {
            eprintln!(
                "Penggunaan:\n  edutren-license verify <token>   (atau '-' untuk membaca stdin)"
            );
            std::process::exit(2);
        }
    }
}

enum Exit {
    Invalid(&'static str, &'static str),
    Config(String),
}

fn run(raw_token: &str) -> Result<String, Exit> {
    let token = raw_token.trim();
    if token.is_empty() {
        return Err(Exit::Config("token kosong".to_string()));
    }
    let public_key = std::env::var("EDUTREN_LICENSE_PUBLIC_KEY")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| Exit::Config("EDUTREN_LICENSE_PUBLIC_KEY belum diisi".to_string()))?;
    let issuer = std::env::var("EDUTREN_LICENSE_ISSUER")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_ISSUER.to_string());

    let claims = verify_offline(token, &public_key, &issuer, chrono::Utc::now())
        .map_err(|err| Exit::Invalid(err.code(), err.message()))?;

    let expires = chrono::DateTime::<chrono::Utc>::from_timestamp(claims.exp, 0)
        .map(|at| at.format("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_else(|| claims.exp.to_string());
    Ok(format!(
        "SAH lisensi={} organisasi=\"{}\" jenis={} berlaku_sampai={} ruang_kerja={} lembaga={}",
        claims.sub,
        claims.org_name,
        claims.org_type,
        expires,
        claims.limits.workspaces,
        claims.limits.institutions
    ))
}
