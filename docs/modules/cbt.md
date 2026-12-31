# Ujian Berbasis Komputer (CBT) — `cbt`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `cbt` |
| Nama tampil | Ujian (CBT) |
| Tier / kategori | Plugin / Web & Pembelajaran |
| Prefix API | `/api/v1/cbt` (staf), `/api/v1/portal/cbt` (peserta) |
| Crate | `mod-cbt`; layanan `services/cbt-lan-node` (mode LAN) |
| Rute web | `/modules/cbt` (target), ruang ujian peserta `/portal/cbt` (target) |
| Menu | Plugin › Web & Pembelajaran › Ujian |
| Prasyarat (informasi) | `academic`, `students` |
| Status implementasi | Backend: bank soal, soal 5 tipe, ujian + token, sesi per rombel, buka/tutup, percobaan peserta (identitas token), soal tanpa kunci (acak per percobaan), penilaian server, log anti-curang, berita acara pengawas. UI web: bank soal, ujian, sesi, hasil, penilaian esai, dan ruang ujian siswa (K-80). |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Ujian/kuis berbasis komputer yang aman: kunci jawaban tidak pernah sampai ke peserta,
nilai dihitung server, identitas peserta dari token, pemantauan kecurangan, mode LAN untuk sekolah
dengan internet terbatas, dan berita acara pengawas.

**Termasuk.** Bank soal (berbagi ke yayasan), soal (PG, PG kompleks, menjodohkan, isian, esai), ujian,
sesi per rombel, ruang ujian peserta, penilaian otomatis + manual esai, anti-curang, berita acara,
rekap nilai ke `academic`.

**Tidak termasuk.** Kuis ringan LMS (`elearning`), rapor (`academic`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Bank soal | Nama unik per ruang kerja, mapel, opsi berbagi ke yayasan. | Ada | FR-EDU-08 |
| F-02 | Soal 5 tipe | Pertanyaan, opsi, kunci (`answer_key.correct`), media. | Ada | FR-EDU-08 |
| F-03 | Kunci tersembunyi | Daftar soal ber-kunci hanya untuk penyusun (`TeachingWrite`); peserta menerima soal tanpa kunci. | Ada | T-050 |
| F-04 | Ujian | Bank, judul, jendela waktu, durasi 1–600 menit, mode ONLINE/LAN_SYNC, token acak 6 karakter. | Ada | FR-EDU-08 |
| F-05 | Sesi per rombel | Satu sesi per ujian per rombel; SCHEDULED/OPEN/CLOSED. | Ada | FR-EDU-08 |
| F-06 | Ruang ujian peserta | Mulai percobaan (anggota rombel, sesi OPEN), soal diacak stabil per percobaan, jawaban disimpan berkala, tenggat ditegakkan server. | Ada | T-050, K-80 |
| F-07 | Penilaian server | PG/PG kompleks/menjodohkan/isian dinilai otomatis; esai → menunggu nilai manual; skor 0–100. | Ada | T-050 |
| F-08 | Penilaian esai manual | Guru menilai jawaban esai; skor akhir dihitung ulang. | Ada | K-80 |
| F-09 | Anti-curang | Log kejadian (pindah tab, keluar layar penuh) per percobaan milik peserta. | Ada | K-80 |
| F-10 | Berita acara pengawas | Satu per sesi: catatan + dokumen bertanda tangan. | Ada | FR-EDU-08 |
| F-11 | Batas durasi | Percobaan otomatis ditutup saat durasi habis. | Belum | catatan WP-2.3 |
| F-12 | Mode LAN terenkripsi | Paket soal terenkripsi untuk `cbt-lan-node`, sinkron hasil. | Belum | BR-CBT-01 |
| F-13 | Nilai ke rapor/remedial | Skor percobaan yang dinilai otomatis disinkronkan ke komponen nilai `academic` (mapel + rombel); nilai akhir mengikuti `remedial_policy` komponen. | Ada (API) | T-053 |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Bank soal | `cbt_question_banks` | unik `(scope_id, name)` | — |
| Soal | `cbt_questions` | — | tipe 5 nilai |
| Ujian | `cbt_exams` | — | mode `ONLINE`/`LAN_SYNC` |
| Sesi | `cbt_exam_sessions` | unik `(exam_id, study_group_id)` | `SCHEDULED`, `OPEN`, `CLOSED` |
| Percobaan | `cbt_student_attempts` | unik `(session_id, student_id)` | `IN_PROGRESS`, `SUBMITTED`, `GRADED` |
| Jawaban | `cbt_attempt_answers` | unik `(attempt_id, question_id)` | `is_correct` null = manual |
| Kejadian anti-curang | `cbt_anti_cheat_events` | — | append-only |
| Berita acara | `cbt_proctor_reports` | unik `(session_id)` | — |

Relasi: soal → bank; ujian → bank; sesi → ujian, `edu_study_groups`; percobaan → sesi, `mod_students`;
jawaban → percobaan, soal; kejadian → percobaan; berita acara → sesi.

```mermaid
erDiagram
    cbt_question_banks ||--o{ cbt_questions : soal
    cbt_question_banks ||--o{ cbt_exams : ujian
    cbt_exams ||--o{ cbt_exam_sessions : sesi
    edu_study_groups ||--o{ cbt_exam_sessions : rombel
    cbt_exam_sessions ||--o{ cbt_student_attempts : percobaan
    mod_students ||--o{ cbt_student_attempts : peserta
    cbt_student_attempts ||--o{ cbt_attempt_answers : jawaban
    cbt_student_attempts ||--o{ cbt_anti_cheat_events : kejadian
    cbt_exam_sessions ||--o| cbt_proctor_reports : berita_acara
```

## 5. Halaman dan UI

Semua **Belum**.

| ID | Rute web | Jenis | Izin lihat |
|---|---|---|---|
| H-01 | `/modules/cbt/bank` | list bank soal | `TeachingWrite` |
| H-02 | `/modules/cbt/bank/{id}` | detail + daftar soal + editor soal per tipe | `TeachingWrite` |
| H-03 | `/modules/cbt/ujian` | list ujian | `AcademicRead` |
| H-04 | `/modules/cbt/ujian/{id}` | detail: sesi per rombel, status, token, tombol Buka/Tutup | `AcademicRead` |
| H-05 | `/modules/cbt/sesi/{id}` | custom (pantauan pengawas: peserta, status, kejadian, berita acara) | `AcademicRead` |
| H-06 | `/modules/cbt/sesi/{id}/nilai` | custom (penilaian esai, rekap skor) | `TeachingWrite` |
| H-07 | `/student/exams` | list ujian saya (sesi OPEN untuk rombel saya) | `SelfService` |
| H-08 | `/student/exams/{id}` | custom (ruang ujian layar penuh: navigasi soal, penanda ragu, waktu tersisa, kirim) | `SelfService` |

**H-08 Ruang ujian:** masukkan token ujian → mulai; soal satu per layar sesuai urutan acak; panel nomor
soal (terjawab/ragu/kosong); penghitung waktu; simpan lokal berkala; tombol **Kumpulkan** dengan konfirmasi
jumlah soal kosong; meninggalkan halaman → `anti-cheat`.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Bank soal | `POST /cbt/banks` | Nama (ya, ≤80), Mapel (ya, ≤80), Bagikan ke yayasan (saklar) | `CBT_BANK_NAME_INVALID`, `CBT_SUBJECT_INVALID`, `CBT_BANK_DUPLICATE` | Ada (API) |
| FM-02 Soal | `POST /cbt/banks/{id}/questions` | Tipe (ya), Pertanyaan (ya, ≤5000), Opsi (editor daftar), Kunci (editor sesuai tipe: satu pilihan, banyak pilihan, pasangan, daftar jawaban; esai tanpa kunci), Media | `CBT_PROMPT_INVALID`, `CBT_BANK_NOT_FOUND`, tipe valid | Ada (API) |
| FM-03 Ujian | `POST /cbt/exams` | Bank (ya), Judul (ya, ≤120), Mulai/Selesai (ya), Durasi menit (1–600), Mode | `CBT_TITLE_INVALID`, `CBT_RANGE_INVALID`, `CBT_DURATION_INVALID` | Ada (API) |
| FM-04 Sesi | `POST /cbt/exams/{id}/sessions` | Rombel (ya), Ruang, Mode | `CBT_EXAM_NOT_FOUND`, `CBT_GROUP_NOT_FOUND`, `CBT_SESSION_DUPLICATE` | Ada (API) |
| FM-05 Status sesi | `POST /cbt/sessions/{id}/status` | Status (SCHEDULED/OPEN/CLOSED) | `CBT_SESSION_NOT_FOUND` | Ada (API) |
| FM-06 Berita acara | `POST /cbt/sessions/{id}/proctor-report` | Catatan (ya, ≤4000), Dokumen bertanda tangan | `CBT_NOTES_INVALID`, `CBT_PROCTOR_REPORT_DUPLICATE` | Ada (API) |
| FM-07 Kumpulkan jawaban | `POST /portal/cbt/attempts/{id}/submit` | `answers[]` (soal, jawaban); field lain (mis. `score`) diabaikan | `CBT_QUESTION_UNKNOWN`, `CBT_ANSWER_DUPLICATE`, `CBT_ATTEMPT_NOT_OPEN`, `CBT_SESSION_NOT_OPEN` | Ada (API) |
| FM-08 Kejadian anti-curang | `POST /portal/cbt/attempts/{id}/anti-cheat` | Jenis kejadian (ya, ≤40), Detail | `CBT_EVENT_INVALID`, `CBT_ATTEMPT_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Lihat/buat bank | login / `TeachingWrite` | `GET /cbt/banks`, `POST /cbt/banks` | Ada (API) |
| A-02 | Lihat soal (ber-kunci) / tambah soal | `TeachingWrite` | `GET /cbt/banks/{id}/questions`, `POST /cbt/banks/{id}/questions` | Ada (API) |
| A-03 | Lihat/buat ujian | login / `AcademicWrite` | `GET /cbt/exams`, `POST /cbt/exams` | Ada (API) |
| A-04 | Lihat/buat sesi | login / `AcademicWrite` | `GET /cbt/exams/{id}/sessions`, `POST /cbt/exams/{id}/sessions` | Ada (API) |
| A-05 | Buka / Tutup sesi | `AcademicWrite` | `POST /cbt/sessions/{id}/status` | Ada (API) |
| A-06 | Pantau percobaan | `TeachingRead` | `GET /cbt/sessions/{id}/attempts` | Ada (API) |
| A-07 | Berita acara | `AcademicWrite` | `POST /cbt/sessions/{id}/proctor-report` | Ada (API) |
| A-08 | Mulai ujian (peserta) | `SelfService` | `POST /portal/cbt/sessions/{id}/attempts` | Ada (API) |
| A-09 | Ambil soal (peserta) | `SelfService` | `GET /portal/cbt/sessions/{id}/questions` | Ada (API) |
| A-10 | Kumpulkan (peserta) | `SelfService` | `POST /portal/cbt/attempts/{id}/submit` | Ada (API) |
| A-11 | Catat kejadian (otomatis) | `SelfService` | `POST /portal/cbt/attempts/{id}/anti-cheat` | Ada (API) |
| A-12 | Periksa jawaban dan nilai esai | `TeachingWrite` | `GET /cbt/attempts/{id}/answers`, `POST /cbt/attempts/{id}/grade` | Ada |
| A-13 | Ubah/hapus soal | `TeachingWrite` | `PATCH /cbt/questions/{id}`, `DELETE /cbt/questions/{id}` (ditolak selama sesinya berlangsung atau bila sudah dijawab) | Ada |
| A-14 | Daftar semua percobaan | `TeachingRead` | `GET /cbt/attempts` | API Ada |
| A-15 | Portal siswa: percobaan saya | `PortalSelf` | `GET /portal/cbt/attempts` | API Ada |
| A-16 | Jadwal dan hasil ujian saya | `PortalSelf` | `GET /portal/cbt/exams` | Ada |
| A-17 | Masuk ruang ujian | `PortalSelf` | `GET /portal/cbt/sessions/{id}/room` | Ada |
| A-18 | Simpan jawaban berkala | `PortalSelf` | `PUT /portal/cbt/attempts/{id}/answers` | Ada |
| A-19 | Buka gambar atau suara soal | `PortalSelf` | `POST /portal/cbt/sessions/{id}/questions/{question_id}/media` | Ada |
| A-20 | Lihat kejadian anti-curang | `AcademicRead` | `GET /cbt/anti-cheat-events` | Ada |
| A-21 | Bank soal bersama satu Yayasan | `AcademicRead` | `GET /cbt/shared-banks` | Ada; hanya nama, mapel, lembaga, dan jumlah soal |
| A-22 | Salin bank bersama ke lembaga ini | `TeachingWrite` | `POST /cbt/shared-banks/{id}/copy` | Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Impor soal | CSV/XLSX/format Moodle-GIFT per bank; pratinjau per soal. | Belum |
| B-02 | Buat sesi untuk banyak rombel | Satu ujian × rombel terpilih. | Belum |
| B-03 | Ekspor nilai | Rekap skor per sesi/rombel; kirim ke buku nilai. | Belum |
| B-04 | Paket LAN | Ekspor paket terenkripsi untuk `cbt-lan-node`, impor hasil. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Bank | Ada | Ada | — | Belum | arsip Belum |
| Soal | Ada | Ada (penyusun) / peserta tanpa kunci | — | Ada (terkunci saat ujian berlangsung atau sudah dijawab) | Ada (syarat sama) |
| Ujian | Ada | Ada | Belum | Belum | Belum (hanya tanpa sesi) |
| Sesi | Ada | Ada | Belum | status Ada | Belum |
| Percobaan | Ada (peserta) | Ada (staf) | Belum | kirim Ada | **Tidak boleh** |
| Jawaban | otomatis saat kirim | Belum | Belum | nilai esai Belum | Tidak boleh |
| Kejadian anti-curang | Ada | Belum | — | Tidak boleh | Tidak boleh |
| Berita acara | Ada | Belum | Belum | Tidak boleh | Tidak boleh |

## 10. Alur Status

```mermaid
stateDiagram-v2
    state "Sesi" as S {
        [*] --> SCHEDULED
        SCHEDULED --> OPEN: buka
        OPEN --> CLOSED: tutup
    }
    state "Percobaan" as P {
        [*] --> IN_PROGRESS: mulai
        IN_PROGRESS --> GRADED: kirim, semua soal otomatis
        IN_PROGRESS --> SUBMITTED: kirim, ada esai
        SUBMITTED --> GRADED: nilai esai (target)
    }
```

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Kunci jawaban hanya untuk penyusun. | `list_questions` wajib `TeachingWrite`; peserta lewat `participant_questions` | Ada |
| R-02 | Skor dihitung server; skor dari klien diabaikan. | `grade_answer`, `compute_score` | Ada |
| R-03 | Peserta = pemilik token; hanya anggota rombel sesi; sekali per sesi. | `current_student`, `CBT_STUDENT_NOT_IN_GROUP`, `CBT_ATTEMPT_DUPLICATE` | Ada |
| R-04 | Mulai/kirim hanya saat sesi OPEN. | `CBT_SESSION_NOT_OPEN`, `CBT_ATTEMPT_NOT_OPEN` | Ada |
| R-05 | Jawaban hanya untuk soal ujian itu, satu per soal. | `CBT_QUESTION_UNKNOWN`, `CBT_ANSWER_DUPLICATE` | Ada |
| R-06 | Kejadian anti-curang hanya untuk percobaan milik peserta. | `CBT_ATTEMPT_NOT_FOUND` | Ada |
| R-07 | Satu berita acara per sesi. | `CBT_PROCTOR_REPORT_DUPLICATE` | Ada |
| R-08 | Percobaan dikumpulkan saat durasi habis atau sesi ditutup; jawaban tersimpan tetap dinilai. | `finish_overdue` | Ada |
| R-09 | Token wajib saat mulai, kecuali kuis kelas daring. | `CBT_TOKEN_INVALID`, `needs_token` | Ada |
| R-10 | Bank yang dibagikan disalin dulu; bank asalnya tidak bisa diubah lembaga lain. | `shared_banks` | Ada |

## 12. Hak Akses

Guru: `TeachingWrite` (bank, soal, penilaian) dan `TeachingRead` (percobaan). Penyelenggara: `AcademicWrite` (ujian, sesi, berita acara). Pengawas: `AcademicRead`
(percobaan). Peserta: `SelfService` lewat `/portal/cbt` (konteks siswa). Daftar bank/ujian/sesi: kode hanya login.

## 13. Integrasi, Audit, dan Notifikasi

`academic` (rombel, buku nilai T-053), `students`, `id_cards` (kartu peserta, target), `cbt-lan-node`.
Audit gateway (kunci jawaban `answer_key` disensor dari audit). Notifikasi (target): peserta — ujian dibuka;
guru — esai menunggu nilai.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | ~~UI penyusun, pengawas, dan ruang ujian belum ada.~~ | Selesai | P1 | K-80 |
| G-02 | ~~Penilaian esai manual belum ada.~~ | Selesai | P1 | K-80 |
| G-03 | ~~Durasi tidak ditegakkan server.~~ | Selesai | P1 | K-80 |
| G-04 | Paket LAN terenkripsi belum ada. | Mode LAN tidak aman. | P2 | BR-CBT-01 |
| G-05 | Ubah soal/ujian, impor soal belum ada. | — | P2 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `cbt` |
| Nama manifest | Ujian CBT |
| Tier | Plugin |
| Kategori | Web & Pembelajaran (`WebAndLearning`) |
| Crate | `mod-cbt` |
| Prefix API | `/api/v1/cbt`, `/api/v1/portal/cbt` |
| Prasyarat (informasi, tidak ditegakkan) | `academic`, `students` |
| Peran terkait | — |
| UI web generik `/modules/cbt` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/web/exams/ExamRoom.svelte`, `frontend/apps/web/src/lib/modules/web/exams/MyExams.svelte`, `frontend/apps/web/src/lib/modules/web/exams/QuestionMedia.svelte`, `frontend/apps/web/src/lib/modules/web/panels/AttemptGradingPanel.svelte`, `frontend/apps/web/src/lib/modules/web/screens/SharedBanks.svelte` |
| Jumlah endpoint / tabel | 25 / 8 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| PATCH | `/cbt/questions/{id}` | `update_question` | staff | TeachingWrite | CreateQuestionRequest | `QuestionRow` | gateway | — |
| DELETE | `/cbt/questions/{id}` | `delete_question` | staff | TeachingWrite | path:Uuid | `Value` | gateway | — |
| GET | `/cbt/exams` | `list_exams` | staff | AcademicRead | KeysetQuery | halaman `ExamRow` | — | — |
| POST | `/cbt/exams` | `create_exam` | staff | AcademicWrite | CreateExamRequest | `ExamRow` | gateway | — |
| GET | `/cbt/exams/{id}/sessions` | `list_sessions` | staff | AcademicRead | KeysetQuery | halaman `SessionRow` | — | — |
| POST | `/cbt/exams/{id}/sessions` | `create_session` | staff | AcademicWrite | CreateSessionRequest | `SessionRow` | gateway | — |
| GET | `/cbt/sessions` | `list_all_sessions` | staff | AcademicRead | SessionFilter | halaman `SessionRow` | — | — |
| POST | `/cbt/sessions/{id}/status` | `set_session_status` | staff | AcademicWrite | SessionStatusRequest | `SessionRow` | gateway | — |
| GET | `/cbt/sessions/{id}/attempts` | `list_attempts` | staff | TeachingRead | KeysetQuery | halaman `AttemptRow` | — | — |
| GET | `/cbt/attempts` | `list_all_attempts` | staff | TeachingRead | KeysetQuery | halaman `AttemptRow` | — | — |
| POST | `/cbt/sessions/{id}/proctor-report` | `proctor_report` | staff | AcademicWrite | ProctorReportRequest | `Value` | gateway | — |
| GET | `/cbt/shared-banks` | `list_shared_banks` | staff | AcademicRead | KeysetQuery | halaman `SharedBankRow` | — | — |
| POST | `/cbt/shared-banks/{id}/copy` | `copy_shared_bank` | staff | TeachingWrite | path:Uuid | `BankRow` | gateway | — |
| GET | `/cbt/attempts/{id}/answers` | `attempt_answers` | staff | TeachingWrite | path:Uuid | `AnswerSheet` | — | — |
| POST | `/cbt/attempts/{id}/grade` | `grade_attempt` | staff | TeachingWrite | GradeRequest | `AnswerSheet` | domain + gateway | — |
| GET | `/cbt/anti-cheat-events` | `list_events` | staff | AcademicRead | ListQuery | halaman `Value` | — | — |
| POST | `/portal/cbt/sessions/{id}/attempts` | `start_attempt` | portal | SelfService; identitas: current_student | StartAttemptRequest | `AttemptRow` | gateway | — |
| GET | `/portal/cbt/attempts` | `portal_attempts` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | halaman `Value` | — | — |
| GET | `/portal/cbt/sessions/{id}/questions` | `participant_questions` | portal | SelfService; identitas: current_student | KeysetQuery | halaman `ParticipantQuestion` | — | — |
| POST | `/portal/cbt/attempts/{id}/submit` | `submit_attempt` | portal | SelfService; identitas: current_student | SubmitAttemptRequest | `AttemptRow` | gateway | — |
| POST | `/portal/cbt/attempts/{id}/anti-cheat` | `log_anti_cheat` | portal | SelfService; identitas: current_student | AntiCheatRequest | `Value` | gateway | — |
| GET | `/portal/cbt/exams` | `my_exams` | portal | PortalSelf; identitas: current_student | — | daftar `MyExam` | — | — |
| GET | `/portal/cbt/sessions/{id}/room` | `enter_room` | portal | PortalSelf; identitas: current_student | path:Uuid | `ExamRoom` | — | — |
| POST | `/portal/cbt/sessions/{id}/questions/{question_id}/media` | `media` | portal | PortalSelf; identitas: current_student | — | `MediaLinkDto` | gateway | — |
| PUT | `/portal/cbt/attempts/{id}/answers` | `save_answers` | portal | PortalSelf; identitas: current_student | SaveAnswersRequest | `SavedAnswers` | gateway | — |

### A.3 DTO request

**`CreateQuestionRequest`** — dipakai `PATCH /cbt/questions/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `question_type` | `String` | ya | — |
| `prompt` | `String` | ya | — |
| `options` | `Option<Value>` | tidak | — |
| `answer_key` | `Option<Value>` | tidak | — |
| `media_key` | `Option<String>` | tidak | — |

**`KeysetQuery`** — dipakai `GET /cbt/exams`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateExamRequest`** — dipakai `POST /cbt/exams`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `bank_id` | `Uuid` | ya | — |
| `title` | `String` | ya | — |
| `starts_at` | `String` | ya | — |
| `ends_at` | `String` | ya | — |
| `duration_minutes` | `i16` | ya | — |
| `mode` | `Option<String>` | tidak | — |

**`CreateSessionRequest`** — dipakai `POST /cbt/exams/{id}/sessions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `study_group_id` | `Uuid` | ya | — |
| `room` | `Option<String>` | tidak | — |
| `mode` | `Option<String>` | tidak | — |

**`SessionFilter`** — dipakai `GET /cbt/sessions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `exam_id` | `Option<Uuid>` | tidak | — |

**`SessionStatusRequest`** — dipakai `POST /cbt/sessions/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`ProctorReportRequest`** — dipakai `POST /cbt/sessions/{id}/proctor-report`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `notes` | `String` | ya | — |
| `signed_document_key` | `Option<String>` | tidak | — |

**`GradeRequest`** — dipakai `POST /cbt/attempts/{id}/grade`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `scores` | `Vec<GivenPoints>` | ya | — |

**`ListQuery`** — dipakai `GET /cbt/anti-cheat-events`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `q` | `Option<String>` | tidak | — |
| `sort` | `Option<String>` | tidak | — |
| `dir` | `Option<String>` | tidak | — |
| `archived` | `Option<bool>` | tidak | — |
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`StartAttemptRequest`** — dipakai `POST /portal/cbt/sessions/{id}/attempts`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `token` | `String` | tidak | The exam token the proctor reads out in the room; a quiz has none. |

**`SubmitAttemptRequest`** — dipakai `POST /portal/cbt/attempts/{id}/submit`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `answers` | `Vec<AnswerInput>` | tidak | — |

**`AntiCheatRequest`** — dipakai `POST /portal/cbt/attempts/{id}/anti-cheat`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `event_type` | `String` | ya | — |
| `detail` | `Option<String>` | tidak | — |

**`SaveAnswersRequest`** — dipakai `PUT /portal/cbt/attempts/{id}/answers`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `answers` | `Vec<AnswerInput>` | ya | — |

### A.4 DTO response

- **`QuestionRow`**: `id`, `bank_id`, `question_type`, `prompt`, `options`, `answer_key`, `media_key`?, `created_at`
- **`ExamRow`**: `id`, `bank_id`, `title`, `starts_at`, `ends_at`, `duration_minutes`, `mode`, `token`, `created_at`
- **`SessionRow`**: `id`, `exam_id`, `study_group_id`, `room`?, `mode`, `status`, `created_at`
- **`AttemptRow`**: `id`, `session_id`, `student_id`, `started_at`, `submitted_at`?, `score`?, `status`
- **`SharedBankRow`**: `id`, `name`, `subject`, `institution_name`, `question_count`
- **`BankRow`**: `id`, `name`, `subject`, `shared_with_foundation`, `created_at`
- **`AnswerSheet`**: `attempt_id`, `status`, `score`?, `items`
- **`ParticipantQuestion`**: `id`, `question_type`, `prompt`, `options`, `media_key`?
- **`MyExam`**: `session_id`, `title`, `subject`, `room`?, `starts_at`, `ends_at`, `duration_minutes`, `question_count`, `needs_token`, `submitted_at`?, `score`?, `state`
- **`ExamRoom`**: `attempt_id`, `title`, `subject`, `started_at`, `deadline_at`, `now`, `answers`
- **`SavedAnswers`**: `saved_at`, `deadline_at`

### A.5 Tabel dan kolom

**`cbt_anti_cheat_events`** — migrasi `20261209000060_fase4_cbt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `attempt_id` | `UUID` | ya | — | — | `cbt_student_attempts` |
| `event_type` | `VARCHAR(40)` | ya | — | — | — |
| `detail` | `VARCHAR(200)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`cbt_attempt_answers`** — migrasi `20261210000016_cbt_server_grading.sql`; RLS: ya; T-050: jawaban peserta disimpan per soal; skor dihitung server dari answer_key.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `attempt_id` | `UUID` | ya | — | — | `cbt_student_attempts` |
| `question_id` | `UUID` | ya | — | — | `cbt_questions` |
| `answer` | `JSONB` | ya | — | — | — |
| `is_correct` | `BOOLEAN` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `manual_score` | `NUMERIC(5, 2)` | tidak | — | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (attempt_id, question_id)`

**`cbt_exam_sessions`** — migrasi `20261209000060_fase4_cbt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `exam_id` | `UUID` | ya | — | — | `cbt_exams` |
| `study_group_id` | `UUID` | ya | — | — | `edu_study_groups` |
| `room` | `VARCHAR(60)` | tidak | — | — | — |
| `mode` | `VARCHAR(20)` | ya | 'ONLINE' | `ONLINE`, `LAN_SYNC` | — |
| `status` | `VARCHAR(20)` | ya | 'SCHEDULED' | `SCHEDULED`, `OPEN`, `CLOSED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (exam_id, study_group_id)`

**`cbt_exams`** — migrasi `20261209000060_fase4_cbt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `bank_id` | `UUID` | ya | — | — | `cbt_question_banks` |
| `title` | `VARCHAR(120)` | ya | — | — | — |
| `starts_at` | `TIMESTAMPTZ` | ya | — | — | — |
| `ends_at` | `TIMESTAMPTZ` | ya | — | — | — |
| `duration_minutes` | `SMALLINT` | ya | — | — | — |
| `mode` | `VARCHAR(20)` | ya | 'ONLINE' | `ONLINE`, `LAN_SYNC` | — |
| `token` | `VARCHAR(12)` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`cbt_proctor_reports`** — migrasi `20261209000060_fase4_cbt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `session_id` | `UUID` | ya | — | — | `cbt_exam_sessions` |
| `notes` | `TEXT` | ya | — | — | — |
| `signed_document_key` | `VARCHAR(200)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (session_id)`

**`cbt_question_banks`** — migrasi `20261209000060_fase4_cbt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(80)` | ya | — | — | — |
| `subject` | `VARCHAR(80)` | ya | — | — | — |
| `shared_with_foundation` | `BOOLEAN` | ya | FALSE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, name)`

**`cbt_questions`** — migrasi `20261209000060_fase4_cbt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `bank_id` | `UUID` | ya | — | — | `cbt_question_banks` |
| `question_type` | `VARCHAR(30)` | ya | — | `SINGLE_CHOICE`, `MULTIPLE_CHOICE`, `MATCHING`, `SHORT_ANSWER`, `ESSAY` | — |
| `prompt` | `TEXT` | ya | — | — | — |
| `options` | `JSONB` | ya | '[]' | — | — |
| `answer_key` | `JSONB` | ya | '{}' | — | — |
| `media_key` | `VARCHAR(200)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`cbt_student_attempts`** — migrasi `20261209000060_fase4_cbt.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `session_id` | `UUID` | ya | — | — | `cbt_exam_sessions` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `started_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `submitted_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `score` | `NUMERIC(6, 2)` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'IN_PROGRESS' | `IN_PROGRESS`, `SUBMITTED`, `GRADED` | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (session_id, student_id)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `cbt_anti_cheat_events.attempt_id` | `cbt_student_attempts` | `cbt` | tidak |
| `cbt_attempt_answers.attempt_id` | `cbt_student_attempts` | `cbt` | tidak |
| `cbt_attempt_answers.question_id` | `cbt_questions` | `cbt` | tidak |
| `cbt_exam_sessions.exam_id` | `cbt_exams` | `cbt` | tidak |
| `cbt_exam_sessions.study_group_id` | `edu_study_groups` | `academic` | ya |
| `cbt_exams.bank_id` | `cbt_question_banks` | `cbt` | tidak |
| `cbt_proctor_reports.session_id` | `cbt_exam_sessions` | `cbt` | tidak |
| `cbt_questions.bank_id` | `cbt_question_banks` | `cbt` | tidak |
| `cbt_student_attempts.session_id` | `cbt_exam_sessions` | `cbt` | tidak |
| `cbt_student_attempts.student_id` | `mod_students` | `students` | ya |
| `cbt_student_attempts.person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `CBT_ATTEMPT_DUPLICATE` | FR-EDU-08 | Siswa sudah memulai percobaan untuk sesi ini. | POST /portal/cbt/sessions/{id}/attempts |
| `CBT_ATTEMPT_NOT_FOUND` | — | Hasil ujian tidak ditemukan. | GET /cbt/attempts/{id}/answers; GET /portal/cbt/sessions/{id}/room; POST /cbt/attempts/{id}/grade; POST /portal/cbt/attempts/{id}/anti-cheat; POST /portal/cbt/attempts/{id}/submit; POST /portal/cbt/sessions/{id}/questions/{question_id}/media; PUT /portal/cbt/attempts/{id}/answers |
| `CBT_ATTEMPT_NOT_OPEN` | FR-EDU-08 | Mulai percobaan pada sesi yang sedang dibuka terlebih dahulu. | GET /portal/cbt/sessions/{id}/questions |
| `CBT_ATTEMPT_NOT_SUBMITTED` | — | Siswa masih mengerjakan ujian ini. Nilai setelah dikumpulkan. | POST /cbt/attempts/{id}/grade |
| `CBT_BANK_DUPLICATE` | FR-EDU-08 | Bank soal dengan nama ini sudah ada di lembaga Anda. Ubah dulu namanya bila ingin menyalin lagi. | POST /cbt/shared-banks/{id}/copy |
| `CBT_BANK_NOT_FOUND` | — | Bank soal tidak ditemukan. | POST /cbt/exams; POST /cbt/shared-banks/{id}/copy |
| `CBT_DURATION_INVALID` | FR-EDU-08 | duration_minutes harus 1-600. | POST /cbt/exams |
| `CBT_EVENT_INVALID` | FR-EDU-08 | event_type wajib, maks 40 karakter. | POST /portal/cbt/attempts/{id}/anti-cheat |
| `CBT_EXAM_NOT_FOUND` | — | Ujian tidak ditemukan. | POST /cbt/exams/{id}/sessions |
| `CBT_GROUP_NOT_FOUND` | — | Rombel tidak ditemukan. | POST /cbt/exams/{id}/sessions |
| `CBT_NOTES_INVALID` | FR-EDU-08 | Catatan wajib, maks 4000 karakter. | POST /cbt/sessions/{id}/proctor-report |
| `CBT_OUTSIDE_SCHEDULE` | FR-EDU-08 | Jam ujian belum tiba. | POST /portal/cbt/sessions/{id}/attempts |
| `CBT_POINTS_INVALID` | — | Poin harus 0 sampai 100. | POST /cbt/attempts/{id}/grade |
| `CBT_PROCTOR_REPORT_DUPLICATE` | FR-EDU-08 | Berita acara untuk sesi ini sudah ada. | POST /cbt/sessions/{id}/proctor-report |
| `CBT_QUESTION_ANSWERED` | FR-EDU-08 | — | DELETE /cbt/questions/{id}; PATCH /cbt/questions/{id} |
| `CBT_QUESTION_IN_EXAM` | FR-EDU-08 | Ujian dengan bank soal ini sedang berlangsung. Tutup sesinya sebelum mengubah soal. | DELETE /cbt/questions/{id}; PATCH /cbt/questions/{id} |
| `CBT_QUESTION_NOT_ANSWERED` | — | Soal yang tidak dijawab siswa tidak dapat diberi poin. | POST /cbt/attempts/{id}/grade |
| `CBT_QUESTION_NOT_FOUND` | — | Soal tidak ditemukan. | DELETE /cbt/questions/{id}; PATCH /cbt/questions/{id} |
| `CBT_RANGE_INVALID` | FR-EDU-08 | ends_at harus setelah starts_at. | POST /cbt/exams |
| `CBT_SESSION_DUPLICATE` | FR-EDU-08 | Sesi ujian untuk rombel ini sudah ada. | POST /cbt/exams/{id}/sessions |
| `CBT_SESSION_NOT_FOUND` | — | Sesi ujian tidak ditemukan. | POST /cbt/sessions/{id}/proctor-report; POST /cbt/sessions/{id}/status; POST /portal/cbt/sessions/{id}/attempts |
| `CBT_SESSION_NOT_OPEN` | FR-EDU-08 | Sesi ujian belum dibuka atau sudah ditutup. | POST /portal/cbt/sessions/{id}/attempts |
| `CBT_STUDENT_NOT_IN_GROUP` | FR-EDU-08 | Siswa bukan anggota rombel sesi ujian ini. | POST /portal/cbt/sessions/{id}/attempts |
| `CBT_TIME_UP` | FR-EDU-08 | Waktu ujian sudah habis. | PUT /portal/cbt/attempts/{id}/answers |
| `CBT_TITLE_INVALID` | FR-EDU-08 | Judul ujian wajib, maks 120 karakter. | POST /cbt/exams |
| `CBT_TOKEN_INVALID` | — | Token ujian salah. Tanyakan token kepada pengawas. | POST /portal/cbt/sessions/{id}/attempts |
| `FILE_NOT_FOUND` | — | Soal ini tidak punya berkas. | POST /portal/cbt/sessions/{id}/questions/{question_id}/media |

### A.8 Konfigurasi UI web generik

Judul: **Ujian CBT** — layar `/cbt/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `bank-soal` | Bank soal | `cbt_question_banks` | ya |
| `bank-bersama` | Bank dari lembaga lain | `cbt_question_banks` | ya |
| `soal` | Soal | `cbt_questions` | tidak (tab anak/tautan) |
| `ujian` | Ujian | `cbt_exams` | ya |
| `sesi` | Sesi & pengawasan | `cbt_exam_sessions` | ya |
| `percobaan` | Hasil ujian | `cbt_student_attempts` | ya |
| `berita-acara` | Berita acara | `cbt_proctor_reports` | tidak (tab anak/tautan) |

<!-- AUTO:END -->
