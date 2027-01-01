# Persetujuan (Approvals) — `approvals`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `approvals` |
| Nama tampil | Persetujuan |
| Tier / kategori | Inti / Tata Kelola |
| Prefix API | `/api/v1/approvals` |
| Crate | `mod-approvals` |
| Rute web | `/modules/approvals` (kotak masuk), `/modules/approvals/{id}` (target), `/modules/approvals/categories` (target) |
| Menu | Modul Inti › Tata Kelola › Persetujuan (lencana jumlah menunggu giliran saya) |
| Dipakai oleh | `employees` (SK), `expenses` (klaim), `time_off` (cuti), `invoicing` (void/credit note); `letters` dan modul lain lewat `issue_request` |
| Peran terkait | `PRINCIPAL` (kepala), peran langkah apa pun yang diisi pada kategori |
| Status implementasi | Backend: mesin alur berjenjang, kategori, putuskan/batal/kirim ulang, outbox + worker efek. UI web: halaman generik (form ajukan manual + aksi Putuskan). Mobile: `approvals.tsx`. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mesin persetujuan berjenjang yang dipakai semua modul: menetapkan siapa yang
menyetujui (per kategori dan urutan peran), mencatat keputusan, dan meneruskan hasil final ke
modul asal secara andal (outbox).

**Pengguna.** Approver (kepala lembaga, admin yayasan, SDM, keuangan), pemohon (pegawai/staf),
admin (mengatur kategori).

**Termasuk.** Kategori dan langkah, permintaan, kotak masuk per giliran, keputusan
Setujui/Tolak/Minta Revisi, pembatalan dan kirim ulang oleh pemohon, ambang nominal kategori,
efek ke modul asal lewat outbox.

**Tidak termasuk.** Isi dokumen yang disetujui (tetap di modul asal) dan tanda tangan (`sign`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Kategori berjenjang | Kategori (kode, nama, minimum nominal) dengan langkah berurutan; tiap langkah = satu peran approver. | Ada | BR-GOV-01 |
| F-02 | Kategori bawaan | `SK_REVIEW`, `EXPENSE_CLAIM`, `LEAVE`, `INVOICE_ADJUSTMENT` dibuat otomatis saat pertama dipakai (peran `INSTITUTION_ADMIN`). | Ada | T-032 |
| F-03 | Ajukan permintaan | Modul asal memanggil `issue_request`; pengguna juga dapat mengajukan manual. | Ada | — |
| F-04 | Keputusan berjenjang | Setujui memajukan langkah; final di langkah terakhir. Tolak = final. Minta revisi kembali ke langkah 1. | Ada | BR-GOV-01 |
| F-05 | Larangan menyetujui sendiri | Pemohon tidak dapat memutuskan permintaannya. | Ada | BR-GOV-01 |
| F-06 | Urutan peran | Hanya pemegang peran langkah aktif yang dapat memutuskan. | Ada | BR-GOV-01 |
| F-07 | Batal & kirim ulang | Pemohon membatalkan permintaan yang berjalan; mengirim ulang setelah revisi. | Ada | T-034 |
| F-08 | Efek ke modul asal | Keputusan final ditulis ke outbox; worker menerapkan efek idempoten di modul asal. | Ada | T-030, T-031 |
| F-09 | Kotak masuk "giliran saya" | Daftar hanya permintaan yang menunggu peran pengguna; tab Diajukan saya, Riwayat. | Belum (daftar menampilkan semua permintaan ruang kerja) | — |
| F-10 | Detail permintaan | Ringkasan data modul asal (slot), linimasa keputusan per langkah. | Belum | T-262 |
| F-11 | Kelola kategori di UI | Buat/ubah kategori dan langkah. | Sebagian (API buat saja) | — |
| F-12 | Delegasi & tenggat | Delegasi approver saat cuti; eskalasi bila lewat tenggat. | Belum | — |
| F-13 | Notifikasi approver | Approver diberi tahu saat giliran tiba. | Belum | T-113 |

## 4. Entitas dan Relasi

### 4.1 Entitas

| Entitas | Tabel | Deskripsi | Kunci/unik | Siklus |
|---|---|---|---|---|
| Kategori | `mod_approval_categories` | Jenis persetujuan per ruang kerja + minimum nominal. | unik `(scope_id, code)` | — |
| Langkah | `mod_approval_steps` | Urutan peran approver per kategori. | unik `(category_id, step_order)` | — |
| Permintaan | `mod_approval_requests` | Satu permintaan atas entitas modul asal. | PK `id` | `PENDING`, `APPROVED`, `REJECTED`, `REVISION_REQUESTED`, `CANCELLED` |

### 4.2 Relasi

| Relasi | Kardinalitas | Ketentuan |
|---|---|---|
| `mod_approval_steps.category_id` → `mod_approval_categories` | 1 : n | langkah dibuat bersama kategori. |
| `mod_approval_requests.category_id` → kategori | n : 1 | kosong = kategori bawaan modul. |
| `requester_id`, `decided_by` → `core_users` | n : 1 | pelaku. |
| `module_code` + `entity_id` → entitas modul asal | polimorfik | tanpa FK; server memeriksa datanya ada di ruang kerja saat diajukan (K-119); modul asal menyimpan `approval_id`. |
| Masuk: `mod_expense_claims.approval_id`, `mod_leave_requests.approval_id`, `mod_invoice_adjustments.approval_id` | 1 : 1 | modul asal menunjuk permintaan. |

```mermaid
erDiagram
    mod_approval_categories ||--o{ mod_approval_steps : langkah
    mod_approval_categories ||--o{ mod_approval_requests : kategori
    mod_approval_requests ||--o| mod_expense_claims : approval_id
    mod_approval_requests ||--o| mod_leave_requests : approval_id
    mod_approval_requests ||--o| mod_invoice_adjustments : approval_id
```

### 4.3 Kebijakan approval (migrasi 20261210000031)

| Entitas | Tabel | Kolom kunci | Ketentuan |
|---|---|---|---|
| Kebijakan approval | `mod_approval_policies` | `feature_key`, `actions`, `approver_roles[]`, `is_active` | Satu baris per fitur/aksi; `matching_approval_policy` belum dipanggil dari jalur CRUD (lihat §14). |

Ditulis lewat `/api/v1/rows/approvals/mod_approval_policies`.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Entitas | Izin lihat | Status |
|---|---|---|---|---|---|
| H-01 | `/modules/approvals` | list (kotak masuk) | permintaan | login | Sebagian |
| H-02 | `/modules/approvals/{id}` | detail | permintaan | pemohon/approver | Belum |
| H-03 | `/modules/approvals/categories` | list + form | kategori & langkah | `Manage` | Belum |
| H-04 | mobile `approvals.tsx` | custom | permintaan | approver | Ada (layar mobile) |

### 5.1 H-01 Kotak Masuk
- Tab: **Giliran saya** (default; status `PENDING` dan peran langkah aktif = peran saya), **Diajukan saya**,
  **Semua** (khusus `Manage`), **Selesai**.
- Cari: modul asal, judul entitas (dari modul asal), pemohon. Filter: modul, kategori, status, rentang tanggal.
- Kolom: Modul asal, Ringkasan (judul entitas modul asal, bukan UUID), Kategori, Langkah (`current_step`/jumlah), Pemohon, Status, Diajukan.
- Aksi baris: **Setujui**, **Tolak**, **Minta revisi** (hanya di tab Giliran saya); **Batalkan**, **Kirim ulang** (tab Diajukan saya).
- Aksi massal: **Setujui terpilih** (hanya permintaan dengan peran sama, tanpa nominal di atas ambang khusus).
- Kondisi kode: tabel generik (Modul, Tahap, Status) dan form ajukan manual dengan input UUID entitas.

### 5.2 H-02 Detail Permintaan
- Header: modul asal + ringkasan entitas (slot dari modul asal), status, langkah aktif.
- Panel `ApprovalPanel`: langkah 1..n dengan peran, pemutus, waktu, catatan.
- Tombol sesuai peran: Setujui/Tolak/Minta revisi (approver), Batalkan/Kirim ulang (pemohon).
- Tab Riwayat (audit `DECIDE`, `CANCEL`, `RESUBMIT`).

### 5.3 H-03 Kategori
- Daftar kategori (kode, nama, minimum nominal, jumlah langkah, peran per langkah).
- Form kategori dengan tabel langkah yang dapat diurutkan (drag) dan pemilih peran dari `GET /roles`.

## 6. Form dan Input

### FM-01 Ajukan Manual — `POST /approvals`

| Label | Field API | Input | Wajib | Validasi/aturan | Sumber/default | Status |
|---|---|---|---|---|---|---|
| Modul asal | `module_code` | pilihan modul aktif | ya | kode modul dikenal (`UNKNOWN_MODULE`) dan punya data yang diajukan: pegawai (SK), klaim nota, tagihan (penyesuaian), surat, kasir (pembatalan), cuti (`APPROVAL_NOT_SUPPORTED`) | modul aktif | Ada (UI: 4 opsi tetap) |
| Entitas | `entity_id` | `EntityPicker` entitas modul asal | ya | data itu ada di ruang kerja ini (`REFERENCE_NOT_FOUND`) dan belum menunggu keputusan (`APPROVAL_ALREADY_PENDING`) | — | Sebagian (UUID mentah) |
| Tahap | `stage` | teks/pilihan | ya | tidak kosong (`STAGE_REQUIRED`) | nama kategori | Ada |
| Kategori | `category_code` | pilihan kategori | tidak | ada (`CATEGORY_NOT_FOUND`) | kategori bawaan modul | Ada (API) / Belum (UI) |
| Nominal | `amount_minor` | `MoneyInput` | tidak | ≥ 0 (`AMOUNT_INVALID`); ≥ minimum kategori (`CATEGORY_AMOUNT_BELOW_MINIMUM`) | — | Ada (API) / Belum (UI) |

Catatan: pengajuan manual dipakai untuk kasus di luar modul; pengajuan normal terjadi otomatis dari modul asal.

### FM-02 Keputusan — `POST /approvals/{id}/decide`

| Label | Field API | Input | Wajib | Validasi | Status |
|---|---|---|---|---|---|
| Keputusan | `decision` | tombol Setujui / Tolak / Minta revisi | ya | `APPROVED`, `REJECTED`, `REVISE` (`INVALID_DECISION`) | Ada (UI: dua opsi, tanpa REVISE) |
| Catatan | `note` | area teks | wajib untuk Tolak/Minta revisi (target) | maks 1000 | Ada (opsional) |

### FM-03 Kategori — `POST /approvals/categories`

| Label | Field API | Input | Wajib | Validasi | Status |
|---|---|---|---|---|---|
| Kode | `code` | teks kapital | ya | unik (`CATEGORY_CODE_EXISTS`) | Ada (API) |
| Nama | `name` | teks | ya | `CATEGORY_INCOMPLETE` | Ada (API) |
| Minimum nominal | `min_amount_minor` | `MoneyInput` | tidak | ≥ 0 (`CATEGORY_AMOUNT_INVALID`) | Ada (API) |
| Langkah | `steps[]` (urutan, peran) | tabel baris + pemilih peran | ya, ≥ 1 | urutan & peran valid (`CATEGORY_STEP_INVALID`) | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Lokasi | Izin | Konfirmasi | Endpoint | Efek | Status |
|---|---|---|---|---|---|---|---|
| A-01 | Lihat kotak masuk | H-01 | login | — | `GET /approvals` | daftar keyset | Ada (tanpa saringan giliran) |
| A-02 | Ajukan | H-01 | `SelfService` | — | `POST /approvals` | permintaan `PENDING` + event outbox | Ada |
| A-03 | Setujui / Tolak / Minta revisi | H-01, H-02, mobile | peran langkah aktif | Tolak & revisi wajib catatan | `POST /approvals/{id}/decide` | maju langkah / final; final → outbox | Ada |
| A-04 | Batalkan | H-02 | pemohon (`SelfService`) | ya | `POST /approvals/{id}/cancel` | `CANCELLED` (dari `PENDING`/`REVISION_REQUESTED`) | Ada |
| A-05 | Kirim ulang | H-02 | pemohon | — | `POST /approvals/{id}/resubmit` | `REVISION_REQUESTED` → `PENDING` | Ada |
| A-06 | Lihat kategori | H-03 | login (target `Manage`) | — | `GET /approvals/categories` | kategori + langkah | Ada |
| A-07 | Tambah kategori | H-03 | `Manage` | — | `POST /approvals/categories` | kategori + langkah | Ada |
| A-08 | Ubah kategori | H-03 | `Manage` | ya bila ada permintaan berjalan | target `PATCH /approvals/categories/{id}` | ubah nama/minimum/langkah (tidak memengaruhi permintaan berjalan) | Belum |
| A-09 | Detail permintaan | H-02 | pemohon/approver | — | target `GET /approvals/{id}` | detail + linimasa | Belum |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Setujui massal | Hanya permintaan di tab Giliran saya, satu per satu diproses dengan aturan A-03; hasil per baris. | Belum |
| B-02 | Ekspor riwayat | CSV permintaan terfilter (modul, status, periode) untuk audit. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip | Catatan |
|---|---|---|---|---|---|---|
| Permintaan | Ada `POST /approvals` (+ `issue_request` dari modul) | Ada `GET /approvals` | Belum | Lewat aksi: `POST /approvals/{id}/decide`, `POST /approvals/{id}/cancel`, `POST /approvals/{id}/resubmit` | **Tidak boleh** (jejak tata kelola) | — |
| Kategori + langkah | Ada `POST /approvals/categories` | Ada `GET /approvals/categories` | — | Belum | Arsip: Belum (hapus tidak boleh bila dipakai) | — |

## 10. Alur Status

```mermaid
stateDiagram-v2
    [*] --> PENDING: diajukan (langkah 1)
    PENDING --> PENDING: Setujui (langkah berikut)
    PENDING --> APPROVED: Setujui di langkah terakhir
    PENDING --> REJECTED: Tolak
    PENDING --> REVISION_REQUESTED: Minta revisi (kembali ke langkah 1)
    REVISION_REQUESTED --> PENDING: Kirim ulang
    PENDING --> CANCELLED: Batalkan (pemohon)
    REVISION_REQUESTED --> CANCELLED: Batalkan (pemohon)
    APPROVED --> [*]
    REJECTED --> [*]
    CANCELLED --> [*]
```

Hanya `APPROVED` dan `REJECTED` yang menulis event outbox ke modul asal.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Pemohon tidak boleh memutuskan permintaannya sendiri. | `SELF_APPROVAL_FORBIDDEN` (BR-GOV-01) | Ada |
| R-02 | Hanya peran langkah aktif yang boleh memutuskan. | `APPROVAL_STEP_ORDER` (BR-GOV-01) | Ada |
| R-03 | Hanya permintaan `PENDING` yang dapat diputuskan. | `APPROVAL_NOT_PENDING` | Ada |
| R-04 | Keputusan hanya `APPROVED`/`REJECTED`/`REVISE`. | `INVALID_DECISION` | Ada |
| R-05 | Batal hanya oleh pemohon saat `PENDING`/`REVISION_REQUESTED`. | `APPROVAL_NOT_CANCELLABLE` | Ada |
| R-06 | Kirim ulang hanya oleh pemohon saat `REVISION_REQUESTED`. | `APPROVAL_RESUBMIT_FORBIDDEN`, `APPROVAL_NOT_IN_REVISION` | Ada |
| R-07 | Kategori minimal satu langkah; kode unik; minimum ≥ 0. | `CATEGORY_INCOMPLETE`, `CATEGORY_CODE_EXISTS`, `CATEGORY_AMOUNT_INVALID`, `CATEGORY_STEP_INVALID` | Ada |
| R-08 | Nominal permintaan ≥ minimum kategori. | `CATEGORY_AMOUNT_BELOW_MINIMUM` | Ada |
| R-09 | Efek ke modul asal idempoten dan tahan gagal (retry, dead-letter). | outbox `FOR UPDATE SKIP LOCKED`, 5 percobaan | Ada |
| R-10 | Catatan wajib untuk Tolak dan Minta revisi. | target `NOTE_REQUIRED` | Belum |

## 12. Hak Akses

| Aksi | Izin | Peran bawaan | Catatan |
|---|---|---|---|
| Lihat kotak masuk | login; target: pemohon melihat miliknya, approver melihat giliran perannya, `Manage` melihat semua | semua | Kode: semua permintaan ruang kerja terbaca (G-02). |
| Ajukan, batal, kirim ulang | `SelfService` | semua staf | identitas = token. |
| Putuskan | peran langkah (`role_matches_step`) | sesuai kategori | bukan izin `Approve` generik. |
| Kelola kategori | `Manage` | ADMIN | — |

## 13. Integrasi, Audit, dan Notifikasi

- **Outbox:** `core_integration_outbox` + worker gateway (`bins/edutren-server/src/outbox.rs`): handler `expenses`, `employees`, `time_off`, `invoicing`, `pos` (void POS); `letters` belum punya produsen event.
- **API untuk modul:** `issue_request`, `issue_request_with_category`, `validate_decision`. Kategori bawaan termasuk `pos`/`POS_VOID` (peran `INSTITUTION_ADMIN`).
- **Audit domain:** `DECIDE`, `CANCEL`, `RESUBMIT`; plus audit gateway.
- **Notifikasi (target):** approver saat giliran tiba; pemohon saat diputuskan/diminta revisi; eskalasi tenggat.
- **Dead-letter:** baris outbox `FAILED` belum punya layar/CLI pemulihan (catatan WP-2.1).

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Kotak masuk tidak disaring per giliran/peran; tidak ada detail. | Approver kesulitan menemukan tugasnya. | P1 | T-110 |
| G-02 | `GET /approvals` menampilkan semua permintaan ruang kerja ke semua pengguna login. | Kebocoran informasi antar-bagian. | P1 | §10 standar |
| G-03 | UI keputusan tanpa opsi Minta revisi; form ajukan meminta UUID mentah. | Fitur revisi tidak terpakai; input rawan salah. | P1 | T-110 |
| G-04 | Kategori tidak dapat diubah/diarsip; tidak ada UI kategori. | Alur tidak dapat disesuaikan tanpa API. | P2 | — |
| G-05 | Notifikasi approver, delegasi, tenggat belum ada. | Permintaan tertahan. | P2 | T-113 |
| G-06 | Pemulihan dead-letter outbox belum ada. | Efek gagal harus diperbaiki manual di DB. | P2 | catatan WP-2.1 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `approvals` |
| Nama manifest | Persetujuan |
| Tier | Inti (core) |
| Kategori | Tata Kelola (`Governance`) |
| Crate | `mod-approvals` |
| Prefix API | `/api/v1/approvals` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | `PRINCIPAL` (Kepala Sekolah) |
| UI web generik `/modules/approvals` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/governance/screens/ApprovalInbox.svelte` |
| Jumlah endpoint / tabel | 8 / 4 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/approvals` | `list` | staff | Approve + SelfService | ListQuery | halaman `ApprovalListRow` | — | — |
| POST | `/approvals` | `create` | staff | SelfService | CreateRequest | `ApprovalRow` | gateway | — |
| GET | `/approvals/categories` | `list_categories` | staff | SelfService | KeysetQuery | halaman `CategoryWithSteps` | — | — |
| POST | `/approvals/categories` | `create_category` | staff | Manage | CreateCategoryRequest | `CategoryWithSteps` | gateway | — |
| GET | `/approvals/{id}` | `get_one` | staff | Approve + SelfService; peran langkah approval | path:Uuid | `ApprovalDetailRow` | — | — |
| POST | `/approvals/{id}/decide` | `decide` | staff | peran langkah approval | DecideRequest | `ApprovalRow` | domain + gateway | — |
| POST | `/approvals/{id}/cancel` | `cancel` | staff | SelfService | path:Uuid, bytes:Bytes | `ApprovalRow` | domain + gateway | — |
| POST | `/approvals/{id}/resubmit` | `resubmit` | staff | SelfService | path:Uuid, bytes:Bytes | `ApprovalRow` | domain + gateway | — |

### A.3 DTO request

**`ListQuery`** — dipakai `GET /approvals`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `mine` | `bool` | tidak | Only what waits for this caller's decision and what they asked for themselves. |

**`CreateRequest`** — dipakai `POST /approvals`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `module_code` | `String` | ya | — |
| `entity_id` | `Uuid` | ya | — |
| `stage` | `String` | ya | — |
| `category_code` | `Option<String>` | tidak | — |
| `amount_minor` | `Option<i64>` | tidak | — |

**`KeysetQuery`** — dipakai `GET /approvals/categories`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateCategoryRequest`** — dipakai `POST /approvals/categories`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `code` | `String` | ya | — |
| `name` | `String` | ya | — |
| `min_amount_minor` | `i64` | tidak | — |
| `steps` | `Vec<CreateStepRequest>` | ya | — |

**`DecideRequest`** — dipakai `POST /approvals/{id}/decide`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `decision` | `String` | ya | — |
| `note` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`ApprovalListRow`**: `id`, `module_code`, `entity_id`, `stage`, `status`, `decision_note`?, `created_at`, `current_step`, `approver_role`?, `requester_id`, `category_id`?, `target_table`?, `title`?, `requester_name`?, `can_decide`
- **`ApprovalRow`**: `id`, `module_code`, `entity_id`, `stage`, `status`, `decision_note`?, `created_at`
- **`CategoryWithSteps`**: `category`, `steps`
- **`ApprovalDetailRow`**: `id`, `scope_type`, `scope_id`, `module_code`, `entity_id`, `stage`, `status`, `decision_note`?, `requester_id`, `decided_by`?, `decided_at`?, `created_at`, `category_id`?, `current_step`, `feature_key`?, `action`?, `payload`?, `title`?, `approver_role`?

### A.5 Tabel dan kolom

**`mod_approval_categories`** — migrasi `20261206000020_approval_workflow.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `code` | `VARCHAR(50)` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `min_amount_minor` | `BIGINT` | ya | 0 | — | — |

Unik: `UNIQUE (scope_id, code)`

**`mod_approval_policies`** — migrasi `20261210000031_crud_approval_policies.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `feature_key` | `VARCHAR(120)` | ya | — | — | — |
| `actions` | `TEXT[]` | ya | ARRAY | — | — |
| `approver_roles` | `TEXT[]` | ya | — | — | — |
| `is_active` | `BOOLEAN` | ya | TRUE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, feature_key)`

**`mod_approval_requests`** — migrasi `20261203000001_fase1_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `module_code` | `VARCHAR(50)` | ya | — | — | — |
| `entity_id` | `UUID` | ya | — | — | — |
| `stage` | `VARCHAR(60)` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'PENDING' | `PENDING`, `APPROVED`, `REJECTED`, `REVISION_REQUESTED`, `CANCELLED` | — |
| `decision_note` | `TEXT` | tidak | — | — | — |
| `requester_id` | `UUID` | ya | — | — | `core_users` |
| `decided_by` | `UUID` | tidak | — | — | `core_users` |
| `decided_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `category_id` | `UUID` | tidak | — | — | `mod_approval_categories` |
| `current_step` | `INTEGER` | ya | 1 | — | — |
| `feature_key` | `VARCHAR(120)` | tidak | — | — | — |
| `action` | `VARCHAR(16)` | tidak | — | — | — |
| `payload` | `JSONB` | tidak | — | — | — |
| `title` | `VARCHAR(240)` | tidak | — | — | — |

**`mod_approval_steps`** — migrasi `20261206000020_approval_workflow.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `category_id` | `UUID` | ya | — | — | `mod_approval_categories` |
| `step_order` | `INTEGER` | ya | — | — | — |
| `approver_role` | `VARCHAR(60)` | ya | — | — | — |

Unik: `UNIQUE (category_id, step_order)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_approval_requests.requester_id` | `core_users` | `core` | tidak |
| `mod_approval_requests.decided_by` | `core_users` | `core` | tidak |
| `mod_approval_requests.category_id` | `mod_approval_categories` | `approvals` | tidak |
| `mod_approval_steps.category_id` | `mod_approval_categories` | `approvals` | tidak |
| `mod_expense_claims.approval_id` (modul `expenses`) | `mod_approval_requests` | `approvals` | masuk |
| `mod_leave_requests.approval_id` (modul `time_off`) | `mod_approval_requests` | `approvals` | masuk |
| `mod_invoice_adjustments.approval_id` (modul `invoicing`) | `mod_approval_requests` | `approvals` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `AMOUNT_INVALID` | — | Jumlah tidak boleh negatif. | POST /approvals |
| `APPROVAL_ALREADY_PENDING` | — | Data ini sudah diajukan dan menunggu persetujuan. | POST /approvals |
| `APPROVAL_NOT_CANCELLABLE` | — | Hanya pemohon dapat membatalkan permintaan yang masih berjalan. | POST /approvals/{id}/cancel |
| `APPROVAL_NOT_FOUND` | — | Permintaan persetujuan tidak ditemukan pada ruang kerja ini. | GET /approvals/{id}; POST /approvals/{id}/resubmit |
| `APPROVAL_NOT_IN_REVISION` | — | Permintaan tidak sedang menunggu revisi. | POST /approvals/{id}/resubmit |
| `APPROVAL_NOT_PENDING` | — | Permintaan tidak ditemukan atau sudah diputuskan. | POST /approvals/{id}/decide |
| `APPROVAL_NOT_SUPPORTED` | — | Modul ini tidak punya data yang diajukan untuk persetujuan. | POST /approvals |
| `APPROVAL_RESUBMIT_FORBIDDEN` | BR-GOV-01 | Hanya pemohon yang dapat mengirim ulang permintaan. | POST /approvals/{id}/resubmit |
| `APPROVAL_STEP_ORDER` | BR-GOV-01 | Bukan giliran peran Anda pada alur approval ini. | POST /approvals/{id}/decide |
| `CATEGORY_AMOUNT_BELOW_MINIMUM` | — | Jumlah di bawah minimum kategori approval. | POST /approvals |
| `CATEGORY_AMOUNT_INVALID` | — | Nilai minimum tidak boleh negatif. | POST /approvals/categories |
| `CATEGORY_CODE_EXISTS` | — | Kode kategori sudah digunakan. | POST /approvals/categories |
| `CATEGORY_INCOMPLETE` | — | Kode, nama, dan minimal satu langkah wajib diisi. | POST /approvals/categories |
| `CATEGORY_NOT_FOUND` | — | Kategori approval tidak ditemukan. | POST /approvals |
| `CATEGORY_STEP_INVALID` | — | Urutan dan peran approval langkah tidak valid. | POST /approvals/categories |
| `INVALID_DECISION` | — | Keputusan harus APPROVED, REJECTED, atau REVISE. | POST /approvals/{id}/decide |
| `SELF_APPROVAL_FORBIDDEN` | BR-GOV-01 | Pemohon tidak dapat menyetujui permintaannya sendiri. | POST /approvals/{id}/decide |
| `STAGE_REQUIRED` | — | Tahap wajib diisi. | POST /approvals |
| `UNKNOWN_MODULE` | — | Modul '{code}' tidak dikenali. | POST /approvals |

### A.8 Konfigurasi UI web generik

Judul: **Persetujuan** — layar `/approvals/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `kotak-masuk` | Kotak masuk | `mod_approval_requests` | ya |
| `permintaan` | Semua permintaan | `mod_approval_requests` | ya |
| `kategori` | Kategori & langkah | `mod_approval_categories` | ya |
| `langkah` | Langkah | `mod_approval_steps` | tidak (tab anak/tautan) |

<!-- AUTO:END -->
