# WP-0.2 — Baseline Build/Test dan Penguatan CI

## Informasi Task
- ID: 1796809734
- WP: WP-0.2
- Tugas: T-000, T-123
- Status: DONE
- Dibuat: 2026-12-09T16:48:54+07:00
- Agent/Pengembang: AI agent (OpenCode)

## Deskripsi Permasalahan
Seluruh analisis sebelumnya belum pernah menjalankan build/test, sehingga status lulus/gagal tidak diketahui (T-000). CI hanya menjalankan fmt, clippy, test, migrasi, install, dan type-check; belum ada pemindaian rahasia, audit dependensi, validasi manifest, alat analisis, build web, smoke web, atau gerbang yang menolak endpoint tulis baru tanpa baris harapan otorisasi (T-123).

## Fitur/Target
- [x] Baseline `cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace` tercatat.
- [x] Baseline frontend `bun install --frozen-lockfile`, `bun run check-types`, `bun run build` tercatat.
- [x] Migrasi dari database kosong dijalankan dan dicatat.
- [x] CI: gitleaks, `cargo audit`, validator manifest, alat analisis, build web, smoke web.
- [x] CI gagal bila endpoint tulis baru belum punya baris harapan otorisasi atau guard lama hilang.
- [x] Angka inventaris awal tercatat dengan alat yang sama dengan audit.

## Solusi & Rencana
1. Jalankan gate backend/frontend pada kondisi kode sebelum perubahan WP ini; perbaiki satu kegagalan clippy yang menghalangi gate.
2. Tambah job CI `audit`, `analysis` (inventory + guard baseline + FK scan + plan + validator manifest), serta langkah build dan smoke web.
3. Tambah `tools/analysis/check_endpoint_guards.py` + baseline `endpoint_guards.json` sebagai tabel harapan otorisasi statis; `--write` hanya dipakai setelah baris ditinjau.
4. Uji negatif gerbang dengan menambahkan endpoint tulis palsu pada `out/endpoints.json` (gagal seperti diharapkan).
5. Kompatibilitas: tidak ada perubahan API/skema; hanya alat dan CI.
6. Pembatalan: hapus job/berkas baru; baseline dapat dibangkitkan ulang.

## Progress
### Sudah Dikerjakan
- Baseline backend dan frontend lengkap; migrasi database kosong 36/36 sukses.
- Job CI baru dan gerbang guard endpoint tulis; uji negatif lulus.
- Satu perbaikan gate: `module_host.rs:181` memakai `contains` (clippy `manual_contains`).

### Belum Dikerjakan
- `bun test` belum dipasang: belum ada berkas test frontend; memasangnya sekarang membuat CI gagal ("0 test files"). Diaktifkan bersama harness T-015/T-023.
- Uji otorisasi dinamis (T-015) dan lintas tenant (T-023) belum ada; tugasnya sendiri akan mendaftarkan suite ke CI. Gerbang statis pada WP ini sudah menutup kriteria penerimaan T-123.
- Migrasi "dari snapshot rilis sebelumnya" belum bisa diuji karena belum ada fixture rilis; migrasi dari nol dan migrasi ulang (idempoten) tercakup.

## Riwayat Pengerjaan
- 2026-12-09T16:48:54+07:00 — `cargo fmt --all -- --check` → exit 0. `cargo clippy --workspace --all-targets -- -D warnings` pertama → gagal `clippy::manual_contains` di `crates/postren-core/src/module_host.rs:181`; diperbaiki menjadi `self.local.contains(&service)`; clippy ulang → exit 0.
- 2026-12-09T16:48:54+07:00 — `cargo test --workspace` percobaan paralel → rustc berhenti `STATUS_STACK_BUFFER_OVERRUN` (mesin 7,8 GB RAM, sisa 1,8 GB; bukan kegagalan test). Diulang `cargo test --workspace -j 1` → exit 0, **133 test lulus, 0 gagal, 114 suite**.
- 2026-12-09T16:48:54+07:00 — Frontend: `bun install --frozen-lockfile` → "Checked 441 installs ... no changes", exit 0; `bun run check-types` → 5/5 task sukses, 0 error; `bun run build` → 2/2 task sukses.
- 2026-12-09T16:48:54+07:00 — Migrasi DB kosong `postren_baseline`: `APP_MODE=migrate cargo run --quiet --bin postren-server` → "PostgreSQL migrations verified", exit 0; `select count(*) from _sqlx_migrations where success` → **36**.
- 2026-12-09T16:48:54+07:00 — Baseline alat: `inventory.py` → 303 endpoint-method, 297 terautentikasi, **179 tulis, 10 ber-guard, 5 tanpa scope, 6 diaudit**; `fkscan.py` → exit 0; `check_plan.py` → 129 tugas/46 WP, OK.
- 2026-12-09T16:48:54+07:00 — Gerbang guard: `check_endpoint_guards.py --write` → baseline 179 endpoint; verifikasi normal → OK. Uji negatif (tambah `POST /test/new`) → exit 1 dengan pesan "endpoint tulis baru belum punya baris harapan otorisasi"; setelah dipulihkan → OK.
- 2026-12-09T16:48:54+07:00 — Smoke web lokal pada hasil build (`node build/index.js`) → `GET /` 200, header `x-content-type-options: nosniff`, `referrer-policy: no-referrer`, `x-frame-options: DENY`, `content-security-policy` terpasang.
