# Kunci instalasi setelah `lock_after` dan ganti token lisensi

## Informasi Task
- ID: 1797804783
- Tugas: permintaan pemilik (jawaban "1" 2026-12-21: heartbeat, `new_token`, dan mengunci diri setelah `lock_after`). Lanjutan `docs/tasks/1797804125_LISENSI_CONSOLE_EDUTREN.md`.
- Keputusan terkait: K-46, K-67
- Status: DONE
- Dibuat: 2026-12-21T05:13:03+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `feat/lisensi-kunci`)

## Deskripsi Permasalahan
`edutren-website/docs/LICENSE-API.md` meminta aplikasi mengunci diri bila laporan gagal sampai melewati `lock_after`, atau console menjawab status selain `active`, sampai laporan berhasil lagi. Setelah PR lisensi console, `lock_after` sudah tersimpan tetapi belum ditegakkan, dan admin tidak punya cara mengganti token yang dicabut.

## Fitur/Target
- [x] Layer gateway `license_lock::lock_guard`: tulis (`POST/PUT/PATCH/DELETE` di `/api/v1`) ditolak `403 LICENSE_LOCKED` bila ada token console dengan `lock_after` lewat, atau berstatus `REVOKED`/`EXPIRED` dengan `lock_after` terisi
- [x] Tetap terbuka saat terkunci: baca, `/auth/*`, `/setup`, `/sso/*`, `/license-status*`, `/public/*`, `/system/*`
- [x] Token `EDT1` (tanpa `lock_after`) dan instalasi tanpa `EDUTREN_LICENSE_PUBLIC_KEY` tidak pernah dikunci
- [x] Status kunci di-cache 30 detik; cache dibuang setelah heartbeat dan ganti token; galat cek tidak mengunci
- [x] `POST /api/v1/license-status/token` (admin ruang kerja atau superadmin): verifikasi + aktivasi + jenis harus sama, simpan token, audit `LICENSE_TOKEN_REPLACED` (hanya hash)
- [x] Web: form "Tempel token baru dari dashboard Edutren" muncul pada pemberitahuan bahaya; pesan `LICENSE_LOCKED`

## Solusi & Rencana
- Modul baru `backend/crates/edutren-core/src/license_lock.rs`; layer dipasang di `assemble_app` (`bins/edutren-server/src/main.rs`).
- Tanpa migrasi baru. Pembatalan: revert cabang (atau kosongkan `lock_after` di `core_license_status` untuk membuka kunci darurat).

## Progress
### Sudah Dikerjakan
- Semua butir di atas.
- Uji e2e lokal (server debug + console tiruan, `edutren_dev`): `lock_after` diundurkan ke masa lalu → `POST /api/v1/org-units` dijawab `403 LICENSE_LOCKED`, `GET` 200, `/license-status` menunjukkan `locked: true`; `POST /license-status/token` dengan token console → `locked: false`, tulis kembali mencapai handler; audit `LICENSE_TOKEN_REPLACED` berisi hash saja.
### Belum Dikerjakan
- Uji dengan console sungguhan (butuh token dari dashboard).

## Gate
| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | OK |
| `cargo clippy --workspace --all-targets -- -D warnings` | OK |
| `cargo test --workspace` (DB `edutren_test`, PostgreSQL 16) | 600 lulus, 0 gagal, 1 diabaikan |
| `cargo test -p edutren-tenant-tests --test license_lock` | 1/0 (kunci per status/`lock_after`, layer gateway) |
| semua skrip `tools/analysis` | OK |
| `bun run check-types`, `bun run test`, `bun run build` | 0 galat, 172/0, build OK |
