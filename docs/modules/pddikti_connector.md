# Konektor PDDIKTI / EMIS — `pddikti_connector`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `pddikti_connector` |
| Nama tampil | Konektor PDDIKTI |
| Tier / kategori | Plugin / Perguruan Tinggi |
| Prefix API | `/api/v1/pddikti` |
| Crate | `mod-pddikti`; layanan `services/neofeeder-bridge` |
| Rute web | `/modules/pddikti_connector` (dashboard custom `pddikti/dashboard`), `/modules/pddikti_connector/configuration`, `/mappings`, `/jobs` (UI generik, ada; status per H); blok "Antrean Feeder" di `/operasional` (Ada) |
| Menu | Plugin › Perguruan Tinggi › Konektor PDDIKTI |
| Prasyarat (informasi) | `academic` |
| Status implementasi | Backend: konfigurasi per entitas (token bridge terenkripsi, mode Neo Feeder/EMIS), pemetaan UUID lokal↔PDDIKTI, job PUSH/PULL (JSON/CSV) dengan pre-flight, kirim (dispatch) ke bridge. UI web: blok antrean di `/operasional`. Mobile: `operasional.tsx`. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Sinkronisasi data akademik perguruan tinggi ke PDDIKTI (Neo Feeder) dan EMIS Pendis lewat
bridge, dengan validasi pra-kirim, pemetaan identitas, dan riwayat job.

**Termasuk.** Konfigurasi koneksi per entitas, pemetaan UUID, job (antre, pre-flight, kirim, hasil),
unggah CSV, log galat per baris, coba ulang.

**Tidak termasuk.** Data sumber (`academic`, `students`, `employees`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Konfigurasi | Per entitas (mahasiswa, dosen, KRS, nilai, lulusan…): URL endpoint, token bridge (disimpan terenkripsi), mode NEO_FEEDER/EMIS_PENDIS, aktif. | Ada | FR-PT-01 |
| F-02 | Pemetaan UUID | Pasangan lokal↔PDDIKTI unik dua arah per entitas. | Ada | FR-PT-01 |
| F-03 | Job sinkron | PUSH/PULL dengan baris data; pre-flight menghitung baris galat. | Ada | FR-PT-01 |
| F-04 | Job dari CSV | Unggah CSV menjadi baris job. | Ada | — |
| F-05 | Kirim ke bridge | Dispatch job PUSH yang lolos pre-flight ke bridge; status transport + percobaan + galat terakhir. | Ada | — |
| F-06 | Tarik data dari sumber | Job PUSH dibentuk otomatis dari `academic` (KRS, BAP, yudisium). | Belum (baris dikirim manual) | — |
| F-07 | Ubah/nonaktifkan konfigurasi | Rotasi token, nonaktifkan entitas. | Belum | — |
| F-08 | Coba ulang & detail galat | Ulang baris gagal; unduh laporan galat. | Sebagian (detail job ada) | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Konfigurasi | `pddikti_sync_configs` | unik `(scope_id, entity)` | `is_active`; `feeder_mode` 2 nilai |
| Pemetaan | `pddikti_entity_mappings` | unik `(scope_id, entity, local_uuid)` dan `(scope_id, entity, pddikti_uuid)` | — |
| Job | `pddikti_sync_jobs` | — | `status` `QUEUED`/`RUNNING`/`SUCCESS`/`FAILED`; `transport_status` |

Relasi: job → konfigurasi. Pemetaan menunjuk entitas lokal secara polimorfik (`entity` + `local_uuid`).

```mermaid
erDiagram
    pddikti_sync_configs ||--o{ pddikti_sync_jobs : job
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/pddikti_connector` | dashboard (status per entitas, job terakhir, galat) | `Manage` | Belum |
| H-02 | `/modules/pddikti_connector/configuration` | list + form | `Manage` | Belum |
| H-03 | `/modules/pddikti_connector/mappings` | list (filter entitas) + form | `Manage` | Belum |
| H-04 | `/modules/pddikti_connector/jobs` | list + detail (baris galat, status transport) | `Manage` | Sebagian (blok antrean di `/operasional`) |

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Konfigurasi | `POST /pddikti/configs` | Entitas (pilihan; ya), URL endpoint (ya, ≤300), Token bridge (input rahasia; ya), Mode (NEO_FEEDER/EMIS_PENDIS) | `PDDIKTI_URL_INVALID`, `PDDIKTI_TOKEN_INVALID`, `PDDIKTI_CONFIG_DUPLICATE` (FR-PT-01) | Ada (API) |
| FM-02 Pemetaan | `POST /pddikti/mappings` | Entitas (ya), Data lokal (picker sesuai entitas; ya), UUID PDDIKTI (ya, ≤64) | `PDDIKTI_UUID_INVALID`, `PDDIKTI_MAPPING_DUPLICATE` | Ada (API) |
| FM-03 Job | `POST /pddikti/jobs` | Konfigurasi (ya), Arah (PUSH/PULL; ya), Baris (JSON; ya) | `PDDIKTI_ROWS_EMPTY`, `PDDIKTI_CONFIG_NOT_FOUND` | Ada (API) |
| FM-04 Job CSV | `POST /pddikti/jobs/csv` | Konfigurasi (ya), Arah (ya), Berkas CSV (ya) | `PDDIKTI_CONFIG_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Konfigurasi: lihat/tambah | login / `Manage` | `GET /pddikti/configs`, `POST /pddikti/configs` | Ada (API) |
| A-02 | Pemetaan: lihat/tambah | login / `Manage` | `GET /pddikti/mappings`, `POST /pddikti/mappings` | Ada (API) |
| A-03 | Job: lihat/buat | login / `Manage` | `GET /pddikti/jobs`, `POST /pddikti/jobs` | Ada (lihat di `/operasional`) |
| A-04 | Buat job dari CSV | `Manage` | `POST /pddikti/jobs/csv` | Ada (API) |
| A-05 | Kirim ke Feeder | `Manage` | `POST /pddikti/jobs/{id}/dispatch` | Ada (tombol di `/operasional`) |
| A-06 | Detail job | login | `GET /pddikti/jobs/{id}` | Ada (API) |
| A-07 | Ubah/nonaktifkan konfigurasi | `Manage` | target `PATCH /pddikti/configs/{id}` | Belum |
| A-08 | Ulang baris gagal | `Manage` | target, belum ada di kode: `POST /pddikti/jobs/{id}/retry` | Belum |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Impor pemetaan | CSV lokal↔PDDIKTI per entitas. | Belum |
| B-02 | Job dari CSV | satu berkas = satu job | Ada |
| B-03 | Bentuk job dari data akademik | pilih entitas + periode → baris otomatis | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Konfigurasi | Ada | Ada | — | Belum | nonaktif Belum |
| Pemetaan | Ada | Ada (filter entitas) | — | Belum | Belum |
| Job | Ada (JSON/CSV) | Ada | Ada | dispatch Ada | Tidak boleh (jejak sinkron) |

## 10. Alur Status

Job: `QUEUED → RUNNING → SUCCESS | FAILED`; dispatch hanya untuk PUSH yang lolos pre-flight; transport
`PENDING → …` dengan `transport_attempts` dan `last_error`.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Satu konfigurasi per entitas; URL & token wajib; token disimpan terenkripsi. | `PDDIKTI_CONFIG_DUPLICATE`, `PDDIKTI_URL_INVALID`, `PDDIKTI_TOKEN_INVALID`, `bridge_token_ciphertext` | Ada |
| R-02 | Pemetaan unik dua arah. | `PDDIKTI_MAPPING_DUPLICATE` | Ada |
| R-03 | Job minimal satu baris. | `PDDIKTI_ROWS_EMPTY` | Ada |
| R-04 | Dispatch hanya PUSH, lolos pre-flight, berpayload, konfigurasi aktif. | `PDDIKTI_PUSH_ONLY`, `PDDIKTI_PREFLIGHT_FAILED`, `PDDIKTI_PAYLOAD_EMPTY`, `PDDIKTI_CONFIG_INACTIVE` | Sebagian: pre-flight (`preflight_rows`) hanya memeriksa baris kosong/bukan objek (uji `preflight_flags_empty_rows`); validasi field wajib dan format per entitas belum ada |

## 12. Hak Akses

Tulis & kirim: `Manage` (ADMIN/operator PDDIKTI). Baca: kode hanya login (target `Manage`; token tidak pernah dikembalikan).

## 13. Integrasi, Audit, dan Notifikasi

`academic` (sumber data), `services/neofeeder-bridge` (transport). Audit gateway (token disensor). Notifikasi
(target): operator — job gagal.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI konfigurasi & pemetaan belum ada. | Pengaturan lewat API. | P2 | T-111 |
| G-02 | Job dibentuk manual dari baris JSON/CSV. | Operator menyiapkan data di luar sistem. | P2 | — |
| G-03 | Konfigurasi/job terbaca semua pengguna login. | Informasi integrasi terbuka. | P2 | §10 standar |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `pddikti_connector` |
| Nama manifest | Konektor Neo Feeder |
| Tier | Plugin |
| Kategori | Perguruan Tinggi (`HigherEducation`) |
| Crate | `mod-pddikti` |
| Prefix API | `/api/v1/pddikti` |
| Prasyarat (informasi, tidak ditegakkan) | `academic` |
| Peran terkait | — |
| UI web generik `/modules/pddikti_connector` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 9 / 3 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/pddikti/configs` | `list_configs` | staff | Manage | — | daftar `ConfigRow` | — | — |
| POST | `/pddikti/configs` | `create_config` | staff | Manage | CreateConfigRequest | `ConfigRow` | gateway | — |
| GET | `/pddikti/mappings` | `list_mappings` | staff | Manage | EntityQuery | halaman `MappingRow` | — | — |
| POST | `/pddikti/mappings` | `create_mapping` | staff | Manage | CreateMappingRequest | `MappingRow` | gateway | — |
| GET | `/pddikti/jobs` | `list_jobs` | staff | Manage | JobQuery | halaman `JobRow` | — | — |
| POST | `/pddikti/jobs` | `create_job` | staff | Manage | CreateJobRequest | `JobRow` | gateway | — |
| POST | `/pddikti/jobs/csv` | `create_job_csv` | staff | Manage | CsvJobRequest | `JobRow` | gateway | — |
| POST | `/pddikti/jobs/{id}/dispatch` | `dispatch_job` | staff | Manage | path:Uuid | `JobRow` | gateway | — |
| GET | `/pddikti/jobs/{id}` | `get_job` | staff | Manage | path:Uuid | `JobRow` | — | — |

### A.3 DTO request

**`CreateConfigRequest`** — dipakai `POST /pddikti/configs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `entity` | `String` | ya | — |
| `endpoint_url` | `String` | ya | — |
| `bridge_token` | `String` | ya | The form names it after its column; the token itself is stored encrypted. |
| `feeder_mode` | `Option<String>` | tidak | — |
| `is_active` | `Option<bool>` | tidak | — |

**`EntityQuery`** — dipakai `GET /pddikti/mappings`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `entity` | `Option<String>` | tidak | — |

**`CreateMappingRequest`** — dipakai `POST /pddikti/mappings`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `entity` | `String` | ya | — |
| `local_uuid` | `Uuid` | ya | — |
| `pddikti_uuid` | `String` | ya | — |

**`JobQuery`** — dipakai `GET /pddikti/jobs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `config_id` | `Option<Uuid>` | tidak | — |

**`CreateJobRequest`** — dipakai `POST /pddikti/jobs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `config_id` | `Uuid` | ya | — |
| `direction` | `String` | ya | — |
| `rows` | `Vec<Value>` | ya | — |

**`CsvJobRequest`** — dipakai `POST /pddikti/jobs/csv`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `config_id` | `Uuid` | ya | — |
| `direction` | `String` | ya | — |
| `csv` | `String` | ya | — |

### A.4 DTO response

- **`ConfigRow`**: `id`, `entity`, `endpoint_url`, `feeder_mode`, `is_active`, `created_at`
- **`MappingRow`**: `id`, `entity`, `local_uuid`, `pddikti_uuid`, `created_at`
- **`JobRow`**: `id`, `config_id`, `direction`, `status`, `preflight_passed`, `total_rows`, `error_rows`, `errors`, `transport_status`, `transport_attempts`, `last_error`?, `created_at`

### A.5 Tabel dan kolom

**`pddikti_entity_mappings`** — migrasi `20261209000130_fase5_pddikti.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `entity` | `VARCHAR(40)` | ya | — | — | — |
| `local_uuid` | `UUID` | ya | — | — | — |
| `pddikti_uuid` | `VARCHAR(64)` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, entity, local_uuid)`; `UNIQUE (scope_id, entity, pddikti_uuid)`

**`pddikti_sync_configs`** — migrasi `20261209000130_fase5_pddikti.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `entity` | `VARCHAR(40)` | ya | — | — | — |
| `endpoint_url` | `VARCHAR(300)` | ya | — | — | — |
| `bridge_token_ciphertext` | `TEXT` | ya | — | — | — |
| `feeder_mode` | `VARCHAR(20)` | ya | 'NEO_FEEDER' | `NEO_FEEDER`, `EMIS_PENDIS` | — |
| `is_active` | `BOOLEAN` | ya | TRUE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, entity)`

**`pddikti_sync_jobs`** — migrasi `20261209000130_fase5_pddikti.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `config_id` | `UUID` | ya | — | — | `pddikti_sync_configs` |
| `direction` | `VARCHAR(10)` | ya | — | `PUSH`, `PULL` | — |
| `status` | `VARCHAR(20)` | ya | 'QUEUED' | `QUEUED`, `RUNNING`, `SUCCESS`, `FAILED` | — |
| `preflight_passed` | `BOOLEAN` | ya | FALSE | — | — |
| `total_rows` | `INTEGER` | ya | 0 | — | — |
| `error_rows` | `INTEGER` | ya | 0 | — | — |
| `errors` | `JSONB` | ya | '[]' | — | — |
| `started_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `finished_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `payload` | `JSONB` | ya | '[]' | — | — |
| `transport_status` | `VARCHAR(20)` | ya | 'PENDING' | — | — |
| `transport_attempts` | `INTEGER` | ya | 0 | — | — |
| `last_error` | `TEXT` | tidak | — | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `pddikti_sync_jobs.config_id` | `pddikti_sync_configs` | `pddikti_connector` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `PDDIKTI_CONFIG_DUPLICATE` | FR-PT-01 | Konfigurasi untuk entitas itu sudah ada. | POST /pddikti/configs |
| `PDDIKTI_CONFIG_INACTIVE` | — | Konfigurasi sinkronisasi sedang nonaktif. | POST /pddikti/jobs/{id}/dispatch |
| `PDDIKTI_CONFIG_NOT_FOUND` | — | Konfigurasi sinkronisasi tidak ditemukan pada ruang kerja ini. | POST /pddikti/jobs; POST /pddikti/jobs/csv; POST /pddikti/jobs/{id}/dispatch |
| `PDDIKTI_JOB_NOT_FOUND` | — | Job sinkronisasi tidak ditemukan pada ruang kerja ini. | GET /pddikti/jobs/{id}; POST /pddikti/jobs/{id}/dispatch |
| `PDDIKTI_MAPPING_DUPLICATE` | FR-PT-01 | Pemetaan lokal atau PDDIKTI itu sudah ada. | POST /pddikti/mappings |
| `PDDIKTI_PAYLOAD_EMPTY` | — | Job tidak menyimpan baris untuk dikirim. | POST /pddikti/jobs/{id}/dispatch |
| `PDDIKTI_PREFLIGHT_FAILED` | — | Job gagal pre-flight sehingga tidak dikirim. | POST /pddikti/jobs/{id}/dispatch |
| `PDDIKTI_PUSH_ONLY` | — | Transport feeder hanya untuk job PUSH. | POST /pddikti/jobs/{id}/dispatch |
| `PDDIKTI_ROWS_EMPTY` | FR-PT-01 | Minimal satu baris data diperlukan. | POST /pddikti/jobs |
| `PDDIKTI_TOKEN_INVALID` | FR-PT-01 | Token bridge wajib diisi. | POST /pddikti/configs |
| `PDDIKTI_URL_INVALID` | FR-PT-01 | Endpoint wajib diisi, maksimal 300 karakter. | POST /pddikti/configs |
| `PDDIKTI_UUID_INVALID` | FR-PT-01 | UUID PDDIKTI wajib diisi, maksimal 64 karakter. | POST /pddikti/mappings |

### A.8 Konfigurasi UI web generik

Judul: **Konektor Neo Feeder** — layar `/pddikti_connector/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `sinkronisasi` | Dasbor sinkron | `pddikti_sync_jobs` | ya |
| `job` | Job sinkron | `pddikti_sync_jobs` | ya |
| `konfigurasi` | Konfigurasi bridge | `pddikti_sync_configs` | ya |
| `pemetaan` | Pemetaan ID | `pddikti_entity_mappings` | ya |

<!-- AUTO:END -->
