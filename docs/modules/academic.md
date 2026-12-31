# Akademik / SIAKAD — `academic`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `academic` |
| Nama tampil | Akademik (SIAKAD untuk perguruan tinggi) |
| Tier / kategori | Inti / Pendidikan |
| Prefix API | `/api/v1/academic` (sekolah, pesantren, kursus) dan `/api/v1/higher_ed` (perguruan tinggi; dipasang dengan kode modul `academic`) |
| Crate | `mod-academic`, `mod-higher-ed` |
| Rute web | `/modules/academic` (beranda, target) dengan sub-halaman di bagian 5 |
| Menu | Modul Inti › Pendidikan › Akademik: Struktur · Rombel · Jadwal · Penilaian · Rapor · (PT) Fakultas & Prodi · KRS · BAP · MBKM · Tugas Akhir · Yudisium · KKN |
| Prasyarat (informasi) | `students`, `employees` |
| Dirujuk oleh | `elearning` (`lms_courses.study_group_id`), `teaching_modules` (`cur_teaching_modules.schedule_id`, `.study_group_id`), `cbt` (`cbt_exam_sessions.study_group_id`); port `homeroom_student_ids` dipakai `counseling` |
| Peran terkait | `TEACHER` (guru) |
| Status implementasi | Backend: 50 endpoint (buat + daftar untuk 25 tabel). UI web: **belum ada**. Mobile: — |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mengelola struktur akademik adaptif empat rumpun (formal, pesantren, kursus,
perguruan tinggi): periode, tingkat, peminatan, kurikulum, rombel/kelas, jadwal dan guru
pengganti, penilaian dengan remedial, rapor multi-format, serta proses khas PT (KRS, BAP, MBKM/RPL,
tugas akhir, yudisium, KKN).

**Pengguna.** Wakasek kurikulum/admin akademik (struktur, jadwal, rapor), wali kelas (rombel,
rapor), guru (nilai, BAP), dosen PA/pembimbing (KRS, TA), mahasiswa/siswa dan wali (portal: jadwal,
nilai, rapor, KRS).

**Termasuk.** Seluruh tabel `edu_*` (kecuali asrama), `cur_curricula`, `grd_*`, `rpt_*`, `pt_*`.

**Tidak termasuk.** Data induk siswa (`students`), modul ajar (`teaching_modules`), LMS (`elearning`),
ujian (`cbt`), sinkron PDDIKTI (`pddikti_connector`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Periode akademik | Tahun ajaran/semester dengan rentang tanggal; tepat satu periode aktif per ruang kerja. Ubah lewat `PATCH /academic/periods/{id}`. | Ada (API) | FR-EDU-01 |
| F-02 | Tingkat & peminatan | Tingkat berurutan (`sequence`); peminatan/jurusan ber-kode. | Ada (API) | FR-EDU-01 |
| F-03 | Kurikulum multi-kerangka | Merdeka, PAUD, K13, KMI, Salaf, SKKNI/kursus, OBE PT, kustom; konfigurasi skala nilai. | Ada (API) | FR-EDU-02, 00 REFERENCE/03 |
| F-04 | Rombel/kelas | Rombel induk (`PRIMARY_HOMEROOM`) atau kelas bergerak (`ELECTIVE_MOVING_CLASS`), kuota, wali kelas, kurikulum. | Ada (API) | FR-EDU-03 |
| F-05 | Anggota rombel | Dialog **Atur anggota** mengisi satu rombel sekaligus. Satu rombel induk per siswa per semester, kuota ditegakkan, siswa rombel lain dipindahkan. Formulir siswa menulis ke catatan yang sama (`edutren_core::classes`, K-78). | Ada | FR-EDU-03, K-78 |
| F-06 | Jadwal | Jadwal mingguan (hari, jam, mapel, guru, ruang); bentrok guru/rombel ditolak DB. | Ada (API) | FR-EDU-05 |
| F-07 | Guru pengganti | Penugasan pengganti per jadwal per tanggal. | Ada (API) | FR-EDU-05, `time_off` |
| F-08 | Komponen nilai | Bobot (%), KKTP, kebijakan remedial (tertinggi, dibatasi KKM, rata-rata). | Ada (API) | FR-EDU-06 |
| F-09 | Nilai & remedial | Nilai 0–100 + huruf + narasi; nilai akhir dihitung menurut `remedial_policy` (tertinggi, dibatasi KKTP, rata-rata); setiap nilai asli (manual, CBT, tugas LMS) tercatat di log remedial. | Ada (API) | FR-EDU-06 |
| F-10 | Templat rapor | Format: akademik, P5, tahfidz, PAUD naratif, progres kursus, KHS PT; tata letak JSON. | Ada (API) | FR-EDU-07 |
| F-11 | Rapor & dispensasi | Rapor per siswa per periode per templat; dispensasi (mis. tunggakan) agar rapor tetap dapat diterbitkan. | Ada (terbitkan per kelas atau satu per satu) | FR-EDU-07, BR-ACA |
| F-12 | Fakultas, prodi, konsentrasi | Struktur PT dengan jenjang (D3–S3, profesi, Ma'had Aly), akreditasi, dekan/kaprodi. | Ada (API) | FR-EDU-11 |
| F-13 | KRS | Rencana studi per semester (total SKS) dengan status persetujuan PA. | Sebagian (status tanpa aturan transisi; tanpa rincian mata kuliah) | FR-EDU-11 |
| F-14 | BAP perkuliahan | Berita acara per jadwal per tanggal (topik, rekap hadir, dokumen bertanda tangan). | Ada (API) | FR-EDU-11 |
| F-15 | MBKM/RPL | Konversi kegiatan ke SKS; persetujuan wajib bukti. | Ada (API) | FR-EDU-11 |
| F-16 | Tugas akhir | Judul, pembimbing, tahapan proposal → seminar → sidang → revisi → lulus. | Sebagian (tahap tanpa aturan transisi) | FR-EDU-11 |
| F-17 | Yudisium | IPK, tanggal lulus, nomor ijazah, SKPI; wajib TA lulus. | Ada (API) | FR-EDU-11 |
| F-18 | KKN | Angkatan, kelompok per desa + DPL, log harian (foto, koordinat). | Ada (API) | FR-EDU-11 |
| F-19 | Ubah/arsip data struktur | Ubah nama/kuota/wali kelas, pindah anggota rombel, hapus jadwal, arsip periode. | Belum | — |
| F-20 | Buku nilai (grid) | Input nilai massal per komponen × siswa, kunci nilai FINAL. | Belum | — |
| F-21 | Terbitkan & cetak rapor | Status `PUBLISHED`, portal siswa dan wali; PDF bersegel belum ada. | Sebagian | `sign`, T-112 |
| F-22 | Kenaikan kelas | Salin rombel ke periode baru + pindah anggota massal. | Belum | — |
| F-23 | Portal siswa/wali | Jadwal, nilai, rapor, KRS (mahasiswa mengisi KRS sendiri). | Belum | T-112 |

## 4. Entitas dan Relasi

### 4.1 Entitas

| Kelompok | Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|---|
| Struktur | Periode | `edu_academic_periods` | unik `(scope_id, name)`; satu `is_active` | aktif/tidak |
| Struktur | Tingkat | `edu_grade_levels` | unik `(scope_id, name)`; urut `sequence` | — |
| Struktur | Peminatan | `edu_specializations` | unik `(scope_id, code)` | — |
| Struktur | Kurikulum | `cur_curricula` | unik `(scope_id, name)`; `framework_type` 8 nilai | — |
| Rombel | Rombel/kelas | `edu_study_groups` | unik `(period_id, name)`; `group_type` 2 nilai | — |
| Rombel | Anggota rombel | `edu_study_group_memberships` | unik `(study_group_id, student_id)`; satu rombel induk per siswa per periode (`uq_edu_study_group_primary`) | — |
| Jadwal | Jadwal | `edu_schedules` | eksklusi bentrok guru (`ex_edu_schedule_teacher`) dan rombel (`ex_edu_schedule_group`) | — |
| Jadwal | Guru pengganti | `edu_schedule_substitutions` | unik `(schedule_id, substitute_date)` | — |
| Penilaian | Komponen nilai | `grd_components` | unik `(study_group_id, subject, name)` | — |
| Penilaian | Nilai | `grd_scores` | unik `(component_id, student_id)` | `DRAFT`, `FINAL` |
| Penilaian | Log remedial | `grd_remedial_logs` | — | append-only |
| Rapor | Templat rapor | `rpt_templates` | unik `(scope_id, name)`; `format` 6 nilai | — |
| Rapor | Rapor | `rpt_cards` | unik `(period_id, student_id, template_id)` | `DRAFT`, `PUBLISHED` |
| Rapor | Dispensasi | `rpt_dispensations` | unik `(card_id)` | — |
| PT | Fakultas | `pt_faculties` | unik `(scope_id, code)` | — |
| PT | Program studi | `pt_study_programs` | unik `(scope_id, code)`; `level` 7 nilai | — |
| PT | Konsentrasi | `pt_concentrations` | unik `(study_program_id, name)` | — |
| PT | KRS | `pt_krs_entries` | unik `(student_id, period_id)` | `DRAFT`, `SUBMITTED`, `APPROVED`, `REJECTED` |
| PT | BAP | `pt_bap_logs` | unik `(schedule_id, held_on)` | — |
| PT | MBKM/RPL | `pt_mbkm_rpl_conversions` | — | `PROPOSED`, `APPROVED`, `REJECTED` |
| PT | Tugas akhir | `pt_theses` | unik `(student_id)` | `PROPOSAL`, `SEMINAR`, `DEFENSE`, `REVISION`, `GRADUATED` |
| PT | Yudisium | `pt_yudisium_graduations` | unik `(student_id)` | final |
| PT | Angkatan KKN | `pt_kkn_batches` | — | — |
| PT | Kelompok KKN | `pt_kkn_groups` | unik `(batch_id, village)` | — |
| PT | Log harian KKN | `pt_kkn_daily_logs` | unik `(group_id, log_date)` | — |

### 4.2 Relasi

| Relasi | Ketentuan |
|---|---|
| Rombel → periode, tingkat, peminatan, kurikulum; wali kelas → `mod_employees` | Lintas modul ke `employees`. |
| Anggota rombel → rombel, `mod_students`, periode induk | Lintas modul ke `students`. |
| Jadwal → periode, rombel, `mod_employees`; pengganti → jadwal, `mod_employees` | Guru pengganti juga dibuat dari `time_off` saat cuti disetujui. |
| Komponen → rombel; nilai → komponen, `mod_students`; log remedial → nilai | — |
| Rapor → periode, `mod_students`, templat; dispensasi → rapor | — |
| Prodi → fakultas; konsentrasi → prodi; KRS → prodi, periode; BAP → jadwal; TA → prodi; yudisium → TA; kelompok KKN → angkatan; log KKN → kelompok | `student_id` di tabel `pt_*` belum ber-FK ke `mod_students` (G-08). |
| Masuk: `lms_courses`, `cur_teaching_modules`, `cbt_exam_sessions` → rombel/jadwal | Rombel tidak boleh dihapus selama dirujuk. |

```mermaid
erDiagram
    edu_academic_periods ||--o{ edu_study_groups : periode
    edu_grade_levels ||--o{ edu_study_groups : tingkat
    cur_curricula ||--o{ edu_study_groups : kurikulum
    edu_study_groups ||--o{ edu_study_group_memberships : anggota
    mod_students ||--o{ edu_study_group_memberships : siswa
    edu_study_groups ||--o{ edu_schedules : jadwal
    edu_schedules ||--o{ edu_schedule_substitutions : pengganti
    edu_study_groups ||--o{ grd_components : komponen
    grd_components ||--o{ grd_scores : nilai
    grd_scores ||--o{ grd_remedial_logs : remedial
    rpt_templates ||--o{ rpt_cards : templat
    rpt_cards ||--o| rpt_dispensations : dispensasi
    pt_faculties ||--o{ pt_study_programs : prodi
    pt_study_programs ||--o{ pt_krs_entries : KRS
    pt_theses ||--o| pt_yudisium_graduations : yudisium
    pt_kkn_batches ||--o{ pt_kkn_groups : kelompok
    pt_kkn_groups ||--o{ pt_kkn_daily_logs : log
```

### 4.3 Tabel pendukung (migrasi 20261210000035/00036/00037)
| Entitas | Tabel | Siklus/opsi | Rujukan |
|---|---|---|---|
| Tahun ajaran | `edu_academic_years` | `PLANNED → ACTIVE → ARCHIVED` | — |
| Kalender akademik | `edu_calendar_events` | `kind`: LIBUR, UJIAN, KEGIATAN, RAPAT, RAPOR, MPLS; `audience`: SEMUA, SISWA, GURU, WALI; `is_effective_day` | — |
| Ruang | `edu_rooms` | `kind`: KELAS, LAB, AULA, MASJID, LAPANGAN, PERPUSTAKAAN, KAMAR; `ACTIVE`/`MAINTENANCE` | — |
| Mata pelajaran | `edu_subjects` | `category`: UMUM, PILIHAN, MULOK, KEJURUAN, DINIYAH, KITAB; kurikulum, jenjang, rumpun, kelompok, fase; KKTP bawaan, `report_order` | — |
| Lembaga penampil mapel | `edu_subject_adoptions` | Mapel Yayasan dengan `shown_in = SELECTED` hanya tampil di lembaga yang tercatat di sini | `edu_subjects`, `core_institutions` |
| Jam pelajaran | `edu_time_slots` | `day_group`: REGULER (hari biasa) atau satu hari tertentu, SENIN sampai MINGGU; `kind`: PELAJARAN, ISTIRAHAT, UPACARA, SHOLAT, NGAJI | — |
| Pengaturan jadwal | `edu_timetable_settings` | Hari sekolah dan hari hadir guru, satu baris per ruang kerja; lihat [timetable](./timetable.md) | — |
| Penugasan mengajar | `edu_teaching_assignments` | `ACTIVE`/`ENDED`; jam per minggu, SK, `group_label` opsional (pembagian kelompok mapel) | `edu_academic_periods`, `mod_employees`, `edu_subjects`, `edu_study_groups` |
| Siswa kelompok penugasan | `edu_teaching_group_members` | keanggotaan siswa per guru pengampu dalam 1 mapel & rombel induk (unik per `(period_id, study_group_id, subject_id)`) | `edu_teaching_assignments`, `mod_students` (logis) |
| Tujuan pembelajaran | `grd_learning_objectives` | fase D/E/F | `edu_grade_levels` |
| Periode rapor | `rpt_report_periods` | 10 `report_type`; `semester`: GANJIL/GENAP; `DRAFT/ACTIVE/COMPLETED` | `edu_academic_periods`, `edu_study_groups` |
| Kokurikuler | `rpt_cocurricular` | 8 dimensi, level BB/MB/BSH/SB | `mod_students`, `edu_academic_periods` |
| Nilai ekstrakurikuler | `rpt_extracurricular_grades` | SANGAT_BAIK/BAIK/CUKUP/KURANG | `saf_extracurriculars` |
| Angkatan kenaikan | `edu_promotion_batches` | `DRAFT → SUBMITTED → APPROVED → APPLIED` (`REJECTED`) | `edu_academic_periods` |
| Item kenaikan | `edu_promotion_items` | `decision`: PENDING, NAIK, TINGGAL, LULUS, TIDAK_LULUS | `edu_promotion_batches`, `mod_students`, `edu_study_groups` |
| Mata kuliah | `pt_courses` | prasyarat sesama `pt_courses` | `pt_study_programs` |
| Kelas kuliah | `pt_class_offerings` | kode kelas, dosen, ruang, hari, jam mulai, jam selesai, catatan jadwal, kapasitas | `edu_academic_periods`, `pt_courses`, `mod_employees` |
| Item KRS | `pt_krs_items` | `DRAFT/SUBMITTED/APPROVED/REJECTED/DROPPED` | `mod_students`, `pt_class_offerings` |
| Mata kuliah yang sudah lulus | `pt_prior_courses` | nilai A–D, asal `EARLIER`/`TRANSFER`/`RPL` (K-113) | `mod_students`, `pt_courses` |
| Nilai PT | `pt_grades` | `DRAFT`/`FINAL` | `pt_krs_items`, `mod_students`, `pt_courses` |
| Semester mahasiswa | `pt_student_semesters` | ACTIVE/LEAVE/INACTIVE/GRADUATED/DROPPED | `mod_students`, `edu_academic_periods` |
| Cuti akademik | `pt_academic_leaves` | PENDING/APPROVED/REJECTED | `mod_students`, `edu_academic_periods`, `core_users` |
| Upacara | `pt_ceremonies` | PLANNED/OPEN/DONE | — |
| Tracer study | `pt_tracer_studies` | EMPLOYED/SELF_EMPLOYED/STUDYING/SEEKING | `mod_students` |

Tabel di atas ditulis lewat jalur generik `/api/v1/rows/academic/<tabel>` (semua terdaftar di
`UPDATABLE_TABLES`); `edu_promotion_items`, `pt_krs_items`, `pt_grades`, `pt_student_semesters`,
`pt_academic_leaves`, `rpt_cocurricular`, dan `rpt_extracurricular_grades` termasuk baris anak.

Empat tabel di atas ditulis dosen dan guru lewat endpoint modul, bukan jalur generik (K-79):
`pt_academic_leaves` dan `pt_tracer_studies` di §7.2, `rpt_cocurricular` dan
`rpt_extracurricular_grades` di dokumen `report_cards`.

## 5. Halaman dan UI

Semua halaman berstatus **Belum** (modul belum punya UI web). Terminologi mengikuti jenis lembaga
(rombel/kelas/halaqah/batch/kelas kuliah).

| ID | Rute web | Jenis | Entitas | Izin lihat |
|---|---|---|---|---|
| H-01 | `/modules/academic` | dashboard | ringkasan periode aktif | `AcademicRead` |
| H-02 | `/modules/academic/periode` | list + form | periode | `AcademicRead` |
| H-03 | `/modules/academic/struktur` | list bertab (Tingkat, Peminatan, Kurikulum) + form | tingkat, peminatan, kurikulum | `AcademicRead` |
| H-04 | `/modules/academic/rombel` | list | rombel | `AcademicRead` |
| H-05 | `/modules/academic/rombel/{id}` | detail | rombel + anggota + jadwal + komponen | `AcademicRead` |
| H-06 | `/modules/academic/jadwal` | custom (kalender mingguan per rombel/guru/ruang) | jadwal, pengganti | `AcademicRead` |
| H-07 | `/modules/academic/penilaian` | custom (buku nilai grid) | komponen, nilai, remedial | `TeachingRead` (guru: rombelnya) |
| H-08 | `/modules/academic/rapor` | list + detail | templat, rapor, dispensasi | `AcademicRead` |
| H-09 | `/modules/academic/pt/struktur` | list bertab (Fakultas, Prodi, Konsentrasi) | `pt_faculties`, `pt_study_programs`, `pt_concentrations` | `AcademicRead` |
| H-10 | `/modules/academic/pt/krs` | list + detail | KRS | `AcademicRead` (dosen PA: bimbingannya) |
| H-11 | `/modules/academic/pt/bap` | list + form | BAP | `TeachingRead` |
| H-12 | `/modules/academic/pt/mbkm` | list + detail | MBKM/RPL | `AcademicRead` |
| H-13 | `/modules/academic/pt/tugas-akhir` | list + detail (kanban tahap) | TA | `AcademicRead` |
| H-14 | `/modules/academic/pt/yudisium` | list + form | yudisium | `AcademicRead` |
| H-15 | `/modules/academic/pt/kkn` | list bertab (Angkatan, Kelompok, Log) | KKN | `AcademicRead` |
| H-16 | `/portal/academic` | detail | jadwal, nilai, rapor, KRS milik sendiri/anak | `PortalSelf` |

### 5.1 Pola halaman utama
- **H-01 Dasbor:** periode aktif, jumlah rombel, siswa tanpa rombel induk, jadwal bentrok/kosong, nilai DRAFT tersisa, rapor belum terbit; tombol pintas.
- **H-04 Rombel:** filter periode (default aktif), tingkat, jenis, peminatan; kolom Nama, Tingkat, Jenis, Wali kelas (nama), Terisi/Kuota, Kurikulum. Aksi: Lihat, Ubah; massal: salin ke periode baru.
- **H-05 Detail rombel:** tab **Anggota** (`GET /academic/study-groups/{id}/members`; tombol Atur anggota membuka daftar centang siswa), **Jadwal**, **Komponen nilai**, **Modul ajar** (slot `teaching_modules`), **Kelas LMS** (slot `elearning`).
- **H-06 Jadwal:** kisi hari × jam; klik slot kosong → form jadwal; klik jadwal → detail + tombol **Tugaskan pengganti**; bentrok ditampilkan dari galat `ACADEMIC_SCHEDULE_CONFLICT`.
- **H-07 Buku nilai:** pilih rombel + mapel → kolom komponen (bobot, KKTP), baris siswa; sel input nilai 0–100, huruf, narasi; tanda di bawah KKTP; tombol **Simpan semua** (massal) dan **Kunci (FINAL)**; ikon riwayat remedial per sel.
- **H-08 Rapor:** filter periode, rombel, templat, status; kolom Siswa, Templat, Status, Diterbitkan; aksi Lihat/Ubah isi (DRAFT), **Terbitkan**, **Dispensasi**, **Cetak PDF**.
- **PT (H-09–H-15):** daftar standar per entitas; H-10 KRS: mahasiswa, prodi, semester, SKS, status; tombol Setujui/Tolak (dosen PA); H-13 TA: kolom per tahap.

## 6. Form dan Input

Semua form berstatus API **Ada**, UI **Belum** kecuali disebut lain. Relasi memakai `EntityPicker`.

### FM-01 Periode — `POST /academic/periods`
| Label | Field | Input | Wajib | Validasi |
|---|---|---|---|---|
| Nama | `name` | teks ("2026/2027 Ganjil") | ya | tidak kosong (`ACADEMIC_PERIOD_NAME_INVALID`); unik (`ACADEMIC_PERIOD_DUPLICATE`) |
| Mulai / selesai | `starts_on`, `ends_on` | tanggal | ya | format (`ACADEMIC_DATE_INVALID`); selesai > mulai (`ACADEMIC_PERIOD_RANGE_INVALID`) |
| Jadikan aktif | `is_active` | saklar | tidak | aktif → periode lain dinonaktifkan |

### FM-02 Tingkat — `POST /academic/grade-levels`: Nama* (`name`, `ACADEMIC_GRADE_LEVEL_INVALID`, unik `ACADEMIC_GRADE_LEVEL_DUPLICATE`), Urutan (`sequence`, angka).
### FM-03 Peminatan — `POST /academic/specializations`: Kode* (`code`), Nama* (`name`); `ACADEMIC_SPECIALIZATION_INVALID`, `ACADEMIC_SPECIALIZATION_DUPLICATE`.
### FM-04 Kurikulum — `POST /academic/curricula`
| Label | Field | Input | Wajib | Validasi |
|---|---|---|---|---|
| Kerangka | `framework_type` | pilihan 8 nilai | ya | `ACADEMIC_FRAMEWORK_TYPE_INVALID` |
| Nama | `name` | teks | ya | `ACADEMIC_CURRICULUM_NAME_INVALID`, unik `ACADEMIC_CURRICULUM_DUPLICATE` |
| Skala nilai | `grading_scale_config` | editor tabel rentang (min, maks, huruf, predikat) | tidak | objek valid (`ACADEMIC_GRADING_SCALE_INVALID`) |

### FM-05 Rombel — `POST /academic/study-groups`
| Label | Field | Input | Wajib | Validasi |
|---|---|---|---|---|
| Periode | `period_id` | picker periode | ya | ada (`ACADEMIC_PERIOD_NOT_FOUND`) |
| Tingkat | `grade_level_id` | picker | ya | `ACADEMIC_GRADE_LEVEL_NOT_FOUND` |
| Nama | `name` | teks | ya | `ACADEMIC_GROUP_NAME_INVALID`; unik per periode (`ACADEMIC_GROUP_DUPLICATE`) |
| Jenis | `group_type` | pilihan Rombel induk / Kelas bergerak | ya | `ACADEMIC_GROUP_TYPE_INVALID` |
| Peminatan | `specialization_id` | picker | tidak | `ACADEMIC_SPECIALIZATION_NOT_FOUND` |
| Kurikulum | `curriculum_id` | picker | tidak | `ACADEMIC_CURRICULUM_NOT_FOUND` |
| Wali kelas | `homeroom_employee_id` | picker pegawai | tidak | `ACADEMIC_HOMEROOM_NOT_FOUND` |
| Kuota | `quota` | angka | tidak | 1–200 (`ACADEMIC_GROUP_QUOTA_INVALID`), default 32 |

### FM-06 Tambah anggota — `POST /academic/study-groups/{id}/members`: Siswa* (`student_id`, picker siswa aktif tanpa rombel induk); galat `ACADEMIC_GROUP_NOT_FOUND`, `ACADEMIC_STUDENT_NOT_FOUND`, `ACADEMIC_GROUP_QUOTA_FULL`, `ACADEMIC_HOMEROOM_TAKEN`, `ACADEMIC_MEMBER_DUPLICATE`.

### FM-07 Jadwal — `POST /academic/schedules`
| Label | Field | Input | Wajib | Validasi |
|---|---|---|---|---|
| Periode, rombel | `period_id`, `study_group_id` | picker | ya | rombel ada (`ACADEMIC_GROUP_NOT_FOUND`); periode sama (`ACADEMIC_SCHEDULE_PERIOD_MISMATCH`) |
| Mapel | `subject` | teks/pilihan mapel kurikulum | ya | `ACADEMIC_SUBJECT_INVALID` |
| Guru | `employee_id` | picker pegawai | tidak | `ACADEMIC_HOMEROOM_NOT_FOUND` (pegawai tidak ada) |
| Hari | `day_of_week` | pilihan Senin–Minggu | ya | 1–7 (`ACADEMIC_DAY_INVALID`) |
| Jam mulai/selesai | `starts_at`, `ends_at` | waktu HH:MM | ya | format (`ACADEMIC_TIME_INVALID`); selesai > mulai (`ACADEMIC_TIME_RANGE_INVALID`); tidak bentrok (`ACADEMIC_SCHEDULE_CONFLICT`) |
| Ruang | `room` | teks | tidak | — |

### FM-08 Guru pengganti — `POST /academic/schedules/{id}/substitutions`: Pengganti* (`substitute_employee_id`), Tanggal* (`substitute_date`), Alasan (`reason`); galat `ACADEMIC_SCHEDULE_NOT_FOUND`, `ACADEMIC_SUBSTITUTION_DUPLICATE`, `ACADEMIC_DATE_INVALID`, `ACADEMIC_SUBSTITUTION_DATE_INVALID` (pelajaran itu tidak berlangsung pada tanggal tersebut), `ACADEMIC_SUBSTITUTION_SAME_TEACHER`, `ACADEMIC_SUBSTITUTION_BUSY` (guru pengganti sedang mengajar pada jam itu) (K-118).

### FM-09 Komponen nilai — `POST /academic/grade-components`
Kelas dan mapel yang diajar* (`assignment_id`, `ACADEMIC_CLASS_REQUIRED`), Nama* (`ACADEMIC_COMPONENT_NAME_INVALID`, unik `ACADEMIC_COMPONENT_DUPLICATE`), Jenis (`kind`), TP yang diukur (`objective_code`), Tanggal. Hanya guru pengampu. Bobot, KKTP, dan kebijakan remedial disalin dari `GET /academic/grade-rules` (K-105).

### FM-10 Nilai — `POST /academic/grade-components/{id}/scores` (sel buku nilai)
Siswa*, Nilai* 0–100 (`ACADEMIC_SCORE_INVALID`), Huruf (`ACADEMIC_LETTER_INVALID`), Narasi, Status DRAFT/FINAL. Simpan ulang = perbarui + log remedial bila nilai berubah.

### FM-11 Templat rapor — `POST /academic/report-templates`: Nama* (unik), Format* (6 nilai), Tata letak (`layout`, editor blok; `ACADEMIC_LAYOUT_INVALID`).
### FM-12 Rapor — `POST /academic/report-cards`: Periode*, Siswa*, Templat*, Isi (`payload`, diisi otomatis dari nilai; `ACADEMIC_PAYLOAD_INVALID`); unik per periode+siswa+templat (`ACADEMIC_CARD_DUPLICATE`).
### FM-13 Dispensasi — `POST /academic/report-cards/{id}/dispensations`: Alasan* (`ACADEMIC_DISPENSATION_REASON_INVALID`), Berlaku sampai (`valid_until`).

### FM-14..FM-22 Perguruan tinggi (`/higher_ed`)
| Form | Endpoint | Field (wajib*) | Galat utama |
|---|---|---|---|
| Fakultas | `POST /higher_ed/faculties` | Nama*, Kode*, Dekan (picker pegawai) | `PT_NAME_INVALID`, `PT_CODE_INVALID`, `PT_FACULTY_DUPLICATE` |
| Prodi | `POST /higher_ed/study-programs` | Fakultas*, Nama*, Kode*, Jenjang* (D3/D4/S1/Profesi/S2/S3/Ma'had Aly), Akreditasi, Kaprodi | `PT_PROGRAM_DUPLICATE` |
| Konsentrasi | `POST /higher_ed/concentrations` | Prodi*, Nama* | `PT_CONCENTRATION_DUPLICATE` |
| KRS | `POST /higher_ed/krs` | Mahasiswa*, Prodi*, Periode*, Semester*, Total SKS* (target: rincian mata kuliah) | `PT_KRS_INVALID`, `PT_KRS_DUPLICATE` |
| BAP | `POST /higher_ed/bap` | Jadwal*, Tanggal*, Topik*, Rekap hadir, Dokumen bertanda tangan | `PT_TOPIC_INVALID`, `PT_BAP_DUPLICATE` |
| MBKM/RPL | `POST /higher_ed/mbkm` | Mahasiswa*, Kegiatan*, SKS*, Bukti (berkas) | `PT_ACTIVITY_INVALID`, `PT_SKS_INVALID` |
| Tugas akhir | `POST /higher_ed/theses` | Mahasiswa*, Prodi*, Judul*, Pembimbing | `PT_TITLE_INVALID`, `PT_THESIS_DUPLICATE` |
| Yudisium | `POST /higher_ed/yudisium` | Mahasiswa*, IPK* (0–4), Tanggal lulus*, No. ijazah | `PT_GPA_INVALID`, `PT_THESIS_REQUIRED`, `PT_THESIS_NOT_GRADUATED`, `PT_YUDISIUM_DUPLICATE` |
| Cuti akademik | `POST /higher_ed/academic-leaves`, `PATCH /higher_ed/academic-leaves/{id}` | Mahasiswa*, Semester*, Alasan* | `STUDENT_NOT_FOUND`, `PT_LEAVE_DUPLICATE`, `PT_LEAVE_DECIDED` |
| Tracer study | `POST /higher_ed/tracer-studies`, `PATCH /higher_ed/tracer-studies/{id}` | Alumni*, Tahun lulus*, Status* (EMPLOYED/SELF_EMPLOYED/STUDYING/SEEKING), Tempat, Lama menunggu (bulan), Catatan | `PT_GRADUATION_YEAR_INVALID`, `PT_TRACER_MONTHS_INVALID`, `PT_TRACER_STILL_SEEKING` |
| KKN | `POST /higher_ed/kkn/batches`, `POST /higher_ed/kkn/groups`, `POST /higher_ed/kkn/logs` | Angkatan: nama*, mulai*, selesai*; Kelompok: angkatan*, desa*, DPL; Log: kelompok*, tanggal*, kegiatan*, foto, lat/long | `PT_RANGE_INVALID`, `PT_VILLAGE_INVALID`, `PT_GROUP_DUPLICATE`, `PT_KKN_LOG_DUPLICATE` |

## 7. Tombol dan Aksi

| ID | Tombol | Halaman | Izin | Endpoint | Efek | Status |
|---|---|---|---|---|---|---|
| A-01 | Daftar periode / Tambah periode | H-02 | baca / `AcademicWrite` | `GET /academic/periods`, `POST /academic/periods` | — | API Ada |
| A-02 | Aktifkan periode | H-02 | `AcademicWrite` | `POST /academic/periods/{id}/activate` | periode lain nonaktif | API Ada |
| A-03 | Daftar/tambah tingkat | H-03 | baca / tulis | `GET /academic/grade-levels`, `POST /academic/grade-levels` | — | API Ada |
| A-04 | Daftar/tambah peminatan | H-03 | baca / tulis | `GET /academic/specializations`, `POST /academic/specializations` | — | API Ada |
| A-05 | Daftar/tambah kurikulum | H-03 | baca / tulis | `GET /academic/curricula`, `POST /academic/curricula` | — | API Ada |
| A-06 | Daftar/tambah rombel | H-04 | baca / tulis | `GET /academic/study-groups`, `POST /academic/study-groups` | — | API Ada |
| A-07 | Atur anggota | H-05 | baca / tulis | `GET /academic/study-groups/{id}/roster`, `PATCH /academic/study-groups/{id}/members` | satu simpan: masuk, pindah, keluar; batal seluruhnya bila satu ditolak | Ada |
| A-08 | Daftar/tambah jadwal | H-06 | baca / tulis | `GET /academic/schedules`, `POST /academic/schedules` | — | API Ada |
| A-09 | Tugaskan pengganti | H-06 | `AcademicWrite` | `POST /academic/schedules/{id}/substitutions` | — | API Ada |
| A-10 | Daftar/tambah komponen | H-07 | baca / tulis | `GET /academic/grade-components`, `POST /academic/grade-components` | — | API Ada |
| A-11 | Lihat/simpan nilai | H-07 | baca / tulis | `GET /academic/grade-components/{id}/scores`, `POST /academic/grade-components/{id}/scores` | upsert + log remedial | API Ada |
| A-12 | Daftar/tambah templat rapor | H-08 | baca / tulis | `GET /academic/report-templates`, `POST /academic/report-templates` | — | API Ada |
| A-13 | Daftar/buat rapor | H-08 | baca / tulis | `GET /academic/report-cards`, `POST /academic/report-cards` | `DRAFT` | API Ada |
| A-14 | Beri dispensasi | H-08 | `AcademicWrite` | `POST /academic/report-cards/{id}/dispensations` | — | API Ada |
| A-15 | Fakultas | H-09 | baca / tulis | `GET /higher_ed/faculties`, `POST /higher_ed/faculties` | — | API Ada |
| A-16 | Program studi | H-09 | baca / tulis | `GET /higher_ed/study-programs`, `POST /higher_ed/study-programs` | — | API Ada |
| A-17 | Konsentrasi | H-09 | baca / tulis | `GET /higher_ed/concentrations`, `POST /higher_ed/concentrations` | — | API Ada |
| A-18 | KRS: daftar/buat | H-10 | baca / tulis | `GET /higher_ed/krs`, `POST /higher_ed/krs` | `DRAFT` | API Ada |
| A-19 | KRS: Ajukan/Setujui/Tolak | H-10 | `AcademicWrite` (target: mahasiswa ajukan, PA setujui) | `POST /higher_ed/krs/{id}/status` | ubah status | API Ada (tanpa aturan transisi) |
| A-20 | BAP | H-11 | baca / tulis | `GET /higher_ed/bap`, `POST /higher_ed/bap` | — | API Ada |
| A-21 | MBKM: daftar/ajukan | H-12 | baca / tulis | `GET /higher_ed/mbkm`, `POST /higher_ed/mbkm` | `PROPOSED` | API Ada |
| A-22 | MBKM: Setujui/Tolak | H-12 | `AcademicWrite` | `POST /higher_ed/mbkm/{id}/status` | setujui wajib bukti (`PT_EVIDENCE_REQUIRED`) | API Ada |
| A-23 | Tugas akhir: daftar/daftarkan | H-13 | baca / tulis | `GET /higher_ed/theses`, `POST /higher_ed/theses` | `PROPOSAL` | API Ada |
| A-24 | Tugas akhir: ubah tahap | H-13 | `AcademicWrite` | `POST /higher_ed/theses/{id}/stage` | `GRADUATED` mengisi `decided_on` | API Ada (tanpa aturan transisi) |
| A-25 | Yudisium | H-14 | baca / tulis | `GET /higher_ed/yudisium`, `POST /higher_ed/yudisium` | lulusan | API Ada |
| A-26 | KKN angkatan | H-15 | baca / tulis | `GET /higher_ed/kkn/batches`, `POST /higher_ed/kkn/batches` | — | API Ada |
| A-27 | KKN kelompok | H-15 | baca / tulis | `GET /higher_ed/kkn/groups`, `POST /higher_ed/kkn/groups` | — | API Ada |
| A-28 | KKN log harian | H-15 | baca / tulis | `GET /higher_ed/kkn/logs`, `POST /higher_ed/kkn/logs` | — | API Ada |
| A-29 | Ubah (semua entitas struktur) | semua | `AcademicWrite` | target, belum ada di kode: `PATCH /academic/<entitas>/{id}` | — | Belum |
| A-30 | Tambah/keluarkan satu anggota | H-05 | `AcademicWrite` | `GET /academic/study-groups/{id}/members`, `POST /academic/study-groups/{id}/members`, `DELETE /academic/study-groups/{id}/members/{student_id}` | — | API Ada |
| A-31 | Hapus jadwal | H-06 | `AcademicWrite` | target, belum ada di kode: `DELETE /academic/schedules/{id}` | — | Belum |
| A-32 | Kunci nilai (FINAL) | H-07 | `TeachingWrite` | target, belum ada di kode: `POST /academic/grade-components/{id}/finalize` | nilai FINAL tidak dapat diubah tanpa remedial resmi | Belum |
| A-33 | Terbitkan rapor | H-08 | `AcademicWrite` (wali kelas/kepala) | `POST /academic/report-cards/publish` (per kelas), `POST /academic/report-cards/{id}/status` | `PUBLISHED`, tampil dan bisa dicetak di portal; PDF bersegel Belum | Ada |
| A-34 | Daftar/detail periode rapor | H-08 | `AcademicRead` | `GET /academic/report-periods`, `GET /academic/report-periods/{id}` | filter `ReportPeriodFilter` | API Ada |
| A-35 | Buat/ubah/hapus periode rapor | H-08 | `AcademicWrite` | `POST /academic/report-periods`, `PATCH /academic/report-periods/{id}`, `DELETE /academic/report-periods/{id}` | tolak hapus bila sudah punya rapor | API Ada |
| A-36 | Cetak rekap periode rapor | H-08 | `AcademicRead` | `GET /academic/report-periods/{id}/pdf` | PDF mentah (`Response`) | API Ada |
| A-37 | Daftar & buat penugasan mengajar | H-06 | `AcademicRead` / `AcademicWrite` | `GET /academic/teaching-assignments`, `POST /academic/teaching-assignments` | filter guru/mapel/rombel; buat penugasan + opsional `group_label` & `student_ids` | API Ada |
| A-37b | Kelola siswa kelompok penugasan | H-06 | `AcademicRead` / `AcademicWrite` | `GET /academic/teaching-assignments/{id}/members`, `PUT /academic/teaching-assignments/{id}/members` | pembagian siswa 1 mapel >1 guru dalam 1 rombel induk; tolak irisan antar kelompok | API Ada |
| A-37c | Bagi siswa | H-05, H-06 | `AcademicRead` / penyusun jadwal | `GET /academic/teaching-assignments/{id}/roster`, `PUT /academic/teaching-assignments/{id}/roster` | satu layar untuk semua kelompok mapel itu di rombel yang sama; satu simpan | Ada |
| A-38 | Daftar semua nilai | H-07 | `TeachingRead` | `GET /academic/scores` | filter komponen/siswa/status | API Ada |
| A-39 | Daftar semester & nilai mahasiswa | H-10 | `AcademicRead` (semester), `TeachingRead` (nilai) | `GET /higher_ed/student-semesters`, `GET /higher_ed/grades` | — | API Ada |
| A-40 | Portal siswa/wali | H-16 | `PortalSelf` | `GET /portal/academic/grades`, `GET /portal/academic/semesters`, `GET /portal/academic/schedules`, `GET /portal/academic/classes`, `GET /portal/academic/krs`, `GET /portal/academic/report-cards` | identitas dari token | API Ada |

### 7.1 Endpoint dari router gabungan

Endpoint berikut dipasang lewat `.merge(...)` di router modul dan baru terdata setelah inventaris mengikuti router gabungan (PR 63 modul). Ketentuannya sama dengan aksi di atas.

| Aksi | Izin | Endpoint | Galat utama | Status |
|---|---|---|---|---|
| list years | `AcademicRead` | `GET /academic/years` | — | Ada (API) |
| create year | `AcademicWrite` | `POST /academic/years` | `ACADEMIC_YEAR_NAME_INVALID`, `INVALID_DATE_RANGE`, `ACADEMIC_YEAR_DUPLICATE` | Ada (API) |
| activate year | `AcademicWrite` | `POST /academic/years/{id}/activate` | `ACADEMIC_YEAR_NOT_FOUND` | Ada (API) |
| list subjects | `AcademicRead` | `GET /academic/subjects` | — | Ada (API) |
| create subject | `AcademicWrite` | `POST /academic/subjects` | `SUBJECT_CODE_TAKEN`, `SUBJECT_PHASE_INVALID` | Ada |
| katalog mapel nasional | `AcademicRead` | `GET /academic/subject-catalog` | — | Ada |
| ambil mapel dari katalog | `AcademicWrite` | `POST /academic/subject-catalog/adopt` | `SUBJECT_CATALOG_MANAGED_BY_FOUNDATION`, `SUBJECT_INSTITUTIONS_EMPTY` | Ada |
| mapel Yayasan dan lembaganya | `AcademicRead` | `GET /academic/subjects/distribution` | `FOUNDATION_SCOPE_REQUIRED` | Ada |
| atur lembaga penampil | `AcademicWrite` | `PUT /academic/subjects/{id}/institutions` | `SUBJECT_IN_USE`, `INSTITUTION_OUTSIDE_FOUNDATION` | Ada |
| list rooms | `AcademicRead` | `GET /academic/rooms` | — | Ada (API) |
| create room | `AcademicWrite` | `POST /academic/rooms` | — | Ada (API) |
| list events | `AcademicRead` | `GET /academic/calendar-events` | — | Ada (API) |
| create event | `AcademicWrite` | `POST /academic/calendar-events` | — | Ada (API) |
| list promotions | `AcademicRead` | `GET /academic/promotions` | — | Ada (API) |
| create promotion | `AcademicWrite` | `POST /academic/promotions` | — | Ada (API) |
| list courses | `AcademicRead` | `GET /higher_ed/courses` | — | Ada (API) |
| create course | `AcademicWrite` | `POST /higher_ed/courses` | `INVALID_CREDITS` | Ada (API) |
| list offerings | `AcademicRead` | `GET /higher_ed/class-offerings` | — | Ada (API) |
| create offering | `AcademicWrite`, bagian akademik | `POST /higher_ed/class-offerings` | `PT_SCHEDULE_INVALID`, `PT_CLASS_SCHEDULE_CLASH`, `PT_CAPACITY_INVALID`, `ACADEMIC_OFFICE_ONLY` (K-113). `more_meetings` memuat sampai 6 pertemuan lain dalam sepekan: hari, jam mulai, jam selesai, dan ruang bila berbeda (K-117) | Ada (API) |
| jadwal kuliah sendiri (portal) | mahasiswa, atau wali untuk anaknya; kelas dari KRS yang disetujui | `GET /portal/higher_ed/schedule` | — | Ada (K-117) |
| jadwal mengajar sendiri (portal) | dosen; kelas yang ia ajar | `GET /portal/higher_ed/teaching-schedule` | — | Ada (K-117) |
### 7.1a Penilaian, tujuan pembelajaran, dan aturan bobot (K-105)

Tabel `grd_assessment_rules` menyimpan bobot, KKTP, dan kebijakan remedial per jenis penilaian. Admin mengisinya sekali; penilaian baru menyalin aturan itu.

| Aksi | Izin | Endpoint | Aturan |
|---|---|---|---|
| Kelas yang diajar akun | `AcademicRead`/`TeachingRead` | `GET /academic/teaching-assignments/mine` | kelas dengan jam pelajaran berjalan tampil pertama |
| Ubah penilaian | `TeachingWrite` | `PATCH /academic/grade-components/{id}` | hanya guru pengampu |
| Hapus penilaian | `TeachingWrite` | `DELETE /academic/grade-components/{id}` | hanya guru pengampu |
| Baca aturan bobot | `AcademicRead`/`TeachingRead` | `GET /academic/grade-rules` | lembaga → yayasan → bawaan |
| Simpan aturan bobot | `Manage` | `PUT /academic/grade-rules` | berlaku untuk penilaian baru |
| Daftar TP | `AcademicRead`/`TeachingRead` | `GET /academic/learning-objectives` | saringan `subject`, `grade_level_id` |
| Tambah TP | `TeachingWrite` | `POST /academic/learning-objectives` | mapel, tingkat, dan fase dari penugasan guru |
| Ubah TP | `TeachingWrite` | `PATCH /academic/learning-objectives/{id}` | guru mapel di tingkat itu |
| Hapus TP | `TeachingWrite` | `DELETE /academic/learning-objectives/{id}` | guru mapel di tingkat itu |

### 7.2 Cuti akademik dan tracer study

| Aksi | Izin | Endpoint | Ketentuan | Status |
|---|---|---|---|---|
| Cuti: daftar, detail | `AcademicRead` | `GET /higher_ed/academic-leaves`, `GET /higher_ed/academic-leaves/{id}` | filter mahasiswa | Ada |
| Cuti: ajukan, ubah, hapus | `AcademicWrite` | `POST /higher_ed/academic-leaves`, `PATCH /higher_ed/academic-leaves/{id}`, `DELETE /higher_ed/academic-leaves/{id}` | ubah dan hapus hanya saat `PENDING` | Ada |
| Cuti: setujui, tolak, batalkan keputusan | `Approve` | `POST /higher_ed/academic-leaves/{id}/decide` | status semester mahasiswa ikut berubah | Ada |
| Tracer: daftar, detail | `AcademicRead` | `GET /higher_ed/tracer-studies`, `GET /higher_ed/tracer-studies/{id}` | filter mahasiswa | Ada |
| Tracer: tambah, ubah, hapus | `AcademicWrite` | `POST /higher_ed/tracer-studies`, `PATCH /higher_ed/tracer-studies/{id}`, `DELETE /higher_ed/tracer-studies/{id}` | tempat dan lama menunggu kosong bila masih mencari kerja | Ada |

### 7.3 Proses kenaikan kelas dan kelulusan (K-121)

| Aksi | Izin | Endpoint | Efek |
|---|---|---|---|
| Isi daftar dari data | `AcademicWrite` | `POST /academic/promotions/{id}/fill` | menghitung nilai dan kehadiran tiap siswa lalu mengusulkan hasil; keputusan yang sudah diubah tangan tidak ditimpa |
| Putuskan sisanya sekaligus | `AcademicWrite` | `POST /academic/promotions/{id}/decide` | satu keputusan untuk semua siswa yang belum diputuskan; keputusan per siswa diubah pada barisnya |
| Terapkan | `AcademicWrite` | `POST /academic/promotions/{id}/apply` | siswa pindah ke kelas barunya, atau berstatus lulus; hanya sekali |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Isi anggota sekaligus | Dialog **Atur anggota** (A-07): cari nama, NIS, atau rombel semester lalu, lalu centang semua. Paling banyak 500 perubahan per simpan. | Ada |
| B-02 | Kenaikan kelas / salin rombel | Salin rombel periode lama ke periode baru + pindahkan anggota sesuai keputusan naik/tinggal. | Belum |
| B-03 | Impor jadwal | CSV (rombel, mapel, guru NIK, hari, jam, ruang) dengan pratinjau bentrok. | Belum |
| B-04 | Simpan nilai massal | Buku nilai mengirim banyak sel; target, belum ada di kode: `POST /academic/grade-components/{id}/scores/bulk`. | Belum |
| B-05 | Impor nilai | CSV (NIK/NIS, nilai) per komponen. | Belum |
| B-06 | Buat & terbitkan rapor massal | Per rombel: buat rapor semua siswa dari templat, terbitkan sekaligus. Pemeriksaan tunggakan dan dispensasi belum ada. | Sebagian |
| B-07 | Cetak rapor massal | PDF gabungan per rombel. | Belum |
| B-08 | Setujui KRS massal | Dosen PA menyetujui KRS bimbingan terpilih. | Belum |
| B-09 | Ekspor | Rombel + anggota, jadwal, nilai, rekap yudisium. | Belum |

## 9. Matriks CRUD

Tanda: "Ada" = endpoint ada; "Belum" = target sesuai konvensi standar §8.

| Entitas | Create | Read daftar | Detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Periode | Ada | Ada | Belum | Belum (+ aktifkan Ada) | Arsip Belum; hapus hanya bila belum dipakai |
| Tingkat, peminatan, kurikulum | Ada | Ada | Belum | Belum | Arsip Belum |
| Rombel | Ada | Ada (filter periode) | Belum | Belum | Hapus hanya bila kosong & tidak dirujuk; arsip Belum |
| Anggota rombel | Ada | Ada | — | pindah Belum | keluarkan Belum |
| Jadwal | Ada | Ada (filter periode/rombel) | Belum | Belum | Belum |
| Guru pengganti | Ada | Belum (daftar per jadwal) | — | Belum | Belum (batal) |
| Komponen nilai | Ada | Ada (filter rombel) | — | Belum | hapus hanya bila belum ada nilai |
| Nilai | Ada (upsert) | Ada | — | Ada (upsert; FINAL belum dikunci) | **Tidak boleh** (log remedial) |
| Log remedial | otomatis | Ada `GET /academic/remedial-logs` (`TeachingRead`) | — | Tidak boleh | Tidak boleh |
| Templat rapor | Ada | Ada | Belum | Belum | arsip Belum |
| Rapor | Ada | Ada (filter periode/siswa) | Belum | Belum (hanya DRAFT) | Tidak boleh setelah terbit |
| Dispensasi | Ada | — | — | — | Belum (cabut) |
| Fakultas, prodi, konsentrasi | Ada | Ada | Belum | Belum | arsip Belum |
| KRS | Ada | Ada | Belum | status Ada | hapus hanya DRAFT (Belum) |
| BAP | Ada | Ada | — | Belum (hanya sebelum ditandatangani) | Tidak boleh setelah ditandatangani |
| MBKM/RPL | Ada | Ada | — | status Ada | Belum |
| Tugas akhir | Ada | Ada | Belum | tahap Ada | Tidak boleh setelah lulus |
| Yudisium | Ada | Ada | — | Tidak boleh (dokumen resmi) | Tidak boleh |
| KKN angkatan/kelompok/log | Ada | Ada | — | Belum | Belum |
| Cuti akademik | Ada | Ada | Ada | Ada (hanya PENDING) | hapus hanya PENDING |
| Tracer study | Ada | Ada | Ada | Ada | hapus Ada |

## 10. Alur Status

```mermaid
stateDiagram-v2
    state "Nilai" as N {
        [*] --> DRAFT
        DRAFT --> FINAL: kunci
    }
    state "Rapor" as R {
        [*] --> RD: DRAFT
        RD --> PUBLISHED: terbitkan (target)
    }
    state "KRS" as K {
        [*] --> KD: DRAFT
        KD --> SUBMITTED: ajukan
        SUBMITTED --> APPROVED: setujui PA
        SUBMITTED --> REJECTED: tolak PA
        REJECTED --> KD: perbaiki
    }
```

Tugas akhir: `PROPOSAL → SEMINAR → DEFENSE → REVISION → GRADUATED` (urutan maju; mundur hanya ke
`REVISION`). MBKM: `PROPOSED → APPROVED | REJECTED`. Cuti akademik: `PENDING → APPROVED | REJECTED`, dan pimpinan dapat mengembalikannya ke `PENDING`. **Kondisi kode:** KRS dan tahap TA menerima
status apa pun tanpa memeriksa status asal (G-03).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Satu periode aktif per ruang kerja. | aktifkan = nonaktifkan lainnya | Ada |
| R-02 | Satu rombel induk per siswa per periode. | `uq_edu_study_group_primary` → `ACADEMIC_HOMEROOM_TAKEN` | Ada |
| R-03 | Kuota rombel ditegakkan. | `ACADEMIC_GROUP_QUOTA_FULL` | Ada |
| R-04 | Jadwal tidak bentrok untuk guru maupun rombel. | eksklusi DB → `ACADEMIC_SCHEDULE_CONFLICT` (FR-EDU-05) | Ada |
| R-05 | Jadwal dan rombel harus pada periode yang sama. | `ACADEMIC_SCHEDULE_PERIOD_MISMATCH` | Ada |
| R-06 | Nilai 0–100; setiap perubahan nilai dicatat di log remedial. | `ACADEMIC_SCORE_INVALID`, `grd_remedial_logs` | Ada |
| R-07 | Nilai FINAL tidak boleh diubah tanpa remedial resmi sesuai kebijakan komponen. | target | Belum |
| R-08 | Rapor unik per periode, siswa, templat. | `ACADEMIC_CARD_DUPLICATE` | Ada |
| R-09 | Yudisium wajib TA berstatus lulus; IPK valid. | `PT_THESIS_REQUIRED`, `PT_THESIS_NOT_GRADUATED`, `PT_GPA_INVALID` | Ada |
| R-10 | MBKM disetujui hanya bila ada bukti. | `PT_EVIDENCE_REQUIRED` | Ada |
| R-11 | Satu KRS per mahasiswa per periode; satu TA dan satu yudisium per mahasiswa. | UNIQUE | Ada |
| R-12 | Transisi KRS/TA mengikuti alur 10. | target `INVALID_STATUS_TRANSITION` | Belum |
| R-13 | Nilai bertipe angka pecahan di API (`f64`) disimpan `NUMERIC`. | — | Ada (catatan: pertahankan maks 2 desimal) |
| R-14 | Mapel katalog dipilih Yayasan untuk lembaganya, atau oleh lembaga mandiri. Lembaga di bawah Yayasan boleh menambah mapelnya sendiri. Lembaga yang sudah memakai mapel di penugasan atau jadwal tidak dapat dilepas. | K-75; `SUBJECT_IN_USE` | Ada |

## 12. Hak Akses

| Aksi | Izin | Peran bawaan | Catatan |
|---|---|---|---|
| Lihat semua data akademik | `AcademicRead` (target) | ADMIN, PRINCIPAL, TEACHER/GURU, STAFF, COUNSELOR | Kode: semua `GET` hanya butuh login (G-02). |
| Tulis struktur, jadwal, rapor, PT | `AcademicWrite` | ADMIN, PRINCIPAL, TEACHER/GURU, STAFF | Target: guru hanya menilai rombel/mapel yang diampu. |
| Nilai | `TeachingWrite` + pengampu (target) | TEACHER | — |
| Setujui KRS | dosen PA (target) | TEACHER | Kode: siapa pun ber-`AcademicWrite`. |
| Portal | `PortalSelf` | STUDENT, GUARDIAN | target. |

## 13. Integrasi, Audit, dan Notifikasi

- **Port untuk modul lain:** `mod_academic::homeroom_student_ids` (dipakai `counseling`).
- **Time Off → Academic:** cuti guru yang disetujui membuat `edu_schedule_substitutions`/pemicu pengganti.
- **Teaching Modules, E-Learning, CBT:** merujuk jadwal/rombel; nilai CBT ke buku nilai (T-053, target).
- **Invoicing:** dispensasi rapor untuk siswa bertunggakan (BR-ACA, target cek otomatis).
- **PDDIKTI:** KRS, BAP, yudisium menjadi sumber sinkron Neo Feeder (`pddikti_connector`).
- **Audit:** gateway; log remedial sebagai jejak domain nilai. Papan jadwal, anggota rombel, pembagian kelompok, dan lembar nilai sekelas juga mencatat keadaan sebelum dan sesudah di dalam transaksinya (`edutren-core/src/change_log.rs`).
- **Notifikasi (target):** wali kelas — siswa baru di rombel; guru — tugas pengganti; mahasiswa — KRS disetujui/ditolak; wali — rapor terbit.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI web seluruh modul belum ada. | Modul inti akademik tidak dapat dipakai dari web. | P0 | F4.02 |
| G-02 | Semua `GET` hanya butuh login; guru dapat membaca nilai semua rombel. | Kebocoran nilai. | P1 | F4.02 (prosedur audit F4) |
| G-03 | KRS dan tahap TA tanpa aturan transisi; nilai FINAL tidak terkunci. | Status akademik dapat dimanipulasi. | P1 | F4.09 (KRS/TA); F4.02 (kunci nilai) |
| G-04 | Tidak ada ubah/hapus/arsip untuk 25 entitas. | Salah input tidak dapat diperbaiki. | P1 | F4.02 |
| G-05 | PDF rapor bersegel belum ada; rapor terbit dicetak dari browser. | Keaslian cetakan tidak bisa diperiksa. | P2 | F4.02 (rapor PDF); F5.03 (portal wali) |
| G-06 | Buku nilai massal dan kenaikan kelas belum ada. | Input nilai per sel lewat API. | P1 | F4.02 |
| G-07 | KRS tanpa rincian mata kuliah. | KRS belum memenuhi kebutuhan PDDIKTI. | P2 | F4.09 |
| G-08 | `student_id` pada tabel `pt_*` tanpa FK ke `mod_students`. | Integritas data PT lemah. | P2 | F4.09 |
| G-09 | `ModuleCode::Academic` melingkupi sekolah dan PT sekaligus. | Profil per rumpun belum terpisah. | P2 | F4.09 (K-06) |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `academic` |
| Nama manifest | SIAKAD |
| Tier | Inti (core) |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-academic`, `mod-higher-ed` |
| Prefix API | `/api/v1/academic`, `/api/v1/higher_ed`, `/api/v1/portal/academic`, `/api/v1/portal/higher_ed` |
| Prasyarat (informasi, tidak ditegakkan) | `students`, `employees` |
| Peran terkait | `TEACHER` (Guru) |
| UI web generik `/modules/academic` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/app/data/DynamicModuleView.svelte`, `frontend/apps/web/src/lib/modules/education/report-cards/ReportCardPanel.svelte`, `frontend/apps/web/src/lib/modules/education/screens/SubjectCatalog.svelte`, `frontend/apps/web/src/lib/modules/education/screens/academic/ClassMembers.svelte`, `frontend/apps/web/src/lib/modules/education/screens/academic/KrsClasses.svelte`, `frontend/apps/web/src/lib/modules/education/screens/academic/MyStudyPlans.svelte`, `frontend/apps/web/src/lib/modules/education/screens/marks/ClassGrades.svelte`, `frontend/apps/web/src/lib/modules/education/screens/marks/CocurricularSheet.svelte`, `frontend/apps/web/src/lib/modules/education/screens/marks/ExtracurricularSheet.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/BellTimes.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/EntryDialog.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/GroupRoster.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/TeachingHours.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/TimetableScreen.svelte`, `frontend/apps/web/src/lib/modules/education/screens/timetable/WeekBoard.svelte`, `frontend/apps/web/src/routes/reports/+page.svelte` |
| Jumlah endpoint / tabel | 95 / 50 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/academic/periods` | `list_periods` | staff | AcademicRead | KeysetQuery | halaman `PeriodRow` | — | — |
| POST | `/academic/periods` | `create_period` | staff | AcademicWrite | CreatePeriodRequest | `PeriodRow` | gateway | — |
| PATCH | `/academic/periods/{id}` | `update_period` | staff | AcademicWrite | UpdatePeriodRequest | `PeriodRow` | gateway | — |
| POST | `/academic/periods/{id}/activate` | `activate_period` | staff | AcademicWrite | path:Uuid | `PeriodRow` | gateway | — |
| GET | `/academic/grade-levels` | `list_grade_levels` | staff | AcademicRead | KeysetQuery | halaman `GradeLevelRow` | — | — |
| POST | `/academic/grade-levels` | `create_grade_level` | staff | AcademicWrite | CreateGradeLevelRequest | `GradeLevelRow` | gateway | — |
| GET | `/academic/specializations` | `list_specializations` | staff | AcademicRead | KeysetQuery | halaman `SpecializationRow` | — | — |
| POST | `/academic/specializations` | `create_specialization` | staff | AcademicWrite | CreateSpecializationRequest | `SpecializationRow` | gateway | — |
| GET | `/academic/curricula` | `list_curricula` | staff | AcademicRead | KeysetQuery | halaman `CurriculumRow` | — | — |
| POST | `/academic/curricula` | `create_curriculum` | staff | AcademicWrite | CreateCurriculumRequest | `CurriculumRow` | gateway | — |
| GET | `/academic/study-groups` | `list_study_groups` | staff | AcademicRead | GroupFilter | halaman `StudyGroupRow` | — | — |
| POST | `/academic/study-groups` | `create_study_group` | staff | AcademicWrite | CreateStudyGroupRequest | `StudyGroupRow` | gateway | — |
| GET | `/academic/study-groups/{id}/members` | `list_members` | staff | AcademicRead | KeysetQuery | halaman `MemberRow` | — | — |
| POST | `/academic/study-groups/{id}/members` | `join_group` | staff | AcademicWrite | JoinGroupRequest | `MemberRow` | gateway | — |
| PATCH | `/academic/study-groups/{id}/members` | `save_class_members` | staff | AcademicWrite | MemberChanges | `ClassRoster` | domain + gateway | — |
| GET | `/academic/study-groups/{id}/roster` | `show_class_roster` | staff | AcademicRead | path:Uuid | `ClassRoster` | — | — |
| DELETE | `/academic/study-groups/{id}/members/{student_id}` | `leave_group` | staff | AcademicWrite | — | `Value` | gateway | — |
| GET | `/academic/grade-components` | `list_components` | staff | TeachingRead | ComponentFilter | halaman `ComponentRow` | — | — |
| POST | `/academic/grade-components` | `create_component` | staff | TeachingWrite | CreateComponentRequest | `ComponentRow` | domain + gateway | — |
| PATCH | `/academic/grade-components/{id}` | `update_component` | staff | TeachingWrite | UpdateComponentRequest | `ComponentRow` | domain + gateway | — |
| DELETE | `/academic/grade-components/{id}` | `delete_component` | staff | TeachingWrite | path:Uuid | `Value` | domain + gateway | — |
| GET | `/academic/grade-rules` | `list_grade_rules` | staff | AcademicRead + TeachingRead | — | daftar `GradeRule` | — | — |
| PUT | `/academic/grade-rules` | `save_grade_rules` | staff | Manage | SaveGradeRulesRequest | daftar `GradeRule` | domain + gateway | — |
| GET | `/academic/learning-objectives` | `list_learning_objectives` | staff | AcademicRead + TeachingRead | ObjectiveFilter | halaman `LearningObjectiveRow` | — | — |
| POST | `/academic/learning-objectives` | `create_learning_objective` | staff | TeachingWrite | CreateObjectiveRequest | `LearningObjectiveRow` | domain + gateway | — |
| PATCH | `/academic/learning-objectives/{id}` | `update_learning_objective` | staff | TeachingWrite | UpdateObjectiveRequest | `LearningObjectiveRow` | domain + gateway | — |
| DELETE | `/academic/learning-objectives/{id}` | `delete_learning_objective` | staff | TeachingWrite | path:Uuid | `Value` | domain + gateway | — |
| GET | `/academic/grade-components/{id}/scores` | `list_scores` | staff | TeachingRead | KeysetQuery | halaman `ScoreRow` | — | — |
| POST | `/academic/grade-components/{id}/scores` | `upsert_score` | staff | TeachingWrite | ScoreRequest | `ScoreRow` | domain + gateway | — |
| GET | `/academic/teaching-assignments` | `list_teaching_assignments` | staff | AcademicRead | TeachingAssignmentFilter | halaman `TeachingAssignmentRow` | — | — |
| POST | `/academic/teaching-assignments` | `create_teaching_assignment` | staff | AcademicWrite | CreateTeachingAssignmentRequest | `TeachingAssignmentRow` | gateway | — |
| GET | `/academic/teaching-assignments/mine` | `list_my_classes` | staff | AcademicRead + TeachingRead | — | daftar `TaughtClass` | — | — |
| GET | `/academic/teaching-assignments/{id}/members` | `list_teaching_group_members` | staff | AcademicRead | path:Uuid | daftar `TeachingGroupMemberRow` | — | — |
| PUT | `/academic/teaching-assignments/{id}/members` | `set_teaching_group_members` | staff | AcademicWrite | SetTeachingGroupMembersRequest | daftar `TeachingGroupMemberRow` | gateway | — |
| GET | `/academic/teaching-assignments/{id}/roster` | `show_group_roster` | staff | AcademicRead | path:Uuid | `Roster` | — | — |
| PUT | `/academic/teaching-assignments/{id}/roster` | `save_group_roster` | staff | AcademicWrite | SaveRoster | `Roster` | domain + gateway | — |
| GET | `/academic/scores` | `list_all_scores` | staff | TeachingRead | ScoreFilter | halaman `ScoreRow` | — | — |
| GET | `/academic/remedial-logs` | `list_remedial_logs` | staff | TeachingRead | RemedialFilter | halaman `RemedialRow` | — | — |
| GET | `/academic/report-templates` | `list_report_templates` | staff | AcademicRead | KeysetQuery | halaman `ReportTemplateRow` | — | — |
| POST | `/academic/report-templates` | `create_report_template` | staff | AcademicWrite | CreateReportTemplateRequest | `ReportTemplateRow` | gateway | — |
| GET | `/academic/years` | `list_years` | staff | AcademicRead | — | daftar `AcademicYearRow` | — | — |
| POST | `/academic/years` | `create_year` | staff | AcademicWrite | CreateAcademicYearRequest | `AcademicYearRow` | gateway | — |
| POST | `/academic/years/{id}/activate` | `activate_year` | staff | AcademicWrite | path:Uuid | `AcademicYearRow` | gateway | — |
| GET | `/academic/subjects` | `list_subjects` | staff | AcademicRead | — | daftar `SubjectRow` | — | — |
| POST | `/academic/subjects` | `create_subject` | staff | AcademicWrite | CreateSubjectRequest | `SubjectRow` | domain + gateway | — |
| GET | `/academic/rooms` | `list_rooms` | staff | AcademicRead | — | daftar `RoomRow` | — | — |
| POST | `/academic/rooms` | `create_room` | staff | AcademicWrite | CreateRoomRequest | `RoomRow` | gateway | — |
| GET | `/academic/calendar-events` | `list_events` | staff | AcademicRead | — | daftar `CalendarEventRow` | — | — |
| POST | `/academic/calendar-events` | `create_event` | staff | AcademicWrite | CreateCalendarEventRequest | `CalendarEventRow` | gateway | — |
| GET | `/academic/promotions` | `list_promotions` | staff | AcademicRead | — | daftar `PromotionBatchRow` | — | — |
| POST | `/academic/promotions` | `create_promotion` | staff | AcademicWrite | CreatePromotionBatchRequest | `PromotionBatchRow` | domain + gateway | — |
| POST | `/academic/promotions/{id}/fill` | `fill_promotion` | staff | AcademicWrite | FillRequest | `Value` | domain + gateway | — |
| POST | `/academic/promotions/{id}/decide` | `decide_promotion` | staff | AcademicWrite | DecideRequest | `Value` | domain + gateway | — |
| POST | `/academic/promotions/{id}/apply` | `apply_promotion` | staff | AcademicWrite | path:Uuid | `Value` | domain + gateway | — |
| GET | `/academic/subject-catalog` | `list_catalog` | staff | AcademicRead | — | daftar `CatalogItem` | — | — |
| POST | `/academic/subject-catalog/adopt` | `adopt` | staff | AcademicWrite | AdoptRequest | `AdoptResult` | domain + gateway | — |
| GET | `/academic/subjects/distribution` | `distribution` | staff | AcademicRead | — | `Distribution` | — | — |
| PUT | `/academic/subjects/{id}/institutions` | `set_institutions` | staff | AcademicWrite | InstitutionsRequest | daftar `Uuid` | domain + gateway | — |
| GET | `/portal/academic/grades` | `portal_grades` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | halaman `Value` | — | — |
| GET | `/portal/academic/semesters` | `portal_semesters` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | halaman `Value` | — | — |
| GET | `/portal/academic/classes` | `portal_classes` | portal | terautentikasi (tanpa izin khusus) | — | daftar `Value` | — | — |
| GET | `/portal/higher_ed/schedule` | `own_lectures` | portal | terautentikasi (tanpa izin khusus) | — | daftar `Lecture` | — | — |
| GET | `/portal/higher_ed/teaching-schedule` | `own_teaching` | portal | terautentikasi (tanpa izin khusus) | — | daftar `Lecture` | — | — |
| GET | `/higher_ed/faculties` | `list_faculties` | staff | AcademicRead | KeysetQuery | halaman `FacultyRow` | — | — |
| POST | `/higher_ed/faculties` | `create_faculty` | staff | AcademicWrite | CreateFacultyRequest | `FacultyRow` | gateway | — |
| GET | `/higher_ed/study-programs` | `list_programs` | staff | AcademicRead | FacultyQuery | halaman `ProgramRow` | — | — |
| POST | `/higher_ed/study-programs` | `create_program` | staff | AcademicWrite | CreateProgramRequest | `ProgramRow` | gateway | — |
| GET | `/higher_ed/concentrations` | `list_concentrations` | staff | AcademicRead | ProgramQuery | halaman `ConcentrationRow` | — | — |
| POST | `/higher_ed/concentrations` | `create_concentration` | staff | AcademicWrite | CreateConcentrationRequest | `ConcentrationRow` | gateway | — |
| GET | `/higher_ed/bap` | `list_bap` | staff | TeachingRead | ScheduleQuery | halaman `BapRow` | — | — |
| POST | `/higher_ed/bap` | `create_bap` | staff | TeachingWrite | CreateBapRequest | `BapRow` | gateway | — |
| GET | `/higher_ed/mbkm` | `list_mbkm` | staff | AcademicRead | StudentQuery | halaman `MbkmRow` | — | — |
| POST | `/higher_ed/mbkm` | `create_mbkm` | staff | AcademicWrite | CreateMbkmRequest | `MbkmRow` | gateway | — |
| POST | `/higher_ed/mbkm/{id}/status` | `set_mbkm_status` | staff | AcademicWrite | StatusRequest | `MbkmRow` | gateway | — |
| GET | `/higher_ed/kkn/batches` | `list_batches` | staff | AcademicRead | KeysetQuery | halaman `BatchRow` | — | — |
| POST | `/higher_ed/kkn/batches` | `create_batch` | staff | AcademicWrite | CreateBatchRequest | `BatchRow` | gateway | — |
| GET | `/higher_ed/kkn/groups` | `list_groups` | staff | AcademicRead | BatchQuery | halaman `GroupRow` | — | — |
| POST | `/higher_ed/kkn/groups` | `create_group` | staff | AcademicWrite | CreateGroupRequest | `GroupRow` | gateway | — |
| GET | `/higher_ed/kkn/logs` | `list_kkn_logs` | staff | AcademicRead | GroupQuery | halaman `KknLogRow` | — | — |
| POST | `/higher_ed/kkn/logs` | `create_kkn_log` | staff | AcademicWrite | CreateKknLogRequest | `KknLogRow` | gateway | — |
| GET | `/higher_ed/courses` | `list_courses` | staff | AcademicRead | — | daftar `CourseRow` | — | — |
| POST | `/higher_ed/courses` | `create_course` | staff | AcademicWrite | CreateCourseRequest | `CourseRow` | gateway | — |
| GET | `/higher_ed/class-offerings` | `list_offerings` | staff | AcademicRead | KeysetQuery | halaman `OfferingRow` | — | — |
| POST | `/higher_ed/class-offerings` | `create_offering` | staff | AcademicWrite | CreateOfferingRequest | `OfferingRow` | gateway | — |
| GET | `/higher_ed/academic-leaves` | `list_academic_leaves` | staff | AcademicRead | ListQuery | halaman `Value` | — | — |
| POST | `/higher_ed/academic-leaves` | `create_academic_leave` | staff | AcademicWrite | AcademicLeaveRequest | `Value` | gateway | — |
| GET | `/higher_ed/academic-leaves/{id}` | `show_academic_leave` | staff | AcademicRead | path:Uuid | `Value` | — | — |
| PATCH | `/higher_ed/academic-leaves/{id}` | `update_academic_leave` | staff | AcademicWrite | AcademicLeaveRequest | `Value` | gateway | — |
| DELETE | `/higher_ed/academic-leaves/{id}` | `delete_academic_leave` | staff | AcademicWrite | path:Uuid | `Value` | gateway | — |
| POST | `/higher_ed/academic-leaves/{id}/decide` | `decide_academic_leave` | staff | Approve | AcademicLeaveDecision | `Value` | gateway | — |
| GET | `/higher_ed/tracer-studies` | `list_tracer_studies` | staff | AcademicRead | ListQuery | halaman `Value` | — | — |
| POST | `/higher_ed/tracer-studies` | `create_tracer_study` | staff | AcademicWrite | TracerStudyRequest | `Value` | gateway | — |
| GET | `/higher_ed/tracer-studies/{id}` | `show_tracer_study` | staff | AcademicRead | path:Uuid | `Value` | — | — |
| PATCH | `/higher_ed/tracer-studies/{id}` | `update_tracer_study` | staff | AcademicWrite | TracerStudyRequest | `Value` | gateway | — |
| DELETE | `/higher_ed/tracer-studies/{id}` | `delete_tracer_study` | staff | AcademicWrite | path:Uuid | `Value` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /academic/periods`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreatePeriodRequest`** — dipakai `POST /academic/periods`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `Option<String>` | tidak | Optional when `academic_year_id` + `semester` are set: the name is built from both. |
| `starts_on` | `String` | ya | — |
| `ends_on` | `String` | ya | — |
| `is_active` | `bool` | tidak | — |
| `academic_year_id` | `Option<Uuid>` | tidak | — |
| `semester` | `Option<String>` | tidak | — |

**`UpdatePeriodRequest`** — dipakai `PATCH /academic/periods/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `Option<String>` | tidak | — |
| `starts_on` | `Option<String>` | tidak | — |
| `ends_on` | `Option<String>` | tidak | — |
| `academic_year_id` | `Option<Uuid>` | tidak | — |
| `semester` | `Option<String>` | tidak | — |

**`CreateGradeLevelRequest`** — dipakai `POST /academic/grade-levels`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `sequence` | `i32` | tidak | — |

**`CreateSpecializationRequest`** — dipakai `POST /academic/specializations`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `code` | `String` | ya | — |
| `name` | `String` | ya | — |

**`CreateCurriculumRequest`** — dipakai `POST /academic/curricula`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `framework_type` | `String` | ya | — |
| `name` | `String` | ya | — |
| `grading_scale_config` | `Option<Value>` | tidak | — |

**`GroupFilter`** — dipakai `GET /academic/study-groups`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `period_id` | `Option<Uuid>` | tidak | — |

**`CreateStudyGroupRequest`** — dipakai `POST /academic/study-groups`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `period_id` | `Uuid` | ya | — |
| `grade_level_id` | `Uuid` | ya | — |
| `name` | `String` | ya | — |
| `group_type` | `String` | ya | — |
| `specialization_id` | `Option<Uuid>` | tidak | — |
| `curriculum_id` | `Option<Uuid>` | tidak | — |
| `homeroom_employee_id` | `Option<Uuid>` | tidak | — |
| `cocurricular_coordinator_id` | `Option<Uuid>` | tidak | Who fills in the co-curricular grades of this class. |
| `quota` | `Option<i32>` | tidak | — |

**`JoinGroupRequest`** — dipakai `POST /academic/study-groups/{id}/members`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |

**`MemberChanges`** — dipakai `PATCH /academic/study-groups/{id}/members`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`ComponentFilter`** — dipakai `GET /academic/grade-components`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `study_group_id` | `Option<Uuid>` | tidak | — |

**`CreateComponentRequest`** — dipakai `POST /academic/grade-components`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `assignment_id` | `Option<Uuid>` | tidak | Teaching assignment of the caller; the class and subject follow from it. |
| `study_group_id` | `Option<Uuid>` | tidak | — |
| `subject` | `Option<String>` | tidak | — |
| `name` | `String` | ya | — |
| `kind` | `Option<String>` | tidak | — |
| `objective_code` | `Option<String>` | tidak | — |
| `assessed_on` | `Option<NaiveDate>` | tidak | — |

**`UpdateComponentRequest`** — dipakai `PATCH /academic/grade-components/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `Option<String>` | tidak | — |
| `objective_code` | `Option<String>` | tidak | — |
| `assessed_on` | `Option<NaiveDate>` | tidak | — |

**`SaveGradeRulesRequest`** — dipakai `PUT /academic/grade-rules`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `rules` | `Vec<GradeRuleInput>` | ya | — |

**`ObjectiveFilter`** — dipakai `GET /academic/learning-objectives`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `subject` | `Option<String>` | tidak | — |
| `grade_level_id` | `Option<Uuid>` | tidak | — |

**`CreateObjectiveRequest`** — dipakai `POST /academic/learning-objectives`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `assignment_id` | `Uuid` | ya | Teaching assignment of the caller; subject, grade, and phase follow from it. |
| `description` | `String` | ya | — |
| `code` | `Option<String>` | tidak | Empty: the next `TP-n` of the subject and grade. |
| `phase` | `Option<String>` | tidak | Only asked when the grade name does not tell the phase. |

**`UpdateObjectiveRequest`** — dipakai `PATCH /academic/learning-objectives/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `description` | `Option<String>` | tidak | — |
| `code` | `Option<String>` | tidak | — |
| `sequence` | `Option<i32>` | tidak | — |

**`ScoreRequest`** — dipakai `POST /academic/grade-components/{id}/scores`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `score` | `f64` | ya | — |
| `letter` | `Option<String>` | tidak | — |
| `narrative` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `mark` | `Option<String>` | tidak | `TERCAPAI`, `BELUM`, or `PERLU_BIMBINGAN`. |

**`TeachingAssignmentFilter`** — dipakai `GET /academic/teaching-assignments`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `period_id` | `Option<Uuid>` | tidak | — |
| `employee_id` | `Option<Uuid>` | tidak | — |
| `study_group_id` | `Option<Uuid>` | tidak | — |
| `subject_id` | `Option<Uuid>` | tidak | — |

**`CreateTeachingAssignmentRequest`** — dipakai `POST /academic/teaching-assignments`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `period_id` | `Uuid` | ya | — |
| `employee_id` | `Uuid` | ya | — |
| `subject_id` | `Uuid` | ya | — |
| `study_group_id` | `Uuid` | ya | — |
| `weekly_hours` | `i32` | ya | — |
| `sk_number` | `Option<String>` | tidak | — |
| `group_label` | `Option<String>` | tidak | — |
| `student_ids` | `Option<Vec<Uuid>>` | tidak | — |

**`SetTeachingGroupMembersRequest`** — dipakai `PUT /academic/teaching-assignments/{id}/members`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_ids` | `Vec<Uuid>` | ya | — |

**`SaveRoster`** — dipakai `PUT /academic/teaching-assignments/{id}/roster`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`ScoreFilter`** — dipakai `GET /academic/scores`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `component_id` | `Option<Uuid>` | tidak | — |
| `student_id` | `Option<Uuid>` | tidak | — |

**`RemedialFilter`** — dipakai `GET /academic/remedial-logs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `score_id` | `Option<Uuid>` | tidak | — |
| `student_id` | `Option<Uuid>` | tidak | — |

**`CreateReportTemplateRequest`** — dipakai `POST /academic/report-templates`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `format` | `String` | ya | — |
| `layout` | `Option<Value>` | tidak | — |

**`CreateAcademicYearRequest`** — dipakai `POST /academic/years`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `starts_on` | `NaiveDate` | ya | — |
| `ends_on` | `NaiveDate` | ya | — |

**`CreateSubjectRequest`** — dipakai `POST /academic/subjects`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `code` | `String` | ya | — |
| `name` | `String` | ya | — |
| `category` | `String` | ya | — |
| `weekly_hours` | `Option<i32>` | tidak | — |
| `kktp_default` | `Option<i32>` | tidak | — |
| `framework_type` | `Option<String>` | tidak | — |
| `stage` | `Option<String>` | tidak | — |
| `cluster` | `Option<String>` | tidak | — |
| `subject_group` | `Option<String>` | tidak | — |
| `phases` | `Option<String>` | tidak | — |
| `report_order` | `Option<i32>` | tidak | — |
| `levels` | `Option<String>` | tidak | — |

**`CreateRoomRequest`** — dipakai `POST /academic/rooms`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `code` | `String` | ya | — |
| `name` | `String` | ya | — |
| `kind` | `String` | ya | — |
| `capacity` | `Option<i32>` | tidak | — |
| `building` | `Option<String>` | tidak | — |

**`CreateCalendarEventRequest`** — dipakai `POST /academic/calendar-events`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `kind` | `String` | ya | — |
| `starts_on` | `NaiveDate` | ya | — |
| `ends_on` | `NaiveDate` | ya | — |
| `audience` | `Option<String>` | tidak | — |
| `is_effective_day` | `Option<bool>` | tidak | — |
| `note` | `Option<String>` | tidak | — |

**`CreatePromotionBatchRequest`** — dipakai `POST /academic/promotions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `kind` | `String` | ya | — |
| `period_from_id` | `Uuid` | ya | — |
| `academic_year_to` | `String` | ya | — |
| `meeting_on` | `Option<NaiveDate>` | tidak | — |
| `minutes_number` | `Option<String>` | tidak | — |
| `note` | `Option<String>` | tidak | — |

**`FillRequest`** — dipakai `POST /academic/promotions/{id}/fill`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `study_group_id` | `Option<Uuid>` | tidak | One class; empty means every class this kind of batch is for. |

**`DecideRequest`** — dipakai `POST /academic/promotions/{id}/decide`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `decision` | `String` | ya | `SUGGESTION` follows the system, `ALL_PASS` promotes or graduates everyone left. |

**`AdoptRequest`** — dipakai `POST /academic/subject-catalog/adopt`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`InstitutionsRequest`** — dipakai `PUT /academic/subjects/{id}/institutions`

_Struktur tidak ditemukan di crate (tipe bersama atau alias)._

**`CreateFacultyRequest`** — dipakai `POST /higher_ed/faculties`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `code` | `String` | ya | — |
| `dean_employee_id` | `Option<Uuid>` | tidak | — |

**`FacultyQuery`** — dipakai `GET /higher_ed/study-programs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `faculty_id` | `Option<Uuid>` | tidak | — |

**`CreateProgramRequest`** — dipakai `POST /higher_ed/study-programs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `faculty_id` | `Uuid` | ya | — |
| `name` | `String` | ya | — |
| `code` | `String` | ya | — |
| `level` | `String` | ya | — |
| `accreditation` | `Option<String>` | tidak | — |
| `head_employee_id` | `Option<Uuid>` | tidak | — |

**`ProgramQuery`** — dipakai `GET /higher_ed/concentrations`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `study_program_id` | `Option<Uuid>` | tidak | — |

**`CreateConcentrationRequest`** — dipakai `POST /higher_ed/concentrations`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `study_program_id` | `Uuid` | ya | — |
| `name` | `String` | ya | — |

**`ScheduleQuery`** — dipakai `GET /higher_ed/bap`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `schedule_id` | `Option<Uuid>` | tidak | — |

**`CreateBapRequest`** — dipakai `POST /higher_ed/bap`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `schedule_id` | `Uuid` | ya | — |
| `held_on` | `String` | ya | — |
| `topic` | `String` | ya | — |
| `attendance_summary` | `Option<Value>` | tidak | — |
| `signed_document_key` | `Option<String>` | tidak | — |

**`StudentQuery`** — dipakai `GET /higher_ed/mbkm`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Option<Uuid>` | tidak | — |

**`CreateMbkmRequest`** — dipakai `POST /higher_ed/mbkm`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `activity` | `String` | ya | — |
| `sks` | `i16` | ya | — |
| `evidence_key` | `Option<String>` | tidak | — |

**`StatusRequest`** — dipakai `POST /higher_ed/mbkm/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`CreateBatchRequest`** — dipakai `POST /higher_ed/kkn/batches`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `starts_on` | `String` | ya | — |
| `ends_on` | `String` | ya | — |

**`BatchQuery`** — dipakai `GET /higher_ed/kkn/groups`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `batch_id` | `Option<Uuid>` | tidak | — |

**`CreateGroupRequest`** — dipakai `POST /higher_ed/kkn/groups`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `batch_id` | `Uuid` | ya | — |
| `village` | `String` | ya | — |
| `dpl_employee_id` | `Option<Uuid>` | tidak | — |

**`GroupQuery`** — dipakai `GET /higher_ed/kkn/logs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `group_id` | `Option<Uuid>` | tidak | — |

**`CreateKknLogRequest`** — dipakai `POST /higher_ed/kkn/logs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `group_id` | `Uuid` | ya | — |
| `log_date` | `String` | ya | — |
| `activity` | `String` | ya | — |
| `photo_key` | `Option<String>` | tidak | — |
| `latitude` | `Option<f64>` | tidak | — |
| `longitude` | `Option<f64>` | tidak | — |

**`CreateCourseRequest`** — dipakai `POST /higher_ed/courses`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `study_program_id` | `Option<Uuid>` | tidak | — |
| `code` | `String` | ya | — |
| `name` | `String` | ya | — |
| `credits` | `i16` | ya | — |
| `semester_no` | `Option<i16>` | tidak | — |
| `prerequisite_course_id` | `Option<Uuid>` | tidak | — |
| `is_active` | `Option<bool>` | tidak | — |

**`CreateOfferingRequest`** — dipakai `POST /higher_ed/class-offerings`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `period_id` | `Uuid` | ya | — |
| `course_id` | `Uuid` | ya | — |
| `class_code` | `String` | ya | — |
| `room` | `Option<String>` | tidak | — |
| `capacity` | `Option<i32>` | tidak | — |
| `lecturer_employee_id` | `Option<Uuid>` | tidak | — |
| `day_of_week` | `Option<i16>` | tidak | — |
| `starts_minute` | `Option<i16>` | tidak | — |
| `ends_minute` | `Option<i16>` | tidak | — |
| `room_shared` | `bool` | tidak | — |
| `more_meetings` | `Vec<Meeting>` | tidak | — |
| `schedule_label` | `Option<String>` | tidak | — |

**`ListQuery`** — dipakai `GET /higher_ed/academic-leaves`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `q` | `Option<String>` | tidak | — |
| `sort` | `Option<String>` | tidak | — |
| `dir` | `Option<String>` | tidak | — |
| `archived` | `Option<bool>` | tidak | — |
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`AcademicLeaveRequest`** — dipakai `POST /higher_ed/academic-leaves`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `period_id` | `Uuid` | ya | — |
| `reason` | `String` | ya | — |

**`AcademicLeaveDecision`** — dipakai `POST /higher_ed/academic-leaves/{id}/decide`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `decision` | `String` | ya | — |

**`TracerStudyRequest`** — dipakai `POST /higher_ed/tracer-studies`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `graduation_year` | `i32` | ya | — |
| `employment_status` | `String` | ya | — |
| `company_name` | `Option<String>` | tidak | — |
| `months_to_job` | `Option<i32>` | tidak | — |
| `note` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`PeriodRow`**: `id`, `name`, `starts_on`, `ends_on`, `is_active`, `academic_year_id`?, `semester`?, `created_at`, `scope_type`
- **`GradeLevelRow`**: `id`, `name`, `sequence`, `created_at`, `scope_type`
- **`SpecializationRow`**: `id`, `code`, `name`, `created_at`, `scope_type`
- **`CurriculumRow`**: `id`, `framework_type`, `name`, `grading_scale_config`, `created_at`, `scope_type`
- **`StudyGroupRow`**: `id`, `period_id`, `grade_level_id`, `grade_level_name`, `name`, `group_type`, `specialization_id`?, `curriculum_id`?, `homeroom_employee_id`?, `cocurricular_coordinator_id`?, `quota`, `member_count`, `created_at`
- **`MemberRow`**: `student_id`, `full_name`, `joined_on`
- **`ComponentRow`**: `id`, `study_group_id`, `subject`, `name`, `weight_pct`, `kktp`, `remedial_policy`, `created_at`, `kind`?, `objective_code`?, `assessed_on`?, `period_id`?
- **`GradeRule`**: `kind`, `weight_pct`, `kktp`?, `remedial_policy`, `source`
- **`LearningObjectiveRow`**: `id`, `subject`, `grade_level_id`, `phase`, `code`, `description`, `sequence`?, `created_by_employee_id`?, `created_at`
- **`ScoreRow`**: `id`, `component_id`, `student_id`, `score`, `letter`?, `narrative`?, `status`, `created_at`, `mark`?, `period_id`?
- **`TeachingAssignmentRow`**: `id`, `period_id`, `employee_id`, `subject_id`, `study_group_id`, `weekly_hours`, `sk_number`?, `group_label`?, `member_count`, `status`, `created_at`
- **`TaughtClass`**: `id`, `study_group_id`, `study_group_name`, `subject_id`, `subject`, `grade_level_id`, `grade_level_name`, `period_id`, `period_name`, `kktp_default`, `in_session`, `current_period`
- **`TeachingGroupMemberRow`**: `id`, `assignment_id`, `student_id`, `full_name`, `nis`?, `created_at`
- **`RemedialRow`**: `id`, `score_id`, `student_id`, `component_id`, `previous_score`, `raw_score`, `new_score`, `note`?, `source_type`, `created_at`
- **`ReportTemplateRow`**: `id`, `name`, `format`, `layout`, `created_at`
- **`AcademicYearRow`**: `id`, `name`, `starts_on`, `ends_on`, `status`, `scope_type`
- **`SubjectRow`**: `id`, `code`, `name`, `category`, `weekly_hours`, `kktp_default`, `status`, `scope_type`, `framework_type`?, `stage`?, `cluster`?, `subject_group`?, `phases`?, `grade_hours`?, `shown_in`, `report_order`?, `levels`?
- **`RoomRow`**: `id`, `code`, `name`, `kind`, `capacity`?, `building`?, `status`, `scope_type`
- **`CalendarEventRow`**: `id`, `title`, `kind`, `starts_on`, `ends_on`, `audience`, `scope_type`, `is_effective_day`, `note`?
- **`PromotionBatchRow`**: `id`, `name`, `kind`, `period_from_id`, `academic_year_to`, `status`, `meeting_on`?, `minutes_number`?, `note`?
- **`Lecture`**: `id`, `period_id`, `period_name`, `day_of_week`?, `starts_minute`?, `ends_minute`?, `course_name`, `class_code`, `lecturer_employee_id`?, `lecturer_name`?, `room`?, `schedule_label`?
- **`FacultyRow`**: `id`, `name`, `code`, `dean_employee_id`?, `created_at`
- **`ProgramRow`**: `id`, `faculty_id`, `name`, `code`, `level`, `accreditation`?, `head_employee_id`?, `created_at`
- **`ConcentrationRow`**: `id`, `study_program_id`, `name`, `created_at`
- **`BapRow`**: `id`, `schedule_id`, `held_on`, `topic`, `attendance_summary`, `signed_document_key`?, `created_at`
- **`MbkmRow`**: `id`, `student_id`, `activity`, `sks`, `evidence_key`?, `status`, `created_at`
- **`BatchRow`**: `id`, `name`, `starts_on`, `ends_on`, `created_at`
- **`GroupRow`**: `id`, `batch_id`, `village`, `dpl_employee_id`?, `created_at`
- **`KknLogRow`**: `id`, `group_id`, `log_date`, `activity`, `photo_key`?, `latitude`?, `longitude`?, `created_at`
- **`CourseRow`**: `id`, `code`, `name`, `credits`, `semester_no`?, `is_active`, `study_program_id`?, `prerequisite_course_id`?
- **`OfferingRow`**: `id`, `period_id`, `course_id`, `class_code`, `room`?, `capacity`, `lecturer_employee_id`?, `day_of_week`?, `starts_minute`?, `ends_minute`?, `room_shared`, `more_meetings`, `schedule_label`?, `taught_by_me`

### A.5 Tabel dan kolom

**`cur_curricula`** — migrasi `20261209000020_fase4_curriculum.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `framework_type` | `VARCHAR(30)` | ya | — | `MERDEKA`, `PAUD`, `K13`, `PESANTREN_KMI`, `PESANTREN_SALAF`, `SKKNI_COURSE`, `OBE_HIGHER_ED`, `CUSTOM` | — |
| `name` | `VARCHAR(80)` | ya | — | — | — |
| `grading_scale_config` | `JSONB` | ya | '{}' | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, name)`

**`edu_academic_periods`** — migrasi `20261209000010_fase4_academic.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(60)` | ya | — | — | — |
| `starts_on` | `DATE` | ya | — | — | — |
| `ends_on` | `DATE` | ya | — | — | — |
| `is_active` | `BOOLEAN` | ya | FALSE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `academic_year_id` | `UUID` | tidak | — | — | `edu_academic_years` |
| `semester` | `VARCHAR(12)` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, name)`

**`edu_academic_years`** — migrasi `20261210000036_academic_setup_tables.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(40)` | ya | — | — | — |
| `starts_on` | `DATE` | ya | — | — | — |
| `ends_on` | `DATE` | ya | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'PLANNED' | `PLANNED`, `ACTIVE`, `ARCHIVED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, name)`

**`edu_calendar_events`** — migrasi `20261210000036_academic_setup_tables.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `kind` | `VARCHAR(20)` | ya | — | `LIBUR`, `UJIAN`, `KEGIATAN`, `RAPAT`, `RAPOR`, `MPLS` | — |
| `starts_on` | `DATE` | ya | — | — | — |
| `ends_on` | `DATE` | ya | — | — | — |
| `audience` | `VARCHAR(16)` | ya | 'SEMUA' | `SEMUA`, `SISWA`, `GURU`, `WALI` | — |
| `is_effective_day` | `BOOLEAN` | ya | FALSE | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`edu_grade_levels`** — migrasi `20261209000010_fase4_academic.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(40)` | ya | — | — | — |
| `sequence` | `INTEGER` | ya | 0 | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, name)`

**`edu_promotion_batches`** — migrasi `20261210000038_academic_promotions.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `kind` | `VARCHAR(16)` | ya | — | `KENAIKAN`, `KELULUSAN` | — |
| `period_from_id` | `UUID` | ya | — | — | `edu_academic_periods` |
| `academic_year_to` | `VARCHAR(40)` | ya | — | — | — |
| `meeting_on` | `DATE` | tidak | — | — | — |
| `minutes_number` | `VARCHAR(80)` | tidak | — | — | — |
| `decided_by` | `VARCHAR(160)` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'DRAFT' | `DRAFT`, `SUBMITTED`, `APPROVED`, `APPLIED`, `REJECTED` | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`edu_promotion_items`** — migrasi `20261210000038_academic_promotions.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `batch_id` | `UUID` | ya | — | — | `edu_promotion_batches` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `from_group_id` | `UUID` | tidak | — | — | `edu_study_groups` |
| `to_group_name` | `VARCHAR(80)` | tidak | — | — | — |
| `average_score` | `NUMERIC(6, 2)` | tidak | — | — | — |
| `attendance_pct` | `NUMERIC(5, 2)` | tidak | — | — | — |
| `below_kktp_count` | `INTEGER` | tidak | — | — | — |
| `recommendation` | `VARCHAR(16)` | tidak | — | `NAIK`, `TINGGAL`, `LULUS`, `TIDAK_LULUS` | — |
| `decision` | `VARCHAR(16)` | ya | 'PENDING' | `PENDING`, `NAIK`, `TINGGAL`, `LULUS`, `TIDAK_LULUS` | — |
| `reason` | `TEXT` | tidak | — | — | — |
| `certificate_number` | `VARCHAR(80)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (batch_id, student_id)`

**`edu_rooms`** — migrasi `20261210000036_academic_setup_tables.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `code` | `VARCHAR(30)` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `kind` | `VARCHAR(20)` | ya | — | `KELAS`, `LAB`, `AULA`, `MASJID`, `LAPANGAN`, `PERPUSTAKAAN`, `KAMAR` | — |
| `capacity` | `INTEGER` | tidak | — | — | — |
| `building` | `VARCHAR(80)` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `MAINTENANCE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, code)`

**`edu_schedule_substitutions`** — migrasi `20261209000030_fase4_academic_teaching.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `schedule_id` | `UUID` | ya | — | — | `edu_schedules` |
| `substitute_employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `substitute_date` | `DATE` | ya | — | — | — |
| `reason` | `VARCHAR(200)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (schedule_id, substitute_date)`

**`edu_schedules`** — migrasi `20261209000030_fase4_academic_teaching.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `period_id` | `UUID` | ya | — | — | `edu_academic_periods` |
| `study_group_id` | `UUID` | ya | — | — | `edu_study_groups` |
| `subject` | `VARCHAR(80)` | ya | — | — | — |
| `employee_id` | `UUID` | tidak | — | — | `mod_employees` |
| `day_of_week` | `SMALLINT` | ya | — | — | — |
| `starts_minute` | `SMALLINT` | ya | — | — | — |
| `ends_minute` | `SMALLINT` | ya | — | — | — |
| `room` | `VARCHAR(60)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `subject_id` | `UUID` | tidak | — | — | `edu_subjects` |
| `assignment_id` | `UUID` | tidak | — | — | `edu_teaching_assignments` |
| `schedule_mode` | `VARCHAR(16)` | ya | 'EVERY_WEEK' | — | — |
| `cycle_length` | `SMALLINT` | ya | 1 | — | — |
| `active_weeks` | `JSONB` | ya | '[1]' | — | — |
| `cycle_anchor_date` | `DATE` | tidak | — | — | — |
| `specific_dates` | `JSONB` | ya | '[]' | — | — |
| `week_label` | `VARCHAR(60)` | tidak | — | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `room_shared` | `BOOLEAN` | ya | FALSE | — | — |

**`edu_specializations`** — migrasi `20261209000010_fase4_academic.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `code` | `VARCHAR(20)` | ya | — | — | — |
| `name` | `VARCHAR(60)` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, code)`

**`edu_study_group_memberships`** — migrasi `20261209000010_fase4_academic.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `study_group_id` | `UUID` | ya | — | — | `edu_study_groups` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `primary_period_id` | `UUID` | tidak | — | — | `edu_academic_periods` |
| `joined_on` | `DATE` | ya | CURRENT_DATE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (study_group_id, student_id)`

**`edu_study_groups`** — migrasi `20261209000010_fase4_academic.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `period_id` | `UUID` | ya | — | — | `edu_academic_periods` |
| `grade_level_id` | `UUID` | ya | — | — | `edu_grade_levels` |
| `name` | `VARCHAR(40)` | ya | — | — | — |
| `group_type` | `VARCHAR(30)` | ya | — | `PRIMARY_HOMEROOM`, `ELECTIVE_MOVING_CLASS` | — |
| `specialization_id` | `UUID` | tidak | — | — | `edu_specializations` |
| `homeroom_employee_id` | `UUID` | tidak | — | — | `mod_employees` |
| `quota` | `INTEGER` | ya | 32 | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `curriculum_id` | `UUID` | tidak | — | — | `cur_curricula` |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `cocurricular_coordinator_id` | `UUID` | tidak | — | — | `mod_employees` |

Unik: `UNIQUE (period_id, name)`

**`edu_subject_adoptions`** — migrasi `20261223000129_subject_catalog.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | — | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `subject_id` | `UUID` | ya | — | — | `edu_subjects` |
| `institution_id` | `UUID` | ya | — | — | `core_institutions` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (subject_id, institution_id)`

**`edu_subjects`** — migrasi `20261210000036_academic_setup_tables.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `code` | `VARCHAR(30)` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `category` | `VARCHAR(20)` | ya | — | `UMUM`, `PILIHAN`, `MULOK`, `KEJURUAN`, `DINIYAH`, `KITAB` | — |
| `weekly_hours` | `INTEGER` | ya | 2 | — | — |
| `kktp_default` | `INTEGER` | ya | 75 | — | — |
| `report_order` | `INTEGER` | tidak | — | — | — |
| `levels` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `framework_type` | `VARCHAR(30)` | tidak | — | — | — |
| `stage` | `VARCHAR(10)` | tidak | — | — | — |
| `cluster` | `VARCHAR(60)` | tidak | — | — | — |
| `subject_group` | `VARCHAR(60)` | tidak | — | — | — |
| `phases` | `VARCHAR(20)` | tidak | — | — | — |
| `grade_hours` | `JSONB` | tidak | — | — | — |
| `catalog_key` | `VARCHAR(60)` | tidak | — | — | — |
| `shown_in` | `VARCHAR(10)` | ya | 'ALL' | — | — |

Unik: `UNIQUE (scope_id, code)`

**`edu_teaching_assignments`** — migrasi `20261210000036_academic_setup_tables.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `period_id` | `UUID` | ya | — | — | `edu_academic_periods` |
| `employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `subject_id` | `UUID` | ya | — | — | `edu_subjects` |
| `study_group_id` | `UUID` | ya | — | — | `edu_study_groups` |
| `weekly_hours` | `INTEGER` | ya | — | — | — |
| `sk_number` | `VARCHAR(80)` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `ENDED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `group_label` | `VARCHAR(40)` | tidak | — | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`edu_teaching_group_members`** — migrasi `20261210000047_academic_split_groups_and_flexible_schedules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `assignment_id` | `UUID` | ya | — | — | `edu_teaching_assignments` |
| `student_id` | `UUID` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (assignment_id, student_id)`

**`edu_time_slots`** — migrasi `20261210000036_academic_setup_tables.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `sequence` | `INTEGER` | ya | — | — | — |
| `label` | `VARCHAR(60)` | ya | — | — | — |
| `day_group` | `VARCHAR(16)` | ya | — | `REGULER`, `SENIN`, `SELASA`, `RABU`, `KAMIS`, `JUMAT`, `SABTU`, `MINGGU` | — |
| `starts_minute` | `INTEGER` | ya | — | — | — |
| `ends_minute` | `INTEGER` | ya | — | — | — |
| `kind` | `VARCHAR(20)` | ya | — | `PELAJARAN`, `ISTIRAHAT`, `UPACARA`, `SHOLAT`, `NGAJI` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`edu_timetable_settings`** — migrasi `20261223000131_timetable_board.sql`; RLS: ya; Timetable board: school days, teacher presence days, and bell times per weekday.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `school_days` | `SMALLINT[]` | ya | '{1,2,3,4,5,6}' | — | — |
| `teacher_days` | `JSONB` | ya | '{}' | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `teacher_codes` | `JSONB` | ya | '{}' | — | — |

Unik: `UNIQUE (scope_type, scope_id)`

**`grd_assessment_rules`** — migrasi `20261230000156_guardians_transfers_assessment_rules.sql`; RLS: ya; ------------------------------------------------------------------ konfigurasi penilaian

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `kind` | `VARCHAR(20)` | ya | — | `FORMATIF`, `SUMATIF_LM`, `SAS`, `SAT`, `PRAKTIK` | — |
| `weight_pct` | `SMALLINT` | ya | — | — | — |
| `kktp` | `SMALLINT` | tidak | — | — | — |
| `remedial_policy` | `VARCHAR(20)` | ya | 'HIGHEST' | `HIGHEST`, `CAPPED_KKM`, `AVERAGE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id, kind)`

**`grd_components`** — migrasi `20261209000030_fase4_academic_teaching.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `study_group_id` | `UUID` | ya | — | — | `edu_study_groups` |
| `subject` | `VARCHAR(80)` | ya | — | — | — |
| `name` | `VARCHAR(80)` | ya | — | — | — |
| `weight_pct` | `SMALLINT` | ya | 100 | — | — |
| `kktp` | `SMALLINT` | ya | 75 | — | — |
| `remedial_policy` | `VARCHAR(20)` | ya | 'HIGHEST' | `HIGHEST`, `CAPPED_KKM`, `AVERAGE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `kind` | `VARCHAR(20)` | tidak | — | — | — |
| `objective_code` | `VARCHAR(40)` | tidak | — | — | — |
| `assessed_on` | `DATE` | tidak | — | — | — |
| `weight_basis` | `VARCHAR(8)` | ya | 'OWN' | — | — |

Unik: `UNIQUE (study_group_id, subject, name)`

**`grd_learning_objectives`** — migrasi `20261210000037_academic_merdeka_grading.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `subject` | `VARCHAR(100)` | ya | — | — | — |
| `grade_level_id` | `UUID` | ya | — | — | `edu_grade_levels` |
| `phase` | `VARCHAR(4)` | ya | — | `A`, `B`, `C`, `D`, `E`, `F` | — |
| `code` | `VARCHAR(30)` | ya | — | — | — |
| `description` | `TEXT` | ya | — | — | — |
| `sequence` | `INTEGER` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `created_by_employee_id` | `UUID` | tidak | — | — | — |

**`grd_remedial_logs`** — migrasi `20261209000030_fase4_academic_teaching.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `score_id` | `UUID` | ya | — | — | `grd_scores` |
| `previous_score` | `NUMERIC(6, 2)` | ya | — | — | — |
| `new_score` | `NUMERIC(6, 2)` | ya | — | — | — |
| `note` | `VARCHAR(200)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `raw_score` | `NUMERIC(6, 2)` | tidak | — | — | — |
| `source_type` | `VARCHAR(20)` | ya | 'MANUAL' | `MANUAL`, `CBT`, `LMS` | — |
| `source_id` | `UUID` | tidak | — | — | — |

**`grd_scores`** — migrasi `20261209000030_fase4_academic_teaching.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `component_id` | `UUID` | ya | — | — | `grd_components` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `score` | `NUMERIC(6, 2)` | ya | — | — | — |
| `letter` | `VARCHAR(4)` | tidak | — | — | — |
| `narrative` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `FINAL` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `mark` | `VARCHAR(24)` | tidak | — | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (component_id, student_id)`

**`pt_academic_leaves`** — migrasi `20261210000042_higher_ed_siakad_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `period_id` | `UUID` | ya | — | — | `edu_academic_periods` |
| `reason` | `TEXT` | ya | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'PENDING' | `PENDING`, `APPROVED`, `REJECTED` | — |
| `decided_by` | `UUID` | tidak | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`pt_bap_logs`** — migrasi `20261209000180_fase4_siakad_pt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `schedule_id` | `UUID` | ya | — | — | `edu_schedules` |
| `held_on` | `DATE` | ya | — | — | — |
| `topic` | `VARCHAR(300)` | ya | — | — | — |
| `attendance_summary` | `JSONB` | ya | '{}' | — | — |
| `signed_document_key` | `VARCHAR(300)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (schedule_id, held_on)`

**`pt_ceremonies`** — migrasi `20261210000042_higher_ed_siakad_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `held_on` | `DATE` | ya | — | — | — |
| `location` | `VARCHAR(200)` | tidak | — | — | — |
| `quota` | `INTEGER` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'PLANNED' | `PLANNED`, `OPEN`, `DONE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`pt_class_offerings`** — migrasi `20261210000042_higher_ed_siakad_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `period_id` | `UUID` | ya | — | — | `edu_academic_periods` |
| `course_id` | `UUID` | ya | — | — | `pt_courses` |
| `class_code` | `VARCHAR(20)` | ya | — | — | — |
| `lecturer_employee_id` | `UUID` | tidak | — | — | `mod_employees` |
| `room` | `VARCHAR(60)` | tidak | — | — | — |
| `schedule_label` | `VARCHAR(120)` | tidak | — | — | — |
| `capacity` | `INTEGER` | ya | 40 | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `day_of_week` | `SMALLINT` | tidak | — | — | — |
| `starts_minute` | `SMALLINT` | tidak | — | — | — |
| `ends_minute` | `SMALLINT` | tidak | — | — | — |
| `room_shared` | `BOOLEAN` | ya | FALSE | — | — |
| `more_meetings` | `JSONB` | ya | '[]' | — | — |

**`pt_concentrations`** — migrasi `20261209000180_fase4_siakad_pt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `study_program_id` | `UUID` | ya | — | — | `pt_study_programs` |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (study_program_id, name)`

**`pt_courses`** — migrasi `20261210000042_higher_ed_siakad_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `study_program_id` | `UUID` | tidak | — | — | `pt_study_programs` |
| `code` | `VARCHAR(30)` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `credits` | `SMALLINT` | ya | — | — | — |
| `semester_no` | `SMALLINT` | tidak | — | — | — |
| `prerequisite_course_id` | `UUID` | tidak | — | — | `pt_courses` |
| `is_active` | `BOOLEAN` | ya | TRUE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, code)`

**`pt_faculties`** — migrasi `20261209000180_fase4_siakad_pt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `code` | `VARCHAR(20)` | ya | — | — | — |
| `dean_employee_id` | `UUID` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, code)`

**`pt_grades`** — migrasi `20261210000042_higher_ed_siakad_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `krs_item_id` | `UUID` | ya | — | — | `pt_krs_items` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `course_id` | `UUID` | ya | — | — | `pt_courses` |
| `numeric_score` | `NUMERIC(5, 2)` | tidak | — | — | — |
| `letter_grade` | `VARCHAR(4)` | tidak | — | — | — |
| `grade_point` | `NUMERIC(3, 2)` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'DRAFT' | `DRAFT`, `FINAL` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (krs_item_id)`

**`pt_kkn_batches`** — migrasi `20261209000180_fase4_siakad_pt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `starts_on` | `DATE` | ya | — | — | — |
| `ends_on` | `DATE` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`pt_kkn_daily_logs`** — migrasi `20261209000180_fase4_siakad_pt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `group_id` | `UUID` | ya | — | — | `pt_kkn_groups` |
| `log_date` | `DATE` | ya | — | — | — |
| `activity` | `TEXT` | ya | — | — | — |
| `photo_key` | `VARCHAR(300)` | tidak | — | — | — |
| `latitude` | `NUMERIC(9, 6)` | tidak | — | — | — |
| `longitude` | `NUMERIC(9, 6)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (group_id, log_date)`

**`pt_kkn_groups`** — migrasi `20261209000180_fase4_siakad_pt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `batch_id` | `UUID` | ya | — | — | `pt_kkn_batches` |
| `village` | `VARCHAR(160)` | ya | — | — | — |
| `dpl_employee_id` | `UUID` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (batch_id, village)`

**`pt_krs_entries`** — migrasi `20261209000180_fase4_siakad_pt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | — |
| `study_program_id` | `UUID` | ya | — | — | `pt_study_programs` |
| `period_id` | `UUID` | ya | — | — | `edu_academic_periods` |
| `semester` | `SMALLINT` | ya | — | — | — |
| `total_sks` | `SMALLINT` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `SUBMITTED`, `APPROVED`, `REJECTED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (student_id, period_id)`

**`pt_krs_items`** — migrasi `20261210000042_higher_ed_siakad_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `offering_id` | `UUID` | ya | — | — | `pt_class_offerings` |
| `status` | `VARCHAR(16)` | ya | 'DRAFT' | `DRAFT`, `SUBMITTED`, `APPROVED`, `REJECTED`, `DROPPED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `krs_id` | `UUID` | tidak | — | — | `pt_krs_entries` |

Unik: `UNIQUE (student_id, offering_id)`

**`pt_mbkm_rpl_conversions`** — migrasi `20261209000180_fase4_siakad_pt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | — |
| `activity` | `VARCHAR(200)` | ya | — | — | — |
| `sks` | `SMALLINT` | ya | — | — | — |
| `evidence_key` | `VARCHAR(300)` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'PROPOSED' | `PROPOSED`, `APPROVED`, `REJECTED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`pt_prior_courses`** — migrasi `20261231000163_class_schedule_and_prior_courses.sql`; RLS: ya; ------------------------------------------------------------------ mata kuliah sebelum Edutren

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `course_id` | `UUID` | ya | — | — | `pt_courses` |
| `letter_grade` | `VARCHAR(2)` | ya | — | `A`, `B`, `C`, `D` | — |
| `grade_point` | `NUMERIC(3, 2)` | ya | — | — | — |
| `origin` | `VARCHAR(16)` | ya | 'EARLIER' | `EARLIER`, `TRANSFER`, `RPL` | — |
| `note` | `VARCHAR(200)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (student_id, course_id)`

**`pt_student_semesters`** — migrasi `20261210000042_higher_ed_siakad_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `period_id` | `UUID` | ya | — | — | `edu_academic_periods` |
| `semester_no` | `SMALLINT` | ya | — | — | — |
| `ips` | `NUMERIC(3, 2)` | ya | 0 | — | — |
| `ipk` | `NUMERIC(3, 2)` | ya | 0 | — | — |
| `credits_taken` | `SMALLINT` | ya | 0 | — | — |
| `credits_total` | `SMALLINT` | ya | 0 | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `LEAVE`, `INACTIVE`, `GRADUATED`, `DROPPED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (student_id, period_id)`

**`pt_study_programs`** — migrasi `20261209000180_fase4_siakad_pt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `faculty_id` | `UUID` | ya | — | — | `pt_faculties` |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `code` | `VARCHAR(20)` | ya | — | — | — |
| `level` | `VARCHAR(20)` | ya | — | `D3`, `D4`, `S1`, `PROFESI`, `S2`, `S3`, `MAHAD_ALY` | — |
| `accreditation` | `VARCHAR(30)` | tidak | — | — | — |
| `head_employee_id` | `UUID` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, code)`

**`pt_theses`** — migrasi `20261209000180_fase4_siakad_pt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | — |
| `study_program_id` | `UUID` | ya | — | — | `pt_study_programs` |
| `title` | `VARCHAR(300)` | ya | — | — | — |
| `advisor_employee_id` | `UUID` | tidak | — | — | — |
| `stage` | `VARCHAR(20)` | ya | 'PROPOSAL' | `PROPOSAL`, `SEMINAR`, `DEFENSE`, `REVISION`, `GRADUATED` | — |
| `decided_on` | `DATE` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (student_id)`

**`pt_tracer_studies`** — migrasi `20261210000042_higher_ed_siakad_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `graduation_year` | `INTEGER` | ya | — | — | — |
| `employment_status` | `VARCHAR(24)` | ya | — | `EMPLOYED`, `SELF_EMPLOYED`, `STUDYING`, `SEEKING` | — |
| `company_name` | `VARCHAR(200)` | tidak | — | — | — |
| `months_to_job` | `INTEGER` | tidak | — | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`pt_yudisium_graduations`** — migrasi `20261209000180_fase4_siakad_pt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | — |
| `thesis_id` | `UUID` | tidak | — | — | `pt_theses` |
| `gpa` | `NUMERIC(4, 2)` | ya | — | — | — |
| `graduated_on` | `DATE` | ya | — | — | — |
| `ijazah_no` | `VARCHAR(80)` | tidak | — | — | — |
| `skpi` | `JSONB` | ya | '{}' | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `ceremony_id` | `UUID` | tidak | — | — | `pt_ceremonies` |
| `predicate` | `VARCHAR(40)` | tidak | — | — | — |

Unik: `UNIQUE (student_id)`

**`rpt_cards`** — migrasi `20261209000030_fase4_academic_teaching.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `period_id` | `UUID` | ya | — | — | `edu_academic_periods` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `template_id` | `UUID` | ya | — | — | `rpt_templates` |
| `payload` | `JSONB` | ya | '{}' | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `PUBLISHED` | — |
| `published_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (period_id, student_id, template_id)`

**`rpt_cocurricular`** — migrasi `20261210000037_academic_merdeka_grading.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `period_id` | `UUID` | ya | — | — | `edu_academic_periods` |
| `theme` | `VARCHAR(200)` | ya | — | — | — |
| `dimension` | `VARCHAR(30)` | ya | — | `KEIMANAN`, `KEWARGAAN`, `PENALARAN_KRITIS`, `KREATIVITAS`, `KOLABORASI`, `KEMANDIRIAN`, `KESEHATAN`, `KOMUNIKASI` | — |
| `level` | `VARCHAR(8)` | ya | — | `BB`, `MB`, `BSH`, `SB` | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`rpt_dispensations`** — migrasi `20261209000030_fase4_academic_teaching.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `card_id` | `UUID` | ya | — | — | `rpt_cards` |
| `reason` | `VARCHAR(200)` | ya | — | — | — |
| `valid_until` | `DATE` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (card_id)`

**`rpt_extracurricular_grades`** — migrasi `20261210000037_academic_merdeka_grading.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `period_id` | `UUID` | ya | — | — | `edu_academic_periods` |
| `extracurricular_id` | `UUID` | ya | — | — | `saf_extracurriculars` |
| `predicate` | `VARCHAR(20)` | ya | — | `SANGAT_BAIK`, `BAIK`, `CUKUP`, `KURANG` | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`rpt_report_periods`** — migrasi `20261210000024_report_periods.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `report_type` | `VARCHAR(30)` | ya | — | `HARIAN`, `MINGGUAN`, `BULANAN`, `PTS`, `PAS`, `PAT`, `SEMESTER_GANJIL`, `SEMESTER_GENAP`, `KENAIKAN_KELAS`, `PROJEK` | — |
| `period_id` | `UUID` | ya | — | — | `edu_academic_periods` |
| `semester` | `VARCHAR(10)` | ya | — | `GANJIL`, `GENAP` | — |
| `study_group_id` | `UUID` | tidak | — | — | `edu_study_groups` |
| `fill_starts_on` | `DATE` | ya | — | — | — |
| `fill_ends_on` | `DATE` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `ACTIVE`, `COMPLETED` | — |
| `note` | `VARCHAR(500)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, name)`

**`rpt_templates`** — migrasi `20261209000030_fase4_academic_teaching.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(80)` | ya | — | — | — |
| `format` | `VARCHAR(30)` | ya | — | `ACADEMIC`, `P5_PROJECT`, `PESANTREN_TAHFIDZ`, `PAUD_NARRATIVE`, `COURSE_PROGRESS`, `HIGHER_ED_KHS` | — |
| `layout` | `JSONB` | ya | '{}' | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, name)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `edu_academic_periods.academic_year_id` | `edu_academic_years` | `academic` | tidak |
| `edu_promotion_batches.period_from_id` | `edu_academic_periods` | `academic` | tidak |
| `edu_promotion_items.batch_id` | `edu_promotion_batches` | `academic` | tidak |
| `edu_promotion_items.student_id` | `mod_students` | `students` | ya |
| `edu_promotion_items.from_group_id` | `edu_study_groups` | `academic` | tidak |
| `edu_promotion_items.person_id` | `core_persons` | `core` | tidak |
| `edu_schedule_substitutions.schedule_id` | `edu_schedules` | `academic` | tidak |
| `edu_schedule_substitutions.substitute_employee_id` | `mod_employees` | `employees` | ya |
| `edu_schedule_substitutions.person_id` | `core_persons` | `core` | tidak |
| `edu_schedules.period_id` | `edu_academic_periods` | `academic` | tidak |
| `edu_schedules.study_group_id` | `edu_study_groups` | `academic` | tidak |
| `edu_schedules.employee_id` | `mod_employees` | `employees` | ya |
| `edu_schedules.subject_id` | `edu_subjects` | `academic` | tidak |
| `edu_schedules.assignment_id` | `edu_teaching_assignments` | `academic` | tidak |
| `edu_schedules.person_id` | `core_persons` | `core` | tidak |
| `edu_study_group_memberships.study_group_id` | `edu_study_groups` | `academic` | tidak |
| `edu_study_group_memberships.student_id` | `mod_students` | `students` | ya |
| `edu_study_group_memberships.primary_period_id` | `edu_academic_periods` | `academic` | tidak |
| `edu_study_group_memberships.person_id` | `core_persons` | `core` | tidak |
| `edu_study_groups.period_id` | `edu_academic_periods` | `academic` | tidak |
| `edu_study_groups.grade_level_id` | `edu_grade_levels` | `academic` | tidak |
| `edu_study_groups.specialization_id` | `edu_specializations` | `academic` | tidak |
| `edu_study_groups.homeroom_employee_id` | `mod_employees` | `employees` | ya |
| `edu_study_groups.curriculum_id` | `cur_curricula` | `academic` | tidak |
| `edu_study_groups.person_id` | `core_persons` | `core` | tidak |
| `edu_study_groups.cocurricular_coordinator_id` | `mod_employees` | `employees` | ya |
| `edu_subject_adoptions.subject_id` | `edu_subjects` | `academic` | tidak |
| `edu_subject_adoptions.institution_id` | `core_institutions` | `core` | tidak |
| `edu_teaching_assignments.period_id` | `edu_academic_periods` | `academic` | tidak |
| `edu_teaching_assignments.employee_id` | `mod_employees` | `employees` | ya |
| `edu_teaching_assignments.subject_id` | `edu_subjects` | `academic` | tidak |
| `edu_teaching_assignments.study_group_id` | `edu_study_groups` | `academic` | tidak |
| `edu_teaching_assignments.person_id` | `core_persons` | `core` | tidak |
| `edu_teaching_group_members.assignment_id` | `edu_teaching_assignments` | `academic` | tidak |
| `grd_components.study_group_id` | `edu_study_groups` | `academic` | tidak |
| `grd_learning_objectives.grade_level_id` | `edu_grade_levels` | `academic` | tidak |
| `grd_remedial_logs.score_id` | `grd_scores` | `academic` | tidak |
| `grd_scores.component_id` | `grd_components` | `academic` | tidak |
| `grd_scores.student_id` | `mod_students` | `students` | ya |
| `grd_scores.person_id` | `core_persons` | `core` | tidak |
| `pt_academic_leaves.student_id` | `mod_students` | `students` | ya |
| `pt_academic_leaves.period_id` | `edu_academic_periods` | `academic` | tidak |
| `pt_academic_leaves.decided_by` | `core_users` | `core` | tidak |
| `pt_academic_leaves.person_id` | `core_persons` | `core` | tidak |
| `pt_bap_logs.schedule_id` | `edu_schedules` | `academic` | tidak |
| `pt_class_offerings.period_id` | `edu_academic_periods` | `academic` | tidak |
| `pt_class_offerings.course_id` | `pt_courses` | `academic` | tidak |
| `pt_class_offerings.lecturer_employee_id` | `mod_employees` | `employees` | ya |
| `pt_class_offerings.person_id` | `core_persons` | `core` | tidak |
| `pt_concentrations.study_program_id` | `pt_study_programs` | `academic` | tidak |
| `pt_courses.study_program_id` | `pt_study_programs` | `academic` | tidak |
| `pt_courses.prerequisite_course_id` | `pt_courses` | `academic` | tidak |
| `pt_grades.krs_item_id` | `pt_krs_items` | `academic` | tidak |
| `pt_grades.student_id` | `mod_students` | `students` | ya |
| `pt_grades.course_id` | `pt_courses` | `academic` | tidak |
| `pt_grades.person_id` | `core_persons` | `core` | tidak |
| `pt_kkn_daily_logs.group_id` | `pt_kkn_groups` | `academic` | tidak |
| `pt_kkn_groups.batch_id` | `pt_kkn_batches` | `academic` | tidak |
| `pt_krs_entries.study_program_id` | `pt_study_programs` | `academic` | tidak |
| `pt_krs_entries.period_id` | `edu_academic_periods` | `academic` | tidak |
| `pt_krs_items.student_id` | `mod_students` | `students` | ya |
| `pt_krs_items.offering_id` | `pt_class_offerings` | `academic` | tidak |
| `pt_krs_items.person_id` | `core_persons` | `core` | tidak |
| `pt_krs_items.krs_id` | `pt_krs_entries` | `academic` | tidak |
| `pt_prior_courses.student_id` | `mod_students` | `students` | ya |
| `pt_prior_courses.course_id` | `pt_courses` | `academic` | tidak |
| `pt_student_semesters.student_id` | `mod_students` | `students` | ya |
| `pt_student_semesters.period_id` | `edu_academic_periods` | `academic` | tidak |
| `pt_student_semesters.person_id` | `core_persons` | `core` | tidak |
| `pt_study_programs.faculty_id` | `pt_faculties` | `academic` | tidak |
| `pt_theses.study_program_id` | `pt_study_programs` | `academic` | tidak |
| `pt_tracer_studies.student_id` | `mod_students` | `students` | ya |
| `pt_tracer_studies.person_id` | `core_persons` | `core` | tidak |
| `pt_yudisium_graduations.thesis_id` | `pt_theses` | `academic` | tidak |
| `pt_yudisium_graduations.ceremony_id` | `pt_ceremonies` | `academic` | tidak |
| `rpt_cards.period_id` | `edu_academic_periods` | `academic` | tidak |
| `rpt_cards.student_id` | `mod_students` | `students` | ya |
| `rpt_cards.template_id` | `rpt_templates` | `academic` | tidak |
| `rpt_cards.person_id` | `core_persons` | `core` | tidak |
| `rpt_cocurricular.student_id` | `mod_students` | `students` | ya |
| `rpt_cocurricular.period_id` | `edu_academic_periods` | `academic` | tidak |
| `rpt_cocurricular.person_id` | `core_persons` | `core` | tidak |
| `rpt_dispensations.card_id` | `rpt_cards` | `academic` | tidak |
| `rpt_extracurricular_grades.student_id` | `mod_students` | `students` | ya |
| `rpt_extracurricular_grades.period_id` | `edu_academic_periods` | `academic` | tidak |
| `rpt_extracurricular_grades.extracurricular_id` | `saf_extracurriculars` | `student_affairs` | ya |
| `rpt_extracurricular_grades.person_id` | `core_persons` | `core` | tidak |
| `rpt_report_periods.period_id` | `edu_academic_periods` | `academic` | tidak |
| `rpt_report_periods.study_group_id` | `edu_study_groups` | `academic` | tidak |
| `mod_students.study_group_id` (modul `students`) | `edu_study_groups` | `academic` | masuk |
| `mod_attendance.schedule_id` (modul `attendance`) | `edu_schedules` | `academic` | masuk |
| `lms_courses.study_group_id` (modul `elearning`) | `edu_study_groups` | `academic` | masuk |
| `cur_teaching_modules.schedule_id` (modul `teaching_modules`) | `edu_schedules` | `academic` | masuk |
| `cur_teaching_modules.study_group_id` (modul `teaching_modules`) | `edu_study_groups` | `academic` | masuk |
| `cbt_exam_sessions.study_group_id` (modul `cbt`) | `edu_study_groups` | `academic` | masuk |
| `ppdb_waves.academic_year_id` (modul `students`) | `edu_academic_years` | `academic` | masuk |
| `stu_transfers.to_group_id` (modul `students`) | `edu_study_groups` | `academic` | masuk |
| `bk_classical_services.study_group_id` (modul `counseling`) | `edu_study_groups` | `academic` | masuk |
| `saf_extracurricular_members.period_id` (modul `student_affairs`) | `edu_academic_periods` | `academic` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ACADEMIC_ASSIGNMENT_NOT_FOUND` | — | Penugasan mengajar tidak ditemukan pada ruang kerja ini. | GET /academic/teaching-assignments/{id}/members; GET /academic/teaching-assignments/{id}/roster; PUT /academic/teaching-assignments/{id}/members; PUT /academic/teaching-assignments/{id}/roster |
| `ACADEMIC_CLASS_REQUIRED` | FR-EDU-06 | Pilih kelas dan mapel yang Anda ajar. | DELETE /academic/grade-components/{id}; PATCH /academic/grade-components/{id}; POST /academic/grade-components; POST /academic/grade-components/{id}/scores; POST /academic/learning-objectives |
| `ACADEMIC_COMPONENT_DUPLICATE` | FR-EDU-06 | Penilaian dengan nama itu sudah ada untuk mapel dan kelas ini. | PATCH /academic/grade-components/{id}; POST /academic/grade-components |
| `ACADEMIC_COMPONENT_HAS_SCORES` | FR-EDU-06 | Penilaian yang sudah berisi nilai tidak dapat dihapus. | DELETE /academic/grade-components/{id} |
| `ACADEMIC_COMPONENT_NAME_INVALID` | FR-EDU-06 | Nama penilaian wajib diisi, maksimal 80 karakter. | POST /academic/grade-components |
| `ACADEMIC_COMPONENT_NOT_FOUND` | — | Penilaian tidak ditemukan pada ruang kerja ini. | DELETE /academic/grade-components/{id}; PATCH /academic/grade-components/{id}; POST /academic/grade-components; POST /academic/grade-components/{id}/scores |
| `ACADEMIC_CURRICULUM_DUPLICATE` | FR-EDU-04 | Nama kurikulum sudah ada pada ruang kerja ini. | POST /academic/curricula |
| `ACADEMIC_CURRICULUM_NAME_INVALID` | FR-EDU-04 | Nama kurikulum wajib diisi, maksimal 80 karakter. | POST /academic/curricula |
| `ACADEMIC_CURRICULUM_NOT_FOUND` | — | Kurikulum tidak ditemukan pada ruang kerja ini. | POST /academic/study-groups |
| `ACADEMIC_DATE_INVALID` | FR-EDU-04 | {field} harus berformat YYYY-MM-DD. | PATCH /academic/periods/{id}; POST /academic/periods |
| `ACADEMIC_FRAMEWORK_TYPE_INVALID` | FR-EDU-04 | framework_type tidak dikenal. | POST /academic/curricula |
| `ACADEMIC_GRADE_LEVEL_DUPLICATE` | FR-EDU-04 | Nama tingkat sudah ada pada ruang kerja ini. | POST /academic/grade-levels |
| `ACADEMIC_GRADE_LEVEL_INVALID` | FR-EDU-04 | Nama tingkat wajib diisi, maksimal 40 karakter. | POST /academic/grade-levels |
| `ACADEMIC_GRADE_LEVEL_NOT_FOUND` | — | Tingkat tidak ditemukan pada ruang kerja ini. | POST /academic/study-groups |
| `ACADEMIC_GRADE_RULE_INVALID` | FR-EDU-06 | — | PUT /academic/grade-rules |
| `ACADEMIC_GRADING_SCALE_INVALID` | FR-EDU-04 | grading_scale_config harus berupa objek JSON. | POST /academic/curricula |
| `ACADEMIC_GROUP_DUPLICATE` | FR-EDU-04 | Nama rombel sudah ada pada periode ini. | POST /academic/study-groups |
| `ACADEMIC_GROUP_LABEL_INVALID` | FR-EDU-05 | group_label maksimal 40 karakter. | POST /academic/teaching-assignments |
| `ACADEMIC_GROUP_MEMBER_CONFLICT` | FR-EDU-05 | — | POST /academic/teaching-assignments; PUT /academic/teaching-assignments/{id}/members; PUT /academic/teaching-assignments/{id}/roster |
| `ACADEMIC_GROUP_NAME_INVALID` | FR-EDU-04 | Nama rombel wajib diisi, maksimal 40 karakter. | POST /academic/study-groups |
| `ACADEMIC_GROUP_QUOTA_INVALID` | FR-EDU-04 | Kuota rombel harus antara 1 dan 200. | POST /academic/study-groups |
| `ACADEMIC_GROUP_TYPE_INVALID` | FR-EDU-04 | group_type harus PRIMARY_HOMEROOM atau ELECTIVE_MOVING_CLASS. | POST /academic/study-groups |
| `ACADEMIC_LAYOUT_INVALID` | FR-EDU-06 | layout harus berupa objek JSON. | POST /academic/report-templates |
| `ACADEMIC_LETTER_INVALID` | FR-EDU-06 | letter maksimal 4 karakter. | POST /academic/grade-components/{id}/scores |
| `ACADEMIC_MEMBERS_INVALID` | FR-EDU-04 | — | PATCH /academic/study-groups/{id}/members |
| `ACADEMIC_MEMBER_NOT_FOUND` | — | Siswa tidak terdaftar pada rombel ini. | DELETE /academic/study-groups/{id}/members/{student_id} |
| `ACADEMIC_OBJECTIVE_INVALID` | FR-EDU-06 | Rumusan tujuan pembelajaran wajib diisi, maksimal 2000 karakter. | POST /academic/learning-objectives |
| `ACADEMIC_OBJECTIVE_NOT_FOUND` | — | Tujuan pembelajaran tidak ditemukan pada ruang kerja ini. | DELETE /academic/learning-objectives/{id}; PATCH /academic/learning-objectives/{id} |
| `ACADEMIC_PERIOD_DUPLICATE` | FR-EDU-04 | Semester atau periode ini sudah ada: nama yang sama, atau semester yang sama pada tahun ajaran itu. | PATCH /academic/periods/{id}; POST /academic/periods |
| `ACADEMIC_PERIOD_NAME_INVALID` | FR-EDU-04 | Nama periode wajib diisi, maksimal 60 karakter. | PATCH /academic/periods/{id}; POST /academic/periods |
| `ACADEMIC_PERIOD_NOT_FOUND` | — | Periode akademik tidak ditemukan. | PATCH /academic/periods/{id}; POST /academic/periods/{id}/activate; POST /academic/promotions; POST /academic/study-groups |
| `ACADEMIC_PERIOD_OUTSIDE_YEAR` | FR-EDU-04 | Rentang semester harus berada di dalam rentang tahun ajaran. | PATCH /academic/periods/{id}; POST /academic/periods |
| `ACADEMIC_PERIOD_RANGE_INVALID` | FR-EDU-04 | Tanggal selesai harus setelah tanggal mulai. | PATCH /academic/periods/{id}; POST /academic/periods |
| `ACADEMIC_PROMOTION_APPLIED` | — | Proses ini sudah diterapkan dan tidak bisa diubah lagi. | POST /academic/promotions/{id}/apply; POST /academic/promotions/{id}/decide; POST /academic/promotions/{id}/fill |
| `ACADEMIC_PROMOTION_NOT_FOUND` | — | Proses kenaikan tidak ditemukan. | POST /academic/promotions/{id}/apply; POST /academic/promotions/{id}/decide; POST /academic/promotions/{id}/fill |
| `ACADEMIC_PROMOTION_NO_CLASS` | — | Tidak ada rombel induk untuk proses ini pada semester asal. Periksa semester asal dan tingkat kelasnya. | POST /academic/promotions/{id}/fill |
| `ACADEMIC_REFERENCE_NOT_FOUND` | — | {field} tidak ditemukan pada ruang kerja ini. | POST /academic/teaching-assignments |
| `ACADEMIC_ROSTER_CLASH` | FR-EDU-05 | Pembagian ini membuat jadwal bentrok. Kelompok tanpa siswa dianggap satu kelas penuh, jadi isi semua kelompok yang jamnya bersamaan. | PUT /academic/teaching-assignments/{id}/roster |
| `ACADEMIC_ROSTER_INVALID` | FR-EDU-05 | — | PUT /academic/teaching-assignments/{id}/roster |
| `ACADEMIC_SCORE_INVALID` | FR-EDU-06 | score harus 0-100. | POST /academic/grade-components/{id}/scores |
| `ACADEMIC_SEMESTER_INVALID` | FR-EDU-04 | Semester harus Ganjil atau Genap. | PATCH /academic/periods/{id}; POST /academic/periods |
| `ACADEMIC_SPECIALIZATION_DUPLICATE` | FR-EDU-04 | Kode peminatan sudah ada pada ruang kerja ini. | POST /academic/specializations |
| `ACADEMIC_SPECIALIZATION_INVALID` | FR-EDU-04 | Kode peminatan wajib huruf/angka/-/_ maksimal 20 karakter. | POST /academic/specializations |
| `ACADEMIC_SPECIALIZATION_NOT_FOUND` | — | Peminatan tidak ditemukan pada ruang kerja ini. | POST /academic/study-groups |
| `ACADEMIC_STUDENT_NOT_FOUND` | — | Siswa tidak ditemukan pada ruang kerja ini. | POST /academic/grade-components/{id}/scores |
| `ACADEMIC_STUDENT_NOT_IN_GROUP` | FR-EDU-05 | Siswa harus terdaftar sebagai anggota rombel terkait. | POST /academic/teaching-assignments; PUT /academic/teaching-assignments/{id}/members; PUT /academic/teaching-assignments/{id}/roster |
| `ACADEMIC_TEMPLATE_DUPLICATE` | FR-EDU-06 | Nama template rapor sudah ada pada ruang kerja ini. | POST /academic/report-templates |
| `ACADEMIC_TEMPLATE_NAME_INVALID` | FR-EDU-06 | Nama template wajib diisi, maksimal 80 karakter. | POST /academic/report-templates |
| `ACADEMIC_WEEKLY_HOURS_INVALID` | FR-EDU-05 | weekly_hours tidak boleh negatif. | POST /academic/teaching-assignments |
| `ACADEMIC_YEAR_DUPLICATE` | — | Tahun ajaran dengan nama itu sudah ada. | POST /academic/years |
| `ACADEMIC_YEAR_NAME_INVALID` | — | Nama tahun ajaran wajib diisi, maksimal 40 karakter. | POST /academic/years |
| `ACADEMIC_YEAR_NOT_FOUND` | FR-EDU-04 | Tahun ajaran tidak ditemukan pada ruang kerja ini. | PATCH /academic/periods/{id}; POST /academic/periods; POST /academic/years/{id}/activate |
| `ACADEMIC_YEAR_REQUIRED` | FR-EDU-04 | Pilih tahun ajaran lebih dulu untuk semester ini. | PATCH /academic/periods/{id}; POST /academic/periods |
| `FOUNDATION_SCOPE_REQUIRED` | — | Pembagian mata pelajaran ke lembaga diatur dari ruang kerja Yayasan. | GET /academic/subjects/distribution; PUT /academic/subjects/{id}/institutions |
| `INSTITUTION_OUTSIDE_FOUNDATION` | — | Pilihan memuat lembaga di luar Yayasan ini. | POST /academic/subject-catalog/adopt; PUT /academic/subjects/{id}/institutions |
| `INVALID_CREDITS` | — | SKS harus antara 1 sampai 12. | POST /higher_ed/courses |
| `INVALID_DATE_RANGE` | — | Tanggal selesai harus setelah tanggal mulai. | POST /academic/years |
| `NOT_SUBJECT_TEACHER` | FR-EDU-06 | Penilaian diisi oleh guru yang ditugaskan mengajar mapel dan kelas ini. | DELETE /academic/learning-objectives/{id}; PATCH /academic/learning-objectives/{id} |
| `PT_ACTIVITY_INVALID` | FR-EDU-01 | Aktivitas MBKM/RPL wajib diisi, maksimal 200 karakter. | POST /higher_ed/kkn/logs; POST /higher_ed/mbkm |
| `PT_BAP_DUPLICATE` | FR-EDU-01 | BAP untuk jadwal dan tanggal itu sudah ada. | POST /higher_ed/bap |
| `PT_CAPACITY_INVALID` | — | Kapasitas kelas paling sedikit 1 kursi. | POST /higher_ed/class-offerings |
| `PT_CLASS_SCHEDULE_CLASH` | FR-EDU-01 | — | POST /higher_ed/class-offerings |
| `PT_CODE_INVALID` | FR-EDU-01 | Kode fakultas wajib diisi, maksimal 20 karakter. | POST /higher_ed/faculties; POST /higher_ed/study-programs |
| `PT_CONCENTRATION_DUPLICATE` | FR-EDU-01 | Peminatan itu sudah ada pada prodi ini. | POST /higher_ed/concentrations |
| `PT_EVIDENCE_REQUIRED` | FR-EDU-01 | Bukti konversi wajib diunggah sebelum APPROVED. | POST /higher_ed/mbkm/{id}/status |
| `PT_FACULTY_DUPLICATE` | FR-EDU-01 | Kode fakultas sudah ada pada ruang kerja ini. | POST /higher_ed/faculties |
| `PT_GROUP_DUPLICATE` | FR-EDU-01 | Posko desa itu sudah ada pada batch ini. | POST /higher_ed/kkn/groups |
| `PT_KKN_LOG_DUPLICATE` | FR-EDU-01 | Log posko untuk tanggal itu sudah ada. | POST /higher_ed/kkn/logs |
| `PT_LEAVE_DECIDED` | — | Pengajuan ini memang masih menunggu keputusan. | POST /higher_ed/academic-leaves/{id}/decide |
| `PT_LEAVE_DUPLICATE` | — | Mahasiswa ini sudah punya pengajuan cuti pada semester tersebut. | POST /higher_ed/academic-leaves/{id}/decide |
| `PT_MBKM_NOT_FOUND` | — | Konversi MBKM tidak ditemukan pada ruang kerja ini. | POST /higher_ed/mbkm/{id}/status |
| `PT_NAME_INVALID` | FR-EDU-01 | Nama fakultas wajib diisi, maksimal 160 karakter. | POST /higher_ed/concentrations; POST /higher_ed/faculties; POST /higher_ed/kkn/batches; POST /higher_ed/study-programs |
| `PT_PROGRAM_DUPLICATE` | FR-EDU-01 | Kode prodi sudah ada pada ruang kerja ini. | POST /higher_ed/study-programs |
| `PT_RANGE_INVALID` | FR-EDU-01 | ends_on harus setelah starts_on. | POST /higher_ed/kkn/batches |
| `PT_SKS_INVALID` | FR-EDU-01 | SKS konversi harus 1-30. | POST /higher_ed/mbkm |
| `PT_TOPIC_INVALID` | FR-EDU-01 | Topik perkuliahan wajib diisi, maksimal 300 karakter. | POST /higher_ed/bap |
| `PT_VILLAGE_INVALID` | FR-EDU-01 | Desa posko wajib diisi, maksimal 160 karakter. | POST /higher_ed/kkn/groups |
| `SUBJECT_CATALOG_KEY_UNKNOWN` | — | Mapel {key} tidak ada di katalog. | POST /academic/subject-catalog/adopt |
| `SUBJECT_CATALOG_MANAGED_BY_FOUNDATION` | — | Mapel dari katalog dipilih Yayasan. Lembaga tetap dapat menambah mapelnya sendiri di daftar Mata pelajaran. | POST /academic/subject-catalog/adopt |
| `SUBJECT_CHOICE_INVALID` | — | — | POST /academic/subjects |
| `SUBJECT_CODE_TAKEN` | — | Kode {code} sudah dipakai mata pelajaran lain. | POST /academic/subjects |
| `SUBJECT_FIELD_TOO_LONG` | — | {label} paling banyak {max} karakter. | PATCH /academic/grade-components/{id}; PATCH /academic/learning-objectives/{id}; POST /academic/calendar-events; POST /academic/grade-components; POST /academic/learning-objectives; POST /academic/promotions; POST /academic/subjects |
| `SUBJECT_INSTITUTIONS_EMPTY` | — | Pilih minimal satu lembaga yang akan menampilkan mapel ini. | POST /academic/subject-catalog/adopt |
| `SUBJECT_IN_USE` | — | Mapel ini sudah dipakai di penugasan atau jadwal {}. Lembaga itu tidak dapat dilepas. | PUT /academic/subjects/{id}/institutions |
| `SUBJECT_NOT_FOUND` | — | Mata pelajaran tidak ditemukan. | PUT /academic/subjects/{id}/institutions |
| `SUBJECT_PHASE_INVALID` | — | Fase diisi huruf A sampai F, pisahkan dengan koma. Contoh: E,F. | POST /academic/subjects |
| `SUBJECT_SELECTION_EMPTY` | — | Pilih minimal satu mata pelajaran. | POST /academic/subject-catalog/adopt |
| `TIMETABLE_VIEW_ONLY` | FR-EDU-05 | Peran Anda hanya dapat melihat jadwal. Perubahan dilakukan admin lembaga, kepala, atau tata usaha. | PUT /academic/teaching-assignments/{id}/roster |

### A.8 Konfigurasi UI web generik

Judul: **SIAKAD** — layar `/academic/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `pengaturan` | Pengaturan akademik | `edu_academic_years` | ya |
| `tahun-ajaran` | Tahun ajaran | `edu_academic_years` | ya |
| `periode` | Semester & periode | `edu_academic_periods` | ya |
| `katalog-mapel` | Katalog mapel | `edu_subjects` | ya |
| `mapel` | Mata pelajaran | `edu_subjects` | ya |
| `penugasan` | Penugasan mengajar | `edu_teaching_assignments` | ya |
| `anggota-penugasan` | Siswa kelompok penugasan | `edu_teaching_group_members` | tidak (tab anak/tautan) |
| `beban-mengajar` | Beban mengajar | `edu_teaching_assignments` | ya |
| `jam-pelajaran` | Jam pelajaran | `edu_time_slots` | ya |
| `ruang` | Ruang | `edu_rooms` | ya |
| `kalender` | Kalender akademik | `edu_calendar_events` | ya |
| `agenda` | Daftar agenda | `edu_calendar_events` | tidak (tab anak/tautan) |
| `kebijakan-penilaian` | Bobot & KKTP penilaian | `grd_assessment_rules` | ya |
| `rombel` | Rombel | `edu_study_groups` | ya |
| `anggota-rombel` | Anggota rombel | `edu_study_group_memberships` | tidak (tab anak/tautan) |
| `tingkat` | Tingkat | `edu_grade_levels` | ya |
| `peminatan` | Peminatan | `edu_specializations` | ya |
| `kurikulum` | Kurikulum | `cur_curricula` | ya |
| `tujuan-pembelajaran` | Tujuan pembelajaran (TP) | `grd_learning_objectives` | ya |
| `jadwal-pekanan` | Jadwal pekanan | `edu_schedules` | ya |
| `jadwal` | Daftar jadwal | `edu_schedules` | ya |
| `pengganti` | Guru pengganti | `edu_schedule_substitutions` | ya |
| `penilaian` | Penilaian per mapel | `grd_components` | ya |
| `buku-nilai` | Buku nilai | `grd_scores` | ya |
| `komponen` | Asesmen & komponen | `grd_components` | ya |
| `nilai` | Daftar nilai | `grd_scores` | ya |
| `remedial` | Log remedial | `grd_remedial_logs` | ya |
| `kokurikuler` | Kokurikuler | `rpt_cocurricular` | ya |
| `academic/cocurricular` | Isi kokurikuler | `` | ya |
| `nilai-ekskul` | Nilai ekstrakurikuler | `rpt_extracurricular_grades` | ya |
| `academic/extracurricular` | Isi nilai ekskul | `` | ya |
| `periode-rapor` | Periode rapor | `rpt_report_periods` | tidak (tab anak/tautan) |
| `rapor` | Rapor | `rpt_cards` | ya |
| `academic/publish-report-cards` | Terbitkan per kelas | `` | ya |
| `templat-rapor` | Templat rapor | `rpt_templates` | ya |
| `dispensasi` | Dispensasi rapor | `rpt_dispensations` | tidak (tab anak/tautan) |
| `kenaikan` | Kenaikan kelas & kelulusan | `edu_promotion_batches` | ya |
| `keputusan-kenaikan` | Keputusan per peserta didik | `edu_promotion_items` | tidak (tab anak/tautan) |
| `kitab` | Daftar kitab | `pst_kitabs` | ya |
| `progres-kitab` | Progres kitab & sorogan | `pst_kitab_progress` | ya |
| `fakultas` | Fakultas | `pt_faculties` | ya |
| `prodi` | Program studi | `pt_study_programs` | ya |
| `konsentrasi` | Konsentrasi | `pt_concentrations` | tidak (tab anak/tautan) |
| `mata-kuliah` | Mata kuliah | `pt_courses` | ya |
| `kelas-kuliah` | Kelas kuliah | `pt_class_offerings` | ya |
| `krs` | KRS & perwalian | `pt_krs_entries` | ya |
| `krs-item` | Item KRS | `pt_krs_items` | tidak (tab anak/tautan) |
| `nilai-mk` | Nilai mata kuliah | `pt_grades` | ya |
| `mk-lulus` | Mata kuliah yang sudah lulus | `pt_prior_courses` | ya |
| `khs` | KHS & transkrip | `pt_student_semesters` | ya |
| `status-semester` | Status & IPK mahasiswa | `pt_student_semesters` | ya |
| `cuti-akademik` | Cuti akademik | `pt_academic_leaves` | ya |
| `tugas-akhir` | Tugas akhir | `pt_theses` | ya |
| `yudisium` | Yudisium | `pt_yudisium_graduations` | ya |
| `wisuda` | Wisuda | `pt_ceremonies` | ya |
| `tracer-study` | Tracer study | `pt_tracer_studies` | ya |
| `mbkm` | Konversi MBKM/RPL | `pt_mbkm_rpl_conversions` | ya |
| `kkn` | KKN | `pt_kkn_batches` | ya |
| `kkn-kelompok` | Kelompok KKN | `pt_kkn_groups` | ya |
| `kkn-log` | Log KKN | `pt_kkn_daily_logs` | tidak (tab anak/tautan) |
| `bap` | Berita acara perkuliahan | `pt_bap_logs` | ya |

<!-- AUTO:END -->
