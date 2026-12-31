# Notifikasi WhatsApp — `whatsapp`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `whatsapp` |
| Nama tampil | Notifikasi WhatsApp |
| Tier / kategori | Plugin / Integrasi |
| Prefix API | `/api/v1/whatsapp` |
| Crate | `mod-integrations` |
| Skema data | `m_whatsapp` |
| Menu | Plugin › Integrasi › Notifikasi WhatsApp |
| Prasyarat | — |
| Status implementasi | Tahap rencana: kode dasar (status, pengaturan, rute aksi 503) tersedia. |

## 2. Tujuan dan Ruang Lingkup

> **Belum tersedia.** Layanan luarnya belum tersambung. Modul tampil di Katalog Modul dengan keterangan itu dan tidak dapat dipasang (`ModuleCode::not_ready`, K-121).

**Tujuan.** Mengirim kabar tagihan, presensi, izin, dan pengumuman ke WhatsApp wali (tahap rencana).

**Termasuk.** Status modul, pengaturan, templat pesan per peristiwa, kirim uji.

**Tidak termasuk.** Penyedia WhatsApp dan antrean kirim (belum dibangun).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Templat | Satu templat per peristiwa. | Ada |
| F-02 | Pengaturan | Simpan pengaturan tanpa rahasia. | Ada |
| F-03 | Kirim uji | Menjawab 503 sampai penyedia tersedia. | Sebagian (kode dasar) |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Pengaturan Notifikasi WhatsApp per ruang kerja (tanpa rahasia) | `wa_settings` | Pengaturan Notifikasi WhatsApp per ruang kerja (tanpa rahasia) | — |
| Templat pesan WhatsApp | `wa_templates` | Templat pesan WhatsApp | `ACTIVE`, `INACTIVE` |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/whatsapp/templates` (Templat pesan) | daftar + form | `wa_templates` |
| H-02 | `/modules/whatsapp/settings` (Pengaturan) | daftar + form | `wa_settings` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 save_whatsapp_settings | `POST /whatsapp/settings` | `sender_label`, `notify_invoices`, `notify_attendance`, `notify_permits` | — | Ada (API) |
| FM-02 save_whatsapp_template | `POST /whatsapp/templates` | `event` (wajib), `body` (wajib) | `INVALID_EVENT`, `INVALID_TEMPLATE` | Ada (API) |
| FM-03 whatsapp_send_test | `POST /whatsapp/send-test` | — | `INTEGRATION_NOT_AVAILABLE` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | whatsapp status | `Manage` | `GET /whatsapp/status` | Ada (API) |
| A-02 | list whatsapp settings | `Manage` | `GET /whatsapp/settings` | Ada (API) |
| A-03 | save whatsapp settings | `Manage` | `POST /whatsapp/settings` | Ada (API) |
| A-04 | list whatsapp templates | `Manage` | `GET /whatsapp/templates` | Ada (API) |
| A-05 | save whatsapp template | `Manage` | `POST /whatsapp/templates` | Ada (API) |
| A-06 | whatsapp send test | `Manage` | `POST /whatsapp/send-test` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `wa_settings` | Ada | Ada | — | Belum (arsip lewat status) |
| `wa_templates` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Templat: ACTIVE ↔ INACTIVE.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Pesan hanya ke nomor wali terdaftar. | rencana | Belum |

## 12. Hak Akses

Izin yang dipakai: `Manage`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Modul ini **tahap rencana**: kode dasar (status, pengaturan, dan rute aksi) sudah ada di crate `mod-integrations`, tetapi aksi yang memerlukan layanan luar selalu menjawab 503 `INTEGRATION_NOT_AVAILABLE` sampai konektornya dibangun. Pengaturan yang disimpan tidak memuat rahasia. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Penyedia WhatsApp belum tersambung. | Pesan belum terkirim. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `whatsapp` |
| Nama manifest | Notifikasi WhatsApp |
| Tier | Plugin |
| Kategori | Integration (`Integration`) |
| Crate | `mod-integrations` |
| Prefix API | `/api/v1/whatsapp` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/whatsapp` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 6 / 2 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/whatsapp/status` | `whatsapp_status` | staff | Manage | — | `Value` | — | — |
| GET | `/whatsapp/settings` | `list_whatsapp_settings` | staff | Manage | — | daftar `Value` | — | — |
| POST | `/whatsapp/settings` | `save_whatsapp_settings` | staff | Manage | WhatsappSettingsRequest | `Value` | gateway | — |
| GET | `/whatsapp/templates` | `list_whatsapp_templates` | staff | Manage | — | daftar `Value` | — | — |
| POST | `/whatsapp/templates` | `save_whatsapp_template` | staff | Manage | WhatsappTemplateRequest | `Value` | gateway | — |
| POST | `/whatsapp/send-test` | `whatsapp_send_test` | staff | Manage | — | `Value` | gateway | — |

### A.3 DTO request

**`WhatsappSettingsRequest`** — dipakai `POST /whatsapp/settings`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `sender_label` | `Option<String>` | tidak | — |
| `notify_invoices` | `Option<bool>` | tidak | — |
| `notify_attendance` | `Option<bool>` | tidak | — |
| `notify_permits` | `Option<bool>` | tidak | — |

**`WhatsappTemplateRequest`** — dipakai `POST /whatsapp/templates`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `event` | `String` | ya | — |
| `body` | `String` | ya | — |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`wa_settings`** — migrasi `20261210000113_module_whatsapp.sql`; RLS: ya; Pengaturan Notifikasi WhatsApp per ruang kerja (tanpa rahasia).

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `sender_label` | `VARCHAR(120)` | tidak | — | — | — |
| `notify_invoices` | `BOOLEAN` | ya | TRUE | — | — |
| `notify_attendance` | `BOOLEAN` | ya | FALSE | — | — |
| `notify_permits` | `BOOLEAN` | ya | TRUE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id)`

**`wa_templates`** — migrasi `20261210000113_module_whatsapp.sql`; RLS: ya; Templat pesan WhatsApp.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `event` | `VARCHAR(40)` | ya | — | `INVOICE_DUE`, `INVOICE_PAID`, `ATTENDANCE_ABSENT`, `PERMIT_APPROVED`, `ANNOUNCEMENT` | — |
| `body` | `TEXT` | ya | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id, event)`

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `INTEGRATION_NOT_AVAILABLE` | — | {what} masih dalam tahap rencana dan belum tersambung ke layanan luar. | POST /whatsapp/send-test |
| `INVALID_EVENT` | — | Peristiwa templat tidak dikenal. | POST /whatsapp/templates |
| `INVALID_TEMPLATE` | — | Isi templat wajib diisi, paling banyak 1.024 karakter. | POST /whatsapp/templates |

### A.8 Konfigurasi UI web generik

Judul: **Notifikasi WhatsApp** — layar `/whatsapp/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `templat` | Templat pesan | `wa_templates` | ya |
| `pengaturan` | Pengaturan | `wa_settings` | ya |

<!-- AUTO:END -->
