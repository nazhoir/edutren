# Modul Ajar — `teaching_modules`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `teaching_modules` |
| Nama tampil | Modul Ajar |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/teaching_modules` |
| Crate | `mod-teaching-modules` |
| Rute web | `/modules/teaching_modules` (target) |
| Menu | Plugin › Pendidikan › Modul Ajar |
| Prasyarat (informasi) | `academic`, `elearning` |
| Status implementasi | Backend: modul ajar per rombel/mapel (opsional jadwal), alur DRAFT → SUBMITTED → APPROVED → PUBLISHED, terbit ke kelas LMS (mapel harus sama). UI web generik tersedia (daftar, form, detail). |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Guru menyusun modul ajar/RPP per rombel dan mapel, diajukan ke kepala untuk disetujui,
lalu diterbitkan sebagai materi kelas LMS dalam satu klik.

**Termasuk.** Penyusunan (konten terstruktur: tujuan, langkah, asesmen), pengajuan, persetujuan,
penerbitan ke `elearning`, templat per kurikulum, generator AI (target).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Susun modul ajar | Rombel, mapel, judul, jadwal opsional, konten JSON. | Ada | FR-EDU-07 |
| F-02 | Ajukan | DRAFT → SUBMITTED. | Ada | FR-EDU-07 |
| F-03 | Setujui | SUBMITTED → APPROVED oleh pemegang `Approve`. | Ada | FR-EDU-07 |
| F-04 | Terbitkan ke LMS | APPROVED → PUBLISHED: membuat materi di kelas LMS bermapel sama (`published_lesson_id`). | Ada | FR-EDU-07 |
| F-05 | Tolak/minta revisi | SUBMITTED → DRAFT dengan catatan. | Belum | — |
| F-06 | Templat per kurikulum | Struktur isian sesuai kerangka (Merdeka, K13, pesantren, kursus, OBE). | Belum | 00 REFERENCE/03 |
| F-07 | Generator AI | Draf modul dari tujuan pembelajaran (penyedia AI, persetujuan guru). | Belum | manifest "AI Generator" |
| F-08 | Ubah draf | Ubah konten selama DRAFT. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci | Siklus |
|---|---|---|---|
| Modul ajar | `cur_teaching_modules` | PK `id` | `DRAFT`, `SUBMITTED`, `APPROVED`, `PUBLISHED` |

Relasi: → `edu_study_groups` (wajib), `edu_schedules` (opsional) di `academic`; `published_lesson_id` →
`lms_lessons` (tanpa FK) di `elearning`.

```mermaid
erDiagram
    edu_study_groups ||--o{ cur_teaching_modules : rombel
    edu_schedules ||--o{ cur_teaching_modules : jadwal
    cur_teaching_modules ||--o| lms_lessons : diterbitkan_sebagai
```

## 5. Halaman dan UI

Semua **Belum**.

| ID | Rute web | Jenis | Izin lihat |
|---|---|---|---|
| H-01 | `/modules/teaching_modules` | list (tab: Milik saya, Perlu persetujuan, Terbit) | `AcademicRead` |
| H-02 | `/modules/teaching_modules/{id}` | form/editor terstruktur + pratinjau | `AcademicWrite` (pemilik) |
| H-03 | `/modules/teaching_modules/{id}/tinjau` | detail + Setujui/Kembalikan | `Approve` |

**H-01:** filter rombel, mapel, status, guru; kolom Judul, Rombel, Mapel, Status, Diperbarui; aksi sesuai
status: **Ajukan** (DRAFT), **Setujui** (SUBMITTED, kepala), **Terbitkan ke kelas** (APPROVED).

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Modul ajar | `POST /teaching_modules` | Rombel (picker; ya), Mapel (ya), Judul (ya), Jadwal (picker), Konten (editor terstruktur: tujuan, profil pelajar, langkah, asesmen, lampiran) | `TEACHING_MODULE_GROUP_NOT_FOUND`, `TEACHING_MODULE_SCHEDULE_NOT_FOUND`, `TEACHING_MODULE_INVALID` (FR-EDU-07) | Ada (API) |
| FM-02 Terbitkan | `POST /teaching_modules/{id}/publish` | Kelas LMS (`course_id`, picker kelas bermapel sama; ya) | `TEACHING_MODULE_NOT_APPROVED`, `TEACHING_MODULE_COURSE_NOT_FOUND`, `TEACHING_MODULE_SUBJECT_MISMATCH` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Lihat/buat modul ajar | login / `AcademicWrite` | `GET /teaching_modules`, `POST /teaching_modules` | Ada (API) |
| A-02 | Ajukan | `AcademicWrite` | `POST /teaching_modules/{id}/submit` | Ada (API) |
| A-03 | Setujui | `Approve` | `POST /teaching_modules/{id}/approve` | Ada (API) |
| A-04 | Terbitkan ke kelas | `ContentPublish` | `POST /teaching_modules/{id}/publish` | Ada (API) |
| A-05 | Kembalikan ke draf | `AcademicWrite` | `POST /teaching_modules/{id}/revise` (dari Diajukan atau Disetujui; harus diajukan ulang) | Ada |
| A-06 | Ubah draf | `AcademicWrite` | `PATCH /teaching_modules/{id}` (hanya DRAFT, `TEACHING_MODULE_NOT_DRAFT`) | Ada |
| A-07 | Buat draf dengan AI | `AcademicWrite` | target, belum ada di kode: `POST /teaching_modules/generate` | Belum |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Salin modul ke rombel lain | Modul APPROVED disalin sebagai DRAFT untuk rombel bermapel sama. | Belum |
| B-02 | Setujui massal | Kepala menyetujui modul terpilih. | Belum |
| B-03 | Ekspor PDF | Modul ajar terpilih untuk administrasi guru. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Modul ajar | Ada | Ada | Belum | transisi Ada; isi draf Ada | hapus hanya DRAFT (Belum); terbit Tidak boleh |

## 10. Alur Status

```mermaid
stateDiagram-v2
    [*] --> DRAFT
    DRAFT --> SUBMITTED: ajukan
    SUBMITTED --> APPROVED: setujui
    SUBMITTED --> DRAFT: kembalikan ke draf
    APPROVED --> DRAFT: kembalikan ke draf
    APPROVED --> PUBLISHED: terbitkan ke kelas LMS
```

Transisi yang tidak sesuai ditolak `TEACHING_MODULE_TRANSITION_INVALID` (FR-EDU-07).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Rombel & jadwal harus milik ruang kerja. | `TEACHING_MODULE_GROUP_NOT_FOUND`, `TEACHING_MODULE_SCHEDULE_NOT_FOUND` | Ada |
| R-02 | Transisi status berurutan. | `TEACHING_MODULE_TRANSITION_INVALID` | Ada |
| R-03 | Terbit hanya bila APPROVED dan mapel kelas LMS sama. | `TEACHING_MODULE_NOT_APPROVED`, `TEACHING_MODULE_SUBJECT_MISMATCH` | Ada |
| R-04 | Penyetuju bukan penyusun. | target | Belum |

## 12. Hak Akses

Susun/ajukan: `AcademicWrite` (guru). Setujui: `Approve` (kepala). Terbitkan: `ContentPublish` (catatan:
guru umumnya tidak punya izin ini — G-03). Baca: kode hanya login.

## 13. Integrasi, Audit, dan Notifikasi

`academic` (rombel, jadwal), `elearning` (materi hasil terbit). Audit gateway. Notifikasi (target): kepala —
modul menunggu persetujuan; guru — disetujui/dikembalikan.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI masih generik; halaman khusus di bagian 5 belum dibuat. | Pemakaian lebih banyak langkah. | P1 | T-111 |
| G-02 | Kembalikan untuk revisi & ubah draf belum ada. | Modul yang ditolak tidak dapat diperbaiki. | P1 | — |
| G-03 | Terbitkan butuh `ContentPublish` yang tidak dimiliki peran guru. | Guru tidak dapat menerbitkan modulnya sendiri. | P2 | keputusan pemilik |
| G-04 | Templat per kurikulum & generator AI belum ada. | — | P3 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `teaching_modules` |
| Nama manifest | Modul Ajar & AI |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-teaching-modules` |
| Prefix API | `/api/v1/teaching_modules` |
| Prasyarat (informasi, tidak ditegakkan) | `academic`, `elearning` |
| Peran terkait | — |
| UI web generik `/modules/teaching_modules` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 7 / 1 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/teaching_modules` | `list` | staff | AcademicRead | KeysetQuery | halaman `TeachingModuleRow` | — | — |
| POST | `/teaching_modules` | `create` | staff | AcademicWrite | CreateRequest | `TeachingModuleRow` | gateway | — |
| PATCH | `/teaching_modules/{id}` | `update` | staff | AcademicWrite | CreateRequest | `TeachingModuleRow` | gateway | — |
| POST | `/teaching_modules/{id}/submit` | `submit` | staff | AcademicWrite | path:Uuid | `TeachingModuleRow` | gateway | — |
| POST | `/teaching_modules/{id}/revise` | `revise` | staff | AcademicWrite | path:Uuid | `TeachingModuleRow` | gateway | — |
| POST | `/teaching_modules/{id}/approve` | `approve` | staff | Approve | path:Uuid | `TeachingModuleRow` | gateway | — |
| POST | `/teaching_modules/{id}/publish` | `publish` | staff | ContentPublish | PublishRequest | `TeachingModuleRow` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /teaching_modules`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateRequest`** — dipakai `POST /teaching_modules`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `study_group_id` | `Uuid` | ya | — |
| `subject` | `String` | ya | — |
| `title` | `String` | ya | — |
| `schedule_id` | `Option<Uuid>` | tidak | — |
| `content` | `Option<Value>` | tidak | — |

**`PublishRequest`** — dipakai `POST /teaching_modules/{id}/publish`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `course_id` | `Uuid` | ya | — |

### A.4 DTO response

- **`TeachingModuleRow`**: `period_id`?, `id`, `study_group_id`, `schedule_id`?, `subject`, `title`, `content`, `status`, `published_lesson_id`?, `created_at`, `updated_at`

### A.5 Tabel dan kolom

**`cur_teaching_modules`** — migrasi `20261209000050_fase4_teaching_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `schedule_id` | `UUID` | tidak | — | — | `edu_schedules` |
| `study_group_id` | `UUID` | ya | — | — | `edu_study_groups` |
| `subject` | `VARCHAR(80)` | ya | — | — | — |
| `title` | `VARCHAR(120)` | ya | — | — | — |
| `content` | `JSONB` | ya | '{}' | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `SUBMITTED`, `APPROVED`, `PUBLISHED` | — |
| `published_lesson_id` | `UUID` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `period_id` | `UUID` | tidak | — | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `cur_teaching_modules.schedule_id` | `edu_schedules` | `academic` | ya |
| `cur_teaching_modules.study_group_id` | `edu_study_groups` | `academic` | ya |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `TEACHING_MODULE_COURSE_NOT_FOUND` | — | Course LMS tidak ditemukan pada ruang kerja ini. | POST /teaching_modules/{id}/publish |
| `TEACHING_MODULE_NOT_APPROVED` | FR-EDU-07 | Modul ajar harus disetujui sebelum diterbitkan. | POST /teaching_modules/{id}/publish |
| `TEACHING_MODULE_NOT_DRAFT` | FR-EDU-07 | Modul ajar ini sudah terbit. Ubah materinya di kelas e-learning. | PATCH /teaching_modules/{id} |
| `TEACHING_MODULE_NOT_FOUND` | — | Modul ajar tidak ditemukan pada ruang kerja ini. | PATCH /teaching_modules/{id} |
| `TEACHING_MODULE_SUBJECT_MISMATCH` | FR-EDU-07 | Mapel course LMS harus sama dengan mapel modul ajar. | POST /teaching_modules/{id}/publish |
| `TEACHING_MODULE_TRANSITION_INVALID` | FR-EDU-07 | Modul ajar harus berstatus {} untuk diubah ke {}. | POST /teaching_modules/{id}/approve; POST /teaching_modules/{id}/revise; POST /teaching_modules/{id}/submit |

### A.8 Konfigurasi UI web generik

Judul: **Modul Ajar & AI** — layar `/teaching_modules/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `modul` | Modul ajar | `cur_teaching_modules` | ya |
| `generator-ai` | Generator AI | `cur_teaching_modules` | ya |

<!-- AUTO:END -->
