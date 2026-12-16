# 1797162000 — Sisa Temuan Audit UI (Penutupan & Verifikasi)

Status: **selesai** (gate backend, frontend, analisis, dan uji DB tenant hijau).
Lanjutan langsung dari [`1797161000_IMPLEMENTASI_TEMUAN_AUDIT_UI.md`](./1797161000_IMPLEMENTASI_TEMUAN_AUDIT_UI.md).

---

## 1. Ringkasan Penyelesaian

Enam butir sisa pada §3 audit sebelumnya telah ditutup dan diverifikasi ulang:

1. **Guard baca GET modul** — `require_read_permission` dipasang pada seluruh endpoint GET staf; rute portal memakai `portal_self::actor` / `own_student_filter`. Picker relasi menggunakan endpoint rujukan ringan (`/refs`, hanya id + label). Hasil `check_endpoint_guards.py`: **198/198 endpoint tulis** dan **175/175 endpoint baca** ber-guard.
2. **Approval CRUD `202 PendingChange`** — `generic_crud.rs` menahan perubahan yang cocok dengan `mod_approval_policies` lewat `stage_change` (indeks unik parsial pada migrasi `20261210000046_approval_request_dedupe.sql`), mengembalikan HTTP `202`, lalu menerapkannya setelah disetujui lewat `apply_staged_change`. Bug binding JSONB bertipe teks pada jalur tulis generik juga sudah diperbaiki dan diverifikasi lewat uji DB dan HTTP.
3. **Ekspor massal CSV** — util CSV + endpoint ekspor data master (peserta didik, pegawai, tagihan, dompet) dengan masking data sensitif (NIK, UID kartu) dan tombol **Ekspor** pada `DynamicModuleView`.
4. **Optimasi beranda & bundel nyata** — beranda menggunakan satu endpoint agregasi (`backend/bins/postren-server/src/dashboard.rs`), dan impor mati ke `demoApi`/seed demo telah dihapus dari `frontend/apps/web/src/lib/app/adapter.ts`.
5. **`/teacher/*`** — dialihkan ke endpoint modul ber-`*Read`, bukan `/rows` yang mensyaratkan `Manage`.
6. **Uji DB tenant** — dijalankan terhadap `postren-db` (port `5434`) untuk `crud_approval`, `crud_approval_http`, `crud_export`, dan `report_periods` — seluruhnya lulus.

---

## 2. Bukti Gate (dijalankan 2026-12-14)

| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo check --workspace --all-targets` | exit 0 |
| `cargo test -p postren-tenant-tests --test crud_approval --test crud_approval_http --test crud_export --test report_periods` | **11/11 lulus** (5 + 2 + 2 + 2) |
| `python tools/analysis/check_endpoint_guards.py` | 198/198 tulis, 175/175 baca, OK |
| `python tools/analysis/gen_module_specs.py --check` | 35/35 modul, 0 masalah, OK |
| `python tools/analysis/db_lint.py` | exit 0 (tanpa pelanggaran baru) |
| `python tools/analysis/scope_lint.py` | exit 0 (122 temuan, baseline 122) |
| `python tools/analysis/fkscan.py` | exit 0 (225 tabel, 266 FK) |
| `python tools/analysis/check_plan.py` | exit 0 (129 tugas, 46 WP) |
| `python docs/system-analysis/specs/validate_manifests.py` | exit 0 |
| `bun run check-types` | 5/5 paket, 0 error, 0 warning |
| `bun run build` | 2/2 build, exit 0 (`@sveltejs/adapter-node`) |

---

## 3. Catatan & Batas

- Belum dilakukan rebuild/redeploy ulang container `postren-selfhosted-api-1` dan `postren-web` pada putaran verifikasi ini; bila diperlukan, bangun ulang kedua image agar perubahan backend (`000046`, guard baca, `202 PendingChange`, `dashboard.rs`, ekspor CSV) dan frontend terbaru aktif di server.
- Tidak ada `git commit`/`push` yang dilakukan.
