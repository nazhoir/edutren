# Spesifikasi Modul Postren

Spesifikasi fungsional dan UI untuk **36 modul** (`ModuleCode`). Setiap dokumen menetapkan
ketentuan halaman, UI, form, input, tombol, relasi, fitur, operasi massal, dan CRUD, lalu
menandai statusnya terhadap kode (Ada / Sebagian / Belum).

## Cara Pakai

| Kebutuhan | Buka |
|---|---|
| Aturan yang berlaku untuk semua modul (pola halaman, tombol baku, form, impor/ekspor, CRUD, hak akses, NIK) | [00-standar-ui-crud.md](./00-standar-ui-crud.md) |
| Ketentuan satu modul | `<kode>.md` di tabel bawah |
| Fakta kode (endpoint, DTO, tabel, enum, FK, kode galat, UI generik) | Lampiran A di tiap dokumen modul (dibangkitkan) |
| Daftar pekerjaan yang belum dibangun | bagian 14 tiap dokumen modul |
| Tampilan nyata semua layar (data contoh, tanpa server) | rute web `/demo` — lihat [`frontend/apps/web/src/lib/demo/README.md`](../../frontend/apps/web/src/lib/demo/README.md) |

## Struktur Dokumen Modul

1. Identitas · 2. Tujuan dan Ruang Lingkup · 3. Fitur · 4. Entitas dan Relasi ·
5. Halaman dan UI · 6. Form dan Input · 7. Tombol dan Aksi · 8. Operasi Massal ·
9. Matriks CRUD · 10. Alur Status · 11. Aturan Bisnis dan Validasi · 12. Hak Akses ·
13. Integrasi, Audit, dan Notifikasi · 14. Gap dan Prioritas · Lampiran A (otomatis).

## Menjaga Dokumen Tetap Sinkron dengan Kode

```
python tools/analysis/module_facts.py              # baca ulang fakta dari kode
python tools/analysis/gen_module_specs.py          # segarkan Lampiran A dan indeks di bawah
python tools/analysis/gen_module_specs.py --check  # gerbang CI
python tools/analysis/gen_module_specs.py --brief <kode>   # ringkasan fakta saat menulis
```

`--check` gagal bila: dokumen modul hilang, judul wajib hilang, Lampiran A tertinggal dari kode,
ada endpoint (`METHOD /path`) atau tabel milik modul yang tidak dibahas di bagian ketentuan.
Jadi setiap endpoint atau tabel baru wajib disertai pembaruan spesifikasi.

Urutan sumber kebenaran tetap: **kode** > `DECISIONS.md` > `GUIDELINE.md` > dokumen ini >
dokumen produk lama. Dokumen ini menggantikan bagian A–E di
`docs/system-analysis/01-module-catalog.md` (snapshot audit 2026-12-09).

## Indeks Modul

Urutan: Modul Inti lalu Plugin, per kategori (sama dengan katalog aplikasi).

<!-- INDEX:BEGIN -->

| # | Modul | Kode | Tier | Kategori | Endpoint | Tabel | UI web generik | Spesifikasi |
|--:|---|---|---|---|--:|--:|---|---|
| 1 | Invoicing | `invoicing` | Inti | Keuangan | 12 | 6 | ya | [invoicing.md](./invoicing.md) |
| 2 | Employees (GTK) | `employees` | Inti | SDM | 5 | 5 | ya | [employees.md](./employees.md) |
| 3 | Approvals | `approvals` | Inti | Tata Kelola | 7 | 4 | ya | [approvals.md](./approvals.md) |
| 4 | Academic / SIAKAD | `academic` | Inti | Pendidikan | 69 | 46 | ya | [academic.md](./academic.md) |
| 5 | Students & PPDB | `students` | Inti | Pendidikan | 7 | 4 | ya | [students.md](./students.md) |
| 6 | Accounting | `accounting` | Plugin | Keuangan | 11 | 6 | ya | [accounting.md](./accounting.md) |
| 7 | Expenses | `expenses` | Plugin | Keuangan | 4 | 1 | ya | [expenses.md](./expenses.md) |
| 8 | Wallet & Tabungan | `wallet` | Plugin | Keuangan | 16 | 5 | ya | [wallet.md](./wallet.md) |
| 9 | Assets & Maintenance | `assets` | Plugin | Operasional | 6 | 4 | ya | [assets.md](./assets.md) |
| 10 | Inventory | `inventory` | Plugin | Operasional | 8 | 3 | ya | [inventory.md](./inventory.md) |
| 11 | Point of Sale | `pos` | Plugin | Operasional | 3 | 11 | ya | [pos.md](./pos.md) |
| 12 | Appraisals | `appraisals` | Plugin | SDM | 7 | 2 | ya | [appraisals.md](./appraisals.md) |
| 13 | Payroll | `payroll` | Plugin | SDM | 13 | 4 | ya | [payroll.md](./payroll.md) |
| 14 | Recruitment | `recruitment` | Plugin | SDM | 4 | 1 | ya | [recruitment.md](./recruitment.md) |
| 15 | Time Off | `time_off` | Plugin | SDM | 8 | 3 | ya | [time_off.md](./time_off.md) |
| 16 | Federasi Lintas Instance | `federation` | Plugin | Tata Kelola | 9 | 3 | ya | [federation.md](./federation.md) |
| 17 | ID Card Studio | `id_cards` | Plugin | Tata Kelola | 6 | 2 | ya | [id_cards.md](./id_cards.md) |
| 18 | Letters & Permits | `letters` | Plugin | Tata Kelola | 4 | 5 | ya | [letters.md](./letters.md) |
| 19 | Sign (E-Signature) | `sign` | Plugin | Tata Kelola | 6 | 1 | ya | [sign.md](./sign.md) |
| 20 | Blog | `blog` | Plugin | Web & Pembelajaran | 5 | 2 | ya | [blog.md](./blog.md) |
| 21 | CBT | `cbt` | Plugin | Web & Pembelajaran | 18 | 8 | ya | [cbt.md](./cbt.md) |
| 22 | LMS / E-Learning | `elearning` | Plugin | Web & Pembelajaran | 12 | 7 | ya | [elearning.md](./elearning.md) |
| 23 | Website | `website` | Plugin | Web & Pembelajaran | 12 | 3 | ya | [website.md](./website.md) |
| 24 | e-Perpus | `library` | Plugin | Web & Pembelajaran | 11 | 5 | ya | [library.md](./library.md) |
| 25 | Attendance | `attendance` | Plugin | Pendidikan | 4 | 1 | ya | [attendance.md](./attendance.md) |
| 26 | Bimbingan Konseling | `counseling` | Plugin | Pendidikan | 19 | 12 | ya | [counseling.md](./counseling.md) |
| 27 | Boarding & Pesantren | `boarding` | Plugin | Pendidikan | 18 | 14 | ya | [boarding.md](./boarding.md) |
| 28 | Industri / DU-DI | `industry` | Plugin | Pendidikan | 10 | 4 | ya | [industry.md](./industry.md) |
| 29 | Kesiswaan & E-Vote | `student_affairs` | Plugin | Pendidikan | 16 | 7 | ya | [student_affairs.md](./student_affairs.md) |
| 30 | Kursus / LKP | `courses` | Plugin | Pendidikan | 11 | 10 | ya | [courses.md](./courses.md) |
| 31 | Modul Ajar & AI | `teaching_modules` | Plugin | Pendidikan | 5 | 1 | ya | [teaching_modules.md](./teaching_modules.md) |
| 32 | Konektor Neo Feeder | `pddikti_connector` | Plugin | Perguruan Tinggi | 9 | 3 | ya | [pddikti_connector.md](./pddikti_connector.md) |
| 33 | LPPM & Kegiatan | `lppm_activities` | Plugin | Perguruan Tinggi | 10 | 4 | ya | [lppm_activities.md](./lppm_activities.md) |
| 34 | Portal Jurnal Ilmiah | `journal` | Plugin | Perguruan Tinggi | 11 | 4 | ya | [journal.md](./journal.md) |
| 35 | Repository Kampus | `repository` | Plugin | Perguruan Tinggi | 8 | 2 | ya | [repository.md](./repository.md) |
| 36 | SPMI & SPME | `quality_assurance` | Plugin | Perguruan Tinggi | 17 | 7 | ya | [quality_assurance.md](./quality_assurance.md) |

<!-- INDEX:END -->
