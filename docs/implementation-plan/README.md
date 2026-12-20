# Rencana Implementasi

Rencana tunggal untuk membawa Edutren ke rilis 1.0 siap produksi sesuai model produk K-67.

| Berkas | Isi |
|---|---|
| [00-MASTER-PLAN.md](00-MASTER-PLAN.md) | Tujuan, fase F0–F7 dan kriteria keluarnya, jalur kritis, kondisi awal terukur |
| [TASKS.md](TASKS.md) | 72 tugas `F<fase>.<nn>` dengan lingkup dan kriteria selesai |
| [PROGRESS.md](PROGRESS.md) | Status setiap tugas dan log sesi (satu-satunya tempat status) |
| [DECISIONS.md](DECISIONS.md) | Keputusan yang berlaku (D-xx, K-xx) |
| [01-TARGET-STRUCTURE.md](01-TARGET-STRUCTURE.md) | Struktur folder/crate yang dituju dan realisasinya |
| [02-ENGINEERING-STANDARDS.md](02-ENGINEERING-STANDARDS.md) | Templat kode (endpoint tulis, migrasi, uji) |
| [03-AGENT-WORKFLOW.md](03-AGENT-WORKFLOW.md) | Protokol sesi kerja |

Alur singkat: baca PROGRESS → pilih tugas yang dependensinya `DONE` → buat task file `docs/<UNIX>_<NAMA>.md` →
kerjakan → jalankan gerbang → catat hasil di task file, status di PROGRESS, keputusan di DECISIONS →
`python3 tools/analysis/check_plan.py`.
