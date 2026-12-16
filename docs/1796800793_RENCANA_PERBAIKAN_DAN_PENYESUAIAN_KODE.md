# Rencana Perbaikan dan Penyesuaian Kode

## Informasi Task
- ID: 1796800793
- WP: — (perencanaan; menghasilkan WP-0.1 … WP-11.2)
- Tugas: seluruh T-000 … T-304 (pemetaan), revisi GUIDELINE (bagian dari T-104)
- Status: DONE
- Dibuat: 2026-12-09T00:00:00+07:00
- Agent/Pengembang: Claude

## Deskripsi Permasalahan
Audit `docs/system-analysis/` menghasilkan 129 tugas tetapi belum ada urutan eksekusi, struktur target, standar penulisan yang sesuai kode nyata, maupun protokol agar sesi AI baru dapat melanjutkan tanpa konteks percakapan. `GUIDELINE.md` lama memuat klaim yang tidak sesuai kode (19 crate, prefiks `hr_/fin_`, hook transaksional, api-client hasil generate, OpenAPI modul, masking terpusat, `BrandThemeContext`, jalur rilis Windows).

## Fitur/Target
- [x] Rencana induk milestone M0–M11, 46 WP, setiap tugas terjadwal tepat sekali, dependensi tidak mundur milestone.
- [x] Struktur folder aktual → target dan urutan perpindahan.
- [x] Standar teknis dengan templat berbasis API nyata.
- [x] Protokol sesi agent, templat task file, templat serah terima.
- [x] PROGRESS dan DECISIONS sebagai berkas status.
- [x] Pintu masuk `AGENTS.md` + `CLAUDE.md`.
- [x] GUIDELINE ditulis ulang berdasarkan verifikasi kode.
- [x] Alat analisis dipindah ke repo (`tools/analysis/`) dengan path relatif + pemeriksa rencana.

## Solusi & Rencana
Berkas yang dibuat/diubah (tanpa mengubah kode aplikasi, DB, atau konfigurasi):
- `AGENTS.md`, `CLAUDE.md` (baru)
- `GUIDELINE.md` (ditulis ulang, revisi 2)
- `docs/implementation-plan/{README, 00-MASTER-PLAN, 01-TARGET-STRUCTURE, 02-ENGINEERING-STANDARDS, 03-AGENT-WORKFLOW, PROGRESS, DECISIONS}.md` (baru)
- `docs/05-development/coding-standards.md` (banner status + 2 koreksi)
- `docs/README.md` (bagian "Mulai di Sini" + catatan keakuratan)
- `tools/analysis/{inventory, gen_inventory_md, fkscan, gen_drawio, check_plan}.py`, `README.md`

## Progress
### Sudah Dikerjakan
Semua target di atas.
### Belum Dikerjakan
- Tidak ada keputusan terbuka. Sisa yang hanya dapat diselesaikan saat implementasi: pemilihan penyedia pembayaran (K-10, WP-10.2), verifikasi nilai tarif BPJS/PPh21 (K-21, WP-10.1), hasil spike SSO (D-05, WP-6.2).
- Eksekusi dimulai di WP-0.1.

## Riwayat Pengerjaan
- 2026-12-09T00:00:00+07:00 — Audit dan rancangan (`docs/system-analysis/`), TASKS.md 129 tugas.
- 2026-12-09T00:00:00+07:00 — Rencana implementasi, GUIDELINE revisi 2, AGENTS/CLAUDE, alat analisis. Bukti: `python tools/analysis/check_plan.py` → "tugas di TASKS.md: 129; tugas terjadwal: 129; WP: 46 — OK"; `inventory.py` dijalankan ulang dari lokasi baru → 303/179/10/6 (identik); `fkscan.py` → 45 FK lintas modul (identik).
- 2026-12-09T00:00:00+07:00 — Pemilik mendelegasikan semua keputusan terbuka ke rekomendasi terbaik/teraman. Dicatat di `DECISIONS.md` (D-03, D-05, D-07..D-10, D-12 baru, K-01, K-06, K-10, K-19..K-23), ringkasan di `TASKS.md`, catatan blokir di `PROGRESS.md` diganti rujukan keputusan. Verifikasi pendukung: `frontend/package.json` workspaces tidak memuat `frontend/edutren`; relasi wali kelas = `homeroom_employee_id` (migrasi 20261209000010); `bk_cases` belum punya kolom konselor.
