# Rencana Implementasi Postren

Rencana perbaikan dan penyesuaian kode berdasarkan audit `docs/system-analysis/` (2026-12-09).

| Berkas | Isi | Kapan dibaca |
|---|---|---|
| [00-MASTER-PLAN.md](00-MASTER-PLAN.md) | Tujuan, milestone M0–M11, 46 paket kerja (WP) yang memetakan 129 tugas, gerbang keluar | memilih pekerjaan |
| [01-TARGET-STRUCTURE.md](01-TARGET-STRUCTURE.md) | Struktur folder aktual → target, perpindahan per WP | menambah/memindah crate, folder |
| [02-ENGINEERING-STANDARDS.md](02-ENGINEERING-STANDARDS.md) | Templat handler, SQL, migrasi, test, OpenAPI, web, mobile | menulis kode |
| [03-AGENT-WORKFLOW.md](03-AGENT-WORKFLOW.md) | Protokol sesi, task file, gate, serah terima | setiap sesi |
| [PROGRESS.md](PROGRESS.md) | Status setiap WP + log sesi | awal & akhir sesi |
| [DECISIONS.md](DECISIONS.md) | Keputusan arsitektur D-01..D-11, K-23 | WP bertanda "butuh D-xx" |

Dokumen terkait:
- [`GUIDELINE.md`](../../GUIDELINE.md) — aturan ringkas + pelanggaran aktual (§15).
- [`docs/system-analysis/TASKS.md`](../system-analysis/TASKS.md) — rincian dan kriteria penerimaan tiap T-xxx.
- [`docs/system-analysis/SYSTEM_ANALYSIS.md`](../system-analysis/SYSTEM_ANALYSIS.md) — indeks hasil audit.
- [`tools/analysis/`](../../tools/analysis/README.md) — alat ukur ulang; `check_plan.py` memeriksa konsistensi rencana.
