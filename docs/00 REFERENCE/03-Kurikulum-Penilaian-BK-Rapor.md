# Kurikulum, Penilaian, BK, dan Rapor

Dokumen ini adalah rujukan kebutuhan pemilik untuk alur akademik: kurikulum, kelompok belajar, penilaian, bimbingan
konseling (BK), rapor, dan CBT. Setiap bagian menyatakan:
- **Kondisi kode [AKTUAL]**: tabel, rute, dan modul yang ada di kode dan migrasi (diverifikasi 2026-12-19).
- **Celah [TARGET]**: yang belum ada, dengan tugas F-ID yang menutupnya.

Sumber kebenaran tetap kode (lihat AGENTS.md §4). Bila dokumen ini bertentangan dengan kode, kode yang berlaku.

---

## 1. Kelompok Belajar, Peminatan, dan Kurikulum

### 1.1 Kondisi kode [AKTUAL]
- **Tingkat** di `edu_grade_levels`.
- **Kelompok belajar / rombel** di `edu_study_groups`, dengan keanggotaan di `edu_study_group_memberships`.
- **Peminatan / jurusan / program** di `edu_specializations`.
- **Mata pelajaran** di `edu_subjects`; penugasan guru di `edu_teaching_assignments`.
- **Jadwal** di `edu_schedules`, slot waktu di `edu_time_slots`, ruang di `edu_rooms`, dan pengganti di
  `edu_schedule_substitutions` (rekomendasi otomatis belum ada, lihat §5.3).
- **Kurikulum** di `cur_curricula`; perangkat ajar di `cur_teaching_modules`.
- **Kenaikan kelas** dengan batch dan item: `edu_promotion_batches`, `edu_promotion_items`.
- **Kalender akademik**: `edu_academic_years`, `edu_academic_periods`, `edu_calendar_events`.

Pemisahan rombel induk dan peran "Wali Kelas" memakai nilai `PRIMARY_HOMEROOM` di kode; kelas pilihan lintas rombel
memakai `ELECTIVE_MOVING_CLASS` (satu referensi di migrasi, belum ada alur penuh).

### 1.2 Celah
- **Beberapa kurikulum dalam satu lembaga** (mis. Kurikulum Merdeka untuk kelas 7–8 dan K13 untuk kelas 9): kurikulum
  belum diikat per kelompok belajar. Target F4.02 (kurikulum per kelompok belajar).
- **Pohon kompetensi universal** (`cur_competency_nodes`, fase → elemen → CP → TP, atau preset K13, pesantren, CEFR,
  SKKNI, dan OBE): tidak ada di kode. Hanya `cur_curricula` dan `cur_teaching_modules`. Target F4.02.
- **Preset kurikulum** (Merdeka + P5, PAUD, K13, pesantren, non-formal, PT, kustom): tidak ada di kode. Target F4.02.
- **Kelas pilihan lintas rombel tanpa bentrok jadwal**: belum ada validasi lintas rombel. Target F4.02.

---

## 2. Penilaian

### 2.1 Kondisi kode [AKTUAL]
- **Komponen nilai** di `grd_components` dengan bobot.
- **Skor** di `grd_scores` (rute `/grade-components/{id}/scores`).
- **Capaian pembelajaran** di `grd_learning_objectives`.
- **Remedial** dicatat di `grd_remedial_logs`.
- **Nilai** di `/grades`; **asesmen** di `/assessments` (tabel `crs_assessments`).
- **Tugas dan pengumpulan** di modul `elearning`: rute `/submissions/{id}/grade`.

### 2.2 Celah
- **Buku nilai terhubung otomatis ke CBT atau e-learning** (skor masuk tanpa input ulang): tidak ada sinkronisasi
  otomatis yang terverifikasi di kode. Target F4.03.
- **Remedial otomatis di e-learning** untuk peserta di bawah KKM, dengan kebijakan nilai akhir (tertinggi, dibatasi
  KKM, atau rata-rata): belum ada. Log remedial ada; kebijakan nilai belum. Target F4.03.
- **Deskripsi capaian otomatis** dari TP dengan nilai tertinggi dan yang perlu bimbingan: belum ada. Target F4.03.
- **Bobot per mata pelajaran yang fleksibel** (formatif, sumatif, UTS, UAS, presensi, tugas): komponen sudah dapat
  dikonfigurasi di `grd_components`; pemetaan ke skema per mapel belum diverifikasi. Target F4.03.

---

## 3. Bimbingan Konseling (BK)

### 3.1 Kondisi kode [AKTUAL]
Modul `counseling` memiliki tabel:
- `bk_requests` (permintaan layanan), `bk_sessions` (sesi konseling), `bk_programs`, `bk_classical_services`.
- `bk_cases` dan `bk_case_access` (akses kasus terbatas).
- `bk_referrals` (rujukan), `bk_anecdotal_notes` (catatan anekdot).
- `bk_home_visits` (kunjungan rumah) dan `bk_parent_summons` (panggilan orang tua).
- `bk_behavior_contracts` (kontrak perilaku) dan `bk_interest_assessments` (asesmen minat).

Akses kasus dibatasi lewat `bk_case_access`, bukan dibagi ke semua staf. Pembatasan ini perlu dijaga karena data BK
bersifat sensitif (F1.06).

### 3.2 Celah
- **Peringatan dini otomatis** (mis. alpa tiga hari dalam sebulan, penurunan nilai tajam, atau melewati batas poin):
  tidak ada pemicu di kode. Target F4.04.
- **Surat peringatan SP1–SP3 bertanda tangan elektronik** dan panggilan orang tua ber-QR: panggilan ada di
  `bk_parent_summons`; tanda tangan lewat `sign` belum diverifikasi. Target F4.08 (sign) dan F4.04.
- **Ringkasan BK yang dibagikan ke wali** lewat portal: belum ada tanda "Bagikan ke Orang Tua". Target F5.03.
- **Pemetaan minat dan rencana studi lanjut** lulusan: `bk_interest_assessments` ada; rencana studi lanjut belum
  diverifikasi. Target F4.04.

---

## 4. Rapor

### 4.1 Kondisi kode [AKTUAL]
- **Periode rapor** di `rpt_report_periods` (rute `/report-periods`, `/report-periods/{id}`).
- **Kartu rapor** di `rpt_cards`.
- **Templat** di `rpt_templates` (rute `/report-templates`).
- **Ekstrakurikuler dan kokurikuler** di `rpt_extracurricular_grades` dan `rpt_cocurricular`.
- **Dispensasi akses rapor** di `rpt_dispensations` (rute `/report-cards/{id}/dispensations`).
- **PDF rapor** lewat `/report-periods/{id}/pdf`.

### 4.2 Celah
- **Beberapa rapor dalam satu periode** (akademik, P5RA, dan kepesantrenan sekaligus): satu `rpt_cards` per periode
  belum terverifikasi sebagai banyak rapor per peserta. Target F4.03.
- **Editor templat (kop surat, logo, urutan tabel, blok tanda tangan)**: templat ada; editor visual belum
  diverifikasi. Target F4.03.
- **Pengesahan digital dengan hash SHA-256 dan QR verifikasi**: belum terverifikasi di modul `sign`. Target F4.08.
- **Syarat rilis rapor oleh administrasi atau keuangan** (cek tunggakan `invoicing`, pengembalian buku
  `library`): dispensasi ada; pemeriksaan otomatis terhadap tunggakan dan perpustakaan belum. Target F4.03.

---

## 5. Modul Ajar, CBT, dan Fitur Pelengkap

### 5.1 Modul ajar dan LMS
- **Perangkat ajar** di `cur_teaching_modules`.
- **Publikasi ke ruang kelas daring** (struktur bab, materi, tugas otomatis dari perangkat ajar): belum ada. Target F4.03.
- **Pembuatan draf dengan AI** (BYOK): tidak ada di kode. Di luar F0–F7 (lihat tugas F3 bila ada keputusan).

### 5.2 CBT
Tabel yang ada: `cbt_exams`, `cbt_exam_sessions`, `cbt_questions`, `cbt_question_banks`, `cbt_student_attempts`,
`cbt_attempt_answers`, `cbt_anti_cheat_events`, `cbt_proctor_reports`. Rute proctor report ada di
`/sessions/{id}/proctor-report`.
- **Bank soal lintas unit Yayasan dan pengacakan**: bank soal ada; pembagian lintas unit belum diverifikasi.
- **Mode LAN luring untuk ujian tanpa internet**: tidak ada di kode. Target F4.03 atau tugas baru (belum dijadwalkan).
- **Berita acara ujian dan analisis butir soal**: laporan proctor ada; analisis butir belum diverifikasi.

### 5.3 Jadwal dan guru pengganti
- **Rekomendasi guru pengganti** (jam kosong, mapel serumpun, bentrok ditolak berdasarkan `person_id`): tabel
  pengganti ada; rekomendasi otomatis belum. Target F4.02.
- **Honor pengganti di `payroll`**: belum diverifikasi. Target F4.06.

### 5.4 Absensi wajah
- **Pengenalan wajah per jam pelajaran** (ONNX dan `pgvector`, foto kelas, liveness): tidak ada di kode. Tidak
  ada di F0–F7. Dicatat sebagai rencana; keputusan lanjut atau tidak diperlukan dari pemilik.

### 5.5 Kesiswaan, industri, perpustakaan, dan aset
- **Kesiswaan**: poin pelanggaran dan prestasi, ekstrakurikuler, dan organisasi (`saf_extracurriculars`, modul
  `student_affairs`). Pemilihan OSIS dengan e-voting ada di modul `evote` (lihat katalog modul).
- **Industri (PKL, magang, DU/DI)**: modul `industry` dengan `ind_bkk_jobs` (BKK). Jurnal harian PKL dengan GPS:
  belum diverifikasi.
- **Perpustakaan**: modul `library`; sirkulasi dan syarat bebas pustaka ke rapor belum terhubung (lihat §4.2).
- **Aset dan ruang**: modul `assets`; peminjaman anti-bentrok belum diverifikasi.
- **Karya tulis, skripsi, dan sidang**: sebagian di `pt_*` (modul `higher-ed`); alur bimbingan digital belum
  diverifikasi.

---

## 6. Tugas Penutup

| Celah | Tugas |
|---|---|
| Kurikulum per kelompok belajar, pohon kompetensi, preset | F4.02 |
| Buku nilai otomatis, remedial, deskripsi capaian, bobot per mapel | F4.03 |
| Rapor ganda, editor templat, syarat rilis | F4.03 |
| Pengesahan digital rapor dan SP | F4.08 |
| Peringatan dini BK, rencana studi lanjut, minat | F4.04 |
| Ringkasan BK ke wali | F5.03 |
| Honor guru pengganti | F4.06 |
| Akses kasus BK dan data sensitif | F1.06 |
| Absensi wajah, CBT LAN luring, AI penyusun perangkat ajar | Belum dijadwalkan (keputusan pemilik) |
