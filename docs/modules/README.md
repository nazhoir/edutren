# Spesifikasi Modul Edutren

Spesifikasi fungsional dan UI untuk **64 modul** (`ModuleCode`: 5 Inti + 59 Plugin; ditambah 4 manifest `platform` internal di `module_manifests.json` sehingga total 68 manifest). Setiap dokumen menetapkan
ketentuan halaman, UI, form, input, tombol, relasi, fitur, operasi massal, dan CRUD, lalu
menandai statusnya terhadap kode (Ada / Sebagian / Belum).

## Cara Pakai

| Kebutuhan | Buka |
|---|---|
| Aturan yang berlaku untuk semua modul (pola halaman, tombol baku, form, impor/ekspor, CRUD, hak akses, NIK) | [00-standar-ui-crud.md](./00-standar-ui-crud.md) |
| Ketentuan satu modul | `<kode>.md` di tabel bawah |
| Fakta kode (endpoint, DTO, tabel, enum, FK, kode galat, UI generik) | Lampiran A di tiap dokumen modul (dibangkitkan) |
| Daftar pekerjaan yang belum dibangun | bagian 14 tiap dokumen modul |
| Tampilan semua layar | aplikasi nyata (`/apps`, `/modules/<kode>`); rute `/demo` dan `lib/demo` sudah dihapus (K-53) |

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
| 1 | Tagihan | `invoicing` | Inti | Keuangan | 25 | 8 | ya | [invoicing.md](./invoicing.md) |
| 2 | GTK | `employees` | Inti | SDM | 29 | 9 | ya | [employees.md](./employees.md) |
| 3 | Persetujuan | `approvals` | Inti | Tata Kelola | 8 | 4 | ya | [approvals.md](./approvals.md) |
| 4 | Data Siswa | `students` | Inti | Pendidikan | 13 | 4 | ya | [students.md](./students.md) |
| 5 | SIAKAD | `academic` | Inti | Pendidikan | 81 | 48 | ya | [academic.md](./academic.md) |
| 6 | Akuntansi | `accounting` | Plugin | Keuangan | 10 | 6 | ya | [accounting.md](./accounting.md) |
| 7 | Cicilan & Tunggakan | `installments` | Plugin | Keuangan | 6 | 2 | ya | [installments.md](./installments.md) |
| 8 | Kartu Non-Tunai & Uang Saku | `cashless_card` | Plugin | Keuangan | 2 | 0 | ya | [cashless_card.md](./cashless_card.md) |
| 9 | Koperasi & Unit Usaha | `cooperative` | Plugin | Keuangan | 8 | 3 | ya | [cooperative.md](./cooperative.md) |
| 10 | Pembayaran Online | `payments` | Plugin | Keuangan | 2 | 0 | ya | [payments.md](./payments.md) |
| 11 | Pengeluaran | `expenses` | Plugin | Keuangan | 4 | 1 | ya | [expenses.md](./expenses.md) |
| 12 | Tabungan | `wallet` | Plugin | Keuangan | 15 | 5 | ya | [wallet.md](./wallet.md) |
| 13 | ZISWAF & Donasi | `ziswaf` | Plugin | Keuangan | 8 | 3 | ya | [ziswaf.md](./ziswaf.md) |
| 14 | Anjungan Mandiri | `kiosk` | Plugin | Operasional | 5 | 1 | ya | [kiosk.md](./kiosk.md) |
| 15 | Antar Jemput | `transport` | Plugin | Operasional | 9 | 4 | ya | [transport.md](./transport.md) |
| 16 | Aset & Pemeliharaan | `assets` | Plugin | Operasional | 6 | 4 | ya | [assets.md](./assets.md) |
| 17 | Buku Tamu | `front_office` | Plugin | Operasional | 4 | 1 | ya | [front_office.md](./front_office.md) |
| 18 | Inventaris | `inventory` | Plugin | Operasional | 6 | 3 | ya | [inventory.md](./inventory.md) |
| 19 | Kasir & Kantin | `pos` | Plugin | Operasional | 51 | 13 | ya | [pos.md](./pos.md) |
| 20 | Penginapan Tamu | `guest_house` | Plugin | Operasional | 6 | 2 | ya | [guest_house.md](./guest_house.md) |
| 21 | Toko Online Wali | `parent_shop` | Plugin | Operasional | 9 | 3 | ya | [parent_shop.md](./parent_shop.md) |
| 22 | Cuti | `time_off` | Plugin | SDM | 8 | 3 | ya | [time_off.md](./time_off.md) |
| 23 | Penggajian | `payroll` | Plugin | SDM | 13 | 4 | ya | [payroll.md](./payroll.md) |
| 24 | Penilaian Kinerja | `appraisals` | Plugin | SDM | 5 | 2 | ya | [appraisals.md](./appraisals.md) |
| 25 | Rekrutmen | `recruitment` | Plugin | SDM | 4 | 1 | ya | [recruitment.md](./recruitment.md) |
| 26 | Kartu Identitas | `id_cards` | Plugin | Tata Kelola | 19 | 3 | ya | [id_cards.md](./id_cards.md) |
| 27 | Persuratan & Perizinan | `letters` | Plugin | Tata Kelola | 45 | 9 | ya | [letters.md](./letters.md) |
| 28 | Tanda Tangan Elektronik | `sign` | Plugin | Tata Kelola | 12 | 2 | ya | [sign.md](./sign.md) |
| 29 | Bank Soal & Konten Belajar | `question_bank` | Plugin | Web & Pembelajaran | 4 | 0 | ya | [question_bank.md](./question_bank.md) |
| 30 | Blog | `blog` | Plugin | Web & Pembelajaran | 5 | 2 | ya | [blog.md](./blog.md) |
| 31 | LMS | `elearning` | Plugin | Web & Pembelajaran | 16 | 7 | ya | [elearning.md](./elearning.md) |
| 32 | Ujian CBT | `cbt` | Plugin | Web & Pembelajaran | 23 | 8 | ya | [cbt.md](./cbt.md) |
| 33 | Website | `website` | Plugin | Web & Pembelajaran | 19 | 3 | ya | [website.md](./website.md) |
| 34 | e-Perpus | `library` | Plugin | Web & Pembelajaran | 11 | 5 | ya | [library.md](./library.md) |
| 35 | Alumni & Tracer Study | `alumni` | Plugin | Pendidikan | 6 | 2 | ya | [alumni.md](./alumni.md) |
| 36 | Asrama & Kamar | `boarding` | Plugin | Pendidikan | 20 | 13 | ya | [boarding.md](./boarding.md) |
| 37 | BK | `counseling` | Plugin | Pendidikan | 46 | 12 | ya | [counseling.md](./counseling.md) |
| 38 | E-Vote | `evote` | Plugin | Pendidikan | 7 | 3 | ya | [evote.md](./evote.md) |
| 39 | Industri/DU-DI | `industry` | Plugin | Pendidikan | 10 | 4 | ya | [industry.md](./industry.md) |
| 40 | Jadwal Pelajaran | `timetable` | Plugin | Pendidikan | 15 | 0 | ya | [timetable.md](./timetable.md) |
| 41 | Kesehatan Santri | `health` | Plugin | Pendidikan | 2 | 0 | ya | [health.md](./health.md) |
| 42 | Kesiswaan | `student_affairs` | Plugin | Pendidikan | 4 | 2 | ya | [student_affairs.md](./student_affairs.md) |
| 43 | Kursus/LKP | `courses` | Plugin | Pendidikan | 24 | 10 | ya | [courses.md](./courses.md) |
| 44 | Modul Ajar & AI | `teaching_modules` | Plugin | Pendidikan | 7 | 1 | ya | [teaching_modules.md](./teaching_modules.md) |
| 45 | PPDB & PMB Online | `admissions` | Plugin | Pendidikan | 5 | 0 | ya | [admissions.md](./admissions.md) |
| 46 | Perizinan & Kunjungan | `permits` | Plugin | Pendidikan | 7 | 0 | ya | [permits.md](./permits.md) |
| 47 | Poin Pelanggaran & Pengasuhan | `discipline` | Plugin | Pendidikan | 7 | 2 | ya | [discipline.md](./discipline.md) |
| 48 | Presensi | `attendance` | Plugin | Pendidikan | 4 | 1 | ya | [attendance.md](./attendance.md) |
| 49 | Rapor | `report_cards` | Plugin | Pendidikan | 26 | 0 | ya | [report_cards.md](./report_cards.md) |
| 50 | Tahfidz & Hafalan | `tahfidz` | Plugin | Pendidikan | 17 | 0 | ya | [tahfidz.md](./tahfidz.md) |
| 51 | BKD Dosen | `lecturer_workload` | Plugin | Perguruan Tinggi | 2 | 0 | ya | [lecturer_workload.md](./lecturer_workload.md) |
| 52 | Konektor Neo Feeder | `pddikti_connector` | Plugin | Perguruan Tinggi | 9 | 3 | ya | [pddikti_connector.md](./pddikti_connector.md) |
| 53 | Kurikulum OBE | `obe` | Plugin | Perguruan Tinggi | 7 | 3 | ya | [obe.md](./obe.md) |
| 54 | LPPM & Kegiatan | `lppm_activities` | Plugin | Perguruan Tinggi | 8 | 4 | ya | [lppm_activities.md](./lppm_activities.md) |
| 55 | Perkuliahan & KRS | `course_registration` | Plugin | Perguruan Tinggi | 6 | 0 | ya | [course_registration.md](./course_registration.md) |
| 56 | Portal Jurnal | `journal` | Plugin | Perguruan Tinggi | 11 | 4 | ya | [journal.md](./journal.md) |
| 57 | Repositori | `repository` | Plugin | Perguruan Tinggi | 9 | 2 | ya | [repository.md](./repository.md) |
| 58 | SPMI & Akreditasi | `quality_assurance` | Plugin | Perguruan Tinggi | 17 | 7 | ya | [quality_assurance.md](./quality_assurance.md) |
| 59 | Tugas Akhir & Wisuda | `thesis` | Plugin | Perguruan Tinggi | 7 | 0 | ya | [thesis.md](./thesis.md) |
| 60 | API & Webhook | `open_api` | Plugin | Integration | 5 | 2 | ya | [open_api.md](./open_api.md) |
| 61 | Asisten AI | `ai_assistant` | Plugin | Integration | 4 | 1 | ya | [ai_assistant.md](./ai_assistant.md) |
| 62 | Google Workspace | `google_workspace` | Plugin | Integration | 35 | 7 | ya | [google_workspace.md](./google_workspace.md) |
| 63 | Konektor Dapodik & EMIS | `dapodik_emis` | Plugin | Integration | 4 | 1 | ya | [dapodik_emis.md](./dapodik_emis.md) |
| 64 | Notifikasi WhatsApp | `whatsapp` | Plugin | Integration | 6 | 2 | ya | [whatsapp.md](./whatsapp.md) |

<!-- INDEX:END -->

## Peta Produk (Menu ke Modul)

Peta ini menghubungkan menu produk dengan **64 modul** yang sudah terdaftar di kode (`ModuleCode`,
diverifikasi terhadap `backend/crates/modules/*/*.module.json`). Keputusan K-67 (satu instalasi, semua modul
gratis) tetap berlaku.

### Pendidikan (19)

| Menu | Modul di kode | Status |
|---|---|---|
| SIAKAD | `academic` | Modul |
| Jadwal Pelajaran | `timetable` | Modul |
| Rapor | `report_cards` | Modul |
| Data Siswa | `students` | Modul |
| PPDB & PMB Online | `admissions` | Modul |
| GTK | `employees` | Modul |
| Presensi | `attendance` | Modul |
| Asrama & Kamar | `boarding` | Modul |
| Tahfidz & Hafalan | `tahfidz` | Modul |
| Perizinan & Kunjungan | `permits` | Modul |
| Kesehatan Santri | `health` | Modul |
| BK | `counseling` | Modul |
| Kursus/LKP | `courses` | Modul |
| Industri/DU-DI | `industry` | Modul |
| Kesiswaan | `student_affairs` | Modul |
| Poin Pelanggaran & Pengasuhan | `discipline` | Modul |
| Alumni & Tracer Study | `alumni` | Modul |
| E-Vote | `evote` | Modul |
| Modul Ajar & AI | `teaching_modules` | Modul |

### Keuangan (9)

| Menu | Modul di kode | Status |
|---|---|---|
| Tagihan | `invoicing` | Modul |
| Pembayaran Online | `payments` | Modul |
| Cicilan & Tunggakan | `installments` | Modul |
| Tabungan | `wallet` | Modul |
| Kartu Non-Tunai & Uang Saku | `cashless_card` | Modul |
| Akuntansi | `accounting` | Modul |
| Pengeluaran | `expenses` | Modul |
| Penggajian | `payroll` | Modul |
| ZISWAF & Donasi | `ziswaf` | Modul |

### SDM (3)

| Menu | Modul di kode | Status |
|---|---|---|
| Rekrutmen | `recruitment` | Modul |
| Penilaian Kinerja | `appraisals` | Modul |
| Cuti | `time_off` | Modul |

### Tata kelola (5)

| Menu | Modul di kode | Status |
|---|---|---|
| Persetujuan | `approvals` | Modul |
| Persuratan & Perizinan | `letters` | Modul |
| Tanda Tangan Elektronik | `sign` | Modul |
| ID Card Studio | `id_cards` | Modul |
| Federasi | — | Dihapus (K-39) |

### Pembelajaran digital (5)

| Menu | Modul di kode | Status |
|---|---|---|
| LMS | `elearning` | Modul |
| Ujian CBT | `cbt` | Modul |
| Bank Soal & Konten Belajar | `question_bank` | Modul |
| e-Perpus | `library` | Modul |
| Blog/Situs | `blog`, `website` | Modul |

### Operasional (9)

| Menu | Modul di kode | Status |
|---|---|---|
| Aset & Pemeliharaan | `assets` | Modul |
| Inventaris | `inventory` | Modul |
| Kasir & Kantin | `pos` | Modul |
| Koperasi & Unit Usaha | `cooperative` | Modul |
| Toko Online Wali | `parent_shop` | Modul |
| Penginapan Tamu | `guest_house` | Modul |
| Anjungan Mandiri | `kiosk` | Modul |
| Antar Jemput | `transport` | Modul |
| Buku Tamu | `front_office` | Modul |

### Pendidikan tinggi (9)

| Menu | Modul di kode | Status |
|---|---|---|
| Perkuliahan & KRS | `course_registration` | Modul |
| Portal Jurnal | `journal` | Modul |
| Repositori | `repository` | Modul |
| Tugas Akhir & Wisuda | `thesis` | Modul |
| LPPM & Kegiatan | `lppm_activities` | Modul |
| SPMI & Akreditasi | `quality_assurance` | Modul |
| Kurikulum OBE | `obe` | Modul |
| BKD Dosen | `lecturer_workload` | Modul |
| Konektor Neo Feeder | `pddikti_connector` | Modul |

### Integrasi (5)

| Menu | Modul di kode | Status |
|---|---|---|
| Konektor Dapodik & EMIS | `dapodik_emis` | Modul |
| Notifikasi WhatsApp | `whatsapp` | Modul |
| API & Webhook | `open_api` (`webhooks` platform) | Modul |
| Asisten AI | `ai_assistant` | Modul |
| Google Workspace | `google_workspace` | Modul |

### Status kelengkapan

Seluruh item aktif di atas (64 kode modul) sudah memiliki manifest dan spesifikasi modul (`docs/modules/<kode>.md`). Item `Federasi` dihapus permanen sesuai K-39. Daftar kode, nama, dan kategori yang dipakai bersama situs ada di [catalog.json](./catalog.json) (dibangkitkan `tools/analysis/gen_module_catalog.py`; repo edutren-website menyalin dan membandingkannya lewat uji). Rincian gap implementasi per modul ada di bagian 14 tiap dokumen modul.
