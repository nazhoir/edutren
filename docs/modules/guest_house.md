# Penginapan Tamu — `guest_house`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `guest_house` |
| Nama tampil | Penginapan Tamu |
| Tier / kategori | Plugin / Operasional |
| Prefix API | `/api/v1/guest_house` |
| Crate | `mod-services` |
| Skema data | `m_guest_house` |
| Menu | Plugin › Operasional › Penginapan Tamu |
| Prasyarat | — |
| Status implementasi | Backend dan UI web generik tersedia. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mengelola kamar tamu dan pemesanan untuk wali yang berkunjung.

**Termasuk.** Kamar, pemesanan, check-in/out, cek ketersediaan.

**Tidak termasuk.** Kunjungan santri (`permits`), aset umum (`assets`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Kamar | Nama, kapasitas, tarif. | Ada |
| F-02 | Pemesanan | Rentang tanggal, tamu, status. | Ada |
| F-03 | Ketersediaan | Kamar yang kosong pada rentang tanggal. | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Pemesanan kamar tamu | `gst_bookings` | Pemesanan kamar tamu | `BOOKED`, `CHECKED_IN`, `CHECKED_OUT`, `CANCELLED` |
| Kamar tamu | `gst_rooms` | Kamar tamu | `ACTIVE`, `INACTIVE` |

Relasi: `gst_bookings.room_id` → `gst_rooms`. Rujukan ke modul lain memakai kolom rujukan tanpa FK lintas modul.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/guest_house/bookings` (Pemesanan) | daftar + form | `gst_bookings` |
| H-02 | `/modules/guest_house/rooms` (Kamar) | daftar + form | `gst_rooms` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_guest_room | `POST /guest_house/rooms` | `name` (wajib), `capacity`, `rate_minor`, `note` | `INVALID_ROOM`, `ROOM_EXISTS`, `ROW_NOT_FOUND` | Ada (API) |
| FM-02 create_guest_booking | `POST /guest_house/bookings` | `room_id` (wajib), `guest_name` (wajib), `guest_phone`, `guest_count`, `check_in` (wajib), `check_out` (wajib), `note` | `INVALID_DATES`, `ROOM_NOT_FOUND`, `ROOM_INACTIVE`, `OVER_CAPACITY`, `ROOM_ALREADY_BOOKED`, `ROW_NOT_FOUND` | Ada (API) |
| FM-03 set_guest_booking_status | `POST /guest_house/bookings/{id}/status` | `status` (wajib) | `BOOKING_NOT_FOUND`, `INVALID_BOOKING_TRANSITION`, `INVALID_STATUS`, `ROW_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list guest rooms | `AssetManage` | `GET /guest_house/rooms` | Ada (API) |
| A-02 | create guest room | `AssetManage` | `POST /guest_house/rooms` | Ada (API) |
| A-03 | list guest bookings | `AssetManage` | `GET /guest_house/bookings` | Ada (API) |
| A-04 | create guest booking | `AssetManage` | `POST /guest_house/bookings` | Ada (API) |
| A-05 | set guest booking status | `AssetManage` | `POST /guest_house/bookings/{id}/status` | Ada (API) |
| A-06 | guest room availability | `AssetManage` | `GET /guest_house/availability` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `gst_bookings` | Ada | Ada | — | Belum (arsip lewat status) |
| `gst_rooms` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Pemesanan: BOOKED → CHECKED_IN → CHECKED_OUT; BOOKED → CANCELLED.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Satu kamar tidak dipesan dua kali pada tanggal yang sama. | `EXCLUDE` daterange → `ROOM_ALREADY_BOOKED` | Ada |
| R-02 | Tanggal keluar setelah tanggal masuk. | `INVALID_DATES` | Ada |

## 12. Hak Akses

Izin yang dipakai: `AssetManage`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Tagihan menginap (target) lewat `invoicing`. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Pemesanan dari portal wali belum ada. | Wali memesan lewat petugas. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `guest_house` |
| Nama manifest | Penginapan Tamu |
| Tier | Plugin |
| Kategori | Operasional (`Operations`) |
| Crate | `mod-services` |
| Prefix API | `/api/v1/guest_house` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/guest_house` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 6 / 2 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/guest_house/rooms` | `list_guest_rooms` | staff | AssetManage | ListQuery | halaman `Value` | — | — |
| POST | `/guest_house/rooms` | `create_guest_room` | staff | AssetManage | RoomRequest | `Value` | gateway | — |
| GET | `/guest_house/bookings` | `list_guest_bookings` | staff | AssetManage | ListQuery | halaman `Value` | — | — |
| POST | `/guest_house/bookings` | `create_guest_booking` | staff | AssetManage | BookingRequest | `Value` | gateway | — |
| POST | `/guest_house/bookings/{id}/status` | `set_guest_booking_status` | staff | AssetManage | StatusRequest | `Value` | gateway | — |
| GET | `/guest_house/availability` | `guest_room_availability` | staff | AssetManage | AvailabilityQuery | daftar `Value` | — | — |

### A.3 DTO request

**`ListQuery`** — dipakai `GET /guest_house/rooms`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `q` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `parent_id` | `Option<Uuid>` | tidak | — |

**`RoomRequest`** — dipakai `POST /guest_house/rooms`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `capacity` | `Option<i32>` | tidak | — |
| `rate_minor` | `Option<i64>` | tidak | — |
| `note` | `Option<String>` | tidak | — |

**`BookingRequest`** — dipakai `POST /guest_house/bookings`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `room_id` | `Uuid` | ya | — |
| `guest_name` | `String` | ya | — |
| `guest_phone` | `Option<String>` | tidak | — |
| `guest_count` | `Option<i32>` | tidak | — |
| `check_in` | `NaiveDate` | ya | — |
| `check_out` | `NaiveDate` | ya | — |
| `note` | `Option<String>` | tidak | — |

**`StatusRequest`** — dipakai `POST /guest_house/bookings/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`AvailabilityQuery`** — dipakai `GET /guest_house/availability`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `check_in` | `NaiveDate` | ya | — |
| `check_out` | `NaiveDate` | ya | — |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`gst_bookings`** — migrasi `20261210000106_module_guest_house.sql`; RLS: ya; Pemesanan kamar tamu.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `room_id` | `UUID` | ya | — | — | `gst_rooms` |
| `guest_name` | `VARCHAR(160)` | ya | — | — | — |
| `guest_phone` | `VARCHAR(32)` | tidak | — | — | — |
| `guest_count` | `INTEGER` | ya | 1 | — | — |
| `check_in` | `DATE` | ya | — | — | — |
| `check_out` | `DATE` | ya | — | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'BOOKED' | `BOOKED`, `CHECKED_IN`, `CHECKED_OUT`, `CANCELLED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`gst_rooms`** — migrasi `20261210000106_module_guest_house.sql`; RLS: ya; Kamar tamu.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `capacity` | `INTEGER` | ya | 1 | — | — |
| `rate_minor` | `BIGINT` | ya | 0 | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id, name)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `gst_bookings.room_id` | `gst_rooms` | `guest_house` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `BOOKING_NOT_FOUND` | — | Pemesanan tidak ditemukan. | POST /guest_house/bookings/{id}/status |
| `INVALID_BOOKING_TRANSITION` | — | Pemesanan berstatus {current} tidak bisa diubah ke {target}. | POST /guest_house/bookings/{id}/status |
| `INVALID_DATES` | — | Tanggal keluar harus sesudah tanggal masuk. | GET /guest_house/availability; POST /guest_house/bookings |
| `INVALID_ROOM` | — | Kapasitas 1–50 orang dan tarif tidak boleh negatif. | POST /guest_house/rooms |
| `INVALID_STATUS` | — | Status tidak dikenal. Pilihan: {}. | POST /guest_house/bookings/{id}/status |
| `OVER_CAPACITY` | — | Kamar ini muat {capacity} orang. | POST /guest_house/bookings |
| `ROOM_ALREADY_BOOKED` | — | Kamar sudah dipesan pada tanggal itu. | POST /guest_house/bookings |
| `ROOM_EXISTS` | — | Nama kamar ini sudah ada. | POST /guest_house/rooms |
| `ROOM_INACTIVE` | — | Kamar ini sedang tidak dipakai. | POST /guest_house/bookings |
| `ROOM_NOT_FOUND` | — | Kamar tidak ditemukan. | POST /guest_house/bookings |
| `ROW_NOT_FOUND` | — | Data tidak ditemukan. | POST /guest_house/bookings; POST /guest_house/bookings/{id}/status; POST /guest_house/rooms |

### A.8 Konfigurasi UI web generik

Judul: **Penginapan Tamu** — layar `/guest_house/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `pemesanan` | Pemesanan | `gst_bookings` | ya |
| `kamar` | Kamar | `gst_rooms` | ya |

<!-- AUTO:END -->
