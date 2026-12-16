# WP-4.5 — Tanda tangan artefak modul wajib di gateway (T-125)

- Tanggal: 2026-12-16
- Milestone: M4
- Task: T-125 (temuan M-09)
- Status: **DONE**

## 1. Masalah

`ensure_binary` menerima checksum dari `<artefak>.sha256` pada origin yang sama bila `POSTREN_MODULE_ARTIFACT_PUBLIC_KEY` kosong. Checksum dari origin yang sama tidak membuktikan integritas: penyerang yang menguasai origin dapat mengganti binary **dan** checksum-nya. Kriteria T-125 mensyaratkan artefak dengan checksum benar tetapi tanpa tanda tangan sah tetap ditolak.

## 2. Perubahan

`backend/crates/postren-core/src/module_artifacts.rs`:

- `ensure_binary` kini mewajibkan `POSTREN_MODULE_ARTIFACT_PUBLIC_KEY`; tanpa kunci → `409 MODULE_ARTIFACT_PUBLIC_KEY_MISSING`.
- Checksum hanya diambil dari `index.json` yang tanda tangan Ed25519-nya (`.sig`) cocok dengan kunci publisher: tidak ada `.sig` → `MODULE_INDEX_SIGNATURE_MISSING`, tanda tangan salah → `MODULE_INDEX_SIGNATURE_INVALID`, `format != 1` → `MODULE_INDEX_INVALID`, artefak tidak tercantum → `MODULE_ARTIFACT_NOT_LISTED`.
- Fungsi `fetch_checksum` (jalur `.sha256`) dihapus; tidak ada lagi jalur yang menerima checksum tanpa tanda tangan.
- Setelah checksum dari katalog sah, ukuran (maks 200 MB) dan SHA-256 binary diverifikasi sebelum `rename` ke `POSTREN_MODULES_DIR`.

`backend/bins/postren-server/src/installer.rs`: berkas env hasil `postren-server install` memuat baris kosong `POSTREN_MODULE_ARTIFACT_PUBLIC_KEY`, `POSTREN_MODULE_PACKAGE_VERSION`, dan `POSTREN_AGENT_SOCKET` dengan komentar agar operator tahu mana yang wajib.

## 3. Uji

| Perintah | Hasil |
|---|---|
| `cargo test -p postren-core --lib -j 1` | **70 lulus** (+1) |
| `cargo clippy -p postren-core -p postren-server --all-targets -j 1 -- -D warnings` | 0 |
| `cargo fmt --all -- --check` | 0 |

Uji baru `module_artifacts::tests::artefak_tanpa_tanda_tangan_ditolak`: server axum uji menyajikan `index.json` sah **tanpa** `index.json.sig`; `fetch_index_checksum` menolak dengan `MODULE_INDEX_SIGNATURE_MISSING`. Uji lama tetap: tanda tangan sah diterima, isi katalog diubah/kunci lain ditolak, artefak asing ditolak, checksum tidak valid ditolak.

## 4. Dampak bagi operator

- Pemasangan modul lewat panel kini gagal sampai `POSTREN_MODULE_ARTIFACT_PUBLIC_KEY` diisi kunci publisher (hex Ed25519). Ini disengaja; tanpa kunci, tidak ada cara membedakan rilis resmi dari binary yang disusupi.
- Artefak boleh tetap menyediakan `.sha256` (dipakai `build-module-artifacts.sh` untuk distribusi), tetapi gateway tidak lagi memakainya sebagai sumber kepercayaan.
- Kerahasiaan kunci privat publisher tetap di luar server: hanya kunci publik yang dipasang di gateway/agen.
