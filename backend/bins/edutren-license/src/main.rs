//! Edutren license token checker (no database, no network).
//!
//! ```text
//! edutren-license verify <token>   # token as an argument (recorded in shell history)
//! edutren-license verify -         # token read from stdin (recommended)
//! ```
//!
//! Checks a token from the Edutren dashboard (PASETO `v4.public`) offline. The public key
//! comes from `EDUTREN_LICENSE_PUBLIC_KEY`; `EDUTREN_LICENSE_ISSUER`, when set, is
//! compared with the token `iss`. Exit codes: 0 valid, 1 token rejected, 2 incomplete
//! configuration.

use std::io::Read;

use edutren_core::license_console::verify_token;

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
        .filter(|value| !value.is_empty());

    let claims = verify_token(token, &public_key, issuer.as_deref(), chrono::Utc::now())
        .map_err(|err| Exit::Invalid(err.code(), err.message()))?;

    let expires = claims
        .expires_at()
        .map(|at| at.format("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_else(|| claims.exp.clone());
    Ok(format!(
        "SAH lisensi={} pemilik={} berlaku_sampai={}{}",
        claims.sub,
        claims.ent,
        expires,
        if claims.is_development() {
            " pengembangan"
        } else {
            ""
        }
    ))
}
