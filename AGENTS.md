# AGENTS.md — Pintu Masuk Sesi Kerja

Baca berkas ini lebih dulu di setiap sesi. Isinya ringkas; rincian ada di berkas yang dirujuk.

## 1. Apa Ini

**Postren**: platform ERP modular untuk yayasan dan lembaga pendidikan (formal, pesantren/diniyah, non-formal/kursus, perguruan tinggi). Lembaga dapat berdiri sendiri atau di bawah yayasan. Modul dapat dipasang/dicopot dan diaktifkan per lembaga.

| Bagian | Teknologi | Lokasi |
|---|---|---|
| Backend | Rust (edition 2024), Axum 0.8, sqlx 0.8 (query runtime, tanpa makro `query!`), PostgreSQL 17 | `backend/` — gateway `bins/postren-server`, inti `crates/postren-core`, bersama `crates/postren-shared`, 33 crate `crates/modules/mod-*`, sidecar `crates/module-host`, 4 `services/` |
| Web | SvelteKit 5, Bun, Turborepo | `frontend/apps/web`, paket `frontend/packages/*` |
| Docs | Fumadocs | `frontend/apps/fumadocs` |
| Mobile | Expo (standalone, bukan workspace Bun) | `frontend/apps/mobile` |
| Target produksi | **Linux Ubuntu/Debian saja** (systemd) | — |

## 2. Status Saat Ini (2026-12-09)

Audit menyeluruh selesai. **M0 selesai; M2 berjalan (WP-2.1 dan WP-2.2 selesai).**
- 183 dari 184 endpoint tulis modul memakai `require_permission`/`require_roles`/`role_matches_step`; sisa satu endpoint publik verifikasi. Audit tulis masih 9/184 (WP-2.4).
- RLS aktif (WP-1.5): `postren_app` non-owner + `FORCE`; konteks tenant per koneksi dari token; 125 pembacaan ulang tanpa predikat dibekukan di `scope_debt.json`; uji lintas tenant baru 2 jalur.
- Outbox approval punya worker (WP-2.1); pembayaran tagihan memakai kunci baris + riwayat idempoten, auto-debit wajib mandat (WP-2.2).
- Rahasia di `backend/.env`/`infra/.env`; repo git lokal, commit lokal saja (belum ada remote).

Rencana: 12 milestone (M0–M11), 46 paket kerja (WP), 129 tugas. **Milestone aktif: M2.** Status terkini selalu di `docs/implementation-plan/PROGRESS.md`.

## 3. Urutan Baca

1. `docs/implementation-plan/PROGRESS.md` — WP aktif.
2. `docs/implementation-plan/03-AGENT-WORKFLOW.md` — protokol sesi (wajib diikuti).
3. Baris WP di `docs/implementation-plan/00-MASTER-PLAN.md` → blok T-xxx di `docs/system-analysis/TASKS.md`.
4. `GUIDELINE.md` (aturan) + `docs/implementation-plan/02-ENGINEERING-STANDARDS.md` (templat) bagian yang relevan.
5. `docs/implementation-plan/01-TARGET-STRUCTURE.md` bila menambah/memindah folder atau crate.
6. `docs/implementation-plan/DECISIONS.md` bila WP bertanda "butuh D-xx/K-xx".

## 4. Sumber Kebenaran

**Kode** > `DECISIONS.md` > `GUIDELINE.md` + `02-ENGINEERING-STANDARDS.md` > `docs/system-analysis/` > dokumen produk lama (`docs/01-…07-`, `00 REFERENCE`). Dokumen produk lama berisi rancangan dan sebagian tertinggal dari kode; bila bertentangan, verifikasi ke kode dan perbaiki dokumennya.

## 5. Aturan Keras

1. Kerjakan hanya WP di PROGRESS sesuai urutan; setiap pekerjaan punya task file `docs/<UNIX>_<NAMA>.md`.
2. Setiap endpoint tulis: periksa izin, scope dari token (bukan body), transaksi tenant, audit (GUIDELINE §5).
3. Jangan mencetak nilai rahasia (`.env`, kredensial); sebut nama key saja.
4. Jangan mengedit migrasi yang sudah ada; migrasi baru mulai `20261210000012_…`.
5. Jangan commit/push kecuali diminta; jangan hapus berkas di luar daftar WP tanpa konfirmasi.
6. Jangan menulis "sudah diuji" tanpa menjalankan gate (GUIDELINE §13); catat perintah + hasil.
7. Jangan memperbaiki pelanggaran lain sambil lalu (GUIDELINE §15) — catat dan biarkan untuk WP-nya.
8. Gunakan `bun run check-types`, bukan `bun run check` (Biome menulis ulang berkas).
9. Akhiri setiap sesi dengan memperbarui task file, PROGRESS.md, dan (bila ada) DECISIONS.md.

## 6. Perintah Penting

```
# backend (dari backend/)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
APP_MODE=migrate cargo run --quiet --bin postren-server

# frontend (dari frontend/)
bun install && bun run check-types && bun run build

# audit & rencana (dari akar repo; PowerShell: $env:PYTHONIOENCODING='utf-8')
python tools/analysis/inventory.py
python tools/analysis/fkscan.py
python tools/analysis/check_plan.py
python docs/system-analysis/specs/validate_manifests.py
```

Lingkungan dev: Windows 11, PostgreSQL di container Podman `postren-db` port host 5434. Bahasa dokumen dan pesan pengguna: Indonesia; identifier kode: Inggris.
