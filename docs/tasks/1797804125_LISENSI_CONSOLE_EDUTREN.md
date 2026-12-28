# Lisensi dari dashboard Edutren (api.edutren.com): token, aktivasi, heartbeat, status

## Informasi Task
- ID: 1797804125
- Tugas: permintaan pemilik (perbaiki dan kembangkan aplikasi utama; jawaban "1" pada 2026-12-21 04:35 WIB: Claude mengerjakan integrasi lisensi dengan empat jawaban usulan). Melanjutkan `docs/tasks/1797800000_LISENSI_PASETO_V4_F6_02.md`.
- Keputusan terkait: K-46, K-47, K-67
- Status: DONE (penguncian instalasi setelah `lock_after` dikerjakan terpisah)
- Dibuat: 2026-12-21T05:02:05+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `feat/lisensi-console`)

## Deskripsi Permasalahan
- `license.rs` hanya memahami token `EDT1` dan kontrak `edutren-console` (`/api/v1/licenses/verify`, `VALID/EXPIRED/REVOKED`, jawaban dibungkus `data`).
- Console yang berjalan (`api.edutren.com`, repo `tanisya-labs/edutren-website`, `docs/LICENSE-API.md`) menerbitkan PASETO `v4.public`, menjawab aktivasi di tingkat atas (`status`, `entity`, `entitlements`, `license`, `lock_after`), memakai kode galat huruf kecil (`token_revoked`, `bound_to_other_installation`, `token_stale`, …), dan meminta heartbeat berkala ke `/v1/licenses/heartbeat` dengan `stats`.
- Akibatnya token dari dashboard selalu ditolak saat membuat ruang kerja (`LICENSE_TOKEN_MALFORMED`), dan validasi klien di `setup.ts` menolak token yang tidak diawali `EDT1.`.
- Empat pertanyaan terbuka di `1797800000` dijawab pemilik dengan usulan berikut.

## Fitur/Target
- [x] Verifikasi luring token `v4.public` (tanda tangan, `aud`, `ver`, `exp`, `nbf`, `iss` bila dikonfigurasi); kunci PASERK `k4.public.…`, base64url, atau hex
- [x] `org_name`/`org_type` dari `entity` jawaban aktivasi; token lembaga ditolak saat membuat Yayasan dan sebaliknya (`LICENSE_ORG_TYPE_MISMATCH`)
- [x] `limits` untuk token console tetap satu ruang kerja (K-67)
- [x] `installation_id`: `EDUTREN_INSTALLATION_ID` atau ID acak yang dibuat sekali (`core_license_installation`)
- [x] Kode galat console dipetakan ke kode platform dengan pesan Indonesia
- [x] Heartbeat harian (`core.license_status`) dengan `stats`; aktivasi ulang otomatis untuk `not_activated_or_different_installation`; `new_token` yang lolos verifikasi menggantikan token lama
- [x] Jawaban disimpan (migrasi 098): status, `lock_after`, `environment`, `entity`, `entitlements`, `sso`, `update_info`, `warning`, kebijakan laporan
- [x] `GET /api/v1/license-status` (admin) tanpa token atau rincian hak paket
- [x] Web: token `v4.public` diterima di form, pesan galat baru, tautan ke dashboard (`EDUTREN_LICENSE_DASHBOARD_URL`), pemberitahuan lisensi di kerangka staf (dicabut, kedaluwarsa, terkunci, laporan tertunda, pembaruan, kuota, mode pengembangan)
- [ ] Penguncian instalasi setelah `lock_after` (tugas berikutnya)

## Solusi & Rencana
- Modul baru `backend/crates/edutren-core/src/license_console.rs`; `license.rs` mendapat cabang untuk token console tanpa menghapus jalur `EDT1`.
- `claim_activation` tetap ada; `claim_activation_for` menambah resolusi `installation_id`. Pemanggil di `org/mod.rs` memakai fungsi baru dan `apply_activation`.
- Migrasi `20261210000098_license_console.sql` (kolom baru + tabel `core_license_installation`), hanya menambah.
- Konfigurasi baru: `EDUTREN_LICENSE_DASHBOARD_URL` (opsional). Heartbeat URL diturunkan dari `EDUTREN_LICENSE_ACTIVATE_URL` (`/activate` → `/heartbeat`).
- Pembatalan: revert commit cabang; migrasi 098 hanya menambah kolom dan tabel.

## Progress
### Sudah Dikerjakan
- Semua butir di atas kecuali penguncian.
- Uji e2e lokal: server debug + console tiruan (`127.0.0.1`, token `v4.public` ditandatangani kunci uji): `/setup` → login → `POST /api/v1/foundations` dengan token console berhasil; console menerima `{installation_id: inst-…, domain: localhost:3096, app_version, stats}`; `core_license_status` berisi nama dari `entity`, `FOUNDATION`, `VALID`, `development`, `lock_after`; `GET /api/v1/license-status` lewat web SvelteKit (proksi `/api`) menjawab status dengan `development: true`.
### Belum Dikerjakan
- Penguncian instalasi (tolak tulis setelah `lock_after` atau status dicabut/kedaluwarsa).
- Uji dengan token dan kunci console sungguhan di instalasi pemilik (butuh token dari dashboard).
- Tampilan pemberitahuan belum dilihat di peramban (Chromium Playwright tidak dapat diunduh di sesi ini); logika diuji `bun test`, komponen lulus `svelte-check`.
- `infra/license-contract-test.sh` masih menguji kontrak `edutren-console` lama; kontrak `LICENSE-API.md` diuji lewat `license_console_flow.rs`.

## Gate
| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | OK |
| `cargo clippy --workspace --all-targets -- -D warnings` | OK |
| `cargo test --workspace` (DB `edutren_test`, PostgreSQL 16) | 597 lulus, 0 gagal, 1 diabaikan |
| `cargo test -p edutren-core license` | 28/0 (8 uji baru `license_console`, 2 uji status) |
| `cargo test -p edutren-tenant-tests --test license_console_flow` | 2/0 (console tiruan HTTP: aktivasi, jenis salah, heartbeat, `new_token`, ringkasan status) |
| semua skrip `tools/analysis` yang dipakai CI | OK |
| `bun run check-types`, `bun run test`, `bun run build` | 0 galat, 172/0, build OK |
