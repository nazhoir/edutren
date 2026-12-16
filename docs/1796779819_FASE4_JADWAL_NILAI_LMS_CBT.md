# FASE 4 — JADWAL, PENILAIAN, RAPOR, LMS, MODUL AJAR, DAN CBT

## 1. Informasi Task

- Task ID: 1796779819
- Nama Task: Fase 4 — Jadwal Anti-Bentrok, Komponen Nilai + Remedial, Rapor & Dispensasi, LMS Kelas Harian, Modul Ajar, serta CBT (Online + LAN Sync)
- Tanggal Dibuat: 2026-12-09T01:30:19+07:00
- Terakhir Dikerjakan: 2026-12-09T01:30:19+07:00
- Status: COMPLETED
- Prioritas: HIGH

## 2. Deskripsi Permasalahan

### Kondisi Saat Ini
Fase 4 sudah punya struktur inti akademik, rombel, keanggotaan, dan kurikulum (task 1796752404 dan 1796753592). Belum ada jadwal pelajaran, komponen penilaian, rapor, ruang kelas digital, modul ajar, maupun ujian berbasis komputer. Modul `elearning`, `teaching_modules`, dan `cbt` masih terdaftar di `edutren-shared/src/modules.rs` tetapi belum punya crate, migrasi, maupun endpoint.

### Permasalahan
Tanpa jadwal, bentrok guru/rombel tidak terdeteksi dan guru pengganti tidak tercatat. Tanpa komponen nilai dan log remedial, nilai rapor tidak bisa dihitung ulang secara auditabel. Tanpa LMS dan modul ajar, guru tidak punya jalur dari modul yang disetujui ke materi kelas. Tanpa CBT, ujian serentak dan ujian lab tanpa jaringan tidak bisa dilayani.

### Penyebab
Pekerjaan Fase 4 sengaja dipecah per increment; ketiga modul ini ditunda pada task kurikulum dan dicatat sebagai sisa pekerjaan.

### Dampak
Sekolah tidak bisa menjalankan operasi harian (jadwal, nilai, rapor) maupun ujian, sehingga modul Fase 4 lain (kesiswaan, industri, perpustakaan, boarding) tidak punya data acuan nilai/kehadiran ujian.

### Hasil Analisis
- `docs/01 Task.md:29-39` — lingkup Fase 4 mencakup FR-EDU-05 (jadwal), FR-EDU-06 (penilaian/rapor), FR-EDU-07 (LMS + modul ajar), FR-EDU-08 (CBT).
- `docs/04-architecture/database-design.md` — nama tabel resmi: `edu_schedules`, `edu_schedule_substitutions`, `grd_components`, `grd_scores`, `rpt_templates`, `rpt_cards`, `lms_*`, `cur_teaching_modules`, `cbt_*`.
- `backend/crates/edutren-core/src/db.rs` — `begin_tenant_tx` dipakai untuk semua penulisan multi-tabel.
- Index parsial + `EXCLUDE USING gist` adalah pola invarian kondisional yang sudah dipakai di Fase 0–3.

## 3. Fitur atau Target Pekerjaan

### Tujuan
Menutup seluruh alur akademik harian sampai ujian: jadwal bebas bentrok, nilai per komponen dengan jejak remedial, rapor dengan dispensasi, kelas digital, publikasi modul ajar, dan CBT dengan sesi per rombel.

### Fitur yang Akan Dibuat atau Diperbaiki
- Migrasi `20261209000030_fase4_academic_teaching.sql`: `edu_schedules` (+ dua constraint `EXCLUDE`), `edu_schedule_substitutions`, `grd_components`, `grd_scores`, `grd_remedial_logs`, `rpt_templates`, `rpt_cards`, `rpt_dispensations`, RLS.
- Migrasi `20261209000040_fase4_elearning.sql`: `lms_courses`, `lms_enrollments`, `lms_class_announcements`, `lms_lessons`, `lms_assignments`, `lms_quizzes`, RLS.
- Migrasi `20261209000050_fase4_teaching_modules.sql`: `cur_teaching_modules`, RLS.
- Migrasi `20261209000060_fase4_cbt.sql`: `cbt_question_banks`, `cbt_questions`, `cbt_exams`, `cbt_exam_sessions`, `cbt_student_attempts`, `cbt_anti_cheat_events`, `cbt_proctor_reports`, RLS.
- Crate `mod-elearning` (`/elearning/*`), `mod-teaching-modules` (`/teaching_modules/*`), `mod-cbt` (`/cbt/*`), plus endpoint baru pada `mod-academic` (`/academic/schedules`, `/academic/grade-components`, `/academic/report-templates`, `/academic/report-cards`).
- Registrasi `module_guard` untuk `ModuleCode::Elearning`, `TeachingModules`, `Cbt` di `edutren-server/src/main.rs`.

### Perilaku yang Diharapkan
- Jadwal menolak bentrok guru dan bentrok rombel pada jam yang sama (409 dari aplikasi, `EXCLUDE` sebagai lapis kedua); jam bersambung (`08:00` mulai setelah `07:00-08:00`) tetap boleh.
- Jam pelajaran diterima `HH:MM` dan ditolak 422 bila di luar `00:00-23:59` atau `ends_at <= starts_at`; periode jadwal harus sama dengan periode rombel.
- Guru pengganti unik per jadwal+tanggal (409).
- Nilai disimpan per komponen+siswa (upsert); perubahan nilai otomatis menulis `grd_remedial_logs`; nilai di luar 0–100 ditolak 422.
- Template rapor memakai 6 format resmi; rapor unik per periode+siswa+template; dispensasi unik per rapor.
- Modul ajar mengikuti alur `DRAFT → SUBMITTED → APPROVED → PUBLISHED`; publikasi menyalin isi ke `lms_lessons` dan hanya boleh sekali.
- CBT: sesi hanya menerima percobaan saat status `OPEN`; siswa harus anggota rombel sesi; satu percobaan per siswa per sesi; berita acara unik per sesi.

### Scope Pekerjaan
Termasuk: empat migrasi di atas, tiga crate modul baru, perluasan `mod-academic`, unit test, smoke test HTTP.
Tidak termasuk (dicatat di §5): sidecar `services/cbt-lan-node`, `face-recognition`, pohon kompetensi, dan modul Fase 4 lain.

### Acceptance Criteria
- [x] Empat migrasi diterapkan dan tercatat `success = t` di `_sqlx_migrations`.
- [x] Semua tabel baru ber-RLS (`relrowsecurity = t`).
- [x] Endpoint jadwal, nilai, rapor, LMS, modul ajar, dan CBT berjalan dengan `module_guard` modul masing-masing.
- [x] Invarian bentrok jadwal, duplikat, dan transisi status punya unit test.
- [x] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` lulus.
- [x] Smoke test HTTP nyata diperluas menjadi 160 assertion, 0 gagal.
- [x] Dokumentasi diperbarui.

## 4. Solusi dan Rencana Pengerjaan

### Solusi
Tiga crate tipis mengikuti pola `mod-students` (router tipis, DTO `serde` snake_case, SQL runtime dengan filter `scope_type`/`scope_id` eksplisit). Jadwal, nilai, dan rapor tetap di `mod-academic` karena satu domain dengan rombel dan kurikulum.

### Pendekatan Teknis
- Anti-bentrok jadwal memakai `int4range(starts_minute, ends_minute)` + `EXCLUDE USING gist` (`btree_gist` sudah terpasang) sehingga bentrok jam bersinggungan pun tertangkap oleh database, bukan hanya oleh kode.
- Jam disimpan sebagai menit (`SMALLINT`) agar range bisa diindeks; DTO mengembalikan `HH:MM` lewat `lpad` supaya klien tidak perlu tahu representasi internal.
- Duplikat dideteksi `ON CONFLICT ... DO NOTHING` + `rows_affected() == 0` → 409, tanpa query cek terpisah (menghindari balapan).
- Remedial: sebelum upsert, nilai lama dibaca `FOR UPDATE`; bila berubah, satu baris `grd_remedial_logs` ditulis dalam transaksi yang sama.
- Publikasi modul ajar memakai transaksi tenant: kunci baris `APPROVED` `FOR UPDATE`, validasi mapel course sama dengan mapel modul, baru menyalin ke `lms_lessons` dan menandai `PUBLISHED` (idempoten ditolak 409 pada percobaan kedua).
- CBT memakai `status` sesi sebagai gerbang; percobaan siswa divalidasi ke `edu_study_group_memberships` agar siswa lintas rombel tidak bisa ikut.

### File atau Modul yang Terdampak
| File | Perubahan |
|---|---|
| `backend/migrations/20261209000030_fase4_academic_teaching.sql` | Jadwal, substitusi, komponen nilai, skor, log remedial, rapor, dispensasi, RLS |
| `backend/migrations/20261209000040_fase4_elearning.sql` | Enam tabel `lms_*`, RLS |
| `backend/migrations/20261209000050_fase4_teaching_modules.sql` | `cur_teaching_modules`, RLS |
| `backend/migrations/20261209000060_fase4_cbt.sql` | Tujuh tabel `cbt_*`, RLS |
| `backend/crates/modules/mod-academic/src/lib.rs` | DTO, `parse_minutes`, `scoped_exists`, handler jadwal/nilai/rapor, 2 unit test |
| `backend/crates/modules/mod-elearning/src/lib.rs` | Handler course, enroll, pengumuman, materi, tugas, kuis |
| `backend/crates/modules/mod-teaching-modules/src/lib.rs` | Handler modul ajar + transisi status + publikasi |
| `backend/crates/modules/mod-cbt/src/lib.rs` | Handler bank soal, ujian, sesi, percobaan, anti-curang, berita acara |
| `backend/Cargo.toml`, `bins/edutren-server/{Cargo.toml,src/main.rs}` | Tiga member workspace baru + nesting router |
| `DESIGN.md`, `GLOSARIUM.md`, `docs/README.md`, task sebelumnya | dokumentasi |

### Tahapan Implementasi
- [x] Tulis empat migrasi dan jalankan (`APP_MODE=migrate`).
- [x] Implementasi handler `mod-academic`, `mod-elearning`, `mod-teaching-modules`, `mod-cbt`.
- [x] Unit test parsing jam, normalisasi nilai, dan validasi timestamp.
- [x] Jalankan fmt, clippy, test workspace.
- [x] Perluas smoke test HTTP dan jalankan ulang end-to-end.
- [x] Perbarui dokumentasi.

### Risiko dan Dependensi
- Risiko: `EXCLUDE` jadwal hanya aktif bila `btree_gist` tersedia; migrasi gagal bila extension belum ada (sudah diverifikasi tersedia di Postgres dev).
- Risiko: `grd_scores.score` bertipe `NUMERIC`; sqlx dibaca `score::float8` dan ditulis sebagai string `$n::numeric` karena fitur Decimal tidak diaktifkan.
- Dependensi: `20261209000010` (rombel), `20261209000020` (kurikulum), `20261209000030` (jadwal untuk modul ajar), `20261209000040` (course LMS untuk publikasi modul ajar).

## 5. Progress Pengerjaan

### Sudah Dikerjakan
- [x] Migrasi `20261209000030` diterapkan; `ex_edu_schedule_teacher` dan `ex_edu_schedule_group` ada sebagai constraint `x`.
- [x] Migrasi `20261209000040` (LMS), `20261209000050` (modul ajar), `20261209000060` (CBT) diterapkan; `_sqlx_migrations` mencatat `20261209000030 | fase4 academic teaching | t`, `20261209000040 | fase4 elearning | t`, `20261209000050 | fase4 teaching modules | t`, `20261209000060 | fase4 cbt | t`.
- [x] RLS terverifikasi `t` pada `lms_courses`, `lms_lessons`, `cbt_exams`, `cbt_student_attempts`, `cur_teaching_modules`.
- [x] `mod-academic`: jadwal (list/create), substitusi, komponen nilai, skor + log remedial, template rapor, rapor, dispensasi.
- [x] `mod-elearning`: course (unik per rombel+mapel), enroll, pengumuman, materi, tugas (RFC 3339), kuis (`QUIZ`/`REMEDIAL`).
- [x] `mod-teaching-modules`: transisi status berlapis + publikasi ke `lms_lessons` dengan validasi mapel.
- [x] `mod-cbt`: bank soal lintas unit, 5 tipe soal, ujian `ONLINE`/`LAN_SYNC` dengan token 8 karakter, sesi per rombel, percobaan siswa bergerbang status sesi, log anti-curang, berita acara pengawas.
- [x] Unit test `mod-academic` menjadi 6 (`parses_clock_times` baru); `mod-elearning` 2; `mod-teaching-modules` 1; `mod-cbt` 3.
- [x] Gate: fmt 0, clippy 0, `cargo test --workspace` 0.
- [x] Smoke test HTTP end-to-end 160 assertion, 0 gagal (sebelumnya 62). Cakupan baru: bentrok guru 409, bentrok rombel 409, jam berdampingan 200, hari/jam tidak valid 422, substitusi + duplikat 409, komponen nilai + duplikat 409, upsert nilai + remedial, nilai 101 ditolak 422, template rapor format tidak dikenal 422 + duplikat 409, rapor + duplikat 409 + siswa lintas scope 404, dispensasi + duplikat 409 + alasan kosong 422, LMS course/enroll/pengumuman/materi/tugas/kuis beserta kasus duplikat dan validasi, alur modul ajar sampai terbit dan tampil di LMS, serta CBT dari bank soal sampai berita acara.
- [x] Verifikasi data nyata di `edutren_dev`: `lms_courses = 3`, `lms_lessons = 6`, `cur_teaching_modules = 3`, `cbt_questions = 3`, `cbt_student_attempts = 3`, `cbt_anti_cheat_events = 3`.
- [x] Dokumentasi diperbarui.

### Belum Dikerjakan
- [ ] Sidecar `services/cbt-lan-node` (sinkronisasi sesi LAN) dan `services/face-recognition`.
- [ ] `cur_competency_nodes` (pohon CP/TP/KD/CPL) dan `cur_p5_projects`.
- [ ] Endpoint ubah/hapus untuk jadwal, komponen nilai, template rapor, course LMS, bank soal, dan ujian (saat ini buat + baca, menyesuaikan pola minimal).
- [ ] Penilaian esai otomatis / rubrik CBT (skor masih dikirim klien saat submit).
- [ ] Modul Fase 4 lain: `counseling`, `student_affairs`, `industry`, `library`, `boarding`.
- [ ] Modul Fase 4 belum terdaftar di OpenAPI (`CoreApiDoc`) — butuh crate agregator.

## 6. Riwayat Pengerjaan

### 2026-12-09T01:30:19+07:00
- Aktivitas: Menambah jadwal anti-bentrok, penilaian + remedial, rapor + dispensasi, LMS, modul ajar, dan CBT.
- File atau Modul: empat migrasi baru; `mod-academic`, `mod-elearning`, `mod-teaching-modules`, `mod-cbt`; workspace + `edutren-server`; smoke test.
- Hasil: Migrasi sukses dan RLS aktif; fmt/clippy/test exit 0; smoke 160 assertion lulus; dokumentasi diperbarui.
- Status: COMPLETED