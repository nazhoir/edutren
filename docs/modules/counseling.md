# Bimbingan Konseling (BK) — `counseling`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `counseling` |
| Nama tampil | Bimbingan Konseling |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/counseling` (staf), `/api/v1/portal/counseling` (wali) |
| Crate | `mod-counseling` |
| Rute web | `/modules/counseling` (target); portal wali `/portal/counseling` (target) |
| Menu | Plugin › Pendidikan › Bimbingan Konseling |
| Prasyarat (informasi) | `students`, `employees` |
| Peran terkait | `COUNSELOR` (Guru BK); koordinator = peran BK berkode `KOORDINATOR`/`COORDINATOR` atau admin (K-19) |
| Status implementasi | Backend: sesi konseling, kasus (konselor penanggung jawab, akses per kasus, audit baca), asesmen minat, kunjungan rumah, panggilan orang tua, tampilan wali kelas & statistik kepala, portal wali. UI web: **belum ada**. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Layanan BK yang menjaga kerahasiaan siswa: penjadwalan sesi, pencatatan kasus dengan akses
terbatas, asesmen minat/bakat, kunjungan rumah, dan panggilan orang tua, dengan berbagi terkendali ke wali.

**Termasuk.** Sesi (dari booking atau peringatan otomatis), kasus + tindak lanjut, akses per kasus,
asesmen, kunjungan rumah, surat panggilan, tampilan wali kelas (status saja), statistik agregat, portal wali.

**Tidak termasuk.** Poin pelanggaran & SP (`discipline`). BK menerima rujukan dari modul itu: event `discipline.point.referred.v1` lewat outbox menjadi sesi bersumber `DISCIPLINE_ALERT` dengan `source_ref` = id catatan poin (`apply_discipline_referral`, migrasi `20261210000116`). Kedua modul tetap bisa diaktifkan sendiri-sendiri.

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Sesi konseling | Siswa, guru BK, sumber (booking, peringatan presensi/disiplin/nilai), jadwal, catatan, bagikan ke wali. | Ada | FR-EDU-09 |
| F-02 | Status sesi | REQUESTED → SCHEDULED → DONE / CANCELLED. | Ada | FR-EDU-09 |
| F-03 | Kasus | Siswa, tingkat (LOW/MEDIUM/HIGH), ringkasan, status (OPEN/MONITORING/CLOSED), bagikan ke wali, konselor penanggung jawab. | Ada | K-19 |
| F-04 | Akses kasus terbatas | Detail hanya untuk konselor penanggung jawab, koordinator BK, dan pemegang akses per kasus yang belum kedaluwarsa. | Ada | K-19, BR-BK-01 |
| F-05 | Beri akses per kasus | Konselor/koordinator memberi akses (mis. wali kelas) dengan kedaluwarsa. | Ada | K-19 |
| F-06 | Audit baca | Setiap kasus yang dibaca dicatat `BK_CASE_READ`. | Ada | K-19 |
| F-07 | Tampilan wali kelas | Status rujukan siswa rombel induknya, tanpa ringkasan. | Ada | K-19 |
| F-08 | Statistik kepala | Jumlah per status/tingkat tanpa identitas. | Ada | K-19 |
| F-09 | Portal wali | Kasus & sesi yang dibagikan untuk anaknya. | Ada (API) | BR-BK-01 |
| F-10 | Asesmen minat | Instrumen + hasil (JSON). | Ada | — |
| F-11 | Kunjungan rumah | Tanggal + temuan. | Ada | — |
| F-12 | Panggilan orang tua | Tingkat (SP1/SP2/SP3/panggilan), alasan, tanggal terbit. | Ada | — |
| F-16 | Rujukan | Tujuan (7 pilihan), alasan, tanggal; status dan hasilnya. | Ada | K-79 |
| F-17 | Kontrak perilaku | Komitmen, tanggal, tanggal tinjau; terpenuhi atau dilanggar. | Ada | K-79 |
| F-18 | Layanan klasikal | Rombel, tanggal, topik, metode, konselor, evaluasi; ditandai selesai. | Ada | K-79 |
| F-19 | Catatan anekdotal | Situasi dan perilaku yang diamati, pengamat. | Ada | K-79 |
| F-13 | Ubah kasus | Ubah status, tingkat, ringkasan, dan berbagi ke wali oleh konselor penanggung jawab. Tindak lanjut dicatat sebagai sesi pada kasus itu. | Ada | K-121 |
| F-14 | Booking sesi oleh siswa | Siswa meminta jadwal konseling dari portal. | Belum | T-112 |
| F-15 | Pemicu otomatis | Peringatan presensi/disiplin/penurunan nilai membuat sesi REQUESTED. | Belum (sumber tersedia, pemicu tidak) | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci | Siklus |
|---|---|---|---|
| Sesi | `bk_sessions` | — | `REQUESTED`, `SCHEDULED`, `DONE`, `CANCELLED`; `trigger_source` 4 nilai |
| Kasus | `bk_cases` | — | `OPEN`, `MONITORING`, `CLOSED`; `severity` 3 nilai |
| Akses kasus | `bk_case_access` | PK `(case_id, user_id)` | kedaluwarsa `expires_at` |
| Asesmen minat | `bk_interest_assessments` | — | — |
| Kunjungan rumah | `bk_home_visits` | — | — |
| Panggilan orang tua | `bk_parent_summons` | — | `level` `SP1`, `SP2`, `SP3`, `CALL` |

Relasi: semua → `mod_students`; sesi → `mod_employees` (guru BK); kasus → `core_users` (konselor);
akses → kasus, `core_users` (penerima, pemberi). Daftar siswa wali kelas lewat port
`mod_academic::homeroom_student_ids`.

```mermaid
erDiagram
    mod_students ||--o{ bk_sessions : sesi
    mod_students ||--o{ bk_cases : kasus
    bk_cases ||--o{ bk_case_access : akses
    mod_students ||--o{ bk_interest_assessments : asesmen
    mod_students ||--o{ bk_home_visits : kunjungan
    mod_students ||--o{ bk_parent_summons : panggilan
    mod_employees ||--o{ bk_sessions : guru_bk
```

### 4.3 Program & layanan BK (migrasi 20261210000040)

| Entitas | Tabel | Siklus/opsi | Rujukan |
|---|---|---|---|
| Program BK | `bk_programs` | TAHUNAN/SEMESTERAN; komponen LAYANAN_DASAR, PEMINATAN, RESPONSIF, DUKUNGAN_SISTEM; bidang PRIBADI, SOSIAL, BELAJAR, KARIR | — |
| Layanan klasikal | `bk_classical_services` | PLANNED/DONE; metode CERAMAH … STUDI_KASUS | `bk_programs`, `edu_study_groups`, `mod_employees` |
| Permintaan konseling | `bk_requests` | `OPEN → SCHEDULED → DONE` (`CANCELLED`); `requested_by`: SISWA/WALI/GURU; 6 topik | `mod_students` |
| Catatan anekdotal | `bk_anecdotal_notes` | dapat diubah dan dihapus konselor; setiap perubahan tercatat di audit tanpa isinya (K-79) | `mod_students`, `mod_employees` |
| Kontrak perilaku | `bk_behavior_contracts` | ACTIVE → FULFILLED / BROKEN | `mod_students` |
| Rujukan | `bk_referrals` | `OPEN → IN_PROGRESS → CLOSED`; 7 tujuan rujukan | `mod_students` |

Permintaan konseling siswa/wali masuk lewat `POST /portal/counseling/requests` (identitas dari token);
rujukan, kontrak perilaku, layanan klasikal, dan catatan anekdotal ditulis konselor lewat endpoint modul (§7.2);
program lewat `POST /counseling/programs`.

## 5. Halaman dan UI

Layar staf ada di `/modules/counseling`; tabel di bawah adalah rancangan awalnya.

| ID | Rute web | Jenis | Izin lihat |
|---|---|---|---|
| H-01 | `/modules/counseling` | dashboard (sesi hari ini, kasus OPEN saya, permintaan baru) | `CounselingRead` |
| H-02 | `/modules/counseling/sesi` | list + kalender | `CounselingRead` |
| H-03 | `/modules/counseling/kasus` | list (kasus yang boleh saya baca) | `CounselingRead` |
| H-04 | `/modules/counseling/kasus/{id}` | detail (ringkasan, sesi terkait, tindak lanjut, akses, riwayat audit) | konselor/koordinator/pemegang akses |
| H-05 | `/modules/counseling/asesmen`, `/kunjungan`, `/panggilan` | list + form | `CounselingRead` |
| H-06 | target, belum ada di kode: `/modules/counseling/wali-kelas` | list (status rujukan siswa rombel saya) | `AcademicRead` + wali kelas |
| H-07 | `/modules/counseling/statistik` | dashboard agregat | `Approve` atau `CounselingRead` |
| H-08 | `/portal/counseling` | list (kasus & sesi yang dibagikan untuk anak) | `PortalSelf` (wali) |

**H-04:** banner "Data rahasia — setiap pembukaan dicatat"; tab Akses (penerima, pemberi, kedaluwarsa, tombol
**Beri akses**); saklar "Bagikan ke wali" menampilkan pratinjau apa yang dilihat wali.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Sesi | `POST /counseling/sessions` | Siswa (picker; ya), Guru BK (picker pegawai), Sumber (BOOKING/ATTENDANCE_ALERT/DISCIPLINE_ALERT/GRADE_DROP), Jadwal (waktu RFC 3339), Catatan (≤4000), Bagikan ke wali | `BK_STUDENT_NOT_FOUND`, `BK_COUNSELOR_NOT_FOUND`, `BK_INVALID` (FR-EDU-09) | Ada (API) |
| FM-02 Status sesi | `POST /counseling/sessions/{id}/status` | Status | `BK_SESSION_NOT_FOUND`, `BK_INVALID` | Ada (API) |
| FM-03 Kasus | `POST /counseling/cases` | Siswa (ya), Tingkat (LOW/MEDIUM/HIGH), Ringkasan (ya, ≤200), Bagikan ke wali, Konselor penanggung jawab (default pembuat; lain hanya koordinator) | `BK_NOT_CASE_COUNSELOR` (BR-BK-01), `BK_STUDENT_NOT_FOUND`, `BK_INVALID` | Ada (API) |
| FM-04 Beri akses | `POST /counseling/cases/{id}/access` | Pengguna (picker; ya), Berlaku sampai (akhir hari itu) | `BK_NOT_CASE_COUNSELOR`, `BK_USER_NOT_FOUND`, `BK_CASE_NOT_FOUND` | Ada (API) |
| FM-05 Asesmen | `POST /counseling/interests` | Siswa (ya), Instrumen (ya), Hasil (tabel nilai) | `BK_INVALID`, `BK_STUDENT_NOT_FOUND` | Ada (API) |
| FM-06 Kunjungan rumah | `POST /counseling/home-visits` | Siswa (ya), Tanggal (ya), Temuan (ya) | `BK_INVALID` | Ada (API) |
| FM-07 Panggilan orang tua | `POST /counseling/summons` | Siswa (ya), Tingkat (SP1/SP2/SP3/CALL; ya), Alasan (ya), Tanggal terbit | `BK_INVALID` | Ada (API) |
| FM-09 Rujukan | `POST /counseling/referrals`, `PATCH /counseling/referrals/{id}` | Siswa (ya), Jenis (ya), Dirujuk ke (ya), Alasan (ya), Tanggal | `STUDENT_NOT_FOUND`, `VALUE_REQUIRED`, `VALUE_UNKNOWN` | Ada |
| FM-10 Status rujukan | `POST /counseling/referrals/{id}/status` | Status (OPEN/IN_PROGRESS/CLOSED), Hasil (wajib saat menutup) | `COUNSELING_OUTCOME_REQUIRED` | Ada |
| FM-11 Kontrak perilaku | `POST /counseling/behavior-contracts`, `PATCH /counseling/behavior-contracts/{id}` | Siswa (ya), Tanggal, Komitmen (ya), Ditinjau pada | `COUNSELING_REVIEW_BEFORE_START`, `STATUS_FINAL` | Ada |
| FM-12 Layanan klasikal | `POST /counseling/classical-services`, `PATCH /counseling/classical-services/{id}` | Program, Rombel (ya), Tanggal (ya), Topik (ya), Metode (ya), Konselor (akun sendiri bila kosong), Evaluasi proses dan hasil | `REFERENCE_NOT_FOUND`, `VALUE_UNKNOWN` | Ada |
| FM-13 Catatan anekdotal | `POST /counseling/anecdotal-notes`, `PATCH /counseling/anecdotal-notes/{id}` | Siswa (ya), Tanggal, Situasi (ya), Perilaku (ya), Pengamat (akun sendiri bila kosong) | `STUDENT_NOT_FOUND`, `VALUE_REQUIRED` | Ada |
| FM-08 Ajukan konseling (portal) | `POST /portal/counseling/requests` | Topik (6 pilihan; ya), Uraian (ya), Waktu diinginkan | `BK_INVALID`; siswa/anak sendiri dari token | Ada |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Lihat/buat sesi | `CounselingRead` / `CounselingWrite` | `GET /counseling/sessions`, `POST /counseling/sessions` | Ada (API) |
| A-02 | Ubah status sesi | `CounselingWrite` | `POST /counseling/sessions/{id}/status` | Ada (API) |
| A-03 | Lihat kasus (tersaring akses) | `CounselingRead` | `GET /counseling/cases` | Ada (API) |
| A-04 | Buat kasus | `CounselingWrite` | `POST /counseling/cases` | Ada (API) |
| A-05 | Detail kasus | konselor/koordinator/pemegang akses | `GET /counseling/cases/{id}` | Ada (API) |
| A-06 | Beri akses | konselor penanggung jawab/koordinator | `POST /counseling/cases/{id}/access` | Ada (API) |
| A-07 | Status rujukan wali kelas | `AcademicRead` + wali kelas | `GET /counseling/cases/homeroom` | Ada (API) |
| A-08 | Statistik | `Approve` atau `CounselingRead` | `GET /counseling/cases/stats` | Ada (API) |
| A-09 | Asesmen | `CounselingRead` / `CounselingWrite` | `GET /counseling/interests`, `POST /counseling/interests` | Ada (API) |
| A-10 | Kunjungan rumah | `CounselingRead` / `CounselingWrite` | `GET /counseling/home-visits`, `POST /counseling/home-visits` | Ada (API) |
| A-11 | Panggilan orang tua | `CounselingRead` / `CounselingWrite` | `GET /counseling/summons`, `POST /counseling/summons` | Ada (API) |
| A-12 | Portal wali: kasus & sesi | `PortalSelf` | `GET /portal/counseling/cases`, `GET /portal/counseling/sessions` | Ada (API) |
| A-13 | Ubah kasus | konselor penanggung jawab | `PATCH /counseling/cases/{id}` | Ada |
| A-14 | Cabut akses | konselor/koordinator | target, belum ada di kode: `DELETE /counseling/cases/{id}/access/{user_id}` | Belum |
| A-15 | Cetak surat panggilan | `CounselingRead` | target PDF lewat `letters`/`sign` | Belum |
| A-16 | Permintaan konseling (siswa/wali) | `PortalSelf` | `GET /portal/counseling/requests`, `POST /portal/counseling/requests` | Ada |
| A-17 | Ubah status kasus (Terbuka, Dipantau, Ditutup) | konselor penanggung jawab/koordinator | `POST /counseling/cases/{id}/status` | Ada |

### 7.1 Endpoint dari router gabungan

Endpoint berikut dipasang lewat `.merge(...)` di router modul dan baru terdata setelah inventaris mengikuti router gabungan (PR 63 modul). Ketentuannya sama dengan aksi di atas.

| Aksi | Izin | Endpoint | Galat utama | Status |
|---|---|---|---|---|
| list programs | `CounselingRead` | `GET /counseling/programs` | — | Ada (API) |
| create program | `CounselingWrite` | `POST /counseling/programs` | — | Ada (API) |
| list requests | `CounselingRead` | `GET /counseling/requests` | — | Ada (API) |
| create request | `SelfService` | `POST /counseling/requests` | — | Ada (API) |
### 7.2 Catatan konselor

Baca `CounselingRead`, tulis `CounselingWrite`.

| Catatan | Daftar, detail | Tambah, ubah, hapus | Ubah status |
|---|---|---|---|
| Rujukan | `GET /counseling/referrals`, `GET /counseling/referrals/{id}` | `POST /counseling/referrals`, `PATCH /counseling/referrals/{id}`, `DELETE /counseling/referrals/{id}` | `POST /counseling/referrals/{id}/status` |
| Kontrak perilaku | `GET /counseling/behavior-contracts`, `GET /counseling/behavior-contracts/{id}` | `POST /counseling/behavior-contracts`, `PATCH /counseling/behavior-contracts/{id}`, `DELETE /counseling/behavior-contracts/{id}` | `POST /counseling/behavior-contracts/{id}/status` |
| Layanan klasikal | `GET /counseling/classical-services`, `GET /counseling/classical-services/{id}` | `POST /counseling/classical-services`, `PATCH /counseling/classical-services/{id}`, `DELETE /counseling/classical-services/{id}` | `POST /counseling/classical-services/{id}/status` |
| Catatan anekdotal | `GET /counseling/anecdotal-notes`, `GET /counseling/anecdotal-notes/{id}` | `POST /counseling/anecdotal-notes`, `PATCH /counseling/anecdotal-notes/{id}`, `DELETE /counseling/anecdotal-notes/{id}` | — |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Ekspor statistik | Agregat tanpa identitas untuk laporan sekolah. | Belum |
| B-02 | Impor asesmen | Hasil instrumen minat/bakat per rombel (CSV). | Belum |

Ekspor data kasus beridentitas **Tidak boleh** (kerahasiaan K-19).

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Sesi | Ada | Ada | — | status Ada | **Tidak boleh** |
| Kasus | Ada | Ada (tersaring) | Ada | Ada | **Tidak boleh** (catatan sensitif) |
| Akses kasus | Ada | dalam detail (Belum endpoint daftar) | — | perbarui kedaluwarsa (upsert) Ada | cabut Belum |
| Asesmen, kunjungan, panggilan | Ada | Ada | — | Belum | Tidak boleh |
| Rujukan | Ada | Ada | Ada | Ada (selain `CLOSED`) | hapus hanya `OPEN` |
| Kontrak perilaku | Ada | Ada | Ada | Ada (hanya `ACTIVE`) | hapus hanya `ACTIVE` |
| Layanan klasikal | Ada | Ada | Ada | Ada | hapus hanya `PLANNED` |
| Catatan anekdotal | Ada | Ada | Ada | Ada | hapus Ada |

## 10. Alur Status

Sesi: `REQUESTED → SCHEDULED → DONE`, `REQUESTED/SCHEDULED → CANCELLED`. Kasus: `OPEN → MONITORING → CLOSED`
(ubah status lewat `PATCH /counseling/cases/{id}`). Rujukan: `OPEN → IN_PROGRESS → CLOSED`, dapat dibuka lagi. Kontrak: `ACTIVE → FULFILLED | BROKEN`, dapat
diaktifkan lagi. Layanan klasikal: `PLANNED → DONE`, dapat dikembalikan.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Detail kasus hanya untuk konselor penanggung jawab, koordinator, pemegang akses aktif. | predikat akses + `BK_CASE_NOT_FOUND` | Ada |
| R-02 | Menunjuk konselor lain & memberi akses hanya konselor penanggung jawab/koordinator. | `BK_NOT_CASE_COUNSELOR` (BR-BK-01) | Ada |
| R-03 | Wali kelas hanya status, tanpa ringkasan. | `homeroom_cases` | Ada |
| R-04 | Kepala hanya statistik agregat. | `case_stats` | Ada |
| R-05 | Wali hanya melihat yang dibagikan untuk anaknya. | `share_with_guardian` + `core_guardianships` | Ada |
| R-06 | Setiap baca kasus diaudit; ringkasan tidak disalin ke audit gateway. | `BK_CASE_READ`; modul tanpa payload audit | Ada |
| R-07 | Guru mapel tidak dapat membaca kasus. | `CounselingRead` | Ada |

## 12. Hak Akses

| Aksi | Izin | Peran bawaan |
|---|---|---|
| Baca daftar BK | `CounselingRead` | ADMIN, COUNSELOR/BK |
| Tulis BK | `CounselingWrite` | ADMIN, COUNSELOR/BK |
| Koordinator | admin atau peran BK berkode `KOORDINATOR`/`COORDINATOR` | sesuai kode peran |
| Wali kelas | `AcademicRead` + `homeroom_employee_id` | TEACHER |
| Statistik | `Approve` atau `CounselingRead` | PRINCIPAL, COUNSELOR |
| Portal | `PortalSelf` | GUARDIAN |

## 13. Integrasi, Audit, dan Notifikasi

`students`, `employees`, `academic` (port wali kelas), `attendance`/`student_affairs`/`academic` (sumber
pemicu, target). Audit domain `BK_CASE_CREATED`, `BK_CASE_READ`, `BK_CASE_ACCESS_GRANTED`; audit gateway
tanpa payload. Notifikasi (target): siswa — jadwal sesi; wali — catatan dibagikan, panggilan; konselor — kasus
baru ditugaskan.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI belum ada. | BK tidak dapat dipakai. | P1 | T-111 (urutan kelima WP-8.3) |
| G-02 | Ubah kasus, tindak lanjut, cabut akses belum ada. | Kasus tidak dapat dikelola sampai selesai. | P1 | — |
| G-03 | Booking siswa & pemicu otomatis belum ada. | Sesi hanya dibuat manual. | P2 | T-112 |
| G-04 | Surat panggilan belum menjadi dokumen resmi. | — | P3 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `counseling` |
| Nama manifest | BK |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-counseling` |
| Prefix API | `/api/v1/counseling`, `/api/v1/portal/counseling` |
| Prasyarat (informasi, tidak ditegakkan) | `students`, `employees` |
| Peran terkait | `COUNSELOR` (Guru BK) |
| UI web generik `/modules/counseling` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 48 / 12 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/counseling/sessions` | `list_sessions` | staff | CounselingRead | SessionFilter | halaman `SessionRow` | — | — |
| POST | `/counseling/sessions` | `create_session` | staff | CounselingWrite | CreateSessionRequest | `SessionRow` | gateway | — |
| POST | `/counseling/sessions/{id}/status` | `set_session_status` | staff | CounselingWrite | StatusRequest | `SessionRow` | gateway | — |
| GET | `/counseling/cases` | `list_cases` | staff | CounselingRead + Manage | KeysetQuery | halaman `CaseRow` | domain + gateway | — |
| POST | `/counseling/cases` | `create_case` | staff | CounselingRead + CounselingWrite + Manage | CreateCaseRequest | `CaseRow` | domain + gateway | — |
| GET | `/counseling/cases/homeroom` | `homeroom_cases` | staff | AcademicRead; identitas: current_employee | KeysetQuery | halaman `HomeroomCaseRow` | — | — |
| GET | `/counseling/cases/stats` | `case_stats` | staff | Approve atau CounselingRead | — | daftar `CaseStatRow` | — | — |
| GET | `/counseling/cases/{id}` | `get_case` | staff | CounselingRead + Manage | path:Uuid | `CaseRow` | domain + gateway | — |
| PATCH | `/counseling/cases/{id}` | `update_case` | staff | CounselingRead + CounselingWrite + Manage | UpdateCaseRequest | `CaseRow` | gateway | — |
| POST | `/counseling/cases/{id}/access` | `grant_case_access` | staff | CounselingRead + CounselingWrite + Manage | GrantAccessRequest | `Value` | domain + gateway | — |
| POST | `/counseling/cases/{id}/status` | `set_case_status` | staff | CounselingRead + CounselingWrite + Manage | StatusRequest | `Value` | gateway | — |
| GET | `/counseling/interests` | `list_interests` | staff | CounselingRead | KeysetQuery | halaman `InterestRow` | — | — |
| POST | `/counseling/interests` | `create_interest` | staff | CounselingWrite | CreateInterestRequest | `InterestRow` | gateway | — |
| GET | `/counseling/home-visits` | `list_home_visits` | staff | CounselingRead | KeysetQuery | halaman `HomeVisitRow` | — | — |
| POST | `/counseling/home-visits` | `create_home_visit` | staff | CounselingWrite | CreateHomeVisitRequest | `HomeVisitRow` | gateway | — |
| GET | `/counseling/summons` | `list_summons` | staff | CounselingRead | KeysetQuery | halaman `SummonsRow` | — | — |
| POST | `/counseling/summons` | `create_summons` | staff | CounselingWrite | CreateSummonsRequest | `SummonsRow` | domain + gateway | — |
| GET | `/counseling/programs` | `list_programs` | staff | CounselingRead | — | daftar `ProgramRow` | — | — |
| POST | `/counseling/programs` | `create_program` | staff | CounselingWrite | CreateProgramRequest | `ProgramRow` | gateway | — |
| GET | `/counseling/requests` | `list_requests` | staff | CounselingRead | KeysetQuery | halaman `BkRequestRow` | — | — |
| POST | `/counseling/requests` | `create_request` | staff | SelfService | CreateBkRequest | `BkRequestRow` | gateway | — |
| GET | `/counseling/referrals` | `list_referrals` | staff | CounselingRead | ListQuery | halaman `Value` | — | — |
| POST | `/counseling/referrals` | `create_referral` | staff | CounselingWrite | ReferralRequest | `Value` | gateway | — |
| GET | `/counseling/referrals/{id}` | `show_referral` | staff | CounselingRead | path:Uuid | `Value` | — | — |
| PATCH | `/counseling/referrals/{id}` | `update_referral` | staff | CounselingWrite | ReferralRequest | `Value` | gateway | — |
| DELETE | `/counseling/referrals/{id}` | `delete_referral` | staff | CounselingWrite | path:Uuid | `Value` | gateway | — |
| POST | `/counseling/referrals/{id}/status` | `set_referral_status` | staff | CounselingWrite | ReferralStatusRequest | `Value` | gateway | — |
| GET | `/counseling/behavior-contracts` | `list_behavior_contracts` | staff | CounselingRead | ListQuery | halaman `Value` | — | — |
| POST | `/counseling/behavior-contracts` | `create_behavior_contract` | staff | CounselingWrite | BehaviorContractRequest | `Value` | gateway | — |
| GET | `/counseling/behavior-contracts/{id}` | `show_behavior_contract` | staff | CounselingRead | path:Uuid | `Value` | — | — |
| PATCH | `/counseling/behavior-contracts/{id}` | `update_behavior_contract` | staff | CounselingWrite | BehaviorContractRequest | `Value` | gateway | — |
| DELETE | `/counseling/behavior-contracts/{id}` | `delete_behavior_contract` | staff | CounselingWrite | path:Uuid | `Value` | gateway | — |
| POST | `/counseling/behavior-contracts/{id}/status` | `set_behavior_contract_status` | staff | CounselingWrite | ContractStatusRequest | `Value` | gateway | — |
| GET | `/counseling/classical-services` | `list_classical_services` | staff | CounselingRead | ListQuery | halaman `Value` | — | — |
| POST | `/counseling/classical-services` | `create_classical_service` | staff | CounselingWrite | ClassicalServiceRequest | `Value` | gateway | — |
| GET | `/counseling/classical-services/{id}` | `show_classical_service` | staff | CounselingRead | path:Uuid | `Value` | — | — |
| PATCH | `/counseling/classical-services/{id}` | `update_classical_service` | staff | CounselingWrite | ClassicalServiceRequest | `Value` | gateway | — |
| DELETE | `/counseling/classical-services/{id}` | `delete_classical_service` | staff | CounselingWrite | path:Uuid | `Value` | gateway | — |
| POST | `/counseling/classical-services/{id}/status` | `set_classical_service_status` | staff | CounselingWrite | ClassicalServiceStatusRequest | `Value` | gateway | — |
| GET | `/counseling/anecdotal-notes` | `list_anecdotal_notes` | staff | CounselingRead | ListQuery | halaman `Value` | — | — |
| POST | `/counseling/anecdotal-notes` | `create_anecdotal_note` | staff | CounselingWrite | AnecdotalNoteRequest | `Value` | gateway | — |
| GET | `/counseling/anecdotal-notes/{id}` | `show_anecdotal_note` | staff | CounselingRead | path:Uuid | `Value` | — | — |
| PATCH | `/counseling/anecdotal-notes/{id}` | `update_anecdotal_note` | staff | CounselingWrite | AnecdotalNoteRequest | `Value` | gateway | — |
| DELETE | `/counseling/anecdotal-notes/{id}` | `delete_anecdotal_note` | staff | CounselingWrite | path:Uuid | `Value` | gateway | — |
| GET | `/portal/counseling/cases` | `portal_cases` | portal | PortalSelf; identitas: current_person | KeysetQuery | halaman `GuardianCaseRow` | — | — |
| GET | `/portal/counseling/sessions` | `portal_sessions` | portal | PortalSelf; identitas: current_person | KeysetQuery | halaman `GuardianSessionRow` | — | — |
| GET | `/portal/counseling/requests` | `portal_requests` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | halaman `Value` | — | — |
| POST | `/portal/counseling/requests` | `create_my_request` | portal | PortalSelf; identitas: current_student | MyRequestInput | `Value` | gateway | — |

### A.3 DTO request

**`SessionFilter`** — dipakai `GET /counseling/sessions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Option<Uuid>` | tidak | — |

**`CreateSessionRequest`** — dipakai `POST /counseling/sessions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `counselor_employee_id` | `Option<Uuid>` | tidak | — |
| `trigger_source` | `Option<String>` | tidak | — |
| `scheduled_at` | `Option<String>` | tidak | — |
| `notes` | `Option<String>` | tidak | — |
| `share_with_guardian` | `bool` | tidak | — |
| `kind` | `Option<String>` | tidak | — |
| `field` | `Option<String>` | tidak | — |
| `topic` | `Option<String>` | tidak | — |
| `case_id` | `Option<Uuid>` | tidak | — |
| `follow_up` | `Option<String>` | tidak | — |

**`StatusRequest`** — dipakai `POST /counseling/sessions/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`KeysetQuery`** — dipakai `GET /counseling/cases`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateCaseRequest`** — dipakai `POST /counseling/cases`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `severity` | `Option<String>` | tidak | — |
| `summary` | `String` | ya | — |
| `share_with_guardian` | `bool` | tidak | — |
| `counselor_user_id` | `Option<Uuid>` | tidak | Konselor penanggung jawab; default pembuat kasus (K-19). |

**`UpdateCaseRequest`** — dipakai `PATCH /counseling/cases/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `severity` | `Option<String>` | tidak | — |
| `summary` | `Option<String>` | tidak | — |
| `share_with_guardian` | `Option<bool>` | tidak | — |
| `counselor_user_id` | `Option<Uuid>` | tidak | Hand the case to another counselor; the coordinator decides that. |

**`GrantAccessRequest`** — dipakai `POST /counseling/cases/{id}/access`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `user_id` | `Uuid` | ya | — |
| `expires_at` | `Option<String>` | tidak | — |

**`CreateInterestRequest`** — dipakai `POST /counseling/interests`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `instrument` | `String` | ya | — |
| `result` | `Option<Value>` | tidak | — |
| `assessed_on` | `Option<NaiveDate>` | tidak | — |
| `summary` | `Option<String>` | tidak | — |

**`CreateHomeVisitRequest`** — dipakai `POST /counseling/home-visits`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `visited_on` | `String` | ya | — |
| `findings` | `String` | ya | — |

**`CreateSummonsRequest`** — dipakai `POST /counseling/summons`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `level` | `String` | ya | — |
| `reason` | `String` | ya | — |
| `issued_on` | `Option<String>` | tidak | — |

**`CreateProgramRequest`** — dipakai `POST /counseling/programs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `kind` | `String` | ya | — |
| `component` | `String` | ya | — |
| `field` | `String` | ya | — |
| `objective` | `String` | ya | — |
| `target_group` | `Option<String>` | tidak | — |
| `planned_hours` | `Option<i32>` | tidak | — |
| `evaluation` | `Option<String>` | tidak | — |

**`CreateBkRequest`** — dipakai `POST /counseling/requests`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `requested_by` | `String` | ya | — |
| `topic` | `String` | ya | — |
| `description` | `String` | ya | — |
| `preferred_on` | `Option<NaiveDate>` | tidak | — |

**`ListQuery`** — dipakai `GET /counseling/referrals`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `q` | `Option<String>` | tidak | — |
| `sort` | `Option<String>` | tidak | — |
| `dir` | `Option<String>` | tidak | — |
| `archived` | `Option<bool>` | tidak | — |
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`ReferralRequest`** — dipakai `POST /counseling/referrals`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `kind` | `String` | ya | — |
| `referred_to` | `String` | ya | — |
| `reason` | `String` | ya | — |
| `referred_on` | `Option<NaiveDate>` | tidak | — |

**`ReferralStatusRequest`** — dipakai `POST /counseling/referrals/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |
| `outcome` | `Option<String>` | tidak | — |

**`BehaviorContractRequest`** — dipakai `POST /counseling/behavior-contracts`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `agreed_on` | `Option<NaiveDate>` | tidak | — |
| `commitments` | `String` | ya | — |
| `review_on` | `Option<NaiveDate>` | tidak | — |

**`ContractStatusRequest`** — dipakai `POST /counseling/behavior-contracts/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`ClassicalServiceRequest`** — dipakai `POST /counseling/classical-services`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `program_id` | `Option<Uuid>` | tidak | — |
| `study_group_id` | `Uuid` | ya | — |
| `held_on` | `NaiveDate` | ya | — |
| `topic` | `String` | ya | — |
| `method` | `String` | ya | — |
| `counselor_employee_id` | `Option<Uuid>` | tidak | The counselor who holds it; without one, the counselor who writes it down. |
| `evaluation_process` | `Option<String>` | tidak | — |
| `evaluation_result` | `Option<String>` | tidak | — |

**`ClassicalServiceStatusRequest`** — dipakai `POST /counseling/classical-services/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |
| `evaluation_process` | `Option<String>` | tidak | — |
| `evaluation_result` | `Option<String>` | tidak | — |

**`AnecdotalNoteRequest`** — dipakai `POST /counseling/anecdotal-notes`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `observed_on` | `Option<NaiveDate>` | tidak | — |
| `situation` | `String` | ya | — |
| `behavior` | `String` | ya | — |
| `observer_employee_id` | `Option<Uuid>` | tidak | Who saw it; without one, the counselor who writes it down. |

**`MyRequestInput`** — dipakai `POST /portal/counseling/requests`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `topic` | `String` | ya | — |
| `description` | `Option<String>` | tidak | — |
| `preferred_on` | `Option<NaiveDate>` | tidak | — |

### A.4 DTO response

- **`SessionRow`**: `id`, `student_id`, `counselor_employee_id`?, `trigger_source`, `scheduled_at`?, `status`, `notes`?, `share_with_guardian`, `source_ref`?, `created_at`, `kind`?, `field`?, `topic`?, `case_id`?, `follow_up`?
- **`CaseRow`**: `id`, `student_id`, `severity`, `summary`, `status`, `share_with_guardian`, `counselor_user_id`?, `created_at`
- **`HomeroomCaseRow`**: `id`, `student_id`, `status`, `created_at`
- **`CaseStatRow`**: `status`, `severity`, `total`
- **`InterestRow`**: `id`, `student_id`, `instrument`, `result`, `created_at`, `assessed_on`?, `summary`?, `status`?
- **`HomeVisitRow`**: `id`, `student_id`, `visited_on`, `findings`, `created_at`
- **`SummonsRow`**: `id`, `student_id`, `level`, `reason`, `issued_on`, `created_at`
- **`ProgramRow`**: `period_id`?, `id`, `name`, `kind`, `component`, `field`, `objective`, `status`, `target_group`?, `planned_hours`?, `evaluation`?
- **`BkRequestRow`**: `id`, `student_id`, `requested_by`, `topic`, `description`, `preferred_on`?, `status`, `created_at`
- **`GuardianCaseRow`**: `id`, `student_id`, `severity`, `summary`, `status`, `created_at`
- **`GuardianSessionRow`**: `id`, `student_id`, `scheduled_at`?, `status`, `notes`?, `created_at`

### A.5 Tabel dan kolom

**`bk_anecdotal_notes`** — migrasi `20261210000040_counseling_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `observed_on` | `DATE` | ya | — | — | — |
| `situation` | `TEXT` | ya | — | — | — |
| `behavior` | `TEXT` | ya | — | — | — |
| `observer_employee_id` | `UUID` | tidak | — | — | `mod_employees` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`bk_behavior_contracts`** — migrasi `20261210000040_counseling_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `agreed_on` | `DATE` | ya | — | — | — |
| `commitments` | `TEXT` | ya | — | — | — |
| `review_on` | `DATE` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `FULFILLED`, `BROKEN` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`bk_case_access`** — migrasi `20261210000018_bk_case_access.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `case_id` | `UUID` | ya | — | — | `bk_cases` |
| `user_id` | `UUID` | ya | — | — | `core_users` |
| `granted_by` | `UUID` | ya | — | — | `core_users` |
| `granted_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `expires_at` | `TIMESTAMPTZ` | tidak | — | — | — |

**`bk_cases`** — migrasi `20261209000070_fase4_counseling.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `severity` | `VARCHAR(20)` | ya | 'LOW' | `LOW`, `MEDIUM`, `HIGH` | — |
| `summary` | `VARCHAR(200)` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'OPEN' | `OPEN`, `MONITORING`, `CLOSED` | — |
| `share_with_guardian` | `BOOLEAN` | ya | FALSE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `counselor_user_id` | `UUID` | tidak | — | — | `core_users` |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`bk_classical_services`** — migrasi `20261210000040_counseling_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `program_id` | `UUID` | tidak | — | — | `bk_programs` |
| `study_group_id` | `UUID` | ya | — | — | `edu_study_groups` |
| `held_on` | `DATE` | ya | — | — | — |
| `topic` | `VARCHAR(200)` | ya | — | — | — |
| `method` | `VARCHAR(20)` | ya | — | `CERAMAH`, `DISKUSI`, `PERMAINAN`, `SIMULASI`, `STUDI_KASUS` | — |
| `counselor_employee_id` | `UUID` | tidak | — | — | `mod_employees` |
| `evaluation_process` | `TEXT` | tidak | — | — | — |
| `evaluation_result` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'PLANNED' | `PLANNED`, `DONE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`bk_home_visits`** — migrasi `20261209000070_fase4_counseling.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `visited_on` | `DATE` | ya | — | — | — |
| `findings` | `TEXT` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`bk_interest_assessments`** — migrasi `20261209000070_fase4_counseling.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `instrument` | `VARCHAR(80)` | ya | — | — | — |
| `result` | `JSONB` | ya | '{}' | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `assessed_on` | `DATE` | tidak | — | — | — |
| `summary` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | tidak | 'ANALYZED' | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`bk_parent_summons`** — migrasi `20261209000070_fase4_counseling.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `level` | `VARCHAR(10)` | ya | — | `SP1`, `SP2`, `SP3`, `CALL` | — |
| `reason` | `TEXT` | ya | — | — | — |
| `issued_on` | `DATE` | ya | CURRENT_DATE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`bk_programs`** — migrasi `20261210000040_counseling_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(200)` | ya | — | — | — |
| `kind` | `VARCHAR(16)` | ya | — | `TAHUNAN`, `SEMESTERAN` | — |
| `component` | `VARCHAR(24)` | ya | — | `LAYANAN_DASAR`, `PEMINATAN`, `RESPONSIF`, `DUKUNGAN_SISTEM` | — |
| `field` | `VARCHAR(16)` | ya | — | `PRIBADI`, `SOSIAL`, `BELAJAR`, `KARIR` | — |
| `objective` | `TEXT` | ya | — | — | — |
| `target_group` | `VARCHAR(120)` | tidak | — | — | — |
| `planned_hours` | `INTEGER` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'DRAFT' | `DRAFT`, `ACTIVE`, `DONE` | — |
| `evaluation` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `period_id` | `UUID` | tidak | — | — | — |

**`bk_referrals`** — migrasi `20261210000040_counseling_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `kind` | `VARCHAR(20)` | ya | — | `PSIKOLOG`, `PSIKIATER`, `PUSKESMAS`, `KEPOLISIAN`, `UPTD_PPA`, `WALI_KELAS`, `ORANG_TUA` | — |
| `referred_to` | `VARCHAR(200)` | ya | — | — | — |
| `reason` | `TEXT` | ya | — | — | — |
| `referred_on` | `DATE` | ya | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'OPEN' | `OPEN`, `IN_PROGRESS`, `CLOSED` | — |
| `outcome` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`bk_requests`** — migrasi `20261210000040_counseling_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `requested_by` | `VARCHAR(16)` | ya | — | `SISWA`, `WALI`, `GURU` | — |
| `topic` | `VARCHAR(24)` | ya | — | `BELAJAR`, `PRIBADI`, `SOSIAL`, `KARIR`, `PERUNDUNGAN`, `LAINNYA` | — |
| `description` | `TEXT` | ya | — | — | — |
| `preferred_on` | `DATE` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'OPEN' | `OPEN`, `SCHEDULED`, `DONE`, `CANCELLED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`bk_sessions`** — migrasi `20261209000070_fase4_counseling.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `counselor_employee_id` | `UUID` | tidak | — | — | `mod_employees` |
| `trigger_source` | `VARCHAR(30)` | ya | 'BOOKING' | `BOOKING`, `ATTENDANCE_ALERT`, `DISCIPLINE_ALERT`, `GRADE_DROP` | — |
| `scheduled_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'REQUESTED' | `REQUESTED`, `SCHEDULED`, `DONE`, `CANCELLED` | — |
| `notes` | `TEXT` | tidak | — | — | — |
| `share_with_guardian` | `BOOLEAN` | ya | FALSE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `kind` | `VARCHAR(24)` | tidak | — | — | — |
| `field` | `VARCHAR(16)` | tidak | — | — | — |
| `topic` | `VARCHAR(200)` | tidak | — | — | — |
| `case_id` | `UUID` | tidak | — | — | `bk_cases` |
| `follow_up` | `TEXT` | tidak | — | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `source_ref` | `UUID` | tidak | — | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `bk_anecdotal_notes.student_id` | `mod_students` | `students` | ya |
| `bk_anecdotal_notes.observer_employee_id` | `mod_employees` | `employees` | ya |
| `bk_anecdotal_notes.person_id` | `core_persons` | `core` | tidak |
| `bk_behavior_contracts.student_id` | `mod_students` | `students` | ya |
| `bk_behavior_contracts.person_id` | `core_persons` | `core` | tidak |
| `bk_case_access.case_id` | `bk_cases` | `counseling` | tidak |
| `bk_case_access.user_id` | `core_users` | `core` | tidak |
| `bk_case_access.granted_by` | `core_users` | `core` | tidak |
| `bk_cases.student_id` | `mod_students` | `students` | ya |
| `bk_cases.counselor_user_id` | `core_users` | `core` | tidak |
| `bk_cases.person_id` | `core_persons` | `core` | tidak |
| `bk_classical_services.program_id` | `bk_programs` | `counseling` | tidak |
| `bk_classical_services.study_group_id` | `edu_study_groups` | `academic` | ya |
| `bk_classical_services.counselor_employee_id` | `mod_employees` | `employees` | ya |
| `bk_classical_services.person_id` | `core_persons` | `core` | tidak |
| `bk_home_visits.student_id` | `mod_students` | `students` | ya |
| `bk_home_visits.person_id` | `core_persons` | `core` | tidak |
| `bk_interest_assessments.student_id` | `mod_students` | `students` | ya |
| `bk_interest_assessments.person_id` | `core_persons` | `core` | tidak |
| `bk_parent_summons.student_id` | `mod_students` | `students` | ya |
| `bk_parent_summons.person_id` | `core_persons` | `core` | tidak |
| `bk_referrals.student_id` | `mod_students` | `students` | ya |
| `bk_referrals.person_id` | `core_persons` | `core` | tidak |
| `bk_requests.student_id` | `mod_students` | `students` | ya |
| `bk_requests.person_id` | `core_persons` | `core` | tidak |
| `bk_sessions.student_id` | `mod_students` | `students` | ya |
| `bk_sessions.counselor_employee_id` | `mod_employees` | `employees` | ya |
| `bk_sessions.case_id` | `bk_cases` | `counseling` | tidak |
| `bk_sessions.person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `BK_CASE_NOT_FOUND` | — | Kasus tidak ditemukan. | GET /counseling/cases/{id}; PATCH /counseling/cases/{id}; POST /counseling/cases/{id}/access; POST /counseling/cases/{id}/status |
| `BK_COUNSELOR_NOT_FOUND` | — | Guru BK tidak ditemukan pada ruang kerja ini. | POST /counseling/sessions |
| `BK_INVALID` | FR-EDU-09 | Ringkasan kasus wajib diisi, maksimal 200 karakter. | POST /counseling/cases; POST /counseling/home-visits; POST /counseling/interests; POST /counseling/summons |
| `BK_NOT_CASE_COUNSELOR` | BR-BK-01 | Hanya koordinator BK yang dapat menunjuk konselor lain. | PATCH /counseling/cases/{id}; POST /counseling/cases; POST /counseling/cases/{id}/access; POST /counseling/cases/{id}/status |
| `BK_SESSION_NOT_FOUND` | — | Sesi konseling tidak ditemukan pada ruang kerja ini. | POST /counseling/sessions/{id}/status |
| `BK_STUDENT_NOT_FOUND` | — | Siswa tidak ditemukan pada ruang kerja ini. | POST /counseling/cases; POST /counseling/home-visits; POST /counseling/interests; POST /counseling/sessions; POST /counseling/summons |
| `BK_USER_NOT_FOUND` | — | Pengguna tidak ditemukan. | POST /counseling/cases/{id}/access |
| `COUNSELING_OUTCOME_REQUIRED` | — | Tulis hasil rujukan sebelum menutupnya. | POST /counseling/referrals/{id}/status |
| `TOPIC_REQUIRED` | FR-EDU-09 | Pilih topik permintaan. | POST /portal/counseling/requests |
| `VALUE_OUT_OF_RANGE` | — | Isi 0 atau lebih. | POST /counseling/programs |

### A.8 Konfigurasi UI web generik

Judul: **BK** — layar `/counseling/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `beranda` | Beranda BK | `bk_cases` | ya |
| `permintaan` | Permintaan konseling | `bk_requests` | ya |
| `kasus` | Kasus | `bk_cases` | ya |
| `sesi` | Sesi konseling | `bk_sessions` | ya |
| `akses` | Akses kasus | `bk_case_access` | tidak (tab anak/tautan) |
| `rujukan` | Alih tangan kasus | `bk_referrals` | ya |
| `kontrak` | Kontrak perilaku | `bk_behavior_contracts` | ya |
| `kunjungan-rumah` | Kunjungan rumah | `bk_home_visits` | ya |
| `panggilan` | Panggilan orang tua | `bk_parent_summons` | ya |
| `program` | Program BK | `bk_programs` | ya |
| `klasikal` | Layanan klasikal | `bk_classical_services` | ya |
| `asesmen` | Asesmen (AUM, DCM, minat) | `bk_interest_assessments` | ya |
| `anekdot` | Catatan anekdot | `bk_anecdotal_notes` | ya |
| `laporan` | Laporan BK | `bk_sessions` | ya |

<!-- AUTO:END -->
