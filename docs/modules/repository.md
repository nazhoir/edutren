# Repositori Institusi — `repository`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `repository` |
| Nama tampil | Repositori |
| Tier / kategori | Plugin / Perguruan Tinggi |
| Prefix API | `/api/v1/repository`; publik OAI-PMH `/api/v1/public/repository/oai` |
| Crate | `mod-repository` |
| Rute web | `/modules/repository` (UI generik), katalog publik `/repository` (ada) |
| Menu | Plugin › Perguruan Tinggi › Repositori |
| Prasyarat (informasi) | `academic` (tugas akhir) |
| Status implementasi | Backend: item (skripsi/tesis/disertasi/risalah/KKN), metadata Dublin Core, impor dari tugas akhir, berkas per bab dengan akses PUBLIC/CAMPUS/EMBARGOED, status terbit, OAI-PMH (Identify, ListRecords). UI web: **belum ada**. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Repositori karya ilmiah kampus yang dapat dipanen (OAI-PMH, Dublin Core), dengan kendali
akses per bab dan embargo, serta penarikan otomatis dari tugas akhir yang lulus.

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Item repositori | Tipe (SKRIPSI/TESIS/DISERTASI/RISALAH/KKN), judul, penulis, abstrak, kata kunci, metadata DC. | Ada | FR-PT-02 |
| F-02 | Impor dari tugas akhir | Satu item per TA; mencegah impor ganda. | Ada | FR-PT-02 |
| F-03 | Berkas per bab | Bab, kunci berkas, akses PUBLIC/CAMPUS/EMBARGOED, tanggal embargo. | Ada | FR-PT-02 |
| F-04 | Status | DRAFT → PUBLISHED → WITHDRAWN. | Ada | FR-PT-02 |
| F-05 | OAI-PMH | `Identify`, `ListRecords` (`oai_dc`) untuk item terbit. | Ada | FR-PT-02 |
| F-06 | Katalog publik | Pencarian & halaman item untuk umum (sesuai akses berkas). | Belum | — |
| F-07 | Unggah berkas | Unggah PDF per bab ke penyimpanan. | Belum (kunci berkas diketik) | — |
| F-08 | Ubah metadata | Koreksi metadata sebelum/ sesudah terbit (berversi). | Belum | — |
| F-09 | OAI lengkap | `GetRecord`, `ListIdentifiers`, `ListSets`, resumption token. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci | Siklus |
|---|---|---|---|
| Item | `repo_items` | — (`thesis_id` unik secara aturan) | `DRAFT`, `PUBLISHED`, `WITHDRAWN` |
| Berkas | `repo_item_files` | — | akses `PUBLIC`/`CAMPUS`/`EMBARGOED` |

Relasi: berkas → item; item → `pt_theses` (`thesis_id`, tanpa FK; lintas modul `academic`).

```mermaid
erDiagram
    repo_items ||--o{ repo_item_files : berkas
    pt_theses ||--o| repo_items : "thesis_id"
```

## 5. Halaman dan UI

Semua **Belum**.

| ID | Rute web | Jenis | Izin lihat |
|---|---|---|---|
| H-01 | `/modules/repository` | list (filter tipe, status) | `AcademicRead` |
| H-02 | `/modules/repository/{id}` | detail + form metadata + tab Berkas | `AcademicRead` |
| H-03 | `/modules/repository/impor-ta` (target, view belum ada di konfigurasi) | list TA lulus belum diimpor + tombol Impor | `AcademicWrite` |
| H-04 | `/repository` (publik, ada) | katalog + detail item (berkas sesuai akses) | publik |

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Item | `POST /repository/items` | Tipe (ya), Judul (ya, ≤300), Penulis (ya, ≤300), Abstrak, Kata kunci, Tugas akhir (picker) | `REPO_TITLE_INVALID`, `REPO_AUTHORS_INVALID`, `REPO_THESIS_NOT_FOUND`, `REPO_THESIS_INGESTED` | Ada (API) |
| FM-02 Impor TA | `POST /repository/items/from-thesis/{thesis_id}` | Tipe (default sesuai jenjang) | `REPO_THESIS_NOT_FOUND`, `REPO_THESIS_INGESTED` (FR-PT-02) | Ada (API) |
| FM-03 Status | `POST /repository/items/{id}/status` | Status (DRAFT/PUBLISHED/WITHDRAWN) | `REPO_ITEM_NOT_FOUND` | Ada (API) |
| FM-04 Berkas | `POST /repository/items/{id}/files` | Bab (ya, ≤20), Berkas (`file_key`, `FileUploader`; ya), Akses, Embargo sampai (wajib bila EMBARGOED, di masa depan) | `REPO_CHAPTER_INVALID`, `REPO_FILE_INVALID`, `REPO_EMBARGO_INVALID`, `REPO_EMBARGO_REQUIRED`, `REPO_EMBARGO_UNEXPECTED` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Lihat/tambah item | login / `AcademicWrite` | `GET /repository/items`, `POST /repository/items` | Ada (API) |
| A-02 | Detail item | login | `GET /repository/items/{id}` | Ada (API) |
| A-03 | Terbitkan / Tarik | `ContentPublish` | `POST /repository/items/{id}/status` | Ada (API) |
| A-04 | Impor dari TA | `AcademicWrite` | `POST /repository/items/from-thesis/{thesis_id}` | Ada (API) |
| A-05 | Berkas: lihat/tambah | login / `AcademicWrite` | `GET /repository/items/{id}/files`, `POST /repository/items/{id}/files` | Ada (API) |
| A-06 | OAI-PMH & daftar item publik | publik | `GET /public/repository/oai`, `GET /public/repository/items` | Ada (API) |
| A-07 | Ubah metadata | `AcademicWrite` | target `PATCH /repository/items/{id}` | Belum |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Impor TA massal | Semua TA `GRADUATED` yang belum masuk repositori. | Belum |
| B-02 | Terbitkan massal | Item DRAFT terpilih. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Item | Ada | Ada (filter tipe/status) | Ada | status Ada; metadata Belum | tarik (WITHDRAWN) Ada; hapus Tidak boleh setelah terbit |
| Berkas | Ada | Ada | — | Belum | Belum |

## 10. Alur Status

`DRAFT → PUBLISHED → WITHDRAWN` (penarikan menyisakan metadata dengan keterangan ditarik).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Satu item per tugas akhir. | `REPO_THESIS_INGESTED` (FR-PT-02) | Ada |
| R-02 | Embargo: wajib tanggal masa depan bila EMBARGOED, dilarang untuk akses lain. | `REPO_EMBARGO_*` | Ada |
| R-03 | OAI hanya verb yang didukung dan item terbit. | `REPO_OAI_VERB` | Ada |
| R-04 | Berkas CAMPUS hanya untuk pengguna terautentikasi; EMBARGOED tertutup sampai tanggal. | target (penyajian berkas) | Belum |

## 12. Hak Akses

Tulis `AcademicWrite`; terbit `ContentPublish`; OAI publik. Baca admin: kode hanya login.

## 13. Integrasi, Audit, dan Notifikasi

`academic` (`pt_theses`), harvester eksternal (OAI-PMH). Audit gateway. Notifikasi (target): penulis — item terbit.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI admin & katalog publik belum ada. | Repositori tidak terlihat publik selain OAI. | P2 | T-111 |
| G-02 | Unggah berkas & penyajian berkas sesuai akses belum ada. | Akses/embargo hanya metadata. | P1 | — |
| G-03 | OAI terbatas Identify/ListRecords tanpa resumption token. | Harvester besar gagal. | P2 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `repository` |
| Nama manifest | Repository Kampus |
| Tier | Plugin |
| Kategori | Perguruan Tinggi (`HigherEducation`) |
| Crate | `mod-repository` |
| Prefix API | `/api/v1/public`, `/api/v1/repository` |
| Prasyarat (informasi, tidak ditegakkan) | `academic` |
| Peran terkait | — |
| UI web generik `/modules/repository` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/app/PublicHome.svelte` |
| Jumlah endpoint / tabel | 9 / 2 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/repository/items` | `list_items` | staff | AcademicRead + ContentPublish | ItemQuery | halaman `ItemRow` | — | — |
| POST | `/repository/items` | `create_item` | staff | AcademicWrite | CreateItemRequest | `ItemRow` | gateway | — |
| GET | `/repository/items/{id}` | `get_item` | staff | AcademicRead + ContentPublish | path:Uuid | `ItemRow` | — | — |
| POST | `/repository/items/{id}/status` | `set_item_status` | staff | ContentPublish | StatusRequest | `ItemRow` | gateway | — |
| POST | `/repository/items/from-thesis/{thesis_id}` | `ingest_thesis` | staff | AcademicWrite | IngestRequest | `ItemRow` | gateway | — |
| GET | `/repository/items/{id}/files` | `list_files` | staff | AcademicRead + ContentPublish | KeysetQuery | halaman `FileRow` | — | — |
| POST | `/repository/items/{id}/files` | `create_file` | staff | AcademicWrite | CreateFileRequest | `FileRow` | gateway | — |
| GET | `/public/repository/oai` | `oai` | public | publik (tanpa token) | OaiQuery | Response | — | — |
| GET | `/public/repository/items` | `public_items` | public | publik (tanpa token) | PublicItemsQuery | halaman `PublicItem` | — | — |

### A.3 DTO request

**`ItemQuery`** — dipakai `GET /repository/items`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `item_type` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |

**`CreateItemRequest`** — dipakai `POST /repository/items`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `item_type` | `String` | ya | — |
| `title` | `String` | ya | — |
| `authors` | `String` | ya | — |
| `abstract_text` | `Option<String>` | tidak | — |
| `keywords` | `Option<String>` | tidak | — |
| `thesis_id` | `Option<Uuid>` | tidak | — |

**`StatusRequest`** — dipakai `POST /repository/items/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`IngestRequest`** — dipakai `POST /repository/items/from-thesis/{thesis_id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `item_type` | `Option<String>` | tidak | — |

**`KeysetQuery`** — dipakai `GET /repository/items/{id}/files`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateFileRequest`** — dipakai `POST /repository/items/{id}/files`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `chapter` | `String` | ya | — |
| `file_key` | `String` | ya | — |
| `access_level` | `Option<String>` | tidak | — |
| `embargo_until` | `Option<String>` | tidak | — |

**`OaiQuery`** — dipakai `GET /public/repository/oai`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `verb` | `Option<String>` | tidak | — |
| `metadata_prefix` | `Option<String>` | tidak | — |
| `resumption_token` | `Option<String>` | tidak | — |

**`PublicItemsQuery`** — dipakai `GET /public/repository/items`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `host` | `String` | ya | — |
| `q` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`ItemRow`**: `id`, `item_type`, `title`, `authors`, `abstract_text`?, `keywords`?, `dc_metadata`, `thesis_id`?, `status`, `created_at`
- **`FileRow`**: `id`, `item_id`, `chapter`, `file_key`, `access_level`, `embargo_until`?, `created_at`
- **`PublicItem`**: `id`, `item_type`, `title`, `authors`, `abstract_text`?, `keywords`?, `created_at`

### A.5 Tabel dan kolom

**`repo_item_files`** — migrasi `20261209000140_fase5_repository.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `item_id` | `UUID` | ya | — | — | `repo_items` |
| `chapter` | `VARCHAR(20)` | ya | — | — | — |
| `file_key` | `VARCHAR(300)` | ya | — | — | — |
| `access_level` | `VARCHAR(20)` | ya | 'CAMPUS' | `PUBLIC`, `CAMPUS`, `EMBARGOED` | — |
| `embargo_until` | `DATE` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`repo_items`** — migrasi `20261209000140_fase5_repository.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `item_type` | `VARCHAR(20)` | ya | — | `SKRIPSI`, `TESIS`, `DISERTASI`, `RISALAH`, `KKN` | — |
| `title` | `VARCHAR(300)` | ya | — | — | — |
| `authors` | `VARCHAR(300)` | ya | — | — | — |
| `abstract` | `TEXT` | tidak | — | — | — |
| `keywords` | `VARCHAR(300)` | tidak | — | — | — |
| `dc_metadata` | `JSONB` | ya | '{}' | — | — |
| `thesis_id` | `UUID` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `PUBLISHED`, `WITHDRAWN` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `repo_item_files.item_id` | `repo_items` | `repository` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `REPO_AUTHORS_INVALID` | FR-PT-02 | Penulis wajib diisi, maksimal 300 karakter. | POST /repository/items |
| `REPO_CHAPTER_INVALID` | FR-PT-02 | Bab wajib diisi, maksimal 20 karakter. | POST /repository/items/{id}/files |
| `REPO_EMBARGO_INVALID` | FR-PT-02 | embargo_until harus di masa depan. | POST /repository/items/{id}/files |
| `REPO_EMBARGO_REQUIRED` | FR-PT-02 | Akses EMBARGOED wajib menyertakan embargo_until. | POST /repository/items/{id}/files |
| `REPO_EMBARGO_UNEXPECTED` | FR-PT-02 | embargo_until hanya untuk akses EMBARGOED. | POST /repository/items/{id}/files |
| `REPO_FILE_INVALID` | FR-PT-02 | file_key wajib diisi, maksimal 300 karakter. | POST /repository/items/{id}/files |
| `REPO_ITEM_NOT_FOUND` | — | Item repository tidak ditemukan pada ruang kerja ini. | POST /repository/items/{id}/status |
| `REPO_OAI_VERB` | FR-PT-02 | verb harus Identify atau ListRecords. | GET /public/repository/oai |
| `REPO_THESIS_INGESTED` | FR-PT-02 | Tugas akhir itu sudah masuk repository. | POST /repository/items; POST /repository/items/from-thesis/{thesis_id} |
| `REPO_THESIS_NOT_FOUND` | — | Tugas akhir tidak ditemukan pada ruang kerja ini. | POST /repository/items; POST /repository/items/from-thesis/{thesis_id} |
| `REPO_TITLE_INVALID` | FR-PT-02 | Judul wajib diisi, maksimal 300 karakter. | POST /repository/items |

### A.8 Konfigurasi UI web generik

Judul: **Repositori** — layar `/repository/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `karya` | Karya ilmiah | `repo_items` | ya |
| `berkas` | Berkas | `repo_item_files` | tidak (tab anak/tautan) |

<!-- AUTO:END -->
