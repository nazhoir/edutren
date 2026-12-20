# Portal Jurnal Ilmiah — `journal`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `journal` |
| Nama tampil | Jurnal Ilmiah |
| Tier / kategori | Plugin / Perguruan Tinggi |
| Prefix API | `/api/v1/journal` |
| Crate | `mod-journal` |
| Rute web | `/modules/journal` (UI generik); publik `/journals` (ada; detail `/journals/{slug}` target) |
| Menu | Plugin › Perguruan Tinggi › Jurnal Ilmiah |
| Status implementasi | Backend: jurnal (ISSN/e-ISSN, prefiks DOI, tautan OJS), terbitan (volume/nomor/tahun), naskah, paket review (blind), penugasan & penyelesaian review, status naskah. UI web: **belum ada**. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Pengelolaan jurnal kampus gaya OJS: naskah masuk, telaah sejawat (double-blind), keputusan
editor, penempatan di terbitan, dan publikasi dengan DOI.

**Termasuk.** Jurnal, terbitan, naskah, reviewer, rekomendasi, keputusan, publikasi, DOI (target), portal publik.

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Jurnal | Nama unik; minimal ISSN atau e-ISSN; prefiks DOI; URL OJS. | Ada | FR-PT-03 |
| F-02 | Terbitan | Volume/nomor positif, tahun 1900–2200, unik per jurnal. | Ada | FR-PT-03 |
| F-03 | Naskah | Judul, abstrak, penulis + e-mail, double-blind (default), terbitan opsional. | Ada | FR-PT-03 |
| F-04 | Paket review blind | Paket naskah tanpa identitas penulis untuk reviewer. | Ada | FR-PT-03 |
| F-05 | Penugasan reviewer | Reviewer unik per naskah, tenggat. | Ada | FR-PT-03 |
| F-06 | Selesaikan review | Rekomendasi ACCEPT/MINOR/MAJOR/REJECT + komentar; sekali. | Ada | FR-PT-03 |
| F-07 | Keputusan editor | SUBMITTED → UNDER_REVIEW → ACCEPTED/REJECTED → PUBLISHED (wajib terbitan). | Ada | FR-PT-03 |
| F-08 | Pengiriman oleh penulis | Penulis eksternal mengirim naskah dari portal publik. | Belum (kode: `AcademicWrite`) | — |
| F-09 | Akun reviewer | Reviewer sebagai pengguna/tautan bertoken. | Belum (`reviewer_ref` teks) | — |
| F-10 | Berkas naskah & revisi | Unggah naskah, versi revisi. | Belum | — |
| F-11 | DOI & portal publik | Registrasi DOI (Crossref), halaman artikel publik. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Jurnal | `jrn_journals` | unik `(scope_id, name)` | — |
| Terbitan | `jrn_issues` | unik `(journal_id, volume, number, year)` | terbit (`published_on`) |
| Naskah | `jrn_submissions` | — | `SUBMITTED`, `UNDER_REVIEW`, `ACCEPTED`, `REJECTED`, `PUBLISHED` |
| Review | `jrn_peer_reviews` | unik `(submission_id, reviewer_ref)` | selesai (`completed_at`); rekomendasi 4 nilai |

Relasi: terbitan → jurnal; naskah → jurnal, terbitan (opsional); review → naskah.

```mermaid
erDiagram
    jrn_journals ||--o{ jrn_issues : terbitan
    jrn_journals ||--o{ jrn_submissions : naskah
    jrn_issues ||--o{ jrn_submissions : ditempatkan
    jrn_submissions ||--o{ jrn_peer_reviews : review
```

## 5. Halaman dan UI

Semua **Belum**.

| ID | Rute web | Jenis | Izin lihat |
|---|---|---|---|
| H-01 | `/modules/journal` | list jurnal + terbitan | `AcademicRead` |
| H-02 | `/modules/journal/submissions` | list (kanban per status; filter jurnal) | editor |
| H-03 | `/modules/journal/submissions/{id}` | detail (metadata, reviewer + rekomendasi, keputusan, penempatan terbitan) | editor |
| H-04 | `/review/{token}` (target, belum ada di kode) | custom (paket blind + form rekomendasi) | reviewer |
| H-05 | `/journals/{slug}` (publik; daftar `/journals` ada, detail target) | terbitan & artikel | publik |
| H-06 | `/journals/{slug}/kirim` (publik, target) | form kirim naskah | penulis |

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Jurnal | `POST /journal/journals` | Nama (ya, ≤200), ISSN / e-ISSN (salah satu wajib), Prefiks DOI, URL OJS | `JOURNAL_NAME_INVALID`, `JOURNAL_ISSN_REQUIRED`, `JOURNAL_DUPLICATE` (FR-PT-03) | Ada (API) |
| FM-02 Terbitan | `POST /journal/journals/{id}/issues` | Volume (ya), Nomor (ya), Tahun (ya), Tanggal terbit | `JOURNAL_ISSUE_INVALID`, `JOURNAL_NOT_FOUND`, `JOURNAL_ISSUE_DUPLICATE` | Ada (API) |
| FM-03 Naskah | `POST /journal/submissions` | Jurnal (ya), Terbitan, Judul (ya, ≤300), Abstrak (ya), Nama & e-mail penulis (ya), Double-blind | `JOURNAL_TITLE_INVALID`, `JOURNAL_ABSTRACT_INVALID`, `JOURNAL_AUTHOR_INVALID`, `JOURNAL_EMAIL_INVALID`, `JOURNAL_ISSUE_NOT_FOUND` | Ada (API) |
| FM-04 Keputusan | `POST /journal/submissions/{id}/status` | Status (ya) | `JOURNAL_ISSUE_REQUIRED` untuk PUBLISHED, `JOURNAL_SUBMISSION_NOT_FOUND` | Ada (API) |
| FM-05 Tugaskan reviewer | `POST /journal/submissions/{id}/reviews` | Reviewer (ya, ≤80; target picker pengguna), Tenggat | `JOURNAL_REVIEWER_INVALID`, `JOURNAL_REVIEWER_DUPLICATE` | Ada (API) |
| FM-06 Selesaikan review | `POST /journal/submissions/{id}/reviews/{review_id}/complete` | Rekomendasi (ya), Komentar | `JOURNAL_REVIEW_NOT_PENDING` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Jurnal: lihat/tambah | login / `AcademicWrite` | `GET /journal/journals`, `POST /journal/journals` | Ada (API) |
| A-02 | Terbitan: lihat/tambah | login / `AcademicWrite` | `GET /journal/journals/{id}/issues`, `POST /journal/journals/{id}/issues` | Ada (API) |
| A-03 | Naskah: lihat/kirim | login / `AcademicWrite` | `GET /journal/submissions`, `POST /journal/submissions` | Ada (API) |
| A-04 | Putuskan naskah | `Approve` | `POST /journal/submissions/{id}/status` | Ada (API) |
| A-05 | Paket review (blind) | login | `GET /journal/submissions/{id}/review-package` | Ada (API) |
| A-06 | Lihat/tugaskan reviewer | login / `AcademicWrite` | `GET /journal/submissions/{id}/reviews`, `POST /journal/submissions/{id}/reviews` | Ada (API) |
| A-07 | Selesaikan review | `AcademicWrite` | `POST /journal/submissions/{id}/reviews/{review_id}/complete` | Ada (API) |
| A-08 | Ubah jurnal/naskah | `AcademicWrite` | target `PATCH …/{id}` | Belum |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Terbitkan satu terbitan | Semua naskah ACCEPTED pada terbitan → PUBLISHED sekaligus. | Belum |
| B-02 | Ekspor metadata | Crossref XML / OAI untuk terbitan. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Jurnal | Ada | Ada | — | Belum | Belum |
| Terbitan | Ada | Ada | — | Belum | Belum (hanya tanpa naskah) |
| Naskah | Ada | Ada (filter jurnal/status) | paket review Ada | status Ada; isi Belum | Tidak boleh setelah review |
| Review | Ada | Ada | — | selesai Ada | Tidak boleh |

## 10. Alur Status

```mermaid
stateDiagram-v2
    [*] --> SUBMITTED
    SUBMITTED --> UNDER_REVIEW
    UNDER_REVIEW --> ACCEPTED
    UNDER_REVIEW --> REJECTED
    ACCEPTED --> PUBLISHED: wajib terbitan
```

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Jurnal wajib ISSN atau e-ISSN; nama unik. | `JOURNAL_ISSN_REQUIRED`, `JOURNAL_DUPLICATE` | Ada |
| R-02 | Terbitan unik volume/nomor/tahun. | `JOURNAL_ISSUE_DUPLICATE` | Ada |
| R-03 | PUBLISHED wajib ditempatkan di terbitan. | `JOURNAL_ISSUE_REQUIRED` (FR-PT-03) | Ada |
| R-04 | Reviewer unik per naskah; review diselesaikan sekali. | `JOURNAL_REVIEWER_DUPLICATE`, `JOURNAL_REVIEW_NOT_PENDING` | Ada |
| R-05 | Paket review menyembunyikan identitas penulis bila double-blind. | `review_package` | Ada |

## 12. Hak Akses

Editor: `AcademicWrite`/`Approve`. Reviewer & penulis eksternal: target tautan bertoken/akun portal. Baca: kode hanya login.

## 13. Integrasi, Audit, dan Notifikasi

`repository` (publikasi dosen, target), `lppm_activities` (luaran publikasi). Audit gateway. Notifikasi
(target): reviewer — penugasan & tenggat; penulis — keputusan.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI editor, reviewer, portal publik belum ada. | Jurnal tidak dapat dikelola. | P2 | T-111 |
| G-02 | Penulis & reviewer eksternal tidak punya jalur akses. | Alur OJS tidak berjalan. | P2 | — |
| G-03 | Berkas naskah, revisi, DOI belum ada. | — | P3 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `journal` |
| Nama manifest | Portal Jurnal Ilmiah |
| Tier | Plugin |
| Kategori | Perguruan Tinggi (`HigherEducation`) |
| Crate | `mod-journal` |
| Prefix API | `/api/v1/journal` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/journal` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 11 / 4 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/journal/journals` | `list_journals` | staff | AcademicRead + ContentPublish | — | daftar `JournalRow` | — | — |
| POST | `/journal/journals` | `create_journal` | staff | AcademicWrite | CreateJournalRequest | `JournalRow` | gateway | — |
| GET | `/journal/journals/{id}/issues` | `list_issues` | staff | AcademicRead + ContentPublish | KeysetQuery | halaman `IssueRow` | — | — |
| POST | `/journal/journals/{id}/issues` | `create_issue` | staff | AcademicWrite | CreateIssueRequest | `IssueRow` | gateway | — |
| GET | `/journal/submissions` | `list_submissions` | staff | AcademicRead + ContentPublish | SubmissionQuery | halaman `SubmissionRow` | — | — |
| POST | `/journal/submissions` | `create_submission` | staff | AcademicWrite | CreateSubmissionRequest | `SubmissionRow` | gateway | — |
| POST | `/journal/submissions/{id}/status` | `set_submission_status` | staff | Approve | StatusRequest | `SubmissionRow` | gateway | — |
| GET | `/journal/submissions/{id}/review-package` | `review_package` | staff | AcademicRead + ContentPublish | path:Uuid | `ReviewPackage` | — | — |
| GET | `/journal/submissions/{id}/reviews` | `list_reviews` | staff | AcademicRead + ContentPublish | KeysetQuery | halaman `ReviewRow` | — | — |
| POST | `/journal/submissions/{id}/reviews` | `create_review` | staff | AcademicWrite | CreateReviewRequest | `ReviewRow` | gateway | — |
| POST | `/journal/submissions/{id}/reviews/{review_id}/complete` | `complete_review` | staff | AcademicWrite | CompleteReviewRequest | `ReviewRow` | gateway | — |

### A.3 DTO request

**`CreateJournalRequest`** — dipakai `POST /journal/journals`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `issn` | `Option<String>` | tidak | — |
| `eissn` | `Option<String>` | tidak | — |
| `doi_prefix` | `Option<String>` | tidak | — |
| `ojs_url` | `Option<String>` | tidak | — |

**`KeysetQuery`** — dipakai `GET /journal/journals/{id}/issues`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateIssueRequest`** — dipakai `POST /journal/journals/{id}/issues`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `volume` | `i16` | ya | — |
| `number` | `i16` | ya | — |
| `year` | `i16` | ya | — |
| `published_on` | `Option<String>` | tidak | — |

**`SubmissionQuery`** — dipakai `GET /journal/submissions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `journal_id` | `Option<Uuid>` | tidak | — |
| `status` | `Option<String>` | tidak | — |

**`CreateSubmissionRequest`** — dipakai `POST /journal/submissions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `journal_id` | `Uuid` | ya | — |
| `issue_id` | `Option<Uuid>` | tidak | — |
| `title` | `String` | ya | — |
| `abstract_text` | `String` | ya | — |
| `author_name` | `String` | ya | — |
| `author_email` | `String` | ya | — |
| `double_blind` | `Option<bool>` | tidak | — |

**`StatusRequest`** — dipakai `POST /journal/submissions/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`CreateReviewRequest`** — dipakai `POST /journal/submissions/{id}/reviews`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `reviewer_ref` | `String` | ya | — |
| `due_on` | `Option<String>` | tidak | — |

**`CompleteReviewRequest`** — dipakai `POST /journal/submissions/{id}/reviews/{review_id}/complete`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `recommendation` | `String` | ya | — |
| `comments` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`JournalRow`**: `id`, `name`, `issn`?, `eissn`?, `doi_prefix`?, `ojs_url`?, `created_at`
- **`IssueRow`**: `id`, `journal_id`, `volume`, `number`, `year`, `published_on`?, `created_at`
- **`SubmissionRow`**: `id`, `journal_id`, `issue_id`?, `title`, `abstract_text`, `author_name`, `author_email`, `double_blind`, `status`, `submitted_at`
- **`ReviewPackage`**: `submission_id`, `title`, `abstract_text`, `author`?
- **`ReviewRow`**: `id`, `submission_id`, `reviewer_ref`, `recommendation`?, `comments`?, `due_on`?, `completed_at`?, `created_at`

### A.5 Tabel dan kolom

**`jrn_issues`** — migrasi `20261209000150_fase5_journal.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `journal_id` | `UUID` | ya | — | — | `jrn_journals` |
| `volume` | `SMALLINT` | ya | — | — | — |
| `number` | `SMALLINT` | ya | — | — | — |
| `year` | `SMALLINT` | ya | — | — | — |
| `published_on` | `DATE` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (journal_id, volume, number, year)`

**`jrn_journals`** — migrasi `20261209000150_fase5_journal.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(200)` | ya | — | — | — |
| `issn` | `VARCHAR(20)` | tidak | — | — | — |
| `eissn` | `VARCHAR(20)` | tidak | — | — | — |
| `doi_prefix` | `VARCHAR(40)` | tidak | — | — | — |
| `ojs_url` | `VARCHAR(300)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, name)`

**`jrn_peer_reviews`** — migrasi `20261209000150_fase5_journal.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `submission_id` | `UUID` | ya | — | — | `jrn_submissions` |
| `reviewer_ref` | `VARCHAR(80)` | ya | — | — | — |
| `recommendation` | `VARCHAR(20)` | tidak | — | `ACCEPT`, `MINOR_REVISION`, `MAJOR_REVISION`, `REJECT` | — |
| `comments` | `TEXT` | tidak | — | — | — |
| `due_on` | `DATE` | tidak | — | — | — |
| `completed_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (submission_id, reviewer_ref)`

**`jrn_submissions`** — migrasi `20261209000150_fase5_journal.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `journal_id` | `UUID` | ya | — | — | `jrn_journals` |
| `issue_id` | `UUID` | tidak | — | — | `jrn_issues` |
| `title` | `VARCHAR(300)` | ya | — | — | — |
| `abstract` | `TEXT` | ya | — | — | — |
| `author_name` | `VARCHAR(200)` | ya | — | — | — |
| `author_email` | `VARCHAR(200)` | ya | — | — | — |
| `double_blind` | `BOOLEAN` | ya | TRUE | — | — |
| `status` | `VARCHAR(20)` | ya | 'SUBMITTED' | `SUBMITTED`, `UNDER_REVIEW`, `ACCEPTED`, `REJECTED`, `PUBLISHED` | — |
| `submitted_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `jrn_issues.journal_id` | `jrn_journals` | `journal` | tidak |
| `jrn_peer_reviews.submission_id` | `jrn_submissions` | `journal` | tidak |
| `jrn_submissions.journal_id` | `jrn_journals` | `journal` | tidak |
| `jrn_submissions.issue_id` | `jrn_issues` | `journal` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `JOURNAL_ABSTRACT_INVALID` | FR-PT-03 | Abstrak wajib diisi. | POST /journal/submissions |
| `JOURNAL_AUTHOR_INVALID` | FR-PT-03 | Nama penulis wajib diisi. | POST /journal/submissions |
| `JOURNAL_DUPLICATE` | FR-PT-03 | Nama jurnal sudah ada pada ruang kerja ini. | POST /journal/journals |
| `JOURNAL_EMAIL_INVALID` | FR-PT-03 | Email penulis wajib diisi. | POST /journal/submissions |
| `JOURNAL_ISSN_REQUIRED` | FR-PT-03 | Minimal ISSN atau e-ISSN wajib diisi. | POST /journal/journals |
| `JOURNAL_ISSUE_DUPLICATE` | FR-PT-03 | Terbitan volume/nomor/tahun itu sudah ada. | POST /journal/journals/{id}/issues |
| `JOURNAL_ISSUE_INVALID` | FR-PT-03 | Volume/nomor harus positif dan tahun 1900-2200. | POST /journal/journals/{id}/issues |
| `JOURNAL_ISSUE_NOT_FOUND` | — | Terbitan tidak ditemukan pada ruang kerja ini. | POST /journal/submissions |
| `JOURNAL_ISSUE_REQUIRED` | FR-PT-03 | Naskah harus ditempatkan pada terbitan sebelum PUBLISHED. | POST /journal/submissions/{id}/status |
| `JOURNAL_NAME_INVALID` | FR-PT-03 | Nama jurnal wajib diisi, maksimal 200 karakter. | POST /journal/journals |
| `JOURNAL_NOT_FOUND` | — | Jurnal tidak ditemukan pada ruang kerja ini. | POST /journal/journals/{id}/issues; POST /journal/submissions |
| `JOURNAL_REVIEWER_DUPLICATE` | FR-PT-03 | Reviewer itu sudah ditugaskan pada naskah ini. | POST /journal/submissions/{id}/reviews |
| `JOURNAL_REVIEWER_INVALID` | FR-PT-03 | Reviewer wajib diisi, maksimal 80 karakter. | POST /journal/submissions/{id}/reviews |
| `JOURNAL_REVIEW_NOT_PENDING` | FR-PT-03 | Review tidak ditemukan atau sudah selesai. | POST /journal/submissions/{id}/reviews/{review_id}/complete |
| `JOURNAL_SUBMISSION_NOT_FOUND` | — | Naskah tidak ditemukan pada ruang kerja ini. | GET /journal/submissions/{id}/review-package; POST /journal/submissions/{id}/reviews; POST /journal/submissions/{id}/status |
| `JOURNAL_TITLE_INVALID` | FR-PT-03 | Judul naskah wajib diisi, maksimal 300 karakter. | POST /journal/submissions |

### A.8 Konfigurasi UI web generik

Judul: **Publikasi Ilmiah** — layar `/journal/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `naskah-papan` | Papan naskah | `jrn_submissions` | ya |
| `naskah` | Naskah | `jrn_submissions` | ya |
| `review` | Review | `jrn_peer_reviews` | tidak (tab anak/tautan) |
| `jurnal` | Daftar jurnal ilmiah | `jrn_journals` | ya |
| `terbitan` | Terbitan | `jrn_issues` | ya |

<!-- AUTO:END -->
