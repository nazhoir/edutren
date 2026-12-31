# E-Vote — `evote`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-18).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `evote` |
| Nama tampil | E-Vote |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/evote` (staf), `/api/v1/portal/evote` (siswa) |
| Crate | `mod-evote` |
| Skema data | `m_evote` |
| Menu | Plugin › Pendidikan › E-Vote |
| Prasyarat (informasi) | `students` |
| Status implementasi | Backend pemilihan, DPT, pemungutan anonim, dan hasil tersegel sudah ada. UI web generik tersedia untuk staf. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menyelenggarakan pemilihan ketua OSIS/OPPM/BEM (dan pemilihan lain di lembaga) yang rahasia,
terikat identitas pemilih, dan hasilnya baru terbuka setelah pemungutan ditutup.

**Termasuk.** Pemilihan (judul, jendela waktu, status), daftar pemilih tetap (DPT), pemungutan suara
anonim, dan rekap hasil agregat.

**Tidak termasuk.** Pembinaan kesiswaan lain (poin, SP, ekstrakurikuler, organisasi) yang tetap di modul
`student_affairs`; presensi (`attendance`); konseling (`counseling`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Pemilihan | Judul ≤120 karakter, jendela waktu valid. | Ada | FR-EDU-10 |
| F-02 | Status pemilihan | `DRAFT → OPEN → CLOSED → PUBLISHED`. | Ada | FR-EDU-10 |
| F-03 | DPT | Daftar pemilih (siswa) per pemilihan, unik. | Ada | BR-VOTE-01 |
| F-04 | Pemungutan suara | Hanya konteks siswa, pemilih = pemilik token, sekali. | Ada | T-051, BR-VOTE-01 |
| F-05 | Surat suara anonim | UUIDv4, `cast_at` presisi hari, tanpa identitas pemilih. | Ada | BR-VOTE-01 |
| F-06 | Hasil tersegel | Hasil hanya terbaca setelah `CLOSED`/`PUBLISHED`. | Ada | T-051 |
| F-07 | Calon terdaftar | Nomor urut, nama, keterangan (visi-misi) per pemilihan; hanya diubah selama `DRAFT`. Foto belum ada. | Ada | K-121 |
| F-08 | DPT massal | Satu rombel atau semua siswa aktif sekaligus. | Ada | K-121 |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Pemilihan | `saf_evote_elections` | — | `DRAFT`, `OPEN`, `CLOSED`, `PUBLISHED` |
| DPT | `saf_evote_voter_roll` | unik `(election_id, student_id)` | `has_voted` |
| Calon | `saf_evote_candidates` | unik `(election_id, position)` | — |
| Surat suara | `saf_evote_ballots` | — | anonim, tanpa identitas pemilih |

Relasi: DPT → `mod_students`; DPT & surat suara → pemilihan. Surat suara sengaja **tidak** berelasi ke
pemilih. Tabel tetap bernama `saf_evote_*` (warisan Kesiswaan) tetapi dimiliki modul `evote` dan berada di
skema `m_evote`.

```mermaid
erDiagram
    saf_evote_elections ||--o{ saf_evote_voter_roll : DPT
    saf_evote_elections ||--o{ saf_evote_candidates : calon
    saf_evote_elections ||--o{ saf_evote_ballots : suara
    mod_students ||--o{ saf_evote_voter_roll : pemilih
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat |
|---|---|---|---|
| H-01 | `/modules/evote` | dashboard (pemilihan aktif, partisipasi) | `evote.read` |
| H-02 | `/modules/evote/elections` (key lama `pemilihan` tetap diterima) | list + form pemilihan, detail DPT | `evote.read` |
| H-03 | `/student/evote` (ada) | bilik suara siswa (pemilihan saya, kandidat, konfirmasi) | `evote.portal` |

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Pemilihan | `POST /evote/elections` | Judul (ya, ≤120), Mulai/Selesai (RFC 3339; ya) | `EVT_TITLE_INVALID`, `EVT_RANGE_INVALID`, `EVT_TIMESTAMP_INVALID` | Ada (API) |
| FM-02 Status | `POST /evote/elections/{id}/status` | Status (`DRAFT`/`OPEN`/`CLOSED`/`PUBLISHED`; ya) | `EVT_VALUE_INVALID`, `EVT_ELECTION_NOT_FOUND` | Ada (API) |
| FM-03 Tambah pemilih | `POST /evote/elections/{id}/voters` | Siswa (ya) | `EVT_VOTER_DUPLICATE`, `EVT_STUDENT_NOT_FOUND` | Ada (API) |
| FM-04 Memilih | `POST /portal/evote/elections/{id}/ballots` | Calon (`candidate_ref` = id calon; ya) | `EVT_CANDIDATE_INVALID`, `EVT_ELECTION_NOT_OPEN`, `EVT_ALREADY_VOTED`, `STUDENT_CONTEXT_REQUIRED` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Pemilihan: lihat/buat | `evote.read` / `evote.write` | `GET /evote/elections`, `POST /evote/elections` | Ada (API) |
| A-02 | Buka / Tutup / Umumkan | `evote.write` | `POST /evote/elections/{id}/status` | Ada (API) |
| A-03 | Tambah pemilih | `evote.write` | `POST /evote/elections/{id}/voters` | Ada (API) |
| A-04 | Lihat hasil | `evote.read` | `GET /evote/elections/{id}/results` | Ada (API; tersegel sebelum tutup) |
| A-05 | Pemilihan saya (siswa) | `evote.self_service` | `GET /portal/evote/elections` | Ada (API) |
| A-06 | Pilih (siswa) | `evote.self_service` | `POST /portal/evote/elections/{id}/ballots` | Ada (API) |
| A-07 | Ubah atau hapus pemilihan | `evote.write` | `PATCH /evote/elections/{id}`, `DELETE /evote/elections/{id}` | Ada; hanya selama masih draf |
| A-08 | Calon: lihat/tambah | `evote.read` / `evote.write` | `GET /evote/elections/{id}/candidates`, `POST /evote/elections/{id}/candidates` | Ada; tidak berubah lagi setelah dibuka |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | DPT massal | Semua siswa aktif / rombel terpilih → DPT; duplikat dilewati. | Ada |
| B-02 | Ekspor partisipasi | Rekap jumlah memilih per rombel/unit. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Pemilihan | Ada | Ada | Belum | status Ada | Belum (hanya DRAFT) |
| DPT | Ada | Ada | — | — | Belum (hanya sebelum OPEN) |
| Surat suara | Ada (siswa) | hasil agregat saja | **Tidak boleh** | Tidak boleh | Tidak boleh |

## 10. Alur Status

Pemilihan: `DRAFT → OPEN → CLOSED → PUBLISHED`. Pemungutan hanya saat `OPEN`; hasil hanya saat
`CLOSED`/`PUBLISHED`. DPT: `has_voted` false → true (sekali).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Pemilih = pemilik token, hanya dari konteks siswa. | `current_student`, `STUDENT_CONTEXT_REQUIRED` (BR-VOTE-01) | Ada |
| R-02 | Satu suara per pemilih DPT. | `EVT_ALREADY_VOTED` | Ada |
| R-03 | Surat suara anonim tanpa korelasi waktu. | UUIDv4, `cast_at` presisi hari | Ada |
| R-04 | Hasil tersegel sampai ditutup. | `EVT_RESULTS_SEALED` | Ada |
| R-05 | Jendela waktu valid dan judul wajib. | `EVT_RANGE_INVALID`, `EVT_TITLE_INVALID` | Ada |
| R-06 | Calon harus terdaftar pada pemilihan. | `EVT_CANDIDATE_INVALID` | Ada |
| R-07 | Pemilihan dibuka hanya bila calonnya cukup dan daftar pemilihnya terisi. | handler status | Ada |
| R-08 | Hasil memuat semua calon, juga yang tidak mendapat suara. | `results`, `portal_elections` | Ada |

## 12. Hak Akses

Tulis: `evote.write` (izin kasar `AcademicWrite`). Hasil: `evote.read` (`AcademicRead`). Pemungutan:
`evote.self_service` (`SelfService`) + konteks siswa. Portal: `evote.portal`.

## 13. Integrasi, Audit, dan Notifikasi

`students` untuk DPT dan identitas pemilih. Audit gateway untuk endpoint tulis. Notifikasi (target): siswa
— pemilihan dibuka; pengelola — pemilihan ditutup.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Calon belum punya foto. | Bilik suara hanya menampilkan nama dan keterangan. | P3 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `evote` |
| Nama manifest | E-Vote |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-evote` |
| Prefix API | `/api/v1/evote`, `/api/v1/portal/evote` |
| Prasyarat (informasi, tidak ditegakkan) | `students` |
| Peran terkait | — |
| UI web generik `/modules/evote` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/evote/VoteDialog.svelte`, `frontend/apps/web/src/lib/modules/evote/panels/EvoteResultsPanel.svelte` |
| Jumlah endpoint / tabel | 11 / 4 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/evote/elections` | `list_elections` | staff | AcademicRead | KeysetQuery | halaman `ElectionRow` | — | — |
| POST | `/evote/elections` | `create_election` | staff | AcademicWrite | CreateElectionRequest | `ElectionRow` | gateway | — |
| PATCH | `/evote/elections/{id}` | `update_election` | staff | AcademicWrite | CreateElectionRequest | `ElectionRow` | gateway | — |
| DELETE | `/evote/elections/{id}` | `delete_election` | staff | AcademicWrite | path:Uuid | `Value` | gateway | — |
| POST | `/evote/elections/{id}/status` | `set_election_status` | staff | AcademicWrite | ElectionStatusRequest | `ElectionRow` | gateway | — |
| GET | `/evote/elections/{id}/candidates` | `list_candidates` | staff | AcademicRead | path:Uuid | daftar `CandidateRow` | — | — |
| POST | `/evote/elections/{id}/candidates` | `add_candidate` | staff | AcademicWrite | AddCandidateRequest | `CandidateRow` | gateway | — |
| POST | `/evote/elections/{id}/voters` | `add_voters` | staff | AcademicWrite | AddVoterRequest | `Value` | gateway | — |
| GET | `/evote/elections/{id}/results` | `results` | staff | AcademicRead | path:Uuid | daftar `ResultRow` | — | — |
| GET | `/portal/evote/elections` | `portal_elections` | portal | SelfService; identitas: current_student, require_student_context | KeysetQuery | halaman `PortalElectionRow` | — | — |
| POST | `/portal/evote/elections/{id}/ballots` | `cast_ballot` | portal | SelfService; identitas: current_student, require_student_context | CastBallotRequest | `Value` | gateway | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /evote/elections`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateElectionRequest`** — dipakai `POST /evote/elections`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `starts_at` | `String` | ya | — |
| `ends_at` | `String` | ya | — |

**`ElectionStatusRequest`** — dipakai `POST /evote/elections/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`AddCandidateRequest`** — dipakai `POST /evote/elections/{id}/candidates`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `description` | `Option<String>` | tidak | — |

**`AddVoterRequest`** — dipakai `POST /evote/elections/{id}/voters`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Option<Uuid>` | tidak | — |
| `study_group_id` | `Option<Uuid>` | tidak | — |

**`CastBallotRequest`** — dipakai `POST /portal/evote/elections/{id}/ballots`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `candidate_ref` | `String` | ya | `id` of the candidate, as the portal list gives it. |

### A.4 DTO response

- **`ElectionRow`**: `id`, `title`, `starts_at`, `ends_at`, `status`, `created_at`
- **`CandidateRow`**: `id`, `election_id`, `position`, `name`, `description`?, `created_at`
- **`ResultRow`**: `candidate_ref`, `name`, `votes`
- **`PortalElectionRow`**: `id`, `title`, `starts_at`, `ends_at`, `status`, `has_voted`, `can_vote`, `candidates`, `results`?

### A.5 Tabel dan kolom

**`saf_evote_ballots`** — migrasi `20261209000080_fase4_student_affairs.sql`; RLS: ya; BR-VOTE-01: kotak suara anonim, tanpa kolom identitas pemilih.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `election_id` | `UUID` | ya | — | — | `saf_evote_elections` |
| `candidate_ref` | `VARCHAR(80)` | ya | — | — | — |
| `cast_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`saf_evote_candidates`** — migrasi `20261231000168_functions_that_work.sql`; RLS: ya; The candidates on the ballot; a vote names one of them.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `election_id` | `UUID` | ya | — | — | `saf_evote_elections` |
| `position` | `SMALLINT` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `description` | `VARCHAR(2000)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (election_id, position)`

**`saf_evote_elections`** — migrasi `20261209000080_fase4_student_affairs.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `title` | `VARCHAR(120)` | ya | — | — | — |
| `starts_at` | `TIMESTAMPTZ` | ya | — | — | — |
| `ends_at` | `TIMESTAMPTZ` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `OPEN`, `CLOSED`, `PUBLISHED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`saf_evote_voter_roll`** — migrasi `20261209000080_fase4_student_affairs.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `election_id` | `UUID` | ya | — | — | `saf_evote_elections` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `has_voted` | `BOOLEAN` | ya | FALSE | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (election_id, student_id)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `saf_evote_ballots.election_id` | `saf_evote_elections` | `evote` | tidak |
| `saf_evote_candidates.election_id` | `saf_evote_elections` | `evote` | tidak |
| `saf_evote_voter_roll.election_id` | `saf_evote_elections` | `evote` | tidak |
| `saf_evote_voter_roll.student_id` | `mod_students` | `students` | ya |
| `saf_evote_voter_roll.person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `EVT_ALREADY_VOTED` | BR-VOTE-01 | Siswa tidak terdaftar sebagai pemilih atau sudah memilih. | POST /portal/evote/elections/{id}/ballots |
| `EVT_CANDIDATE_INVALID` | FR-EDU-10 | Kandidat wajib diisi, maksimal 80 karakter. | POST /portal/evote/elections/{id}/ballots |
| `EVT_ELECTION_CLOSED` | — | Pemilihan sudah ditutup, daftar pemilihnya tidak bisa ditambah. | POST /evote/elections/{id}/voters |
| `EVT_ELECTION_NOT_FOUND` | — | Pemilihan tidak ditemukan pada ruang kerja ini. | DELETE /evote/elections/{id}; GET /evote/elections/{id}/results; PATCH /evote/elections/{id}; POST /evote/elections/{id}/candidates; POST /evote/elections/{id}/status; POST /evote/elections/{id}/voters; POST /portal/evote/elections/{id}/ballots |
| `EVT_ELECTION_NOT_OPEN` | FR-EDU-10 | Pemilihan belum dibuka atau sudah ditutup. | POST /portal/evote/elections/{id}/ballots |
| `EVT_ELECTION_STARTED` | — | Pemilihan yang sudah dibuka tidak bisa diubah atau dihapus. | DELETE /evote/elections/{id}; PATCH /evote/elections/{id}; POST /evote/elections/{id}/candidates |
| `EVT_NOT_READY` | — | Isi dulu minimal dua calon dan daftar pemilihnya sebelum pemilihan dibuka. | POST /evote/elections/{id}/status |
| `EVT_RANGE_INVALID` | FR-EDU-10 | Waktu selesai harus setelah waktu mulai. | PATCH /evote/elections/{id}; POST /evote/elections |
| `EVT_RANGE_PAST` | — | Waktu pemilihan sudah lewat. Buat pemilihan baru dengan waktu yang akan datang. | POST /evote/elections/{id}/status |
| `EVT_RESULTS_SEALED` | BR-VOTE-01 | Hasil baru dapat dibaca setelah pemilihan ditutup. | GET /evote/elections/{id}/results |
| `EVT_STEP_INVALID` | BR-VOTE-01 | Urutannya: Draf, Dibuka, Ditutup, lalu Diumumkan. Pemilihan yang sudah ditutup tidak bisa dibuka lagi. | POST /evote/elections/{id}/status |
| `EVT_STUDENT_NOT_FOUND` | — | Siswa tidak ditemukan pada ruang kerja ini. | POST /evote/elections/{id}/voters |
| `EVT_TITLE_INVALID` | FR-EDU-10 | Judul pemilihan wajib diisi, maksimal 120 karakter. | PATCH /evote/elections/{id}; POST /evote/elections |
| `EVT_VOTER_DUPLICATE` | FR-EDU-10 | Tidak ada pemilih baru: semuanya sudah ada di daftar pemilih, atau kelasnya kosong. | POST /evote/elections/{id}/voters |
| `STUDENT_CONTEXT_REQUIRED` | BR-VOTE-01 | Pemungutan suara hanya dari konteks siswa. | GET /portal/evote/elections; POST /portal/evote/elections/{id}/ballots |

### A.8 Konfigurasi UI web generik

Judul: **E-Vote** — layar `/evote/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `pemilihan` | Pemilihan | `saf_evote_elections` | ya |
| `calon` | Calon | `saf_evote_candidates` | tidak (tab anak/tautan) |
| `dpt` | DPT | `saf_evote_voter_roll` | tidak (tab anak/tautan) |

<!-- AUTO:END -->
