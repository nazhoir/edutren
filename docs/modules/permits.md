# Perizinan & Kunjungan — `permits`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `permits` |
| Nama tampil | Perizinan & Kunjungan |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/boarding`, `/api/v1/portal/boarding` (portal) |
| Crate | `mod-boarding` |
| Skema data | `m_boarding` (milik modul induk `boarding`) |
| Menu | Plugin › Pendidikan › Perizinan & Kunjungan |
| Prasyarat | `boarding` |
| Status implementasi | Backend dan UI web generik tersedia. |

Modul ini adalah **facet**: tabel dan handler tetap di modul induk `boarding` (skema `m_boarding`), tetapi menu, izin pasang, dan langganan dipisah sebagai modul sendiri. Rute di bawah prefix induk ditolak `MODULE_NOT_ENABLED` bila facet ini tidak aktif, walaupun modul induk aktif (`edutren-shared/src/facets.rs`, `module_guard`, `authorize_table_module`). Migrasi `20261210000099_module_facets.sql` mengaktifkan facet otomatis untuk lembaga yang sudah memakai modul induk. Memasang modul induk ikut memasang facet-nya; menonaktifkan atau mencopot modul induk ikut menonaktifkan atau mencopot facet-nya.

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mengatur izin keluar dan pulang santri serta jadwal kunjungan (sambang) wali.

**Termasuk.** Izin keluar/pulang dengan persetujuan, kunjungan wali, dan riwayat izin di portal.

**Tidak termasuk.** Kesehatan (`health`), pelanggaran (`discipline`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Izin keluar & pulang | Siswa, alasan, rentang waktu, persetujuan. | Ada |
| F-02 | Sambang wali | Jadwal kunjungan wali ke santri. | Ada |
| F-03 | Portal wali | Wali melihat izin dan kunjungan anaknya. | Ada |
| F-04 | Kode QR izin | Token QR tersimpan per izin dan kunjungan; pemindai gerbang belum ada. | Sebagian |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| edu_leave_permits | `edu_leave_permits` |  | `REQUESTED`, `APPROVED`, `REJECTED`, `RETURNED` |
| pst_visits | `pst_visits` |  | `BOOKED`, `CHECKED_IN`, `DONE`, `CANCELLED` |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/permits/permits` (Izin keluar & pulang) | daftar + form | `edu_leave_permits` |
| H-02 | `/modules/permits/visits` (Sambang wali) | daftar + form | `pst_visits` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_permit | `POST /boarding/leave-permits` | `student_id` (wajib), `purpose` (wajib), `starts_at` (wajib), `ends_at` (wajib) | `BOARDING_PURPOSE_INVALID`, `BOARDING_RANGE_INVALID`, `BOARDING_STUDENT_NOT_FOUND` | Ada (API) |
| FM-02 set_permit_status | `POST /boarding/leave-permits/{id}/status` | `status` (wajib) | `BOARDING_PERMIT_NOT_FOUND` | Ada (API) |
| FM-03 create_visit | `POST /boarding/visits` | `student_id` (wajib), `visitor_name` (wajib), `visit_date` (wajib), `slot_label` | — | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list permits | `AcademicRead` | `GET /boarding/leave-permits` | Ada (API) |
| A-02 | create permit | `AcademicWrite` | `POST /boarding/leave-permits` | Ada (API) |
| A-03 | set permit status | `AcademicWrite` | `POST /boarding/leave-permits/{id}/status` | Ada (API) |
| A-04 | list visits | `AcademicRead` | `GET /boarding/visits` | Ada (API) |
| A-05 | create visit | `AcademicWrite` | `POST /boarding/visits` | Ada (API) |
| A-06 | portal permits | terautentikasi (portal, data milik sendiri) | `GET /portal/boarding/leave-permits` | Ada (API) |
| A-07 | portal visits | terautentikasi (portal, data milik sendiri) | `GET /portal/boarding/visits` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `edu_leave_permits` | Ada | Ada | status/aksi | Belum (arsip lewat status) |
| `pst_visits` | — | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Izin: `REQUESTED → APPROVED/REJECTED`, lalu `APPROVED → RETURNED`. Kunjungan: `BOOKED → CHECKED_IN → DONE`, atau `CANCELLED`.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Status izin hanya berubah lewat aksi status. | `POST /boarding/leave-permits/{id}/status` | Ada |

## 12. Hak Akses

Izin yang dipakai: `AcademicRead`, `AcademicWrite`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.
 Rute portal hanya mengembalikan data milik pengguna atau anak walinya.

## 13. Integrasi, Audit, dan Notifikasi

Notifikasi (target): wali diberi tahu saat izin disetujui; WhatsApp lewat modul `whatsapp`. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Pemindai QR di gerbang belum ada. | Pemeriksaan izin manual. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `permits` |
| Nama manifest | Perizinan & Kunjungan |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-boarding` |
| Prefix API | `/api/v1/boarding` |
| Prasyarat (informasi, tidak ditegakkan) | `boarding` |
| Peran terkait | — |
| UI web generik `/modules/permits` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/education/screens/boarding/HalaqahMembers.svelte` |
| Jumlah endpoint / tabel | 7 / 0 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/boarding/leave-permits` | `list_permits` | staff | AcademicRead | KeysetQuery | halaman `PermitRow` | — | — |
| POST | `/boarding/leave-permits` | `create_permit` | staff | AcademicWrite | CreatePermitRequest | `PermitRow` | gateway | — |
| POST | `/boarding/leave-permits/{id}/status` | `set_permit_status` | staff | AcademicWrite | PermitStatusRequest | `PermitRow` | gateway | — |
| GET | `/boarding/visits` | `list_visits` | staff | AcademicRead | KeysetQuery | halaman `VisitRow` | — | — |
| POST | `/boarding/visits` | `create_visit` | staff | AcademicWrite | CreateVisitRequest | `VisitRow` | gateway | — |
| GET | `/portal/boarding/leave-permits` | `portal_permits` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | halaman `Value` | — | — |
| GET | `/portal/boarding/visits` | `portal_visits` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | halaman `Value` | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /boarding/leave-permits`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreatePermitRequest`** — dipakai `POST /boarding/leave-permits`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `purpose` | `String` | ya | — |
| `starts_at` | `String` | ya | — |
| `ends_at` | `String` | ya | — |
| `kind` | `Option<String>` | tidak | — |

**`PermitStatusRequest`** — dipakai `POST /boarding/leave-permits/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`CreateVisitRequest`** — dipakai `POST /boarding/visits`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |
| `visitor_name` | `String` | ya | — |
| `visit_date` | `NaiveDate` | ya | — |
| `slot_label` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`PermitRow`**: `id`, `student_id`, `purpose`, `starts_at`, `ends_at`, `qr_token`, `status`, `created_at`, `kind`?
- **`VisitRow`**: `id`, `student_id`, `visitor_name`, `visit_date`, `slot_label`?, `status`

### A.5 Tabel dan kolom

_Modul tidak memiliki tabel sendiri._

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `BOARDING_PERMIT_NOT_FOUND` | — | Izin tidak ditemukan pada ruang kerja ini. | POST /boarding/leave-permits/{id}/status |
| `BOARDING_PURPOSE_INVALID` | FR-EDU-13 | Keperluan izin wajib diisi, maksimal 200 karakter. | POST /boarding/leave-permits |
| `BOARDING_RANGE_INVALID` | FR-EDU-13 | ends_at harus setelah starts_at. | POST /boarding/leave-permits |
| `BOARDING_STUDENT_NOT_FOUND` | — | Santri tidak ditemukan pada ruang kerja ini. | POST /boarding/leave-permits |

### A.8 Konfigurasi UI web generik

Judul: **Perizinan & Kunjungan** — layar `/permits/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `izin` |  | `edu_leave_permits` | ya |
| `sambang` |  | `pst_visits` | ya |

<!-- AUTO:END -->
