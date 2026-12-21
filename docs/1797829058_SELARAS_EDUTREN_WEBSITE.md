# Menghapus yang tidak sesuai dengan edutren-website

## Informasi Task
- ID: 1797829058
- Tugas: permintaan pemilik (2026-12-21): "hapus semua code, file, folder, komentar dan task yang tidak sesuai dengan edutren-website." lalu "Langsung hapus lewat PR"
- Status: DONE
- Dibuat: 2026-12-21T11:57:38+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `chore/align-with-website`, di atas `feat/installer-scripts`)

## Deskripsi Permasalahan
Pembanding: repo `tanisya-labs/edutren-website` (main `a48cd32`): `docs/LICENSE-API.md` (kontrak lisensi), `packages/data/pricing.json` (harga), `packages/data/modules.json` (63 modul), tema dan logo.

- Lisensi: situs dan dashboard Edutren hanya menerbitkan token PASETO `v4.public` lewat `api.edutren.com`. Aplikasi utama masih membawa jalur token `EDT1` dari `edutren-console` (repo lama): verifikasi `EDT1`, cek status harian lewat `EDUTREN_LICENSE_VERIFY_URL`, ikatan IP server, masa tenggang, penerbit bawaan `edutren-console`, uji kontrak `infra/license-contract-test.sh`.
- Harga: dokumen menyebut "satu-satunya layanan berbayar adalah white-label", sedangkan situs menjual Edutren managed dan layanan tambahan aplikasi mobile.
- Nama modul: 28 nama di manifest masih berbahasa Inggris atau berbeda dari situs (mis. "Accounting", "Invoicing"), dan 21 label menu berbeda dari situs.

## Fitur/Target
- [x] Hapus jalur token `EDT1`: `verify_offline`, `RemoteStatus`/`fetch_remote_status`, `effective_status`, `derive_activate_url`, `server_ip`/`detect_outbound_ip`/`hostname`, cabang respons `data`/`409 LICENSE_IP_MISMATCH`, konstanta `TOKEN_PREFIX`/`DEFAULT_ISSUER` (`license.rs`)
- [x] Hapus konfigurasi lama: `EDUTREN_LICENSE_VERIFY_URL` dan `verify_url` di berkas konfigurasi, `EDUTREN_LICENSE_SERVER_IP`, `EDUTREN_LICENSE_GRACE_DAYS`, opsi `--license-verify-url`; `EDUTREN_LICENSE_ISSUER` kini opsional tanpa bawaan
- [x] Hapus uji kontrak `edutren-console`: crate `backend/tests/license-contract`, `infra/license-contract-test.sh`, mount di `infra/dev-rust.sh`
- [x] `edutren-license verify` memeriksa token `v4.public`
- [x] Web: format token hanya `v4.public`; pesan "Edutren Console" menjadi "dashboard Edutren"; pesan `LICENSE_IP_MISMATCH` dihapus
- [x] Dokumen hidup (AGENTS, GLOSARIUM, README, PRD, BRD, aturan bisnis, roadmap, rencana uji, arsitektur, panduan deploy, DECISIONS sebagai tambahan bertanggal, TASKS F2.02/F2.09) disamakan dengan situs
- [x] Nama modul di `edutren-shared/src/modules.rs` dan label menu `frontend/apps/web/src/lib/shared/modules/*.ts` memakai nama di situs; manifest, OpenAPI, spesifikasi modul, dan skema web dibangkitkan ulang

## Solusi & Rencana
- Tanpa migrasi. Migrasi lama yang menyebut `EDT1` tidak diubah (aturan repo).
- Dokumen sesi bertanggal (`docs/<UNIX>_*.md`) dan Log Sesi PROGRESS adalah catatan sejarah dan tidak diubah.
- Tidak ada task di aplikasi Claude Duet yang diarsipkan.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
- Susulan (PR terpisah, karena #16 di-merge sebelum perbaikan ini sampai): `verify_url` di berkas konfigurasi dari #15 tetap dibaca lalu diabaikan agar server yang dipasang dari `main` tetap bisa start; label dan nama manifest modul kartu identitas memakai "Kartu Identitas" (aturan UI berbahasa Indonesia mengalahkan nama "ID Card Studio" di situs). Keduanya temuan review Codex.
### Belum Dikerjakan (dipertahankan karena belum pasti tidak sesuai)
- Situs mencantumkan modul "Federasi"; aplikasi utama menghapus modul `federation` lewat K-67.
- Situs punya satu modul "Blog/Situs"; aplikasi utama memisahkan `website` dan `blog`.
- Kunci modul di aplikasi utama (snake_case, mis. `quality_assurance`, `lppm_activities`, `pddikti_connector`) berbeda dari kunci situs (`qa`, `research`, `pddikti`); mengganti kunci mengubah data dan izin.
- Aplikasi mobile Android dan iOS: situs hanya menyebut Play Store.
- Status "planned" di situs belum mengikuti modul yang sudah ada di aplikasi utama (mis. Poin Pelanggaran); itu perubahan di repo situs.

## Gate
| Perintah | Hasil |
|---|---|
| `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings` | OK |
| `cargo test --workspace` (PostgreSQL lokal) | 627 lulus, 0 gagal (uji `EDT1` ikut terhapus) |
| web `bun run test` | 193 lulus, 0 gagal |
| web `check-types` | 0 galat |
| gate analisis (manifest, OpenAPI, spesifikasi, ikon, bahasa) | OK |
