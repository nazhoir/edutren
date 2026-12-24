# API & Webhook — `open_api`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `open_api` |
| Nama tampil | API & Webhook |
| Tier / kategori | Plugin / Integrasi |
| Prefix API | `/api/v1/open_api` |
| Crate | `mod-services` |
| Skema data | `m_open_api` |
| Menu | Plugin › Integrasi › API & Webhook |
| Prasyarat | — |
| Status implementasi | Backend dan UI web generik tersedia. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menyambungkan aplikasi lain milik lembaga lewat langganan webhook yang aman.

**Termasuk.** Langganan webhook (URL, peristiwa), status langganan, kirim uji, riwayat kiriman.

**Tidak termasuk.** Kunci API pihak ketiga dan konektor resmi (`pddikti`, `dapodik_emis`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Webhook | URL https, daftar peristiwa, status aktif/jeda. | Ada |
| F-02 | Rahasia tanda tangan | Ditampilkan sekali saat dibuat; tersimpan hanya hash. | Ada |
| F-03 | Kirim uji | Mengantrekan kiriman uji. | Ada |
| F-04 | Pengirim latar | Pekerja yang mengirim antrean dan mencoba ulang. | Belum |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Antrean dan riwayat pengiriman webhook | `oapi_deliveries` | Antrean dan riwayat pengiriman webhook | `QUEUED`, `DELIVERED`, `FAILED` |
| Langganan webhook | `oapi_webhooks` | Langganan webhook | `ACTIVE`, `PAUSED` |

Relasi: `oapi_deliveries.webhook_id` → `oapi_webhooks`. Rujukan ke modul lain memakai kolom rujukan tanpa FK lintas modul.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/open_api/webhooks` (Webhook) | daftar + form | `oapi_webhooks` |
| H-02 | `/modules/open_api/deliveries` (Kiriman) | daftar (baca saja) | `oapi_deliveries` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_webhook | `POST /open_api/webhooks` | `name` (wajib), `target_url` (wajib), `events` (wajib) | `INVALID_TARGET_URL`, `INVALID_EVENTS`, `ROW_NOT_FOUND` | Ada (API) |
| FM-02 set_webhook_status | `POST /open_api/webhooks/{id}/status` | `status` (wajib) | `INVALID_STATUS`, `ROW_NOT_FOUND` | Ada (API) |
| FM-03 test_webhook | `POST /open_api/webhooks/{id}/test` | — | `WEBHOOK_PAUSED`, `ROW_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list webhooks | `Manage` | `GET /open_api/webhooks` | Ada (API) |
| A-02 | create webhook | `Manage` | `POST /open_api/webhooks` | Ada (API) |
| A-03 | set webhook status | `Manage` | `POST /open_api/webhooks/{id}/status` | Ada (API) |
| A-04 | test webhook | `Manage` | `POST /open_api/webhooks/{id}/test` | Ada (API) |
| A-05 | list webhook deliveries | `Manage` | `GET /open_api/deliveries` | Ada (API) |
| A-06 | Ganti kunci tanda tangan | `Manage` | `POST /open_api/webhooks/{id}/secret` | Ada; kunci baru tampil sekali |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `oapi_deliveries` | — | Ada | status/aksi | Belum (arsip lewat status) |
| `oapi_webhooks` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Webhook: ACTIVE ↔ PAUSED. Kiriman: QUEUED → DELIVERED/FAILED.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | URL wajib https dan bukan alamat lokal/privat. | `target_url_allowed`, `INVALID_TARGET_URL` | Ada |
| R-02 | Rahasia tidak pernah dibaca ulang. | kolom `secret_hash`, tidak dibuka di `/rows` | Ada |

## 12. Hak Akses

Izin yang dipakai: `Manage`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Kiriman dicatat di `oapi_deliveries`. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| — | Pengirim webhook sudah ada (migrasi 153, `open_api.rs::deliver_due`): badan JSON bertanda tangan `x-edutren-signature: sha256=<HMAC-SHA256>`, dicoba lagi setelah 1, 5, 30, 120, dan 720 menit. | — | Selesai |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `open_api` |
| Nama manifest | API & Webhook |
| Tier | Plugin |
| Kategori | Integration (`Integration`) |
| Crate | `mod-services` |
| Prefix API | `/api/v1/open_api` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/open_api` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 6 / 2 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/open_api/webhooks` | `list_webhooks` | staff | Manage | ListQuery | halaman `Value` | — | — |
| POST | `/open_api/webhooks` | `create_webhook` | staff | Manage | WebhookRequest | `Value` | gateway | — |
| POST | `/open_api/webhooks/{id}/status` | `set_webhook_status` | staff | Manage | StatusRequest | `Value` | gateway | — |
| POST | `/open_api/webhooks/{id}/test` | `test_webhook` | staff | Manage | path:Uuid | `Value` | gateway | — |
| POST | `/open_api/webhooks/{id}/secret` | `renew_webhook_secret` | staff | Manage | path:Uuid | `Value` | gateway | — |
| GET | `/open_api/deliveries` | `list_webhook_deliveries` | staff | Manage | ListQuery | halaman `Value` | — | — |

### A.3 DTO request

**`ListQuery`** — dipakai `GET /open_api/webhooks`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `q` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `parent_id` | `Option<Uuid>` | tidak | — |

**`WebhookRequest`** — dipakai `POST /open_api/webhooks`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `target_url` | `String` | ya | — |
| `events` | `Vec<String>` | ya | — |

**`StatusRequest`** — dipakai `POST /open_api/webhooks/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`oapi_deliveries`** — migrasi `20261210000111_module_open_api.sql`; RLS: ya; Antrean dan riwayat pengiriman webhook.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `webhook_id` | `UUID` | ya | — | — | `oapi_webhooks` |
| `event` | `VARCHAR(80)` | ya | — | — | — |
| `payload` | `JSONB` | ya | '{}' | — | — |
| `attempts` | `INTEGER` | ya | 0 | — | — |
| `response_code` | `INTEGER` | tidak | — | — | — |
| `delivered_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'QUEUED' | `QUEUED`, `DELIVERED`, `FAILED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `next_attempt_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `last_error` | `VARCHAR(300)` | tidak | — | — | — |

**`oapi_webhooks`** — migrasi `20261210000111_module_open_api.sql`; RLS: ya; Langganan webhook.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `target_url` | `VARCHAR(500)` | ya | — | — | — |
| `events` | `TEXT[]` | ya | ARRAY | — | — |
| `secret_hash` | `VARCHAR(128)` | ya | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `PAUSED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `secret_sealed` | `TEXT` | tidak | — | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `oapi_deliveries.webhook_id` | `oapi_webhooks` | `open_api` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `INVALID_EVENTS` | — | Pilih peristiwa dari: {}. | POST /open_api/webhooks |
| `INVALID_STATUS` | — | Status tidak dikenal. Pilihan: {}. | POST /open_api/webhooks/{id}/status |
| `INVALID_TARGET_URL` | — | URL tujuan harus https dan bukan alamat lokal. | POST /open_api/webhooks |
| `ROW_NOT_FOUND` | — | Data tidak ditemukan. | POST /open_api/webhooks; POST /open_api/webhooks/{id}/secret; POST /open_api/webhooks/{id}/status; POST /open_api/webhooks/{id}/test |
| `WEBHOOK_NOT_FOUND` | — | Webhook tidak ditemukan. | POST /open_api/webhooks/{id}/secret |
| `WEBHOOK_PAUSED` | — | Aktifkan webhook sebelum mengirim uji. | POST /open_api/webhooks/{id}/test |

### A.8 Konfigurasi UI web generik

Judul: **API & Webhook** — layar `/open_api/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `webhook` | Webhook | `oapi_webhooks` | ya |
| `kiriman` | Kiriman | `oapi_deliveries` | ya |

<!-- AUTO:END -->
