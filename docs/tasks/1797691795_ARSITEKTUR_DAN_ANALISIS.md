# Arsitektur dan Analisis Sistem

## Informasi Task
- ID: 1797691795
- Tugas: F0.06
- Keputusan terkait: K-31, K-43, K-67
- Status: DONE
- Dibuat: 2026-12-19T21:49:55+07:00
- Diselesaikan: 2026-12-19 (sesi lanjutan)
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
Dokumen arsitektur dan analisis sistem belum sesuai kode dan K-67: rujukan ke federasi, AFFILIATED, entitlement
langganan, tugas lama (WP/T), dan angka lama (37 modul, 179 endpoint, dsb.). Angka dan status harus diambil dari
alat audit dan kode, bukan dari rencana lama.

## Fitur/Target
- [x] Angka diambil dari alat audit (lihat Gate).
- [x] Diagram sesuai kode: komponen gateway (`edutren-server`: outbox, notifikasi, dashboard, installer), inti
  (`edutren-core`: domain, idempotensi, scheduler, audit), sidecar (`module-host`), agen (`edutren-agent`), penempatan
  `REMOTE`/`CONTAINER`, skema `m_*`, dan RLS diperiksa keberadaannya di kode dan basis data dev. Diagram dibuat
  sebagai teks; tidak ada berkas Draw.io yang berlaku.
- [x] Tidak ada rujukan ke fitur yang sudah dihapus sebagai fitur yang berlaku. Sisa kemunculan (AFFILIATED,
  entitlement, federasi, langganan) hanya di kalimat yang menyatakan bahwa fitur itu dicabut atau ditiadakan
  (K-67), atau sebagai pengukuran lama yang diberi tanda.

## Berkas yang Direvisi
| Berkas | Revisi | Catatan |
|---|---|---|
| `docs/04-architecture/system-architecture.md` | 2026-12-19 | Dari kode; K-67; penyimpanan berkas dicatat (`file_key` tanpa penyimpanan) |
| `docs/04-architecture/database-design.md` | 2026-12-19 | Angka dari DB dev; `BYPASSRLS` pada peran `edutren` dicatat |
| `docs/04-architecture/api-design.md` | 2026-12-19 | Header dan kode galat diverifikasi; katalog dari `module_openapi_paths.json` |
| `docs/system-analysis/SYSTEM_ANALYSIS.md` | 2026-12-19 | Ringkasan eksekutif dan tabel gap memakai status revisi 3 dan F-ID |
| `docs/system-analysis/01-module-catalog.md` | 2026-12-19 | ID lama diganti; klaim guard cuti dan POS dikoreksi ke izin di kode; klaim "Missing" yang belum diverifikasi ulang ditandai |
| `docs/system-analysis/02-business-workflow.md` | 2026-12-19 | AFFILIATED dicabut; H-04 tertutup; ID lama diganti |
| `docs/system-analysis/03-data-model.md` | 2026-12-19 | Dari DB: 66 tabel `core_*`, 36 skema, 211 tabel modul, 373 FK, 85 lintas modul |
| `docs/system-analysis/04-roles-permissions-api.md` | 2026-12-19 | Angka otorisasi dari `check_endpoint_guards.py`; label WP/T dicabut |
| `docs/system-analysis/05-gap-and-recommendations.md` | 2026-12-19 (revisi 3) | Setiap temuan berstatus Tertutup, Sebagian, Terbuka, atau Belum diverifikasi |
| `docs/system-analysis/06-business-rule-conformance.md` | 2026-12-19 | 49 aturan aktif; 18 Terpenuhi, 22 Sebagian, 9 Belum, 1 Tidak berlaku |
| `docs/system-analysis/07-endpoint-inventory.md` | 2026-12-19 | Dibangkitkan ulang dengan `gen_inventory_md.py`; 0 rujukan lama |
| `docs/system-analysis/08-modular-platform-blueprint.md` | 2026-12-19 | Ditulis ulang untuk K-67; federasi, entitlement, dan tautan yayasan dicabut |
| `docs/system-analysis/09-module-manifest-spec.md` | 2026-12-19 | ID lama diganti; kolom `license` ditandai tidak berlaku |
| `docs/system-analysis/10-database-modularity-plan.md` | 2026-12-19 | Status skema dan angka per 2026-12-19; ID lama diganti; federasi dicabut |
| `docs/system-analysis/11-module-runtime-analysis.md` | 2026-12-19 | ID lama diganti tugas F3/F6; WASM di luar rencana |

## Catatan Batas (tidak menghalangi DONE)
- Angka pengukuran lama yang belum diukur ulang ditandai di dokumen (mis. pembacaan SQL lintas modul 21 tabel, pemecahan
  FK per pasangan). Pengukuran ulang dijadwalkan di F3.01 sebelum pekerjaan dimulai.
- `validate_manifests.py` (`docs/system-analysis/specs/`) belum dijalankan: paket Python `jsonschema` belum terpasang
  di host. Ini perlu dijalankan sebelum F3.04.
- Kolom `license` masih ada di skema manifes. Penghapusannya termasuk F3.04.
- Tabel `core_institutions` masih memuat nilai `AFFILIATED` di CHECK lama. Pembersihan memerlukan migrasi baru
  (`20261210000094_…`); belum ada tugas yang memegangnya.

## Gate
| Perintah | Hasil |
|---|---|
| `python3 tools/analysis/inventory.py` | 416 pasangan metode-path; 407 terautentikasi; 218 tulis (ber-guard 218, teraudit 218); 4 tulis tanpa scope |
| `python3 tools/analysis/check_endpoint_guards.py` | endpoint tulis: 221 (baseline 221, ber-guard 221); endpoint baca: 189 (ber-guard 189); OK |
| `python3 tools/analysis/fkscan.py` | FK total 373; ke core 91; lintas modul (non-core) 85 |
| `python3 tools/analysis/scope_lint.py` | temuan 112 (baseline 112); Status OK |
| `python3 tools/analysis/db_lint.py` | Status OK; tidak ada pelanggaran modularitas baru |
| `python3 tools/analysis/check_plan.py` | OK |
| Pemeriksaan tautan relatif di `docs/`, `README.md`, `AGENTS.md`, `GUIDELINE.md` (dengan decode URL) | 277 tautan, 0 rusak |
| `python3 docs/system-analysis/specs/validate_manifests.py` | **Tidak dijalankan**: paket `jsonschema` belum terpasang |

Selisih: `inventory.py` menghitung 218 tulis, sedangkan `check_endpoint_guards.py` menghitung 221 tulis. Keduanya berasal
dari alat yang sama dengan cara hitung berbeda. Dokumen memakai angka gerbang (221) dan mencatat sumbernya.
