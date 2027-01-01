# Antar Jemput — `transport`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-20).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `transport` |
| Nama tampil | Antar Jemput |
| Tier / kategori | Plugin / Operasional |
| Prefix API | `/api/v1/transport` |
| Crate | `mod-services` |
| Skema data | `m_transport` |
| Menu | Plugin › Operasional › Antar Jemput |
| Prasyarat | — |
| Status implementasi | Backend dan UI web generik tersedia. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mengatur armada antar jemput, rute, penumpang, dan kehadiran di kendaraan.

**Termasuk.** Kendaraan, rute, penumpang per rute, catatan naik/turun, manifes rute.

**Tidak termasuk.** Aset umum (`assets`), presensi kelas (`attendance`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Kendaraan | Nomor polisi, kapasitas. | Ada |
| F-02 | Rute | Nama rute, kendaraan, jam. | Ada |
| F-03 | Penumpang | Siswa per rute, tidak melebihi kapasitas. | Ada |
| F-04 | Naik/turun | Catatan jemput dan antar. | Ada |
| F-05 | Manifes | Daftar penumpang rute hari ini. | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Kehadiran penumpang di kendaraan | `trn_boardings` | Kehadiran penumpang di kendaraan | — |
| Penumpang tetap per rute | `trn_passengers` | Penumpang tetap per rute | — |
| Rute antar jemput | `trn_routes` | Rute antar jemput | `ACTIVE`, `INACTIVE` |
| Armada antar jemput | `trn_vehicles` | Armada antar jemput | `ACTIVE`, `INACTIVE` |

Relasi: `trn_boardings.route_id` → `trn_routes`; `trn_boardings.passenger_id` → `trn_passengers`; `trn_passengers.route_id` → `trn_routes`; `trn_passengers.person_id` → `core_persons`; `trn_routes.vehicle_id` → `trn_vehicles`. Rujukan ke modul lain memakai kolom rujukan tanpa FK lintas modul.

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/transport/routes` (Rute) | daftar + form | `trn_routes` |
| H-02 | `/modules/transport/vehicles` (Kendaraan) | daftar + form | `trn_vehicles` |
| H-03 | `/modules/transport/passengers` (Penumpang) | daftar + form | `trn_passengers` |
| H-04 | `/modules/transport/boardings` (Jemput & antar) | daftar + form | `trn_boardings` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 create_transport_vehicle | `POST /transport/vehicles` | `plate_no` (wajib), `name`, `capacity`, `driver_name`, `driver_phone` | `INVALID_CAPACITY`, `VEHICLE_EXISTS`, `ROW_NOT_FOUND` | Ada (API) |
| FM-02 create_transport_route | `POST /transport/routes` | `name` (wajib), `vehicle_id`, `departs_at`, `note` | `ROW_NOT_FOUND` | Ada (API) |
| FM-03 create_transport_passenger | `POST /transport/passengers` | `route_id` (wajib), `passenger_name` (wajib), `person_id`, `stop_name` | `ROUTE_NOT_FOUND`, `ROUTE_FULL`, `ROW_NOT_FOUND` | Ada (API) |
| FM-04 record_transport_boarding | `POST /transport/boardings` | `passenger_id` (wajib), `direction` (wajib) | `INVALID_DIRECTION`, `ROUTE_NOT_FOUND`, `ROW_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | list transport vehicles | `AssetManage` | `GET /transport/vehicles` | Ada (API) |
| A-02 | create transport vehicle | `AssetManage` | `POST /transport/vehicles` | Ada (API) |
| A-03 | list transport routes | `AssetManage` | `GET /transport/routes` | Ada (API) |
| A-04 | create transport route | `AssetManage` | `POST /transport/routes` | Ada (API) |
| A-05 | transport route manifest | `AssetManage` | `GET /transport/routes/{id}/manifest` | Ada (API) |
| A-06 | list transport passengers | `AssetManage` | `GET /transport/passengers` | Ada (API) |
| A-07 | create transport passenger | `AssetManage` | `POST /transport/passengers` | Ada (API) |
| A-08 | list transport boardings | `AssetManage` | `GET /transport/boardings` | Ada (API) |
| A-09 | record transport boarding | `AssetManage` | `POST /transport/boardings` | Ada (API) |

## 8. Operasi Massal

Belum ada operasi massal yang direncanakan.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `trn_boardings` | Ada | Ada | — | Belum (arsip lewat status) |
| `trn_passengers` | Ada | Ada | — | Belum (arsip lewat status) |
| `trn_routes` | Ada | Ada | — | Belum (arsip lewat status) |
| `trn_vehicles` | Ada | Ada | — | Belum (arsip lewat status) |

## 10. Alur Status

Kendaraan dan rute: ACTIVE ↔ INACTIVE.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Penumpang tidak melebihi kapasitas kendaraan. | `ROUTE_FULL` | Ada |

## 12. Hak Akses

Izin yang dipakai: `AssetManage`. Semua data dibatasi cakupan lembaga/yayasan lewat RLS.

## 13. Integrasi, Audit, dan Notifikasi

Notifikasi (target): wali diberi tahu saat anak naik/turun. Audit gateway mencatat setiap endpoint tulis.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Notifikasi wali belum ada. | Wali tidak tahu posisi anak. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `transport` |
| Nama manifest | Antar Jemput |
| Tier | Plugin |
| Kategori | Operasional (`Operations`) |
| Crate | `mod-services` |
| Prefix API | `/api/v1/transport` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/transport` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 9 / 4 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/transport/vehicles` | `list_transport_vehicles` | staff | AssetManage | ListQuery | halaman `Value` | — | — |
| POST | `/transport/vehicles` | `create_transport_vehicle` | staff | AssetManage | VehicleRequest | `Value` | gateway | — |
| GET | `/transport/routes` | `list_transport_routes` | staff | AssetManage | ListQuery | halaman `Value` | — | — |
| POST | `/transport/routes` | `create_transport_route` | staff | AssetManage | RouteRequest | `Value` | gateway | — |
| GET | `/transport/routes/{id}/manifest` | `transport_route_manifest` | staff | AssetManage | path:Uuid | daftar `Value` | — | — |
| GET | `/transport/passengers` | `list_transport_passengers` | staff | AssetManage | ListQuery | halaman `Value` | — | — |
| POST | `/transport/passengers` | `create_transport_passenger` | staff | AssetManage | PassengerRequest | `Value` | gateway | — |
| GET | `/transport/boardings` | `list_transport_boardings` | staff | AssetManage | ListQuery | halaman `Value` | — | — |
| POST | `/transport/boardings` | `record_transport_boarding` | staff | AssetManage | BoardingRequest | `Value` | gateway | — |

### A.3 DTO request

**`ListQuery`** — dipakai `GET /transport/vehicles`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `q` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `parent_id` | `Option<Uuid>` | tidak | — |

**`VehicleRequest`** — dipakai `POST /transport/vehicles`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `plate_no` | `String` | ya | — |
| `name` | `Option<String>` | tidak | — |
| `capacity` | `Option<i32>` | tidak | — |
| `driver_name` | `Option<String>` | tidak | — |
| `driver_phone` | `Option<String>` | tidak | — |

**`RouteRequest`** — dipakai `POST /transport/routes`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `vehicle_id` | `Option<Uuid>` | tidak | — |
| `departs_at` | `Option<chrono::NaiveTime>` | tidak | — |
| `note` | `Option<String>` | tidak | — |

**`PassengerRequest`** — dipakai `POST /transport/passengers`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `route_id` | `Uuid` | ya | — |
| `passenger_name` | `Option<String>` | tidak | — |
| `person_id` | `Option<Uuid>` | tidak | — |
| `stop_name` | `Option<String>` | tidak | — |

**`BoardingRequest`** — dipakai `POST /transport/boardings`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `passenger_id` | `Uuid` | ya | — |
| `direction` | `String` | ya | — |

### A.4 DTO response

_Tidak ada DTO response terstruktur._

### A.5 Tabel dan kolom

**`trn_boardings`** — migrasi `20261210000108_module_transport.sql`; RLS: ya; Kehadiran penumpang di kendaraan.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `route_id` | `UUID` | ya | — | — | `trn_routes` |
| `passenger_id` | `UUID` | ya | — | — | `trn_passengers` |
| `direction` | `VARCHAR(8)` | ya | — | `PICKUP`, `DROPOFF` | — |
| `boarded_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`trn_passengers`** — migrasi `20261210000108_module_transport.sql`; RLS: ya; Penumpang tetap per rute.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `route_id` | `UUID` | ya | — | — | `trn_routes` |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `passenger_name` | `VARCHAR(160)` | ya | — | — | — |
| `stop_name` | `VARCHAR(160)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`trn_routes`** — migrasi `20261210000108_module_transport.sql`; RLS: ya; Rute antar jemput.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `vehicle_id` | `UUID` | tidak | — | — | `trn_vehicles` |
| `departs_at` | `TIME` | tidak | — | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`trn_vehicles`** — migrasi `20261210000108_module_transport.sql`; RLS: ya; Armada antar jemput.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `plate_no` | `VARCHAR(20)` | ya | — | — | — |
| `name` | `VARCHAR(120)` | tidak | — | — | — |
| `capacity` | `INTEGER` | ya | 1 | — | — |
| `driver_name` | `VARCHAR(160)` | tidak | — | — | — |
| `driver_phone` | `VARCHAR(32)` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id, plate_no)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `trn_boardings.route_id` | `trn_routes` | `transport` | tidak |
| `trn_boardings.passenger_id` | `trn_passengers` | `transport` | tidak |
| `trn_passengers.route_id` | `trn_routes` | `transport` | tidak |
| `trn_passengers.person_id` | `core_persons` | `core` | tidak |
| `trn_routes.vehicle_id` | `trn_vehicles` | `transport` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `INVALID_CAPACITY` | — | Kapasitas harus 1 sampai 100 orang. | POST /transport/vehicles |
| `INVALID_DIRECTION` | — | Pilih jemput atau antar. | POST /transport/boardings |
| `ROUTE_FULL` | — | Kendaraan rute ini hanya muat {capacity} orang. | POST /transport/passengers |
| `ROUTE_NOT_FOUND` | — | Rute tidak ditemukan. | POST /transport/boardings; POST /transport/passengers |
| `ROW_NOT_FOUND` | — | Data tidak ditemukan. | GET /transport/routes/{id}/manifest; POST /transport/boardings; POST /transport/passengers; POST /transport/routes; POST /transport/vehicles |
| `VEHICLE_EXISTS` | — | Nomor polisi ini sudah terdaftar. | POST /transport/vehicles |

### A.8 Konfigurasi UI web generik

Judul: **Antar Jemput** — layar `/transport/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `rute` | Rute | `trn_routes` | ya |
| `kendaraan` | Kendaraan | `trn_vehicles` | ya |
| `penumpang` | Penumpang | `trn_passengers` | ya |
| `jemput-antar` | Jemput & antar | `trn_boardings` | ya |

<!-- AUTO:END -->
