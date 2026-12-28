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
| F-07 | Kandidat terdaftar | Kandidat (nomor urut, nama, foto, visi-misi) per pemilihan. | Belum (`candidate_ref` teks bebas) | — |
| F-08 | DPT massal | Tambah semua siswa aktif/rombel sebagai pemilih. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Pemilihan | `saf_evote_elections` | — | `DRAFT`, `OPEN`, `CLOSED`, `PUBLISHED` |
| DPT | `saf_evote_voter_roll` | unik `(election_id, student_id)` | `has_voted` |
| Surat suara | `saf_evote_ballots` | — | anonim, tanpa identitas pemilih |

Relasi: DPT → `mod_students`; DPT & surat suara → pemilihan. Surat suara sengaja **tidak** berelasi ke
pemilih. Tabel tetap bernama `saf_evote_*` (warisan Kesiswaan) tetapi dimiliki modul `evote` dan berada di
skema `m_evote`.

```mermaid
erDiagram
    saf_evote_elections ||--o{ saf_evote_voter_roll : DPT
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
| FM-04 Memilih | `POST /portal/evote/elections/{id}/ballots` | Kandidat (`candidate_ref`; ya, ≤80) | `EVT_CANDIDATE_INVALID`, `EVT_ELECTION_NOT_OPEN`, `EVT_ALREADY_VOTED`, `STUDENT_CONTEXT_REQUIRED` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Pemilihan: lihat/buat | `evote.read` / `evote.write` | `GET /evote/elections`, `POST /evote/elections` | Ada (API) |
| A-02 | Buka / Tutup / Umumkan | `evote.write` | `POST /evote/elections/{id}/status` | Ada (API) |
| A-03 | Tambah pemilih | `evote.write` | `POST /evote/elections/{id}/voters` | Ada (API) |
| A-04 | Lihat hasil | `evote.read` | `GET /evote/elections/{id}/results` | Ada (API; tersegel sebelum tutup) |
| A-05 | Pemilihan saya (siswa) | `evote.self_service` | `GET /portal/evote/elections` | Ada (API) |
| A-06 | Pilih (siswa) | `evote.self_service` | `POST /portal/evote/elections/{id}/ballots` | Ada (API) |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | DPT massal | Semua siswa aktif / rombel terpilih → DPT; duplikat dilewati. | Belum |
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
| R-06 | Kandidat harus terdaftar pada pemilihan. | target | Belum |

## 12. Hak Akses

Tulis: `evote.write` (izin kasar `AcademicWrite`). Hasil: `evote.read` (`AcademicRead`). Pemungutan:
`evote.self_service` (`SelfService`) + konteks siswa. Portal: `evote.portal`.

## 13. Integrasi, Audit, dan Notifikasi

`students` untuk DPT dan identitas pemilih. Audit gateway untuk endpoint tulis. Notifikasi (target): siswa
— pemilihan dibuka; pengelola — pemilihan ditutup.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Kandidat tidak terdaftar (teks bebas). | Suara untuk kandidat fiktif tercatat. | P1 | — |
| G-02 | DPT massal belum ada. | DPT diisi satu per satu. | P1 | — |
| G-03 | UI bilik suara siswa belum ada. | Pemilihan belum dapat dilakukan lewat portal. | P1 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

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
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/evote/panels/EvoteResultsPanel.svelte` |
| Jumlah endpoint / tabel | 7 / 3 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/evote/elections` | `list_elections` | staff | AcademicRead | KeysetQuery | halaman `ElectionRow` | — | — |
| POST | `/evote/elections` | `create_election` | staff | AcademicWrite | CreateElectionRequest | `ElectionRow` | gateway | — |
| POST | `/evote/elections/{id}/status` | `set_election_status` | staff | AcademicWrite | ElectionStatusRequest | `ElectionRow` | gateway | — |
| POST | `/evote/elections/{id}/voters` | `add_voter` | staff | AcademicWrite | AddVoterRequest | `Value` | gateway | — |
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

**`AddVoterRequest`** — dipakai `POST /evote/elections/{id}/voters`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |

**`CastBallotRequest`** — dipakai `POST /portal/evote/elections/{id}/ballots`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `candidate_ref` | `String` | ya | — |

### A.4 DTO response

- **`ElectionRow`**: `id`, `title`, `starts_at`, `ends_at`, `status`, `created_at`
- **`ResultRow`**: `candidate_ref`, `votes`
- **`PortalElectionRow`**: `id`, `title`, `starts_at`, `ends_at`, `status`, `has_voted`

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
| `saf_evote_voter_roll.election_id` | `saf_evote_elections` | `evote` | tidak |
| `saf_evote_voter_roll.student_id` | `mod_students` | `students` | ya |
| `saf_evote_voter_roll.person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `EVT_ALREADY_VOTED` | BR-VOTE-01 | Siswa tidak terdaftar sebagai pemilih atau sudah memilih. | POST /portal/evote/elections/{id}/ballots |
| `EVT_CANDIDATE_INVALID` | FR-EDU-10 | Kandidat wajib diisi, maksimal 80 karakter. | POST /portal/evote/elections/{id}/ballots |
| `EVT_ELECTION_NOT_FOUND` | — | Pemilihan tidak ditemukan pada ruang kerja ini. | GET /evote/elections/{id}/results; POST /evote/elections/{id}/status; POST /evote/elections/{id}/voters; POST /portal/evote/elections/{id}/ballots |
| `EVT_ELECTION_NOT_OPEN` | FR-EDU-10 | Pemilihan belum dibuka atau sudah ditutup. | POST /portal/evote/elections/{id}/ballots |
| `EVT_RANGE_INVALID` | FR-EDU-10 | ends_at harus setelah starts_at. | POST /evote/elections |
| `EVT_RESULTS_SEALED` | BR-VOTE-01 | Hasil baru dapat dibaca setelah pemilihan ditutup. | GET /evote/elections/{id}/results |
| `EVT_STUDENT_NOT_FOUND` | — | Siswa tidak ditemukan pada ruang kerja ini. | POST /evote/elections/{id}/voters |
| `EVT_TITLE_INVALID` | FR-EDU-10 | Judul pemilihan wajib diisi, maksimal 120 karakter. | POST /evote/elections |
| `EVT_VOTER_DUPLICATE` | FR-EDU-10 | Siswa sudah terdaftar sebagai pemilih pada pemilihan ini. | POST /evote/elections/{id}/voters |
| `STUDENT_CONTEXT_REQUIRED` | BR-VOTE-01 | Pemungutan suara hanya dari konteks siswa. | GET /portal/evote/elections; POST /portal/evote/elections/{id}/ballots |

### A.8 Konfigurasi UI web generik

Judul: **E-Vote** — layar `/evote/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `pemilihan` | Pemilihan | `saf_evote_elections` | ya |
| `dpt` | DPT | `saf_evote_voter_roll` | tidak (tab anak/tautan) |

<!-- AUTO:END -->
