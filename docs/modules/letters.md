# Surat & Perizinan — `letters`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `letters` |
| Nama tampil | Surat & Perizinan |
| Tier / kategori | Plugin / Tata Kelola |
| Prefix API | `/api/v1/letters` |
| Crate | `mod-letters` |
| Rute web | `/modules/letters` (surat), `/modules/letters/{id}` (target), `/modules/letters/templates` (target) |
| Menu | Plugin › Tata Kelola › Surat & Perizinan |
| Prasyarat (informasi) | `sign` |
| Dipakai oleh | `employees` (SK lewat `issue_letter`; `mod_employees.sk_letter_id`) |
| Status implementasi | Backend: buat surat bernomor otomatis, tanda tangani (membuat dokumen `sign`). UI web: generik (buat + Tanda Tangani). Mobile: — |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Membuat surat resmi bernomor (SK, surat keterangan, undangan, surat tugas) dan
perizinan (izin keluar, izin kegiatan) dari templat, lalu menandatanganinya secara elektronik.

**Termasuk.** Templat surat dengan variabel, penomoran otomatis per jenis, draf → tanda tangan,
pencabutan, arsip surat masuk/keluar, permohonan izin (target).

**Tidak termasuk.** Segel PDF dan verifikasi publik (`sign`), alur persetujuan (`approvals`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Surat bernomor | Judul + isi; nomor unik per ruang kerja dari mesin nomor urut. | Ada | FR-GOV-03 |
| F-02 | Tanda tangan elektronik | Membuat dokumen bersegel di `sign` dan menautkan `sign_document_id`; sekali saja. | Ada | FR-GOV-02 |
| F-03 | Terbit dari modul lain | `issue_letter` dipakai `employees` untuk SK. | Ada | BR-HR-02 |
| F-04 | Templat surat | Jenis surat, kop, variabel (`{{nama}}`, `{{nip}}`), pola nomor per jenis. | Belum | — |
| F-05 | Persetujuan sebelum tanda tangan | Kategori approval per jenis surat. | Belum (`letters` belum menerbitkan event approval) | catatan WP-2.1 |
| F-06 | Surat masuk/keluar | Register surat masuk (pengirim, perihal, disposisi). | Belum | — |
| F-07 | Perizinan | Permohonan izin (keluar asrama, kegiatan) → persetujuan → surat izin. | Belum (izin asrama ada di `boarding`) | — |
| F-08 | Detail & cetak | Pratinjau surat, unduh PDF bersegel. | Sebagian (PDF lewat `sign`) | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Surat | `mod_letters` | unik `(scope_id, letter_number)` | draf (tanpa `sign_document_id`) → ditandatangani |

Relasi: `sign_document_id` → `mod_sign_documents` (lintas modul `sign`); `created_by` → `core_users`;
masuk `mod_employees.sk_letter_id`.

```mermaid
erDiagram
    mod_letters |o--o| mod_sign_documents : sign_document_id
    mod_letters ||--o| mod_employees : SK
```

### 4.3 Register & templat surat (migrasi 20261210000034)

| Entitas | Tabel | Siklus/opsi | Rujukan |
|---|---|---|---|
| Templat surat | `ltr_templates` | `category` 10 nilai (KETERANGAN … EDARAN); `requestable`, `requires_approval`; ACTIVE/INACTIVE | — |
| Surat masuk | `ltr_incoming` | `NEW → DISPOSED → DONE → ARCHIVED`; `nature`: BIASA, PENTING, SEGERA, RAHASIA | — |
| Disposisi | `ltr_dispositions` | `SENT → READ → DONE`; 5 instruksi | `ltr_incoming`, `mod_employees` |
| Permohonan surat | `ltr_requests` | `SUBMITTED → PROCESSING → APPROVED → SIGNED → DONE` (`REJECTED`); `requester_kind`: SISWA, WALI, GURU, PEGAWAI | `ltr_templates`, `core_users`, `mod_students`, `mod_letters` |

Templat, register, dan disposisi ditulis lewat `/api/v1/rows/letters/<tabel>`; permohonan surat dibaca
lewat `GET /portal/letters/requests` (identitas dari token).

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/letters` | list | `HrRead` | Sebagian |
| H-02 | `/modules/letters/{id}` | detail (pratinjau, status tanda tangan, tautan verifikasi) | `HrRead` | Belum |
| H-03 | `/modules/letters/editor` | editor surat: pilih templat, format teks, kolom gabung, pratinjau berkop (Kop & cetak), simpan draf/templat, cetak | `LetterProcess` atau `HrWrite` | Ada |
| H-04 | `/modules/letters/templates` | list + editor | `Manage` | Belum |

**H-01:** cari nomor/judul; filter jenis, status (draf/ditandatangani/dicabut), tanggal; kolom Nomor,
Judul, Jenis, Status tanda tangan (teks), Dibuat oleh, Tanggal; aksi **Tanda tangani** (draf), **Unduh PDF**,
**Lihat**. Kondisi kode: kolom nomor, judul, ID dokumen tanda tangan; aksi Tanda Tangani.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Buat surat | `POST /letters` | Templat/jenis (target), Judul (`title`; ya), Isi (`body`, editor teks kaya; ya) | `LETTER_INCOMPLETE` | Ada |
| FM-02 Templat (target) | `POST /letters/templates` | Jenis, nama, kop, isi dengan variabel, pola nomor | variabel dikenal | Belum |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Konfirmasi | Endpoint | Status |
|---|---|---|---|---|---|
| A-01 | Lihat surat | `HrRead` | — | `GET /letters` | Ada (tanpa izin baca khusus) |
| A-02 | Buat surat (juga `template_id`, `recipient`, `classification_code`, `letter_date`) | `HrWrite` atau `LetterProcess` | — | `POST /letters` | Ada |
| A-03 | Tanda tangani | `Approve` | ya: "Tanda tangani surat <nomor>? Isi tidak dapat diubah lagi." | `POST /letters/{id}/sign` | Ada |
| A-04 | Ubah draf (editor; hanya `DRAFT` tanpa tanda tangan) | `HrWrite` atau `LetterProcess` | — | `PATCH /letters/{id}` | Ada |
| A-05 | Buka satu surat (editor & panel cetak di detail surat) | `HrRead` atau `LetterProcess` | — | `GET /letters/{id}` | Ada |
| A-05 | Cabut surat | `Manage` | ya + alasan | lewat `POST /sign/{id}/revoke` (dokumen) | Sebagian |

### 7.1 Endpoint dari router gabungan

Endpoint berikut dipasang lewat `.merge(...)` di router modul dan baru terdata setelah inventaris mengikuti router gabungan (PR 63 modul). Ketentuannya sama dengan aksi di atas. Daftar templat dan daftar permohonan kini mewajibkan `LetterProcess`, `HrRead`, atau `SelfService`; pengguna tanpa `LetterProcess`/`HrRead` hanya melihat permohonan miliknya (diperbaiki di PR 63 modul; sebelumnya rute ini hanya butuh login).

| Aksi | Izin | Endpoint | Galat utama | Status |
|---|---|---|---|---|
| list templates | `HrRead` atau `LetterProcess` atau `SelfService` | `GET /letters/templates` | — | Ada (API) |
| list requests | `HrRead` atau `LetterProcess` atau `SelfService` | `GET /letters/requests` | — | Ada (API) |
| create request | `SelfService` | `POST /letters/requests` | — | Ada (API) |
| list incoming | `HrRead` atau `LetterProcess` | `GET /letters/incoming` | — | Ada (API) |
| create incoming | `HrWrite` atau `LetterProcess` | `POST /letters/incoming` | — | Ada (API) |
| list dispositions | `HrRead` atau `LetterProcess` | `GET /letters/dispositions` | — | Ada (API) |
| create disposition | `Approve` atau `LetterProcess` | `POST /letters/dispositions` | — | Ada (API) |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Surat massal (mail merge) | Satu templat × daftar orang → banyak surat bernomor berurutan. | Belum |
| B-02 | Tanda tangan massal | Surat draf terpilih; satu dokumen `sign` per surat. | Belum |
| B-03 | Ekspor register | Register surat keluar per periode. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Surat | Ada | Ada | Belum | draf Belum; setelah ditandatangani **Tidak boleh** | hapus hanya draf (Belum); bertanda tangan: cabut |

## 10. Alur Status

`DRAF` (belum `sign_document_id`) → `DITANDATANGANI` (`POST /letters/{id}/sign`) → `DICABUT` (dokumen sign
dicabut). Target: `DRAF → MENUNGGU_PERSETUJUAN → DISETUJUI → DITANDATANGANI`.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Judul dan isi wajib. | `LETTER_INCOMPLETE` | Ada |
| R-02 | Nomor unik otomatis. | UNIQUE + mesin nomor urut | Ada |
| R-03 | Surat hanya ditandatangani sekali. | `LETTER_ALREADY_SIGNED`; `LETTER_NOT_FOUND` | Ada |
| R-04 | Surat bertanda tangan tidak diubah. | tidak ada endpoint ubah | Ada |

## 12. Hak Akses

Lihat `HrRead` (target; kode hanya login). Buat `HrWrite`. Tanda tangan `Approve` (PRINCIPAL/HEAD/KEPALA, ADMIN).

## 13. Integrasi, Audit, dan Notifikasi

`sign` (`issue_document`), `employees` (SK), `approvals` (target event). Audit gateway + audit `SIGN` di `sign`.
Notifikasi (target): penanda tangan — surat menunggu; pembuat — surat ditandatangani.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Templat, variabel, pola nomor per jenis belum ada. | Setiap surat diketik manual. | P1 | — |
| G-02 | Persetujuan sebelum tanda tangan belum ada. | Penanda tangan langsung tanpa review. | P2 | catatan WP-2.1 |
| G-03 | Perizinan & surat masuk belum ada. | — | P2 | — |
| G-04 | Detail/pratinjau belum ada; surat terbaca semua pengguna login. | — | P2 | T-110, §10 standar |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `letters` |
| Nama manifest | Persuratan & Perizinan |
| Tier | Plugin |
| Kategori | Tata Kelola (`Governance`) |
| Crate | `mod-letters` |
| Prefix API | `/api/v1/letters`, `/api/v1/portal/letters` |
| Prasyarat (informasi, tidak ditegakkan) | `sign` |
| Peran terkait | — |
| UI web generik `/modules/letters` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/letters/LetterEditor.svelte`, `frontend/apps/web/src/lib/letters/LetterPrintPanel.svelte` |
| Jumlah endpoint / tabel | 14 / 5 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/letters` | `list` | staff | HrRead + LetterProcess | KeysetQuery | halaman `LetterRow` | — | — |
| POST | `/letters` | `create` | staff | HrWrite atau LetterProcess | CreateRequest | `LetterRow` | gateway | — |
| GET | `/letters/{id}` | `get_letter` | staff | HrRead + LetterProcess | path:Uuid | `LetterRow` | — | — |
| PATCH | `/letters/{id}` | `update_letter` | staff | HrWrite atau LetterProcess | UpdateRequest | `LetterRow` | gateway | — |
| POST | `/letters/{id}/sign` | `sign_letter` | staff | Approve | path:Uuid | `Value` | gateway | — |
| GET | `/letters/templates` | `list_templates` | staff | HrRead atau LetterProcess atau SelfService | — | daftar `TemplateRow` | — | — |
| POST | `/letters/templates` | `create_template` | staff | HrWrite atau LetterProcess | CreateTemplateRequest | `TemplateRow` | gateway | — |
| GET | `/letters/requests` | `list_requests` | staff | HrRead atau LetterProcess atau SelfService | KeysetQuery | halaman `RequestRow` | — | — |
| POST | `/letters/requests` | `create_request` | staff | SelfService | CreateLetterRequest | `RequestRow` | gateway | — |
| GET | `/letters/incoming` | `list_incoming` | staff | HrRead atau LetterProcess | KeysetQuery | halaman `IncomingRow` | — | — |
| POST | `/letters/incoming` | `create_incoming` | staff | HrWrite atau LetterProcess | CreateIncomingRequest | `IncomingRow` | gateway | — |
| GET | `/letters/dispositions` | `list_dispositions` | staff | HrRead atau LetterProcess | KeysetQuery | halaman `DispositionRow` | — | — |
| POST | `/letters/dispositions` | `create_disposition` | staff | Approve atau LetterProcess | CreateDispositionRequest | `DispositionRow` | gateway | — |
| GET | `/portal/letters/requests` | `portal_requests` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | Response | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /letters`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateRequest`** — dipakai `POST /letters`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `body` | `String` | ya | — |
| `kind` | `Option<String>` | tidak | Letter kind (e.g. `UNDANGAN`, `SK`); selects the `(LETTER, kind)` numbering format (K-51). |
| `template_id` | `Option<Uuid>` | tidak | Template the letter was written from (letter editor); must belong to the workspace. |
| `recipient` | `Option<String>` | tidak | — |
| `classification_code` | `Option<String>` | tidak | — |
| `letter_date` | `Option<NaiveDate>` | tidak | — |

**`UpdateRequest`** — dipakai `PATCH /letters/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `Option<String>` | tidak | — |
| `body` | `Option<String>` | tidak | — |
| `recipient` | `Option<String>` | tidak | — |
| `classification_code` | `Option<String>` | tidak | — |
| `letter_date` | `Option<NaiveDate>` | tidak | — |

**`CreateTemplateRequest`** — dipakai `POST /letters/templates`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `category` | `String` | ya | — |
| `classification_code` | `String` | ya | — |
| `body` | `String` | ya | — |
| `signer_role` | `String` | ya | — |
| `requestable` | `Option<bool>` | tidak | — |
| `requires_approval` | `Option<bool>` | tidak | — |

**`CreateLetterRequest`** — dipakai `POST /letters/requests`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `template_id` | `Uuid` | ya | — |
| `requester_kind` | `String` | ya | — |
| `requester_name` | `String` | ya | — |
| `student_id` | `Option<Uuid>` | tidak | — |
| `purpose` | `String` | ya | — |
| `needed_by` | `Option<NaiveDate>` | tidak | — |

**`CreateIncomingRequest`** — dipakai `POST /letters/incoming`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `agenda_number` | `Option<String>` | tidak | — |
| `received_on` | `NaiveDate` | ya | — |
| `letter_number` | `String` | ya | — |
| `letter_date` | `Option<NaiveDate>` | tidak | — |
| `sender` | `String` | ya | — |
| `subject` | `String` | ya | — |
| `nature` | `Option<String>` | tidak | — |

**`CreateDispositionRequest`** — dipakai `POST /letters/dispositions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `incoming_id` | `Uuid` | ya | — |
| `to_employee_id` | `Uuid` | ya | — |
| `instruction` | `String` | ya | — |
| `note` | `Option<String>` | tidak | — |
| `due_on` | `Option<NaiveDate>` | tidak | — |

### A.4 DTO response

- **`LetterRow`**: `id`, `letter_number`, `title`, `body`, `sign_document_id`?, `created_at`, `status`, `template_id`?, `recipient`?, `classification_code`?, `letter_date`?
- **`TemplateRow`**: `id`, `name`, `category`, `classification_code`, `body`, `signer_role`, `requestable`, `requires_approval`, `status`
- **`RequestRow`**: `id`, `request_number`?, `template_id`, `requester_kind`, `requester_name`, `purpose`, `needed_by`?, `status`
- **`IncomingRow`**: `id`, `agenda_number`?, `received_on`, `letter_number`, `sender`, `subject`, `nature`, `status`
- **`DispositionRow`**: `id`, `incoming_id`, `to_employee_id`, `instruction`, `note`?, `due_on`?, `status`

### A.5 Tabel dan kolom

**`ltr_dispositions`** — migrasi `20261210000034_letters_workflows_sign.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `incoming_id` | `UUID` | ya | — | — | `ltr_incoming` |
| `to_employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `instruction` | `VARCHAR(24)` | ya | — | `TINDAK_LANJUTI`, `PELAJARI`, `HADIRI`, `ARSIPKAN`, `SIAPKAN_JAWABAN` | — |
| `note` | `TEXT` | tidak | — | — | — |
| `due_on` | `DATE` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'SENT' | `SENT`, `READ`, `DONE` | — |
| `response` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`ltr_incoming`** — migrasi `20261210000034_letters_workflows_sign.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `agenda_number` | `VARCHAR(50)` | tidak | — | — | — |
| `received_on` | `DATE` | ya | — | — | — |
| `letter_number` | `VARCHAR(100)` | ya | — | — | — |
| `letter_date` | `DATE` | tidak | — | — | — |
| `sender` | `VARCHAR(200)` | ya | — | — | — |
| `subject` | `VARCHAR(300)` | ya | — | — | — |
| `nature` | `VARCHAR(16)` | ya | 'BIASA' | `BIASA`, `PENTING`, `SEGERA`, `RAHASIA` | — |
| `attachment_key` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'NEW' | `NEW`, `DISPOSED`, `DONE`, `ARCHIVED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`ltr_requests`** — migrasi `20261210000034_letters_workflows_sign.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `request_number` | `VARCHAR(50)` | tidak | — | — | — |
| `template_id` | `UUID` | ya | — | — | `ltr_templates` |
| `requester_kind` | `VARCHAR(16)` | ya | — | `SISWA`, `WALI`, `GURU`, `PEGAWAI` | — |
| `requester_name` | `VARCHAR(200)` | ya | — | — | — |
| `requester_user_id` | `UUID` | tidak | — | — | `core_users` |
| `student_id` | `UUID` | tidak | — | — | `mod_students` |
| `purpose` | `TEXT` | ya | — | — | — |
| `needed_by` | `DATE` | tidak | — | — | — |
| `letter_id` | `UUID` | tidak | — | — | `mod_letters` |
| `status` | `VARCHAR(20)` | ya | 'SUBMITTED' | `SUBMITTED`, `PROCESSING`, `APPROVED`, `SIGNED`, `DONE`, `REJECTED` | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`ltr_templates`** — migrasi `20261210000034_letters_workflows_sign.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `category` | `VARCHAR(24)` | ya | — | `KETERANGAN`, `REKOMENDASI`, `TUGAS`, `UNDANGAN`, `KEPUTUSAN`, `PANGGILAN`, `PEMBERITAHUAN`, `IZIN`, `MUTASI`, `EDARAN` | — |
| `classification_code` | `VARCHAR(20)` | ya | — | — | — |
| `body` | `TEXT` | ya | — | — | — |
| `signer_role` | `VARCHAR(100)` | ya | — | — | — |
| `requestable` | `BOOLEAN` | ya | FALSE | — | — |
| `requires_approval` | `BOOLEAN` | ya | TRUE | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`mod_letters`** — migrasi `20261203000001_fase1_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `letter_number` | `VARCHAR(80)` | ya | — | — | — |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `body` | `TEXT` | ya | — | — | — |
| `sign_document_id` | `UUID` | tidak | — | — | `mod_sign_documents` |
| `created_by` | `UUID` | ya | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | — | — |
| `template_id` | `UUID` | tidak | — | — | `ltr_templates` |
| `recipient` | `VARCHAR(200)` | tidak | — | — | — |
| `classification_code` | `VARCHAR(20)` | tidak | — | — | — |
| `letter_date` | `DATE` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, letter_number)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `ltr_dispositions.incoming_id` | `ltr_incoming` | `letters` | tidak |
| `ltr_dispositions.to_employee_id` | `mod_employees` | `employees` | ya |
| `ltr_dispositions.person_id` | `core_persons` | `core` | tidak |
| `ltr_requests.template_id` | `ltr_templates` | `letters` | tidak |
| `ltr_requests.requester_user_id` | `core_users` | `core` | tidak |
| `ltr_requests.student_id` | `mod_students` | `students` | ya |
| `ltr_requests.letter_id` | `mod_letters` | `letters` | tidak |
| `ltr_requests.person_id` | `core_persons` | `core` | tidak |
| `mod_letters.sign_document_id` | `mod_sign_documents` | `sign` | ya |
| `mod_letters.created_by` | `core_users` | `core` | tidak |
| `mod_letters.template_id` | `ltr_templates` | `letters` | tidak |
| `mod_employees.sk_letter_id` (modul `employees`) | `mod_letters` | `letters` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `LETTER_ALREADY_SIGNED` | — | Surat ini sudah ditandatangani. | POST /letters/{id}/sign |
| `LETTER_BODY_TOO_LARGE` | — | Isi surat terlalu panjang. | PATCH /letters/{id}; POST /letters |
| `LETTER_FIELD_TOO_LONG` | — | Kolom {field} maksimal {max} karakter. | PATCH /letters/{id}; POST /letters |
| `LETTER_INCOMPLETE` | — | Judul dan isi surat wajib diisi. | PATCH /letters/{id}; POST /letters |
| `LETTER_NOT_EDITABLE` | — | Hanya surat berstatus draf yang dapat diubah. | PATCH /letters/{id} |
| `LETTER_NOT_FOUND` | — | Surat tidak ditemukan. | GET /letters/{id}; PATCH /letters/{id}; POST /letters; POST /letters/{id}/sign |
| `LETTER_TEMPLATE_NOT_FOUND` | — | Templat surat tidak ditemukan pada ruang kerja ini. | POST /letters |

### A.8 Konfigurasi UI web generik

Judul: **Persuratan & Perizinan** — layar `/letters/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `editor` | Buat surat (editor) | `mod_letters` | ya |
| `surat` | Surat keluar | `mod_letters` | ya |
| `templat` | Templat surat | `ltr_templates` | ya |
| `ajuan` | Ajuan surat | `ltr_requests` | ya |
| `surat-masuk` | Surat masuk | `ltr_incoming` | ya |
| `disposisi` | Disposisi | `ltr_dispositions` | ya |

<!-- AUTO:END -->
