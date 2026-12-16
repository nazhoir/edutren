# Kesiswaan & E-Vote — `student_affairs`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `student_affairs` |
| Nama tampil | Kesiswaan |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/student_affairs` (staf), `/api/v1/portal/student_affairs` (siswa) |
| Crate | `mod-student-affairs` |
| Rute web | `/modules/student_affairs` (target); bilik suara siswa `/portal/student_affairs` (target) |
| Menu | Plugin › Pendidikan › Kesiswaan |
| Prasyarat (informasi) | `students`, `employees` |
| Status implementasi | Backend: poin pelanggaran/prestasi, surat peringatan, ekstrakurikuler, organisasi siswa (OSIS/OPPM/BEM), E-Vote (pemilihan, DPT, surat suara anonim, hasil tersegel). UI web: **belum ada**. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Pembinaan kesiswaan: pencatatan poin, surat peringatan, ekstrakurikuler, organisasi siswa,
dan pemilihan ketua OSIS/BEM yang rahasia dan terikat identitas pemilih.

**Termasuk.** Poin (kategori, nilai), SP1–SP3, ekskul + pembina, organisasi per periode, pemilihan
(DPT, kandidat, pemungutan, hasil).

**Tidak termasuk.** Konseling (`counseling`), presensi (`attendance`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Poin pelanggaran/prestasi | Siswa, poin 1–100, kategori, catatan, tanggal. | Ada | FR-EDU-10 |
| F-02 | Surat peringatan | SP1/SP2/SP3, alasan, dokumen bertanda tangan. | Ada | FR-EDU-10 |
| F-03 | Ekstrakurikuler | Nama unik, pembina (pegawai), catatan jadwal. | Ada | FR-EDU-10 |
| F-04 | Organisasi siswa | OSIS/OPPM/BEM per periode (unik). | Ada | FR-EDU-10 |
| F-05 | Pemilihan | Judul, jendela waktu, DRAFT → OPEN → CLOSED → PUBLISHED. | Ada | FR-EDU-10 |
| F-06 | DPT | Daftar pemilih (siswa) per pemilihan, unik. | Ada | BR-VOTE-01 |
| F-07 | Pemungutan suara | Hanya konteks siswa, pemilih = pemilik token, sekali; surat suara anonim (UUIDv4, waktu presisi hari). | Ada | T-051, BR-VOTE-01 |
| F-08 | Hasil tersegel | Hasil hanya terbaca setelah CLOSED/PUBLISHED. | Ada | T-051 |
| F-09 | Daftar kandidat | Kandidat (nomor urut, nama, foto, visi-misi) per pemilihan. | Belum (`candidate_ref` teks bebas) | — |
| F-10 | Anggota ekskul & organisasi | Keanggotaan siswa, jabatan, presensi ekskul, nilai ekskul ke rapor. | Belum | — |
| F-11 | Ambang poin → SP | Total poin melewati ambang memicu SP/panggilan BK. | Belum | — |
| F-12 | DPT massal | Tambah semua siswa aktif/rombel sebagai pemilih. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Poin | `saf_discipline_points` | — | — |
| Surat peringatan | `saf_warning_letters` | — | `level` `SP1`/`SP2`/`SP3` |
| Ekstrakurikuler | `saf_extracurriculars` | unik `(scope_id, name)` | — |
| Organisasi | `saf_student_orgs` | unik `(scope_id, org_type, period_label)` | `org_type` `OSIS`/`OPPM`/`BEM` |
| Pemilihan | `saf_evote_elections` | — | `DRAFT`, `OPEN`, `CLOSED`, `PUBLISHED` |
| DPT | `saf_evote_voter_roll` | unik `(election_id, student_id)` | `has_voted` |
| Surat suara | `saf_evote_ballots` | — | anonim, tanpa identitas pemilih |

Relasi: poin, SP, DPT → `mod_students`; ekskul → `mod_employees` (pembina); DPT & surat suara → pemilihan.
Surat suara sengaja **tidak** berelasi ke pemilih.

```mermaid
erDiagram
    mod_students ||--o{ saf_discipline_points : poin
    mod_students ||--o{ saf_warning_letters : SP
    mod_employees ||--o{ saf_extracurriculars : pembina
    saf_evote_elections ||--o{ saf_evote_voter_roll : DPT
    saf_evote_elections ||--o{ saf_evote_ballots : suara
    mod_students ||--o{ saf_evote_voter_roll : pemilih
```

## 5. Halaman dan UI

Semua **Belum**.

| ID | Rute web | Jenis | Izin lihat |
|---|---|---|---|
| H-01 | `/modules/student_affairs` | dashboard (poin bulan ini, SP terbit, pemilihan aktif) | `AcademicRead` |
| H-02 | `/modules/student_affairs/poin` | list + form (filter rombel, kategori; total poin per siswa) | `AcademicRead` |
| H-03 | `/modules/student_affairs/sp` | list + form | `AcademicRead` |
| H-04 | `/modules/student_affairs/ekskul` | list + detail (anggota, pembina) | `AcademicRead` |
| H-05 | `/modules/student_affairs/organisasi` | list + form | `AcademicRead` |
| H-06 | `/modules/student_affairs/evote` | list pemilihan | `AcademicRead` |
| H-07 | `/modules/student_affairs/evote/{id}` | detail (kandidat, DPT + jumlah memilih, status, hasil setelah tutup) | `AcademicRead` |
| H-08 | `/portal/student_affairs/evote` | custom (bilik suara: daftar pemilihan saya, kartu kandidat, konfirmasi) | `SelfService` (konteks siswa) |

**H-08 Bilik suara:** hanya pemilihan yang memuat siswa di DPT; kartu kandidat besar (nomor, nama, foto);
konfirmasi "Pilihan tidak dapat diubah"; setelah memilih tampil "Terima kasih" tanpa menampilkan pilihan.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Poin | `POST /student_affairs/discipline-points` | Siswa (picker; ya), Poin (1–100; ya), Kategori (ya, ≤60), Catatan, Tanggal | `SAF_POINTS_INVALID`, `SAF_CATEGORY_INVALID`, `SAF_DATE_INVALID`, `SAF_STUDENT_NOT_FOUND` | Ada (API) |
| FM-02 Surat peringatan | `POST /student_affairs/warning-letters` | Siswa (ya), Tingkat (SP1–SP3; ya), Alasan (ya, ≤2000), Dokumen | `SAF_REASON_INVALID` | Ada (API) |
| FM-03 Ekskul | `POST /student_affairs/extracurriculars` | Nama (ya, ≤80), Pembina (picker pegawai), Catatan jadwal | `SAF_NAME_INVALID`, `SAF_COACH_NOT_FOUND`, `SAF_EXTRACURRICULAR_DUPLICATE` | Ada (API) |
| FM-04 Organisasi | `POST /student_affairs/orgs` | Nama (ya), Jenis (OSIS/OPPM/BEM; ya), Periode (ya, ≤40) | `SAF_PERIOD_INVALID`, `SAF_ORG_DUPLICATE` | Ada (API) |
| FM-05 Pemilihan | `POST /student_affairs/evote/elections` | Judul (ya, ≤120), Mulai/Selesai (ya), Kandidat (target) | `SAF_TITLE_INVALID`, `SAF_RANGE_INVALID` | Ada (API) |
| FM-06 Status pemilihan | `POST /student_affairs/evote/elections/{id}/status` | Status | `SAF_ELECTION_NOT_FOUND` | Ada (API) |
| FM-07 Tambah pemilih | `POST /student_affairs/evote/elections/{id}/voters` | Siswa (ya) | `SAF_VOTER_DUPLICATE`, `SAF_STUDENT_NOT_FOUND` | Ada (API) |
| FM-08 Memilih | `POST /portal/student_affairs/evote/elections/{id}/ballots` | Kandidat (`candidate_ref`; ya, ≤80) | `SAF_CANDIDATE_INVALID`, `SAF_ELECTION_NOT_OPEN`, `SAF_ALREADY_VOTED`, `STUDENT_CONTEXT_REQUIRED` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Poin: lihat/catat | login / `AcademicWrite` | `GET /student_affairs/discipline-points`, `POST /student_affairs/discipline-points` | Ada (API) |
| A-02 | SP: lihat/terbitkan | login / `AcademicWrite` | `GET /student_affairs/warning-letters`, `POST /student_affairs/warning-letters` | Ada (API) |
| A-03 | Ekskul: lihat/tambah | login / `AcademicWrite` | `GET /student_affairs/extracurriculars`, `POST /student_affairs/extracurriculars` | Ada (API) |
| A-04 | Organisasi: lihat/tambah | login / `AcademicWrite` | `GET /student_affairs/orgs`, `POST /student_affairs/orgs` | Ada (API) |
| A-05 | Pemilihan: lihat/buat | login / `AcademicWrite` | `GET /student_affairs/evote/elections`, `POST /student_affairs/evote/elections` | Ada (API) |
| A-06 | Buka / Tutup / Umumkan | `AcademicWrite` | `POST /student_affairs/evote/elections/{id}/status` | Ada (API) |
| A-07 | Tambah pemilih | `AcademicWrite` | `POST /student_affairs/evote/elections/{id}/voters` | Ada (API) |
| A-08 | Lihat hasil | `AcademicRead` | `GET /student_affairs/evote/elections/{id}/results` | Ada (API; tersegel saat OPEN) |
| A-09 | Pemilihan saya (siswa) | `SelfService` | `GET /portal/student_affairs/evote/elections` | Ada (API) |
| A-10 | Pilih (siswa) | `SelfService` | `POST /portal/student_affairs/evote/elections/{id}/ballots` | Ada (API) |
| A-11 | Kelola kandidat | `AcademicWrite` | target `POST /student_affairs/evote/elections/{id}/candidates` | Belum |
| A-12 | Portal siswa/wali: poin disiplin | `PortalSelf` | `GET /portal/student_affairs/discipline-points` | API Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | DPT massal | Semua siswa aktif / rombel terpilih → DPT; duplikat dilewati. | Belum |
| B-02 | Poin massal | Satu kejadian untuk banyak siswa (mis. terlambat upacara). | Belum |
| B-03 | Ekspor rekap poin | Per rombel/periode. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Poin | Ada | Ada | — | Belum (koreksi dengan alasan) | Tidak boleh (koreksi = poin balik) |
| Surat peringatan | Ada | Ada | — | Tidak boleh | Tidak boleh (cabut, Belum) |
| Ekskul, organisasi | Ada | Ada | Belum | Belum | arsip Belum |
| Pemilihan | Ada | Ada | Belum | status Ada | Belum (hanya DRAFT) |
| DPT | Ada | Belum | — | — | Belum (hanya sebelum OPEN) |
| Surat suara | Ada (siswa) | hasil agregat saja | **Tidak boleh** | Tidak boleh | Tidak boleh |

## 10. Alur Status

Pemilihan: `DRAFT → OPEN → CLOSED → PUBLISHED`. Pemungutan hanya saat `OPEN`; hasil hanya saat
`CLOSED`/`PUBLISHED`. DPT: `has_voted` false → true (sekali).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Pemilih = pemilik token, hanya dari konteks siswa. | `current_student`, `STUDENT_CONTEXT_REQUIRED` (BR-VOTE-01) | Ada |
| R-02 | Satu suara per pemilih DPT. | `SAF_ALREADY_VOTED` | Ada |
| R-03 | Surat suara anonim tanpa korelasi waktu. | UUIDv4, `cast_at` presisi hari | Ada |
| R-04 | Hasil tersegel sampai ditutup. | `SAF_RESULTS_SEALED` | Ada |
| R-05 | Validasi poin, kategori, nama, periode, tanggal. | `SAF_*` | Ada |
| R-06 | Kandidat harus terdaftar pada pemilihan. | target | Belum |

## 12. Hak Akses

Tulis: `AcademicWrite` (kesiswaan). Hasil: `AcademicRead`. Pemungutan: `SelfService` + konteks siswa. Baca
daftar poin/SP: kode hanya login (target `AcademicRead`, dan wali lewat portal untuk anaknya).

## 13. Integrasi, Audit, dan Notifikasi

`students`, `employees`, `counseling` (ambang poin → panggilan BK, target), `academic` (nilai ekskul ke rapor,
target). Audit gateway. Notifikasi (target): wali — poin/SP anak; siswa — pemilihan dibuka.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI staf & bilik suara belum ada. | Modul tidak dapat dipakai. | P1 | T-111 (urutan keenam WP-8.3) |
| G-02 | Kandidat tidak terdaftar (teks bebas). | Suara untuk kandidat fiktif tercatat. | P1 | — |
| G-03 | DPT massal belum ada. | DPT diisi satu per satu. | P1 | — |
| G-04 | Anggota ekskul/organisasi, ambang poin → SP belum ada. | — | P2 | — |
| G-05 | Poin & SP terbaca semua pengguna login. | Privasi siswa. | P1 | §10 standar |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `student_affairs` |
| Nama manifest | Kesiswaan & E-Vote |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-student-affairs` |
| Prefix API | `/api/v1/portal/student_affairs`, `/api/v1/student_affairs` |
| Prasyarat (informasi, tidak ditegakkan) | `students`, `employees` |
| Peran terkait | — |
| UI web generik `/modules/student_affairs` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 16 / 7 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/student_affairs/discipline-points` | `list_points` | staff | AcademicRead | — | daftar `PointsRow` | — | — |
| POST | `/student_affairs/discipline-points` | `create_points` | staff | AcademicWrite | CreatePointsRequest | `PointsRow` | gateway | — |
| GET | `/student_affairs/warning-letters` | `list_letters` | staff | AcademicRead | — | daftar `LetterRow` | — | — |
| POST | `/student_affairs/warning-letters` | `create_letter` | staff | AcademicWrite | CreateLetterRequest | `LetterRow` | gateway | — |
| GET | `/student_affairs/extracurriculars` | `list_extracurriculars` | staff | AcademicRead | — | daftar `ExtracurricularRow` | — | — |
| POST | `/student_affairs/extracurriculars` | `create_extracurricular` | staff | AcademicWrite | CreateExtracurricularRequest | `ExtracurricularRow` | gateway | — |
| GET | `/student_affairs/orgs` | `list_orgs` | staff | AcademicRead | — | daftar `OrgRow` | — | — |
| POST | `/student_affairs/orgs` | `create_org` | staff | AcademicWrite | CreateOrgRequest | `OrgRow` | gateway | — |
| GET | `/student_affairs/evote/elections` | `list_elections` | staff | AcademicRead | — | daftar `ElectionRow` | — | — |
| POST | `/student_affairs/evote/elections` | `create_election` | staff | AcademicWrite | CreateElectionRequest | `ElectionRow` | gateway | — |
| POST | `/student_affairs/evote/elections/{id}/status` | `set_election_status` | staff | AcademicWrite | ElectionStatusRequest | `ElectionRow` | gateway | — |
| POST | `/student_affairs/evote/elections/{id}/voters` | `add_voter` | staff | AcademicWrite | AddVoterRequest | `Value` | gateway | — |
| GET | `/student_affairs/evote/elections/{id}/results` | `results` | staff | AcademicRead | path:Uuid | daftar `ResultRow` | — | — |
| GET | `/portal/student_affairs/evote/elections` | `portal_elections` | portal | SelfService; identitas: current_student, require_student_context | — | daftar `PortalElectionRow` | — | — |
| POST | `/portal/student_affairs/evote/elections/{id}/ballots` | `cast_ballot` | portal | SelfService; identitas: current_student, require_student_context | CastBallotRequest | `Value` | gateway | — |
| GET | `/portal/student_affairs/discipline-points` | `portal_points` | portal | terautentikasi (tanpa izin khusus) | — | Response | — | — |

### A.3 DTO request

**`CreatePointsRequest`** — dipakai `POST /student_affairs/discipline-points`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `points` | `i16` | ya | — |
| `category` | `String` | ya | — |
| `note` | `Option<String>` | tidak | — |
| `recorded_on` | `Option<String>` | tidak | — |

**`CreateLetterRequest`** — dipakai `POST /student_affairs/warning-letters`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `level` | `String` | ya | — |
| `reason` | `String` | ya | — |
| `signed_document_key` | `Option<String>` | tidak | — |

**`CreateExtracurricularRequest`** — dipakai `POST /student_affairs/extracurriculars`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `coach_employee_id` | `Option<Uuid>` | tidak | — |
| `schedule_note` | `Option<String>` | tidak | — |

**`CreateOrgRequest`** — dipakai `POST /student_affairs/orgs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `org_type` | `String` | ya | — |
| `period_label` | `String` | ya | — |

**`CreateElectionRequest`** — dipakai `POST /student_affairs/evote/elections`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `starts_at` | `String` | ya | — |
| `ends_at` | `String` | ya | — |

**`ElectionStatusRequest`** — dipakai `POST /student_affairs/evote/elections/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`AddVoterRequest`** — dipakai `POST /student_affairs/evote/elections/{id}/voters`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |

**`CastBallotRequest`** — dipakai `POST /portal/student_affairs/evote/elections/{id}/ballots`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `candidate_ref` | `String` | ya | — |

### A.4 DTO response

- **`PointsRow`**: `id`, `student_id`, `points`, `category`, `note`?, `recorded_on`, `created_at`
- **`LetterRow`**: `id`, `student_id`, `level`, `reason`, `issued_on`, `signed_document_key`?, `created_at`
- **`ExtracurricularRow`**: `id`, `name`, `coach_employee_id`?, `schedule_note`?, `created_at`
- **`OrgRow`**: `id`, `name`, `org_type`, `period_label`, `created_at`
- **`ElectionRow`**: `id`, `title`, `starts_at`, `ends_at`, `status`, `created_at`
- **`ResultRow`**: `candidate_ref`, `votes`
- **`PortalElectionRow`**: `id`, `title`, `starts_at`, `ends_at`, `status`, `has_voted`

### A.5 Tabel dan kolom

**`saf_discipline_points`** — migrasi `20261209000080_fase4_student_affairs.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `points` | `SMALLINT` | ya | — | — | — |
| `category` | `VARCHAR(60)` | ya | — | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `recorded_on` | `DATE` | ya | CURRENT_DATE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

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

**`saf_extracurriculars`** — migrasi `20261209000080_fase4_student_affairs.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(80)` | ya | — | — | — |
| `coach_employee_id` | `UUID` | tidak | — | — | `mod_employees` |
| `schedule_note` | `VARCHAR(120)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (scope_id, name)`

**`saf_student_orgs`** — migrasi `20261209000080_fase4_student_affairs.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(80)` | ya | — | — | — |
| `org_type` | `VARCHAR(20)` | ya | — | `OSIS`, `OPPM`, `BEM` | — |
| `period_label` | `VARCHAR(40)` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, org_type, period_label)`

**`saf_warning_letters`** — migrasi `20261209000080_fase4_student_affairs.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `level` | `VARCHAR(10)` | ya | — | `SP1`, `SP2`, `SP3` | — |
| `reason` | `TEXT` | ya | — | — | — |
| `issued_on` | `DATE` | ya | CURRENT_DATE | — | — |
| `signed_document_key` | `VARCHAR(200)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `saf_discipline_points.student_id` | `mod_students` | `students` | ya |
| `saf_discipline_points.person_id` | `core_persons` | `core` | tidak |
| `saf_evote_ballots.election_id` | `saf_evote_elections` | `student_affairs` | tidak |
| `saf_evote_voter_roll.election_id` | `saf_evote_elections` | `student_affairs` | tidak |
| `saf_evote_voter_roll.student_id` | `mod_students` | `students` | ya |
| `saf_evote_voter_roll.person_id` | `core_persons` | `core` | tidak |
| `saf_extracurriculars.coach_employee_id` | `mod_employees` | `employees` | ya |
| `saf_extracurriculars.person_id` | `core_persons` | `core` | tidak |
| `saf_warning_letters.student_id` | `mod_students` | `students` | ya |
| `saf_warning_letters.person_id` | `core_persons` | `core` | tidak |
| `rpt_extracurricular_grades.extracurricular_id` (modul `academic`) | `saf_extracurriculars` | `student_affairs` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `SAF_ALREADY_VOTED` | BR-VOTE-01 | Siswa tidak terdaftar sebagai pemilih atau sudah memilih. | POST /portal/student_affairs/evote/elections/{id}/ballots |
| `SAF_CANDIDATE_INVALID` | — | Kandidat wajib diisi, maksimal 80 karakter. | POST /portal/student_affairs/evote/elections/{id}/ballots |
| `SAF_CATEGORY_INVALID` | — | Kategori wajib diisi, maksimal 60 karakter. | POST /student_affairs/discipline-points |
| `SAF_COACH_NOT_FOUND` | — | Pembina tidak ditemukan pada ruang kerja ini. | POST /student_affairs/extracurriculars |
| `SAF_DATE_INVALID` | — | Tanggal harus YYYY-MM-DD. | POST /student_affairs/discipline-points |
| `SAF_ELECTION_NOT_FOUND` | — | Pemilihan tidak ditemukan pada ruang kerja ini. | GET /student_affairs/evote/elections/{id}/results; POST /portal/student_affairs/evote/elections/{id}/ballots; POST /student_affairs/evote/elections/{id}/status; POST /student_affairs/evote/elections/{id}/voters |
| `SAF_ELECTION_NOT_OPEN` | FR-EDU-10 | Pemilihan belum dibuka atau sudah ditutup. | POST /portal/student_affairs/evote/elections/{id}/ballots |
| `SAF_EXTRACURRICULAR_DUPLICATE` | FR-EDU-10 | Nama ekskul sudah ada pada ruang kerja ini. | POST /student_affairs/extracurriculars |
| `SAF_NAME_INVALID` | — | Nama ekskul wajib diisi, maksimal 80 karakter. | POST /student_affairs/extracurriculars; POST /student_affairs/orgs |
| `SAF_ORG_DUPLICATE` | FR-EDU-10 | Organisasi dengan tipe dan periode itu sudah ada. | POST /student_affairs/orgs |
| `SAF_PERIOD_INVALID` | — | Periode wajib diisi, maksimal 40 karakter. | POST /student_affairs/orgs |
| `SAF_POINTS_INVALID` | — | points harus 1-100. | POST /student_affairs/discipline-points |
| `SAF_RANGE_INVALID` | — | ends_at harus setelah starts_at. | POST /student_affairs/evote/elections |
| `SAF_REASON_INVALID` | — | Alasan wajib diisi, maksimal 2000 karakter. | POST /student_affairs/warning-letters |
| `SAF_RESULTS_SEALED` | BR-VOTE-01 | Hasil baru dapat dibaca setelah pemilihan ditutup. | GET /student_affairs/evote/elections/{id}/results |
| `SAF_STUDENT_NOT_FOUND` | — | Siswa tidak ditemukan pada ruang kerja ini. | POST /student_affairs/discipline-points; POST /student_affairs/evote/elections/{id}/voters; POST /student_affairs/warning-letters |
| `SAF_TITLE_INVALID` | — | Judul pemilihan wajib diisi, maksimal 120 karakter. | POST /student_affairs/evote/elections |
| `SAF_VOTER_DUPLICATE` | FR-EDU-10 | Siswa sudah terdaftar sebagai pemilih pada pemilihan ini. | POST /student_affairs/evote/elections/{id}/voters |
| `STUDENT_CONTEXT_REQUIRED` | BR-VOTE-01 | Pemungutan suara hanya dari konteks siswa. | GET /portal/student_affairs/evote/elections; POST /portal/student_affairs/evote/elections/{id}/ballots |

### A.8 Konfigurasi UI web generik

Judul: **Kesiswaan** — layar `/student_affairs/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `poin` | Poin disiplin | `saf_discipline_points` | ya |
| `sp` | Surat peringatan | `saf_warning_letters` | ya |
| `evote` | E-vote | `saf_evote_elections` | ya |
| `dpt` | DPT | `saf_evote_voter_roll` | tidak (tab anak/tautan) |
| `ekskul` | Ekstrakurikuler | `saf_extracurriculars` | ya |
| `organisasi` | Organisasi | `saf_student_orgs` | ya |

<!-- AUTO:END -->
