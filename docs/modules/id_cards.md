# Kartu Identitas (ID Card Studio) — `id_cards`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `id_cards` |
| Nama tampil | Kartu Identitas |
| Tier / kategori | Plugin / Tata Kelola |
| Prefix API | `/api/v1/id_cards` |
| Crate | `mod-id-cards` |
| Rute web | `/modules/id_cards` (kartu), `/modules/id_cards/templat` (editor, target); mobile `ecard.tsx` |
| Menu | Plugin › Tata Kelola › Kartu Identitas |
| Dipakai oleh | `wallet` (UID kartu & pencabutan), `library`, `cbt`, `attendance` (kartu RFID/QR) |
| Status implementasi | Backend: templat (buat), terbitkan kartu (QR token, versi, masa berlaku; kartu lama otomatis dicabut), cabut. UI web: generik (terbitkan + Cabut). Mobile: `ecard.tsx` (E-Card). |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Desain kartu dua sisi (CR80/kustom), penerbitan kartu pelajar/pegawai/santri dengan QR
token dan UID RFID, E-Card di aplikasi, cetak massal, serta pencabutan kartu hilang.

**Termasuk.** Templat visual, penerbitan per orang (versi kartu), cetak massal, E-Card, pencabutan,
masa berlaku, verifikasi QR.

**Tidak termasuk.** Saldo dompet (`wallet`), peminjaman buku (`library`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Templat kartu | Nama unik, ukuran (default CR80), tata letak depan & belakang (JSON). | Sebagian (buat saja; daftar/ubah Belum) | 00 REFERENCE/06 |
| F-02 | Terbitkan kartu | Per orang: nama pemegang, UID kartu (unik), QR token acak, versi bertambah, masa berlaku; kartu aktif sebelumnya otomatis dicabut. | Ada | BR-CARD-01 |
| F-03 | Cabut kartu | Kartu hilang/rusak → REVOKED; dompet menolak kartu tercabut. | Ada | BR-CARD-01 |
| F-04 | E-Card | Kartu digital di aplikasi mobile. | Ada (mobile) | — |
| F-05 | Editor visual | Kanvas 2 sisi: teks dinamis (nama, NIS/NIP, unit), foto, logo, QR, barcode. | Belum | 00 REFERENCE/06 |
| F-06 | Cetak massal | Pilih orang (rombel/unit) → PDF lembar cetak. | Belum | — |
| F-07 | Kedaluwarsa otomatis | Kartu lewat `valid_until` menjadi EXPIRED. | Belum (status ada, proses tidak) | — |
| F-08 | Verifikasi QR | Pindai QR menampilkan status kartu (aktif/dicabut). | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Templat | `mod_id_card_templates` | unik `(scope_id, name)` | — |
| Kartu | `mod_id_cards` | unik `(scope_id, card_uid)`; `card_version` per orang | `ACTIVE`, `REVOKED`, `EXPIRED` |

Relasi: kartu → templat (`template_id`, opsional). `person_id` tanpa FK (target: `core_persons`).

```mermaid
erDiagram
    mod_id_card_templates ||--o{ mod_id_cards : templat
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/id_cards` | list kartu | `HrRead` | Sebagian |
| H-02 | `/modules/id_cards/templat` | list templat | `HrRead` | Belum |
| H-03 | `/modules/id_cards/desainer` | custom (desainer kanvas 2 sisi: geser/ubah ukuran elemen, data contoh, QR, logo dari Kop & cetak) | `HrWrite` (lihat: `HrRead`) | Ada |
| H-04 | `/modules/id_cards/cetak-massal` | pilih kartu terbit → desain → pratinjau lembar (ukuran kertas dari Kop & cetak) → cetak dengan tanda potong, sisi belakang dicerminkan untuk cetak bolak-balik | `HrRead` | Ada |
| H-05 | mobile `ecard.tsx` | custom | pemegang | Ada |

**H-01:** cari nama/UID; filter status, templat, jenis (siswa/pegawai); kolom Pemegang, UID kartu, Versi,
Status, Berlaku sampai; aksi **Cabut**, **Terbitkan ulang**, **Cetak**. Kondisi kode: kolom pemegang, UID,
payload QR, status; aksi Cabut.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Terbitkan kartu | `POST /id_cards` | Orang (`person_id`, picker NIK/nama; ya), Nama pemegang (`holder_name`, otomatis dari data orang; ya), Templat (`template_id`), UID kartu (`card_uid`, dari pembaca RFID), Berlaku sampai (`valid_until`) | `HOLDER_REQUIRED`, `INVALID_VALID_UNTIL`, `CARD_UID_USED` | Ada (UI: UUID orang) |
| FM-02 Templat | `POST /id_cards/templates` | Nama (ya), Depan (`front_json`, editor), Belakang (`back_json`, editor) | `NAME_REQUIRED`, `TEMPLATE_EXISTS` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Konfirmasi | Endpoint | Status |
|---|---|---|---|---|---|
| A-01 | Lihat kartu | `HrRead` | — | `GET /id_cards` | Ada (tanpa izin baca khusus) |
| A-02 | Terbitkan kartu | `HrWrite` | ya bila orang sudah punya kartu aktif ("kartu lama akan dicabut") | `POST /id_cards` | Ada |
| A-03 | Cabut kartu | `HrWrite` | ya | `POST /id_cards/{id}/revoke` | Ada |
| A-04 | Buat templat | `HrWrite` | — | `POST /id_cards/templates` | Ada (API) |
| A-05 | Lihat/ubah templat (desainer) | `HrRead`/`HrWrite` | — | `GET /id_cards/templates`; `PATCH /id_cards/templates/{id}` (nama, ukuran, `front_json`, `back_json`; bentuk desain diperiksa `CARD_DESIGN_INVALID`/`CARD_DESIGN_TOO_LARGE`) | Ada |
| A-06 | Cetak kartu (data cetak: nama, nomor, status, unit, QR; tanpa NIK/alamat) | `HrRead` | — | `GET /id_cards/print-data?ids=...` (maks. 200 kartu); dicetak di peramban | Ada |
| A-07 | Lihat templat | `HrRead` | — | `GET /id_cards/templates` | API Ada |
| A-08 | Portal pemegang: kartu saya | `PortalSelf` | — | `GET /portal/id_cards` | API Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Terbitkan massal | Semua siswa rombel/pegawai unit tanpa kartu aktif; satu kartu per orang. | Belum |
| B-02 | Cetak massal | PDF lembar A4/CR80 dengan tanda potong. | Belum |
| B-03 | Impor UID kartu | CSV NIK + UID untuk kartu RFID yang sudah dibagikan. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Templat | Ada | Belum | Belum | Belum | arsip Belum |
| Kartu | Ada | Ada | Belum | **Tidak boleh** (terbitkan versi baru) | **Tidak boleh**; cabut `POST /id_cards/{id}/revoke` |

## 10. Alur Status

`ACTIVE → REVOKED` (cabut manual atau saat kartu versi baru diterbitkan) · `ACTIVE → EXPIRED`
(lewat `valid_until`, proses Belum).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Nama pemegang wajib; tanggal berlaku valid. | `HOLDER_REQUIRED`, `INVALID_VALID_UNTIL` | Ada |
| R-02 | UID kartu unik per ruang kerja. | `CARD_UID_USED` | Ada |
| R-03 | Satu kartu aktif per orang; penerbitan baru mencabut yang lama. | `UPDATE … SET status = 'REVOKED'` (BR-CARD-01) | Ada |
| R-04 | Kartu tercabut ditolak di dompet/perpustakaan/CBT. | `wallet`: `CARD_REVOKED` | Ada (dompet) |

## 12. Hak Akses

Lihat `HrRead` (target; kode hanya login). Terbitkan/cabut/templat: `HrWrite` (ADMIN, HR, peran kepala).
Pemegang melihat E-Card sendiri (`SelfService`).

## 13. Integrasi, Audit, dan Notifikasi

`wallet`, `library`, `attendance`, `cbt` membaca kartu/UID. Audit gateway. Notifikasi (target): pemegang — kartu
dicabut/diterbitkan ulang.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Editor templat, daftar templat, cetak massal belum ada. | Kartu tidak dapat didesain/dicetak dari aplikasi. | P1 | T-111 |
| G-02 | `person_id` tanpa FK; UI meminta UUID. | — | P2 | T-102, T-110 |
| G-03 | Kedaluwarsa otomatis & verifikasi QR belum ada. | Kartu kedaluwarsa tetap aktif. | P2 | WP-3.5 (scheduler) |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `id_cards` |
| Nama manifest | ID Card Studio |
| Tier | Plugin |
| Kategori | Tata Kelola (`Governance`) |
| Crate | `mod-id-cards` |
| Prefix API | `/api/v1/id_cards`, `/api/v1/portal/id_cards` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/id_cards` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/mobile/app/ecard.tsx`, `frontend/apps/web/src/lib/id-cards/CardDesigner.svelte`, `frontend/apps/web/src/lib/id-cards/CardPreviewPanel.svelte`, `frontend/apps/web/src/lib/id-cards/CardPrintSheet.svelte` |
| Jumlah endpoint / tabel | 8 / 2 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/id_cards` | `list` | staff | HrRead | KeysetQuery | halaman `CardRow` | — | — |
| POST | `/id_cards` | `issue` | staff | HrWrite | IssueRequest | `CardRow` | gateway | — |
| GET | `/id_cards/templates` | `list_templates` | staff | HrRead | KeysetQuery | halaman `Value` | — | — |
| POST | `/id_cards/templates` | `create_template` | staff | HrWrite | TemplateRequest | `Value` | gateway | — |
| PATCH | `/id_cards/templates/{id}` | `update_template` | staff | HrWrite | TemplateUpdateRequest | `Value` | gateway | — |
| GET | `/id_cards/print-data` | `print_data` | staff | HrRead | PrintDataQuery | daftar `PrintCard` | — | — |
| POST | `/id_cards/{id}/revoke` | `revoke` | staff | HrWrite | path:Uuid | `Value` | gateway | — |
| GET | `/portal/id_cards` | `portal_cards` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | halaman `Value` | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /id_cards`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`IssueRequest`** — dipakai `POST /id_cards`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `template_id` | `Option<Uuid>` | tidak | — |
| `person_id` | `Uuid` | ya | — |
| `holder_name` | `String` | ya | — |
| `card_uid` | `Option<String>` | tidak | — |
| `valid_until` | `Option<String>` | tidak | Masa berlaku kartu; kosong berarti tanpa batas. |

**`TemplateRequest`** — dipakai `POST /id_cards/templates`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `front_json` | `Option<Value>` | tidak | — |
| `back_json` | `Option<Value>` | tidak | — |

**`TemplateUpdateRequest`** — dipakai `PATCH /id_cards/templates/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `Option<String>` | tidak | — |
| `size_code` | `Option<String>` | tidak | — |
| `front_json` | `Option<Value>` | tidak | — |
| `back_json` | `Option<Value>` | tidak | — |

**`PrintDataQuery`** — dipakai `GET /id_cards/print-data`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `ids` | `String` | ya | Comma-separated card ids; at most [`MAX_PRINT_CARDS`]. |

### A.4 DTO response

- **`CardRow`**: `id`, `holder_name`, `card_uid`?, `qr_payload`, `qr_token`, `card_version`, `valid_until`?, `status`, `issued_at`
- **`PrintCard`**: `id`, `template_id`?, `holder_name`, `card_uid`?, `qr_payload`, `card_version`, `valid_until`?, `status`, `role`, `number`?, `unit`?

### A.5 Tabel dan kolom

**`mod_id_card_templates`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `size_code` | `VARCHAR(10)` | ya | 'CR80' | — | — |
| `front_json` | `JSONB` | ya | '{}' | — | — |
| `back_json` | `JSONB` | ya | '{}' | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, name)`

**`mod_id_cards`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `template_id` | `UUID` | tidak | — | — | `mod_id_card_templates` |
| `person_id` | `UUID` | ya | — | — | — |
| `holder_name` | `VARCHAR(200)` | ya | — | — | — |
| `card_uid` | `VARCHAR(32)` | tidak | — | — | — |
| `qr_payload` | `TEXT` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'ACTIVE' | `ACTIVE`, `REVOKED`, `EXPIRED` | — |
| `issued_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `card_version` | `INTEGER` | ya | 1 | — | — |
| `qr_token` | `VARCHAR(64)` | tidak | — | — | — |
| `valid_until` | `DATE` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, card_uid)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_id_cards.template_id` | `mod_id_card_templates` | `id_cards` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `CARD_DESIGN_INVALID` | — | Desain kartu tidak dikenali. Simpan ulang dari desainer kartu. | PATCH /id_cards/templates/{id}; POST /id_cards/templates |
| `CARD_DESIGN_TOO_LARGE` | — | Desain kartu terlalu besar. Perkecil gambar latar atau logo. | PATCH /id_cards/templates/{id}; POST /id_cards/templates |
| `CARD_IDS_INVALID` | — | Daftar kartu tidak valid. | GET /id_cards/print-data |
| `CARD_NOT_FOUND` | — | Kartu tidak ditemukan. | POST /id_cards/{id}/revoke |
| `CARD_SIZE_INVALID` | — | Ukuran kartu tidak dikenal. | PATCH /id_cards/templates/{id} |
| `CARD_UID_USED` | — | UID kartu sudah dipakai. | POST /id_cards |
| `HOLDER_REQUIRED` | — | Nama pemegang wajib diisi. | POST /id_cards |
| `INVALID_VALID_UNTIL` | — | valid_until harus YYYY-MM-DD. | POST /id_cards |
| `NAME_REQUIRED` | — | Nama template wajib diisi. | PATCH /id_cards/templates/{id}; POST /id_cards/templates |
| `TEMPLATE_EXISTS` | — | Template dengan nama itu sudah ada. | PATCH /id_cards/templates/{id}; POST /id_cards/templates |
| `TEMPLATE_NOT_FOUND` | — | Template kartu tidak ditemukan. | PATCH /id_cards/templates/{id} |

### A.8 Konfigurasi UI web generik

Judul: **Kartu Identitas** — layar `/id_cards/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `kartu` | Kartu terbit | `mod_id_cards` | ya |
| `desainer` | Desainer kartu | `mod_id_card_templates` | ya |
| `cetak-massal` | Cetak massal | `mod_id_cards` | ya |
| `templat` | Templat | `mod_id_card_templates` | ya |

<!-- AUTO:END -->
