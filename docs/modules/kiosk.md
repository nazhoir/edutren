# Anjungan Mandiri — `kiosk`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `kiosk` |
| Nama tampil | Anjungan Mandiri |
| Tier / kategori | Plugin / Operasional |
| Prefix API | `/api/v1/kiosk` |
| Crate | `mod-services` |
| Skema data | `m_kiosk` |
| Menu | Plugin › Operasional › Anjungan Mandiri |
| Prasyarat | — |
| Status implementasi | Backend dan UI web generik tersedia. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mendaftarkan anjungan layar mandiri untuk cek saldo, jadwal, dan presensi kegiatan.

**Termasuk.** Perangkat, kode pasang, status, sinyal hidup perangkat.

**Tidak termasuk.** Isi layar anjungan (memakai modul lain).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Perangkat | Nama, lokasi, kode pasang. | Ada |
| F-02 | Ganti kode | Kode pasang lama tidak berlaku. | Ada |
| F-03 | Sinyal hidup | Waktu terakhir perangkat terlihat. | Ada |
| F-04 | Aplikasi anjungan | Layar untuk santri/wali. | Belum |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Perangkat anjungan mandiri | `ksk_devices` | Perangkat anjungan mandiri | `ACTIVE`, `INACTIVE` |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/kiosk/devices` (Perangkat) | daftar + form | `ksk_devices` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_kiosk_device | `POST /kiosk/devices` | `name` (wajib), `location`, `features` | `INVALID_FEATURE`, `ROW_NOT_FOUND` | Ada (API) |
| FM-02 set_kiosk_device_status | `POST /kiosk/devices/{id}/status` | `status` (wajib) | `INVALID_STATUS`, `ROW_NOT_FOUND` | Ada (API) |
| FM-03 rotate_kiosk_code | `POST /kiosk/devices/{id}/code` | — | `DEVICE_NOT_FOUND`, `ROW_NOT_FOUND` | Ada (API) |
| FM-04 kiosk_heartbeat | `POST /kiosk/devices/{id}/heartbeat` | — | `DEVICE_NOT_FOUND`, `ROW_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list kiosk devices | `Manage` | `GET /kiosk/devices` | Ada (API) |
| A-02 | create kiosk device | `Manage` | `POST /kiosk/devices` | Ada (API) |
| A-03 | set kiosk device status | `Manage` | `POST /kiosk/devices/{id}/status` | Ada (API) |
| A-04 | rotate kiosk code | `Manage` | `POST /kiosk/devices/{id}/code` | Ada (API) |
| A-05 | kiosk heartbeat | `Manage` | `POST /kiosk/devices/{id}/heartbeat` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `ksk_devices` | Ada | Ada | status/aksi | Belum (arsip lewat status) |

## 10. Alur Status

Perangkat: ACTIVE ↔ INACTIVE.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Kode pasang dibuat acak oleh server. | handler `rotate_kiosk_code` | Ada |

## 12. Hak Akses

Izin yang dipakai: `Manage`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Kode pasang dibuat ulang lewat aksi ganti kode. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Aplikasi anjungan belum ada. | Perangkat belum bisa dipakai siswa. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `kiosk` |
| Nama manifest | Anjungan Mandiri |
| Tier | Plugin |
| Kategori | Operasional (`Operations`) |
| Crate | `mod-services` |
| Prefix API | `/api/v1/kiosk` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/kiosk` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 5 / 1 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/kiosk/devices` | `list_kiosk_devices` | staff | Manage | ListQuery | halaman `Value` | — | — |
| POST | `/kiosk/devices` | `create_kiosk_device` | staff | Manage | DeviceRequest | `Value` | gateway | — |
| POST | `/kiosk/devices/{id}/status` | `set_kiosk_device_status` | staff | Manage | StatusRequest | `Value` | gateway | — |
| POST | `/kiosk/devices/{id}/code` | `rotate_kiosk_code` | staff | Manage | path:Uuid | `Value` | gateway | — |
| POST | `/kiosk/devices/{id}/heartbeat` | `kiosk_heartbeat` | staff | Manage | path:Uuid | `Value` | gateway | — |

### A.3 DTO request

**`ListQuery`** — dipakai `GET /kiosk/devices`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `q` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `parent_id` | `Option<Uuid>` | tidak | — |

**`DeviceRequest`** — dipakai `POST /kiosk/devices`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `location` | `Option<String>` | tidak | — |
| `features` | `Option<Vec<String>>` | tidak | — |

**`StatusRequest`** — dipakai `POST /kiosk/devices/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`ksk_devices`** — migrasi `20261210000107_module_kiosk.sql`; RLS: ya; Perangkat anjungan mandiri.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `location` | `VARCHAR(160)` | tidak | — | — | — |
| `device_code` | `VARCHAR(16)` | ya | — | — | — |
| `features` | `TEXT[]` | ya | ARRAY | — | — |
| `last_seen_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id, device_code)`

### A.6 Relasi

_Tidak ada FK._

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `DEVICE_NOT_FOUND` | — | Perangkat tidak ditemukan. | POST /kiosk/devices/{id}/code; POST /kiosk/devices/{id}/heartbeat |
| `INVALID_FEATURE` | — | Fitur anjungan tidak dikenal. | POST /kiosk/devices |
| `INVALID_STATUS` | — | Status tidak dikenal. Pilihan: {}. | POST /kiosk/devices/{id}/status |
| `ROW_NOT_FOUND` | — | Data tidak ditemukan. | POST /kiosk/devices; POST /kiosk/devices/{id}/code; POST /kiosk/devices/{id}/heartbeat; POST /kiosk/devices/{id}/status |

### A.8 Konfigurasi UI web generik

Judul: **Anjungan Mandiri** — layar `/kiosk/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `perangkat` | Perangkat | `ksk_devices` | ya |

<!-- AUTO:END -->
