# Audit dependensi (F1.09) — baseline

**Tugas:** F1.09 — Audit dependensi, pemindaian rahasia, dan SBOM di CI.
**Status:** SEBAGIAN (2026-12-20). Semua isi tugas selesai dan perintah job dijalankan lokal; satu-satunya sisa adalah eksekusi job di GitHub, yang butuh remote (F0.12, ditunda pemilik).
**Tanggal:** 2026-12-20. **Fase:** F1.

## Yang dikerjakan

- `cargo-audit` 0.23.0 dipasang di container `localhost/edutren-rust:1.91` (`infra/dev-rust.sh cargo install cargo-audit --locked`).
- Perintah: `infra/dev-rust.sh cargo audit` (basis: `backend/Cargo.lock`).

## Hasil baseline (tidak diperbaiki di tugas ini)

| Advisori | Crate | Versi | Perbaikan |
|---|---|---|---|
| RUSTSEC-2026-0459 | libsqlite3-sys | 0.30.1 | >= 0.39.0 |
| RUSTSEC-2023-0071 | rsa | 0.9.10 | >= 0.10.0 |
| RUSTSEC-2026-0659 | serde_json | 1.0.154 | >= 1.0.156 |
| RUSTSEC-2026-0650 | serde_json | 1.0.154 | >= 1.0.157 |
| RUSTSEC-2026-0649 | serde_json | 1.0.154 | >= 1.0.157 |

Peringatan (bukan kerentanan): `chrono` 0.4.45 tidak terpelihara (RUSTSEC-2026-0543, tanpa perbaikan);
`pin-project-lite` 0.2.18, `serde` / `serde_core` / `serde_derive` 1.0.229 ditarik (yanked).

## Penyelesaian (sesi 2026-12-20 09:47–10:05)

### Kerentanan
- `serde_json` 1.0.154 → 1.0.157 (`cargo update -p serde_json`): menutup RUSTSEC-2026-0659/0650/0649.
- `serde`/`serde_core`/`serde_derive` 1.0.229 → 1.0.230 dan `pin-project-lite` 0.2.18 → 0.2.19: versi yanked diganti.
- `rsa` 0.9.10 dan `libsqlite3-sys` 0.30.1: `cargo tree -i <crate> --target all -e all` kosong — keduanya hanya
  tercatat di `Cargo.lock` sebagai dependensi opsional `sqlx-macros-core` (MySQL/SQLite) dan **tidak dikompilasi**.
  `cargo audit` memindai lockfile sehingga tetap melapor; `cargo deny` menilai graf build nyata dan lulus.
- `chrono` RUSTSEC-2026-0543 (tidak terpelihara, bukan kerentanan, belum ada pengganti): di-ignore beralasan di
  `backend/deny.toml`.

### Gerbang
- `backend/deny.toml` (baru): advisori + yanked = deny, lisensi allowlist permisif (Apache/MIT/BSD/ISC/Unicode/
  Zlib/BSL/CC0/CDLA/Unlicense/0BSD/MIT-0), sumber hanya crates.io, target Linux saja (D-11). Wildcard diizinkan
  karena semuanya dependensi path internal.
- `infra/dev-web.sh audit` (baru): `bun audit --audit-level=high`.
- `tools/release/sbom.sh` (baru): CycloneDX 1.5 untuk semua biner workspace (cargo-cyclonedx 0.5.10, tanpa
  dependensi build) + frontend (syft v1.58.0 dari `bun.lock`) + image opsional (argumen `IMAGE…`) ke `dist/sbom/`.
- `.github/workflows/ci.yml`: job `audit` (cargo audit) diganti `supply-chain` (cargo-deny-action + bun audit) dan
  job baru `sbom` (unggah artefak `sbom-cyclonedx`); workflow juga berjalan pada tag `v*` sehingga SBOM ikut rilis.
  YAML divalidasi (pyyaml): job `secret-scan, supply-chain, sbom, analysis, backend, frontend`. gitleaks tetap.

### Bukti
| Perintah | Hasil |
|---|---|
| `infra/dev-rust.sh cargo audit` (setelah update) | 2 kerentanan tersisa: `rsa`, `libsqlite3-sys` (tidak dikompilasi, lihat atas) |
| `infra/dev-rust.sh cargo deny check` | `advisories ok, bans ok, licenses ok, sources ok` |
| `infra/dev-web.sh audit` | `No vulnerabilities found (checked 134 packages)` |
| `tools/release/sbom.sh` | 38 berkas: 37 biner (server 308 komponen, agent 58, license 242, node modul) + frontend 577 |
| `tools/release/sbom.sh registry:docker.io/library/alpine:3` (uji jalur image, ke scratchpad) | 1 SBOM image, 96 komponen |
| clippy + `cargo test --workspace` setelah pembaruan lockfile | clippy OK; workspace 538/0; peran produksi 139/0 (gate bersama F1.10) |

Alat dipasang di volume `edutren_cargo` container dev: `cargo-deny` 0.21.0 (0.22 butuh rustc 1.95),
`cargo-cyclonedx` 0.5.10.
