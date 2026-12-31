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
| Rute web | `/modules/id_cards` (kartu), `/modules/id_cards/desainer` (satu-satunya editor templat; tautan lama `/templat` diarahkan ke sini); mobile `ecard.tsx` |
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
| F-01 | Templat kartu | Nama unik, ukuran (CR80/A7/CUSTOM mm), kategori, favorit/default, tata letak depan & belakang (JSON). | Ada | 00 REFERENCE/06 |
| F-02 | Terbitkan kartu | Per orang: nama pemegang, UID kartu (unik), QR token acak, versi bertambah, masa berlaku; kartu aktif sebelumnya otomatis dicabut. | Ada | BR-CARD-01 |
| F-03 | Cabut kartu | Kartu hilang/rusak → REVOKED; dompet menolak kartu tercabut. | Ada | BR-CARD-01 |
| F-04 | E-Card | Kartu digital di aplikasi mobile. | Ada (mobile) | — |
| F-05 | Editor visual | Kanvas 2 sisi: 12 tipe elemen (teks, data dinamis, foto, logo, TTD, stempel, gambar, bentuk, QR, barcode Code 128), rotasi, snap grid, undo/redo. | Ada | 00 REFERENCE/06 |
| F-06 | Cetak massal | Pilih anggota (siswa/pegawai) atau kartu terbit → pratinjau multi-kartu per lembar, tanda potong, PDF/cetak. | Ada | — |
| F-07 | Kedaluwarsa otomatis | Kartu lewat `valid_until` menjadi EXPIRED (otomatis di verifikasi publik + job terjadwal `id_cards.expire_overdue` + tombol manual). | Ada | — |
| F-08 | Verifikasi QR | Pindai QR menampilkan status kartu (aktif/kedaluwarsa/dicabut) tanpa data sensitif. | Ada | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Templat | `mod_id_card_templates` | unik `(scope_id, name)` | — |
| Kartu | `mod_id_cards` | unik `(scope_id, card_uid)`; `public_token` unik untuk verifikasi QR publik; `card_version` per orang | `ACTIVE`, `REVOKED`, `EXPIRED` |
| Aset kartu | `mod_id_card_assets` | `kind`: `LOGO`, `BACKGROUND`, `SIGNATURE`, `STAMP`, `DECORATION`; PNG/JPG/WebP/SVG aman | — |

Relasi: kartu → templat (`template_id`, opsional). `person_id` tanpa FK (target: `core_persons`).

```mermaid
erDiagram
    mod_id_card_templates ||--o{ mod_id_cards : templat
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/id_cards` | list kartu | `HrRead` | Sebagian |
| H-02 | `/modules/id_cards/desainer` | manajemen templat terpadu di Desainer kartu (buat, ubah, duplikasi, hapus, favorit, default) | `HrRead` | Ada |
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
| A-09 | Daftar kandidat anggota (siswa/pegawai via port `people`) | `HrRead` | — | `GET /id_cards/candidates` | Ada |
| A-10 | Terbitkan massal (maks. 200 anggota/transaksi; cabut kartu aktif lama) | `HrWrite` | ya | `POST /id_cards/bulk-issue` | Ada |
| A-11 | Daftar / unggah / ambil / hapus aset desain kartu | `HrRead` / `HrWrite` | hapus: ya | `GET /id_cards/assets`, `POST /id_cards/assets`, `GET /id_cards/assets/{id}`, `DELETE /id_cards/assets/{id}` | Ada |
| A-12 | Hapus / duplikasi templat kartu | `HrWrite` | hapus: ya | `DELETE /id_cards/templates/{id}`, `POST /id_cards/templates/{id}/duplicate` | Ada |
| A-13 | Verifikasi QR publik kartu (`public_token` tak tertebak, cek `EXPIRED` dinamis, foto privat aman) | publik | — | `GET /public/id-cards/verify/{token}`, `GET /public/id-cards/verify/{token}/photo` (web `/verify/card/{token}`) | Ada |
| A-14 | Impor UID RFID massal (CSV/JSON berdasarkan NIS/NISN/NIP) | `HrWrite` | — | `POST /id_cards/import-uids` | Ada |
| A-15 | Sapu status kedaluwarsa manual | `HrWrite` | — | `POST /id_cards/expire-overdue` | Ada |
| A-16 | Ekspor PDF lembar multi-kartu server (QR + Code 128B + tanda potong + belakang cermin) | `HrRead` | — | `POST /id_cards/sheet-pdf` | Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Terbitkan massal | Semua siswa rombel/pegawai unit; satu kartu aktif per orang (kartu lama dicabut). | Ada (`POST /id_cards/bulk-issue`) |
| B-02 | Cetak massal | Lembar cetak A4/CR80/kustom (browser & PDF server `POST /id_cards/sheet-pdf`) dengan tanda potong & belakang dicerminkan. | Ada |
| B-03 | Impor UID kartu | Pemetaan NIS/NISN/NIP + UID RFID ke kartu aktif (`POST /id_cards/import-uids`). | Ada |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Templat | Ada | Ada | Ada | Ada | hapus `DELETE /id_cards/templates/{id}` |
| Kartu | Ada | Ada | Belum | **Tidak boleh** (terbitkan versi baru) | **Tidak boleh**; cabut `POST /id_cards/{id}/revoke` |

## 10. Alur Status

`ACTIVE → REVOKED` (cabut manual atau saat kartu versi baru diterbitkan) · `ACTIVE → EXPIRED`
(lewat `valid_until`, proses Belum).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Nama pemegang wajib; masa berlaku kartu baru paling awal hari ini. | `HOLDER_REQUIRED`, `INVALID_VALID_UNTIL` | Ada |
| R-02 | UID kartu unik per ruang kerja. | `CARD_UID_USED` | Ada |
| R-03 | Satu kartu aktif per orang; penerbitan baru mencabut yang lama. | `UPDATE … SET status = 'REVOKED'` (BR-CARD-01) | Ada |
| R-04 | Kartu tercabut ditolak di dompet/perpustakaan/CBT. | `wallet`: `CARD_REVOKED` | Ada (dompet) |
| R-05 | Penerbitan massal mencakup semua anggota yang dipilih; satu saja tidak dikenal, semuanya batal (K-118). | `CARD_HOLDER_NOT_FOUND` | Ada |
| R-06 | UID ganda di impor hanya menggagalkan barisnya sendiri; baris lain tetap terpasang (K-118). | `POST /id_cards/import-uids` | Ada |

## 12. Hak Akses

Lihat `HrRead` (target; kode hanya login). Terbitkan/cabut/templat: `HrWrite` (ADMIN, HR, peran kepala).
Pemegang melihat E-Card sendiri (`SelfService`).

## 13. Integrasi, Audit, dan Notifikasi

`wallet`, `library`, `attendance`, `cbt` membaca kartu/UID. Audit gateway. Notifikasi (target): pemegang — kartu
dicabut/diterbitkan ulang.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | ~~Editor templat, daftar templat, cetak massal belum ada.~~ Sudah tersedia (`CardDesigner`, `CardPrintSheet`, `POST /id_cards/bulk-issue`, `POST /id_cards/sheet-pdf`, `POST /id_cards/import-uids`). | Selesai | P1 | T-111 |
| G-02 | `person_id` tanpa FK lintas modul (referensi lunak); UI memakai pemilih kandidat (`GET /id_cards/candidates`). | Disengaja untuk isolasi modul | P2 | T-102, T-110 |
| G-03 | ~~Kedaluwarsa otomatis & verifikasi QR belum ada.~~ Sudah tersedia (`id_cards.expire_overdue`, `POST /id_cards/expire-overdue`, `GET /public/id-cards/verify/{token}`). | Selesai | P2 | WP-3.5 (scheduler) |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `id_cards` |
| Nama manifest | Kartu Identitas |
| Tier | Plugin |
| Kategori | Tata Kelola (`Governance`) |
| Crate | `mod-id-cards` |
| Prefix API | `/api/v1/id_cards`, `/api/v1/portal/id_cards` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/id_cards` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/governance/id-cards/CardDesigner.svelte`, `frontend/apps/web/src/lib/modules/governance/id-cards/CardPreviewPanel.svelte`, `frontend/apps/web/src/lib/modules/governance/id-cards/CardPrintSheet.svelte` |
| Jumlah endpoint / tabel | 19 / 3 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/id_cards` | `list` | staff | HrRead | CardListQuery | halaman `CardRow` | — | — |
| POST | `/id_cards` | `issue` | staff | HrWrite | IssueRequest | `CardRow` | gateway | — |
| POST | `/id_cards/bulk-issue` | `bulk_issue` | staff | HrWrite | BulkIssueRequest | daftar `CardRow` | domain + gateway | — |
| POST | `/id_cards/import-uids` | `import_uids` | staff | HrWrite | ImportUidsRequest | `Value` | domain + gateway | — |
| POST | `/id_cards/expire-overdue` | `expire_overdue` | staff | HrWrite | — | `Value` | domain + gateway | — |
| POST | `/id_cards/sheet-pdf` | `sheet_pdf` | staff | HrRead | SheetPdfRequest | Response | gateway | — |
| GET | `/id_cards/candidates` | `list_candidates` | staff | HrRead | CandidateQuery | daftar `CardCandidateDto` | — | — |
| GET | `/id_cards/assets` | `list_assets` | staff | HrRead | CardAssetQuery | daftar `CardAssetRow` | — | — |
| POST | `/id_cards/assets` | `upload_asset` | staff | HrWrite | UploadCardAssetRequest | `CardAssetRow` | domain + gateway | — |
| GET | `/id_cards/assets/{id}` | `get_asset` | staff | HrRead | path:Uuid | `CardAssetRow` | — | — |
| DELETE | `/id_cards/assets/{id}` | `delete_asset` | staff | HrWrite | path:Uuid | `Value` | domain + gateway | — |
| GET | `/id_cards/templates` | `list_templates` | staff | HrRead | KeysetQuery | halaman `Value` | — | — |
| POST | `/id_cards/templates` | `create_template` | staff | HrWrite | TemplateRequest | `Value` | domain + gateway | — |
| PATCH | `/id_cards/templates/{id}` | `update_template` | staff | HrWrite | TemplateUpdateRequest | `Value` | domain + gateway | — |
| DELETE | `/id_cards/templates/{id}` | `delete_template` | staff | HrWrite | path:Uuid | `Value` | domain + gateway | — |
| POST | `/id_cards/templates/{id}/duplicate` | `duplicate_template` | staff | HrWrite | path:Uuid | `Value` | domain + gateway | — |
| GET | `/id_cards/print-data` | `print_data` | staff | HrRead | PrintDataQuery | daftar `PrintCard` | — | — |
| POST | `/id_cards/{id}/revoke` | `revoke` | staff | HrWrite | path:Uuid, bytes:Bytes | `Value` | domain + gateway | — |
| GET | `/portal/id_cards` | `portal_cards` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | halaman `Value` | — | — |

### A.3 DTO request

**`CardListQuery`** — dipakai `GET /id_cards`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |
| `q` | `Option<String>` | tidak | Part of the holder's name or the card UID. |
| `status` | `Option<String>` | tidak | — |

**`IssueRequest`** — dipakai `POST /id_cards`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `template_id` | `Option<Uuid>` | tidak | — |
| `person_id` | `Uuid` | ya | — |
| `holder_name` | `String` | ya | — |
| `card_uid` | `Option<String>` | tidak | — |
| `valid_until` | `Option<String>` | tidak | Card validity period; empty means no limit. |

**`BulkIssueRequest`** — dipakai `POST /id_cards/bulk-issue`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `template_id` | `Option<Uuid>` | tidak | — |
| `person_ids` | `Vec<Uuid>` | ya | — |
| `valid_until` | `Option<String>` | tidak | — |

**`ImportUidsRequest`** — dipakai `POST /id_cards/import-uids`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `items` | `Vec<ImportUidItem>` | ya | — |

**`SheetPdfRequest`** — dipakai `POST /id_cards/sheet-pdf`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `card_ids` | `Vec<Uuid>` | ya | — |
| `sheet_width_mm` | `Option<f64>` | tidak | — |
| `sheet_height_mm` | `Option<f64>` | tidak | — |
| `margin_mm` | `Option<f64>` | tidak | — |
| `card_width_mm` | `Option<f64>` | tidak | — |
| `card_height_mm` | `Option<f64>` | tidak | — |
| `gap_mm` | `Option<f64>` | tidak | — |
| `cut_marks` | `Option<bool>` | tidak | — |
| `include_back` | `Option<bool>` | tidak | — |
| `accent_hex` | `Option<String>` | tidak | — |

**`CandidateQuery`** — dipakai `GET /id_cards/candidates`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `role` | `Option<String>` | tidak | — |
| `unit` | `Option<String>` | tidak | — |
| `q` | `Option<String>` | tidak | — |
| `include_inactive` | `Option<bool>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CardAssetQuery`** — dipakai `GET /id_cards/assets`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `kind` | `Option<String>` | tidak | — |

**`UploadCardAssetRequest`** — dipakai `POST /id_cards/assets`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `kind` | `String` | ya | — |
| `name` | `String` | ya | — |
| `mime_type` | `String` | ya | — |
| `data_base64` | `String` | ya | — |

**`KeysetQuery`** — dipakai `GET /id_cards/templates`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`TemplateRequest`** — dipakai `POST /id_cards/templates`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `size_code` | `Option<String>` | tidak | — |
| `category` | `Option<String>` | tidak | — |
| `description` | `Option<String>` | tidak | — |
| `width_mm` | `Option<f64>` | tidak | — |
| `height_mm` | `Option<f64>` | tidak | — |
| `is_default` | `Option<bool>` | tidak | — |
| `is_favorite` | `Option<bool>` | tidak | — |
| `access_role` | `Option<String>` | tidak | — |
| `show_photo_on_verify` | `Option<bool>` | tidak | — |
| `front_json` | `Option<Value>` | tidak | — |
| `back_json` | `Option<Value>` | tidak | — |

**`TemplateUpdateRequest`** — dipakai `PATCH /id_cards/templates/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `Option<String>` | tidak | — |
| `size_code` | `Option<String>` | tidak | — |
| `category` | `Option<String>` | tidak | — |
| `description` | `Option<String>` | tidak | — |
| `width_mm` | `Option<f64>` | tidak | — |
| `height_mm` | `Option<f64>` | tidak | — |
| `is_default` | `Option<bool>` | tidak | — |
| `is_favorite` | `Option<bool>` | tidak | — |
| `access_role` | `Option<String>` | tidak | — |
| `show_photo_on_verify` | `Option<bool>` | tidak | — |
| `front_json` | `Option<Value>` | tidak | — |
| `back_json` | `Option<Value>` | tidak | — |

**`PrintDataQuery`** — dipakai `GET /id_cards/print-data`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `ids` | `String` | ya | Comma-separated card ids; at most [`MAX_PRINT_CARDS`]. |

### A.4 DTO response

- **`CardRow`**: `id`, `holder_name`, `card_uid`?, `qr_payload`, `qr_token`, `public_token`?, `card_version`, `valid_until`?, `status`, `issued_at`, `template_id`?
- **`CardCandidateDto`**: `person_id`, `full_name`, `role`, `number`?, `unit`?, `status`, `joined_at`, `photo_url`?
- **`CardAssetRow`**: `id`, `kind`, `name`, `mime_type`, `size_bytes`, `sha256_hex`, `storage_ref`?, `data_url`, `created_at`
- **`PrintCard`**: `id`, `template_id`?, `holder_name`, `card_uid`?, `qr_payload`, `public_token`?, `verify_url`?, `card_version`, `valid_until`?, `status`, `role`, `number`?, `unit`?, `joined_at`?, `photo_url`?

### A.5 Tabel dan kolom

**`mod_id_card_assets`** — migrasi `20261221000120_id_cards_builder.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `kind` | `VARCHAR(24)` | ya | — | `LOGO`, `BACKGROUND`, `SIGNATURE`, `STAMP`, `DECORATION` | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `mime_type` | `VARCHAR(64)` | ya | — | `image/png`, `image/jpeg`, `image/webp`, `image/svg+xml` | — |
| `size_bytes` | `INTEGER` | ya | — | — | — |
| `sha256_hex` | `VARCHAR(64)` | ya | — | — | — |
| `data_base64` | `TEXT` | ya | — | — | — |
| `created_by` | `UUID` | tidak | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `storage_ref` | `VARCHAR(120)` | tidak | — | — | — |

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
| `category` | `VARCHAR(40)` | ya | 'GENERAL' | — | — |
| `description` | `VARCHAR(300)` | tidak | — | — | — |
| `width_mm` | `DOUBLE PRECISION` | tidak | — | — | — |
| `height_mm` | `DOUBLE PRECISION` | tidak | — | — | — |
| `is_default` | `BOOLEAN` | ya | FALSE | — | — |
| `is_favorite` | `BOOLEAN` | ya | FALSE | — | — |
| `access_role` | `VARCHAR(40)` | tidak | — | — | — |
| `show_photo_on_verify` | `BOOLEAN` | ya | TRUE | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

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
| `public_token` | `VARCHAR(64)` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, card_uid)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_id_card_assets.created_by` | `core_users` | `core` | tidak |
| `mod_id_cards.template_id` | `mod_id_card_templates` | `id_cards` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ASSET_INVALID` | — | Isi berkas base64 tidak valid. | POST /id_cards/assets |
| `ASSET_INVALID_KIND` | — | Jenis aset kartu tidak dikenali. | POST /id_cards/assets |
| `ASSET_NOT_FOUND` | — | Aset kartu tidak ditemukan. | DELETE /id_cards/assets/{id}; GET /id_cards/assets/{id} |
| `BULK_IDS_INVALID` | — | Pilih 1 sampai {MAX_PRINT_CARDS} anggota untuk penerbitan massal. | POST /id_cards/bulk-issue |
| `CARD_DESIGN_INVALID` | — | Desain kartu tidak dikenali. Simpan ulang dari desainer kartu. | PATCH /id_cards/templates/{id}; POST /id_cards/templates |
| `CARD_DESIGN_TOO_LARGE` | — | Desain kartu terlalu besar. Perkecil gambar latar atau logo. | PATCH /id_cards/templates/{id}; POST /id_cards/templates |
| `CARD_HOLDER_NOT_FOUND` | — | Ada anggota terpilih yang tidak terdaftar di ruang kerja ini. Muat ulang daftar anggota. | POST /id_cards/bulk-issue |
| `CARD_IDS_INVALID` | — | Pilih 1 sampai {MAX_PRINT_CARDS} kartu untuk dicetak. | GET /id_cards/print-data; POST /id_cards/sheet-pdf |
| `CARD_NOT_FOUND` | — | Tidak ada kartu yang ditemukan pada ruang kerja ini. | POST /id_cards/sheet-pdf; POST /id_cards/{id}/revoke |
| `CARD_SIZE_INVALID` | — | Ukuran kartu tidak dikenal. | PATCH /id_cards/templates/{id}; POST /id_cards/templates |
| `CARD_UID_USED` | — | UID kartu sudah dipakai. | POST /id_cards |
| `HOLDER_REQUIRED` | — | Nama pemegang wajib diisi. | POST /id_cards |
| `IMPORT_INVALID` | — | Kirim 1 sampai 500 baris nomor induk dan UID kartu. | POST /id_cards/import-uids |
| `INVALID_VALID_UNTIL` | — | Tanggal masa berlaku kartu tidak dikenali. | POST /id_cards; POST /id_cards/bulk-issue |
| `NAME_REQUIRED` | — | Nama aset wajib diisi (maksimal 160 karakter). | PATCH /id_cards/templates/{id}; POST /id_cards/assets; POST /id_cards/templates |
| `TEMPLATE_EXISTS` | — | Template dengan nama itu sudah ada. | PATCH /id_cards/templates/{id}; POST /id_cards/templates; POST /id_cards/templates/{id}/duplicate |
| `TEMPLATE_NOT_FOUND` | — | Template kartu tidak ditemukan. | DELETE /id_cards/templates/{id}; PATCH /id_cards/templates/{id}; POST /id_cards/templates/{id}/duplicate |

### A.8 Konfigurasi UI web generik

Judul: **Kartu Identitas** — layar `/id_cards/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `kartu` | Kartu terbit | `mod_id_cards` | ya |
| `desainer` | Desainer kartu | `mod_id_card_templates` | ya |
| `cetak-massal` | Cetak massal | `mod_id_cards` | ya |

<!-- AUTO:END -->
