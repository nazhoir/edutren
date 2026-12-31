# Surat & Perizinan — `letters`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `letters` |
| Nama tampil | Surat & Perizinan |
| Tier / kategori | Plugin / Tata Kelola |
| Prefix API | `/api/v1/letters` |
| Crate | `mod-letters` |
| Rute web | `/modules/letters` (surat), `/modules/letters/{id}` (target), `/modules/letters/templates` (target) |
| Menu | Plugin › Tata Kelola › Surat & Perizinan |
| Prasyarat (informasi) | `sign` |
| Dipakai oleh | `employees` (SK lewat `issue_letter_kind`; `mod_employees.sk_letter_id`) |
| Status implementasi | Backend: buat surat bernomor otomatis, tanda tangani (membuat dokumen `sign`). UI web: generik (buat + Tanda Tangani). Mobile: — |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Membuat surat resmi bernomor (SK, surat keterangan, undangan, surat tugas) dan
perizinan (izin keluar, izin kegiatan) dari templat, lalu menandatanganinya secara elektronik.

**Termasuk.** Templat surat dengan variabel, penomoran otomatis per jenis, draf → tanda tangan,
pencabutan, arsip surat masuk/keluar, permohonan izin (target).

**Tidak termasuk.** Segel PDF dan verifikasi publik (`sign`), alur persetujuan (`approvals`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Surat bernomor | Judul + isi; nomor unik per ruang kerja dari mesin nomor urut. | Ada | FR-GOV-03 |
| F-02 | Tanda tangan elektronik | Membuat dokumen bersegel di `sign` dan menautkan `sign_document_id`; sekali saja. | Ada | FR-GOV-02 |
| F-03 | Terbit dari modul lain | `issue_letter_kind` dipakai `employees` untuk SK. | Ada | BR-HR-02 |
| F-04 | Templat surat | Jenis surat, kop, variabel (`{nama_penerima}`, `{nomor_surat}`, dll.), pola nomor per jenis, favorit/default. | Ada | — |
| F-05 | Persetujuan sebelum tanda tangan | Kategori approval per jenis surat. | Ada (`ApprovalPort` mengirim permintaan `LETTER_APPROVAL` saat status beralih ke `PENDING` dan menyimpan `approval_request_id`) | catatan WP-2.1 |
| F-06 | Surat masuk/keluar | Register surat masuk (pengirim, perihal, disposisi). | Ada (API & DB; UI register lanjutan) | — |
| F-07 | Perizinan | Permohonan izin (keluar asrama, kegiatan) → persetujuan → surat izin. | Belum (izin asrama ada di `boarding`) | — |
| F-08 | Detail & cetak | Pratinjau surat berkop per halaman; teks atas, teks bawah, dan nomor halaman ada di setiap lembar, dan boleh memuat isian seperti `{nomor_surat}`; ekspor PDF multi-halaman & DOCX, unduh PDF bersegel. | Ada | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Surat | `mod_letters` | unik `(scope_id, letter_number)` | draf (tanpa `sign_document_id`) → ditandatangani |

Relasi: `sign_document_id` → `mod_sign_documents` (lintas modul `sign`); `created_by` → `core_users`;
masuk `mod_employees.sk_letter_id`.

```mermaid
erDiagram
    mod_letters |o--o| mod_sign_documents : sign_document_id
    mod_letters ||--o| mod_employees : SK
```

### 4.4 Builder Surat: Kop, Aset, Profil Penandatangan, dan Revisi (migrasi 20261221000118)

| Entitas | Tabel | Siklus/opsi | Rujukan |
|---|---|---|---|
| Kop surat | `ltr_letterheads` | `mode`: `MANUAL`, `IMAGE`; `config_json`; `is_default` | `core_users` |
| Aset surat | `ltr_assets` | `kind`: `LETTERHEAD`, `LOGO`, `SIGNATURE`, `STAMP`, `QR_LOGO`, `BODY_IMAGE`; PNG/JPG/WebP/SVG aman | `core_users` |
| Profil penandatangan | `ltr_signer_profiles` | `opening_phrase`, `role_title`, `full_name`, `identity_label`, `identity_number`, `rank_title`, aset TTD & stempel | `ltr_assets`, `core_users` |
| Riwayat versi surat | `ltr_letter_revisions` | Snapshot `version_no` unik per surat; pulihkan hanya untuk status `DRAFT` | `mod_letters`, `core_users` |

Perluasan `mod_letters`: `DRAFT`, `PENDING`, `FINAL`, `APPROVED`, `SIGNED`, `PUBLISHED`, `REVOKED`, `CANCELLED`, plus `verification_token` (token verifikasi publik tak tertebak), `number_manual`, `design_json`, `signers_json`, `qr_config_json`, `header_text`, `footer_text`, `revised_from_id`, dan `cancellation_reason`. Perluasan `ltr_templates`: kategori bertambah `PERMOHONAN` & `BERITA_ACARA` serta metadata favorit/default/akses/desain lengkap.

### 4.3 Register & templat surat (migrasi 20261210000034)

| Entitas | Tabel | Siklus/opsi | Rujukan |
|---|---|---|---|
| Templat surat | `ltr_templates` | `category` 10 nilai (KETERANGAN … EDARAN); `requestable`, `requires_approval`; ACTIVE/INACTIVE | — |
| Surat masuk | `ltr_incoming` | `NEW → DISPOSED → DONE → ARCHIVED`; `nature`: BIASA, PENTING, SEGERA, RAHASIA | — |
| Disposisi | `ltr_dispositions` | `SENT → READ → DONE`; 5 instruksi | `ltr_incoming`, `mod_employees` |
| Permohonan surat | `ltr_requests` | `SUBMITTED → PROCESSING → APPROVED → SIGNED → DONE` (`REJECTED`); `requester_kind`: SISWA, WALI, GURU, PEGAWAI | `ltr_templates`, `core_users`, `mod_students`, `mod_letters` |

Templat, register, dan disposisi ditulis lewat `/api/v1/rows/letters/<tabel>`; permohonan surat dibaca
lewat `GET /portal/letters/requests` (identitas dari token).

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/letters` | list | `HrRead` | Sebagian |
| H-02 | `/modules/letters/{id}` | detail (pratinjau berkop, ekspor PDF/DOCX, status tanda tangan, tautan verifikasi, revisi/duplikasi) | `HrRead` | Ada |
| H-03 | `/modules/letters/editor` | studio surat 3-panel: kop, templat, format teks, variabel, multi-penandatangan, stempel, QR, riwayat, ekspor PDF/DOCX | `LetterProcess` atau `HrWrite` | Ada |
| H-04 | `/modules/letters/templates` | daftar templat: nama, kategori, izin pengajuan, dan status. Isi, kop, penandatangan, dan QR hanya diubah di Studio Surat (`/modules/letters/editor?template={id}`) | `LetterProcess` atau `HrWrite` | Ada |

**H-04:** `PATCH /letters/templates/{id}` membiarkan kolom yang tidak dikirim; `letterhead_id: null` melepas kop dari templat.

**H-01:** cari nomor/judul; filter jenis, status (draf/ditandatangani/dicabut), tanggal; kolom Nomor,
Judul, Jenis, Status tanda tangan (teks), Dibuat oleh, Tanggal; aksi **Tanda tangani** (draf), **Unduh PDF**,
**Lihat**. Kondisi kode: kolom nomor, judul, ID dokumen tanda tangan; aksi Tanda Tangani.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Buat surat | `POST /letters` | Templat/jenis (target), Judul (`title`; ya), Isi (`body`, editor teks kaya; ya) | `LETTER_INCOMPLETE` | Ada |
| FM-02 Templat | `POST /letters/templates` | Kategori (12 nilai), nama, deskripsi, kop, isi dengan variabel, penandatangan, QR, akses peran, favorit/default | `INVALID_CATEGORY`, `CONFIG_TOO_LARGE`, `LETTER_TEMPLATE_INCOMPLETE` (nama dan isi wajib) | Ada |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Konfirmasi | Endpoint | Status |
|---|---|---|---|---|---|
| A-01 | Lihat surat | `HrRead` | — | `GET /letters` | Ada (tanpa izin baca khusus) |
| A-02 | Buat surat (juga `template_id`, `recipient`, `classification_code`, `letter_date`) | `HrWrite` atau `LetterProcess` | — | `POST /letters` | Ada |
| A-03 | Tanda tangani | `Approve` | ya: "Tanda tangani surat <nomor>? Isi tidak dapat diubah lagi." | `POST /letters/{id}/sign` | Ada |
| A-06 | Ajukan TTD (segel surat lalu kirim ke penanda tangan berurutan; status `PENDING`) | `LetterProcess`, `HrWrite`, atau `Approve` | — | `POST /letters/{id}/request-signing` | Ada |
| A-04 | Ubah draf (editor; hanya `DRAFT` tanpa tanda tangan) | `HrWrite` atau `LetterProcess` | — | `PATCH /letters/{id}` | Ada |
| A-05 | Buka satu surat (editor & panel cetak di detail surat) | `HrRead` atau `LetterProcess` | — | `GET /letters/{id}` | Ada |
| A-05 | Cabut surat | `Manage` | ya + alasan | lewat `POST /sign/{id}/revoke` (dokumen) | Sebagian |

### 7.1 Endpoint dari router gabungan

Endpoint berikut dipasang lewat `.merge(...)` di router modul dan baru terdata setelah inventaris mengikuti router gabungan (PR 63 modul). Ketentuannya sama dengan aksi di atas. Daftar templat dan daftar permohonan kini mewajibkan `LetterProcess`, `HrRead`, atau `SelfService`; pengguna tanpa `LetterProcess`/`HrRead` hanya melihat permohonan miliknya (diperbaiki di PR 63 modul; sebelumnya rute ini hanya butuh login).

| Aksi | Izin | Endpoint | Galat utama | Status |
|---|---|---|---|---|
| list templates | `HrRead` atau `LetterProcess` atau `SelfService` | `GET /letters/templates` | — | Ada (API) |
| list requests | `HrRead` atau `LetterProcess` atau `SelfService` | `GET /letters/requests` | — | Ada (API) |
| create request | `SelfService` | `POST /letters/requests` | — | Ada (API) |
| jawab ajuan | `HrWrite` atau `LetterProcess` | `POST /letters/requests/{id}/status` | `REPLY_REQUIRED`, `STATUS_FINAL` | Ada |
| surat yang dapat diajukan (portal) | identitas token | `GET /portal/letters/templates` | — | Ada |
| anak yang dapat diwakili (portal) | identitas token | `GET /portal/letters/students` | — | Ada |
| ajukan surat (portal) | identitas token | `POST /portal/letters/requests` | `STUDENT_REQUIRED`, `STUDENT_NOT_LINKED`, `LETTER_NOT_REQUESTABLE`, `DATE_IN_PAST` | Ada |
| list incoming | `HrRead` atau `LetterProcess` | `GET /letters/incoming` | — | Ada (API) |
| create incoming | `HrWrite` atau `LetterProcess` | `POST /letters/incoming` | — | Ada (API) |
| list dispositions | `HrRead` atau `LetterProcess` | `GET /letters/dispositions` | — | Ada (API) |
| create disposition | `Approve` atau `LetterProcess` | `POST /letters/dispositions` | — | Ada (API) |
| Perbarui status disposisi (`SENT → READ`, `SENT`/`READ → DONE`, beserta tanggapan); surat masuk menjadi `DONE` bila semua disposisinya selesai | `LetterProcess`, `Approve`, atau `HrWrite` | `POST /letters/dispositions/{id}/status` | `INVALID_STATUS`, `INVALID_TRANSITION`, `DISPOSITION_NOT_FOUND` | Ada |

### 7.2 Endpoint Studio Builder Surat, Ekspor, dan Riwayat

| Aksi | Izin | Endpoint | Galat utama | Status |
|---|---|---|---|---|
| Unduh PDF surat (multi-halaman, kop, penandatangan, QR) | `HrRead` atau `LetterProcess` | `GET /letters/{id}/pdf` | `LETTER_NOT_FOUND` | Ada |
| Unduh DOCX surat (OOXML) | `HrRead` atau `LetterProcess` | `GET /letters/{id}/docx` | `LETTER_NOT_FOUND` | Ada |
| Daftar riwayat versi | `HrRead` atau `LetterProcess` | `GET /letters/{id}/revisions` | — | Ada |
| Pulihkan versi draf | `HrWrite` atau `LetterProcess` | `POST /letters/{id}/revisions/{rev_id}/restore` | `LETTER_NOT_EDITABLE`, `REVISION_NOT_FOUND` | Ada |
| Transisi status siklus hidup | `Approve` (`APPROVED`/`PUBLISHED`/`REVOKED`) atau `LetterProcess`/`HrWrite` | `POST /letters/{id}/status` | `INVALID_TRANSITION`, `REASON_REQUIRED` | Ada |
| Buat revisi surat terkunci | `HrWrite` atau `LetterProcess` | `POST /letters/{id}/revise` | `LETTER_NUMBER_EXISTS` | Ada |
| Duplikasi surat | `HrWrite` atau `LetterProcess` | `POST /letters/{id}/duplicate` | `LETTER_NUMBER_EXISTS` | Ada |
| Hapus draf belum ditandatangani | `HrWrite` atau `LetterProcess` | `DELETE /letters/{id}` | `LETTER_NOT_DELETABLE` | Ada |
| Daftar kop surat | `HrRead` atau `LetterProcess` | `GET /letters/letterheads` | — | Ada |
| Buat kop surat | `HrWrite` atau `LetterProcess` | `POST /letters/letterheads` | `LETTERHEAD_EXISTS`, `ASSET_UNSAFE_SVG` | Ada |
| Ubah kop surat | `HrWrite` atau `LetterProcess` | `PATCH /letters/letterheads/{id}` | `LETTERHEAD_NOT_FOUND` | Ada |
| Hapus kop surat | `HrWrite` atau `LetterProcess` | `DELETE /letters/letterheads/{id}` | `LETTERHEAD_NOT_FOUND` | Ada |
| Daftar profil penandatangan | `HrRead` atau `LetterProcess` | `GET /letters/signer-profiles` | — | Ada |
| Buat profil penandatangan | `HrWrite` atau `LetterProcess` | `POST /letters/signer-profiles` | `SIGNER_EXISTS` | Ada |
| Ubah profil penandatangan | `HrWrite` atau `LetterProcess` | `PATCH /letters/signer-profiles/{id}` | `SIGNER_NOT_FOUND` | Ada |
| Hapus profil penandatangan | `HrWrite` atau `LetterProcess` | `DELETE /letters/signer-profiles/{id}` | `SIGNER_NOT_FOUND` | Ada |
| Daftar aset surat | `HrRead` atau `LetterProcess` | `GET /letters/assets` | — | Ada |
| Unggah aset surat (PNG/JPG/WebP/SVG aman) | `HrWrite` atau `LetterProcess` | `POST /letters/assets` | `ASSET_INVALID_MIME`, `ASSET_UNSAFE_SVG`, `ASSET_TOO_LARGE` | Ada |
| Ambil satu aset surat | `HrRead` atau `LetterProcess` | `GET /letters/assets/{id}` | `ASSET_NOT_FOUND` | Ada |
| Hapus aset surat | `HrWrite` atau `LetterProcess` | `DELETE /letters/assets/{id}` | `ASSET_NOT_FOUND` | Ada |
| Ubah templat surat | `HrWrite` atau `LetterProcess` | `PATCH /letters/templates/{id}` | `LETTER_TEMPLATE_NOT_FOUND` | Ada |
| Hapus templat surat | `HrWrite` atau `LetterProcess` | `DELETE /letters/templates/{id}` | `LETTER_TEMPLATE_NOT_FOUND` | Ada |
| Duplikasi templat surat | `HrWrite` atau `LetterProcess` | `POST /letters/templates/{id}/duplicate` | `TEMPLATE_EXISTS` | Ada |
| Buat surat massal (Mail Merge) | `HrWrite` atau `LetterProcess` | `POST /letters/bulk-generate` | `BULK_RECIPIENTS_INVALID` | Ada |
| Ekspor register surat keluar (CSV aman) | `HrRead` atau `LetterProcess` | `GET /letters/export` | — | Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Surat massal (mail merge) | Satu templat × daftar orang → banyak surat bernomor berurutan. | Ada (`POST /letters/bulk-generate`) |
| B-02 | Tanda tangan massal | Surat draf terpilih; satu dokumen `sign` per surat. | Belum |
| B-03 | Ekspor register | Register surat keluar per periode (CSV aman formula injection). | Ada (`GET /letters/export`) |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Surat | Ada | Ada | Belum | draf Belum; setelah ditandatangani **Tidak boleh** | hapus hanya draf (Belum); bertanda tangan: cabut |

## 10. Alur Status

`DRAF` (belum `sign_document_id`) → `DITANDATANGANI` (`POST /letters/{id}/sign`) → `DICABUT` (dokumen sign
dicabut). Target: `DRAF → MENUNGGU_PERSETUJUAN → DISETUJUI → DITANDATANGANI`.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Judul dan isi wajib. | `LETTER_INCOMPLETE` | Ada |
| R-02 | Nomor unik otomatis. | UNIQUE + mesin nomor urut | Ada |
| R-03 | Surat hanya ditandatangani sekali. | `LETTER_ALREADY_SIGNED`; `LETTER_NOT_FOUND` | Ada |
| R-04 | Surat bertanda tangan tidak diubah. | tidak ada endpoint ubah | Ada |

## 12. Hak Akses

Lihat `HrRead` (target; kode hanya login). Buat `HrWrite`. Tanda tangan `Approve` (PRINCIPAL/HEAD/KEPALA, ADMIN).

## 13. Integrasi, Audit, dan Notifikasi

`sign` (`issue_document`), `employees` (SK), `approvals` (target event). Audit gateway + audit `SIGN` di `sign`.
Notifikasi (target): penanda tangan — surat menunggu; pembuat — surat ditandatangani.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | ~~Templat, variabel, pola nomor per jenis belum ada.~~ Sudah tersedia (`ltr_templates`, `ltr_letterheads`, substitusi variabel, pola nomor per jenis, dan Studio Surat). | Selesai | P1 | — |
| G-02 | ~~Persetujuan sebelum tanda tangan belum mengirim event otomatis ke `approvals`.~~ Sudah terhubung lewat `ApprovalPort` (`LETTER_APPROVAL`). | Selesai | P2 | catatan WP-2.1 |
| G-03 | ~~Perizinan & surat masuk belum ada.~~ Sudah tersedia (`ltr_requests`, `ltr_incoming`, `ltr_dispositions`). | Selesai | P2 | — |
| G-04 | Daftar/detail surat memakai guard `LetterProcess`/`HrRead`/`SelfService`; editor rich-text Tiptap belum terpasang. | Pengeditan isi masih berbasis HTML/toolbar ringan. | P2 | T-110, §10 standar |
| G-05 | ~~Siswa dan wali tidak dapat mengajukan surat.~~ Sudah lewat portal; petugas menjawab dan pemohon diberi tahu. | Selesai | P1 | K-80 |
| G-06 | `access_role` templat dan `request_number` ajuan belum dipakai. | Semua templat yang ditandai dapat diajukan tampil untuk siswa dan wali. | P3 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `letters` |
| Nama manifest | Persuratan & Perizinan |
| Tier | Plugin |
| Kategori | Tata Kelola (`Governance`) |
| Crate | `mod-letters` |
| Prefix API | `/api/v1/letters`, `/api/v1/portal/letters` |
| Prasyarat (informasi, tidak ditegakkan) | `sign` |
| Peran terkait | — |
| UI web generik `/modules/letters` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/governance/letters/LetterEditor.svelte`, `frontend/apps/web/src/lib/modules/governance/letters/LetterPrintPanel.svelte`, `frontend/apps/web/src/routes/print-settings/+page.svelte` |
| Jumlah endpoint / tabel | 45 / 9 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/letters` | `list` | staff | HrRead + LetterProcess | KeysetQuery | halaman `LetterRow` | — | — |
| POST | `/letters` | `create` | staff | HrWrite atau LetterProcess | CreateRequest | `LetterRow` | domain + gateway | — |
| GET | `/letters/{id}` | `get_letter` | staff | HrRead + LetterProcess | path:Uuid | `LetterRow` | — | — |
| PATCH | `/letters/{id}` | `update_letter` | staff | HrWrite atau LetterProcess | UpdateRequest | `LetterRow` | gateway | — |
| POST | `/letters/{id}/request-signing` | `request_signing` | staff | Approve atau HrWrite atau LetterProcess | path:Uuid | `Value` | domain + gateway | — |
| POST | `/letters/{id}/sign` | `sign_letter` | staff | Approve | path:Uuid | `Value` | domain + gateway | — |
| POST | `/letters/bulk-generate` | `bulk_generate` | staff | HrWrite atau LetterProcess | BulkGenerateRequest | daftar `LetterRow` | domain + gateway | — |
| GET | `/letters/export` | `export_register_csv` | staff | HrRead + LetterProcess | — | Response | — | — |
| GET | `/letters/{id}/pdf` | `download_pdf` | staff | HrRead + LetterProcess | path:Uuid | Response | — | — |
| GET | `/letters/{id}/docx` | `download_docx` | staff | HrRead + LetterProcess | path:Uuid | Response | — | — |
| GET | `/letters/{id}/revisions` | `list_revisions` | staff | HrRead + LetterProcess | path:Uuid | daftar `RevisionRow` | — | — |
| POST | `/letters/{id}/revisions/{rev_id}/restore` | `restore_revision` | staff | HrWrite atau LetterProcess | — | `LetterRow` | domain + gateway | — |
| POST | `/letters/{id}/status` | `transition_status` | staff | Approve atau HrWrite atau LetterProcess atau SelfService | StatusTransitionRequest | `LetterRow` | domain + gateway | — |
| POST | `/letters/{id}/revise` | `revise_letter` | staff | HrWrite atau LetterProcess | ReviseRequest | `LetterRow` | domain + gateway | — |
| POST | `/letters/{id}/duplicate` | `duplicate_letter` | staff | HrWrite atau LetterProcess | path:Uuid | `LetterRow` | domain + gateway | — |
| DELETE | `/letters/{id}` | `delete_draft` | staff | HrWrite atau LetterProcess | path:Uuid | `Value` | domain + gateway | — |
| GET | `/letters/letterheads` | `list_letterheads` | staff | HrRead atau LetterProcess | — | daftar `LetterheadRow` | — | — |
| POST | `/letters/letterheads` | `create_letterhead` | staff | HrWrite atau LetterProcess | LetterheadRequest | `LetterheadRow` | domain + gateway | — |
| PATCH | `/letters/letterheads/{id}` | `update_letterhead` | staff | HrWrite atau LetterProcess | LetterheadUpdateRequest | `LetterheadRow` | domain + gateway | — |
| DELETE | `/letters/letterheads/{id}` | `delete_letterhead` | staff | HrWrite atau LetterProcess | path:Uuid | `Value` | domain + gateway | — |
| GET | `/letters/signer-profiles` | `list_signer_profiles` | staff | HrRead atau LetterProcess | — | daftar `SignerProfileRow` | — | — |
| POST | `/letters/signer-profiles` | `create_signer_profile` | staff | HrWrite atau LetterProcess | SignerProfileRequest | `SignerProfileRow` | domain + gateway | — |
| PATCH | `/letters/signer-profiles/{id}` | `update_signer_profile` | staff | HrWrite atau LetterProcess | SignerProfileRequest | `SignerProfileRow` | domain + gateway | — |
| DELETE | `/letters/signer-profiles/{id}` | `delete_signer_profile` | staff | HrWrite atau LetterProcess | path:Uuid | `Value` | domain + gateway | — |
| GET | `/letters/assets` | `list_assets` | staff | HrRead atau LetterProcess | AssetListQuery | daftar `AssetMetaRow` | — | — |
| POST | `/letters/assets` | `upload_asset` | staff | HrWrite atau LetterProcess | UploadAssetRequest | `AssetMetaRow` | domain + gateway | — |
| GET | `/letters/assets/{id}` | `get_asset` | staff | HrRead atau LetterProcess | path:Uuid | `AssetMetaRow` | — | — |
| DELETE | `/letters/assets/{id}` | `delete_asset` | staff | HrWrite atau LetterProcess | path:Uuid | `Value` | domain + gateway | — |
| PATCH | `/letters/templates/{id}` | `update_template` | staff | HrWrite atau LetterProcess | TemplateUpdateRequest | `Value` | domain + gateway | — |
| DELETE | `/letters/templates/{id}` | `delete_template` | staff | HrWrite atau LetterProcess | path:Uuid | `Value` | domain + gateway | — |
| POST | `/letters/templates/{id}/duplicate` | `duplicate_template` | staff | HrWrite atau LetterProcess | path:Uuid | `Value` | domain + gateway | — |
| GET | `/letters/templates` | `list_templates` | staff | HrRead atau LetterProcess atau SelfService | — | daftar `TemplateRow` | — | — |
| POST | `/letters/templates` | `create_template` | staff | HrWrite atau LetterProcess | CreateTemplateRequest | `TemplateRow` | domain + gateway | — |
| GET | `/letters/requests` | `list_requests` | staff | HrRead atau LetterProcess atau SelfService | KeysetQuery | halaman `RequestRow` | — | — |
| POST | `/letters/requests` | `create_request` | staff | HrWrite atau LetterProcess atau SelfService | CreateLetterRequest | `RequestRow` | gateway | — |
| GET | `/letters/incoming` | `list_incoming` | staff | HrRead atau LetterProcess | KeysetQuery | halaman `IncomingRow` | — | — |
| POST | `/letters/incoming` | `create_incoming` | staff | HrWrite atau LetterProcess | CreateIncomingRequest | `IncomingRow` | domain + gateway | — |
| GET | `/letters/dispositions` | `list_dispositions` | staff | HrRead atau LetterProcess | KeysetQuery | halaman `DispositionRow` | — | — |
| POST | `/letters/dispositions` | `create_disposition` | staff | Approve atau LetterProcess | CreateDispositionRequest | `DispositionRow` | gateway | — |
| POST | `/letters/dispositions/{id}/status` | `transition_disposition_status` | staff | Approve atau HrWrite atau LetterProcess | DispositionStatusRequest | `DispositionRow` | domain + gateway | — |
| POST | `/letters/requests/{id}/status` | `answer_request` | staff | HrWrite atau LetterProcess | AnswerRequest | `Value` | gateway | — |
| GET | `/portal/letters/requests` | `portal_requests` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | Response | — | — |
| POST | `/portal/letters/requests` | `request_mine` | portal | PortalSelf | MyLetterRequest | `Value` | gateway | — |
| GET | `/portal/letters/templates` | `requestable_templates` | portal | PortalSelf | — | daftar `RequestableTemplate` | — | — |
| GET | `/portal/letters/students` | `students_to_ask_for` | portal | PortalSelf | — | daftar `ChildChoice` | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /letters`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateRequest`** — dipakai `POST /letters`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `body` | `String` | ya | — |
| `kind` | `Option<String>` | tidak | Letter kind (e.g. `UNDANGAN`, `SK`); selects the `(LETTER, kind)` numbering format (K-51). |
| `template_id` | `Option<Uuid>` | tidak | Template the letter was written from (letter editor); must belong to the workspace. |
| `letter_number` | `Option<String>` | tidak | Optional manual letter number override (checked unique in the workspace). |
| `unit_code` | `Option<String>` | tidak | Optional unit code passed into `{kode_unit}` / `{KODE_UNIT}` pattern token. |
| `recipient` | `Option<String>` | tidak | — |
| `recipient_role` | `Option<String>` | tidak | — |
| `recipient_address` | `Option<String>` | tidak | — |
| `attachment` | `Option<String>` | tidak | — |
| `classification_code` | `Option<String>` | tidak | — |
| `letter_date` | `Option<NaiveDate>` | tidak | — |
| `letterhead_id` | `Option<Uuid>` | tidak | — |
| `design_json` | `Option<Value>` | tidak | — |
| `signers_json` | `Option<Value>` | tidak | — |
| `qr_config_json` | `Option<Value>` | tidak | — |
| `header_text` | `Option<String>` | tidak | — |
| `footer_text` | `Option<String>` | tidak | — |

**`UpdateRequest`** — dipakai `PATCH /letters/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `Option<String>` | tidak | — |
| `body` | `Option<String>` | tidak | — |
| `recipient` | `Option<String>` | tidak | — |
| `recipient_role` | `Option<String>` | tidak | — |
| `recipient_address` | `Option<String>` | tidak | — |
| `attachment` | `Option<String>` | tidak | — |
| `classification_code` | `Option<String>` | tidak | — |
| `letter_date` | `Option<NaiveDate>` | tidak | — |
| `letterhead_id` | `Option<Option<Uuid>>` | tidak | — |
| `design_json` | `Option<Value>` | tidak | — |
| `signers_json` | `Option<Value>` | tidak | — |
| `qr_config_json` | `Option<Value>` | tidak | — |
| `header_text` | `Option<String>` | tidak | — |
| `footer_text` | `Option<String>` | tidak | — |
| `save_revision` | `Option<bool>` | tidak | Set to `false` for silent autosave so version history stays clean. |
| `change_note` | `Option<String>` | tidak | — |

**`BulkGenerateRequest`** — dipakai `POST /letters/bulk-generate`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `template_id` | `Uuid` | ya | — |
| `unit_code` | `Option<String>` | tidak | — |
| `letter_date` | `Option<chrono::NaiveDate>` | tidak | — |
| `recipients` | `Vec<BulkRecipientItem>` | ya | — |

**`StatusTransitionRequest`** — dipakai `POST /letters/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |
| `reason` | `Option<String>` | tidak | — |

**`ReviseRequest`** — dipakai `POST /letters/{id}/revise`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `letter_number` | `Option<String>` | tidak | — |
| `change_note` | `Option<String>` | tidak | — |

**`LetterheadRequest`** — dipakai `POST /letters/letterheads`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `mode` | `Option<String>` | tidak | — |
| `config_json` | `Option<Value>` | tidak | — |
| `is_default` | `Option<bool>` | tidak | — |

**`LetterheadUpdateRequest`** — dipakai `PATCH /letters/letterheads/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `Option<String>` | tidak | — |
| `mode` | `Option<String>` | tidak | — |
| `config_json` | `Option<Value>` | tidak | — |
| `is_default` | `Option<bool>` | tidak | — |

**`SignerProfileRequest`** — dipakai `POST /letters/signer-profiles`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `label` | `String` | ya | — |
| `opening_phrase` | `Option<String>` | tidak | — |
| `role_title` | `String` | ya | — |
| `full_name` | `String` | ya | — |
| `identity_label` | `Option<String>` | tidak | — |
| `identity_number` | `Option<String>` | tidak | — |
| `rank_title` | `Option<String>` | tidak | — |
| `signature_asset_id` | `Option<Uuid>` | tidak | — |
| `stamp_asset_id` | `Option<Uuid>` | tidak | — |
| `extra_info` | `Option<String>` | tidak | — |
| `is_default` | `Option<bool>` | tidak | — |

**`AssetListQuery`** — dipakai `GET /letters/assets`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `kind` | `Option<String>` | tidak | — |

**`UploadAssetRequest`** — dipakai `POST /letters/assets`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `kind` | `String` | ya | — |
| `name` | `String` | ya | — |
| `mime_type` | `String` | ya | — |
| `data_base64` | `String` | ya | Raw base64 or `data:<mime>;base64,<payload>`. |

**`TemplateUpdateRequest`** — dipakai `PATCH /letters/templates/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `Option<String>` | tidak | — |
| `category` | `Option<String>` | tidak | — |
| `description` | `Option<String>` | tidak | — |
| `classification_code` | `Option<String>` | tidak | — |
| `body` | `Option<String>` | tidak | — |
| `signer_role` | `Option<String>` | tidak | — |
| `requestable` | `Option<bool>` | tidak | — |
| `requires_approval` | `Option<bool>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `is_favorite` | `Option<bool>` | tidak | — |
| `is_default` | `Option<bool>` | tidak | — |
| `access_role` | `Option<String>` | tidak | — |
| `letterhead_id` | `Option<Option<Uuid>>` | tidak | — |
| `number_kind` | `Option<String>` | tidak | — |
| `design_json` | `Option<Value>` | tidak | — |
| `signers_json` | `Option<Value>` | tidak | — |
| `qr_config_json` | `Option<Value>` | tidak | — |
| `header_text` | `Option<String>` | tidak | — |
| `footer_text` | `Option<String>` | tidak | — |

**`CreateTemplateRequest`** — dipakai `POST /letters/templates`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `category` | `String` | ya | — |
| `description` | `Option<String>` | tidak | — |
| `classification_code` | `String` | ya | — |
| `body` | `String` | ya | — |
| `signer_role` | `String` | ya | — |
| `requestable` | `Option<bool>` | tidak | — |
| `requires_approval` | `Option<bool>` | tidak | — |
| `is_favorite` | `Option<bool>` | tidak | — |
| `is_default` | `Option<bool>` | tidak | — |
| `access_role` | `Option<String>` | tidak | — |
| `letterhead_id` | `Option<Uuid>` | tidak | — |
| `number_kind` | `Option<String>` | tidak | — |
| `design_json` | `Option<serde_json::Value>` | tidak | — |
| `signers_json` | `Option<serde_json::Value>` | tidak | — |
| `qr_config_json` | `Option<serde_json::Value>` | tidak | — |
| `header_text` | `Option<String>` | tidak | — |
| `footer_text` | `Option<String>` | tidak | — |

**`CreateLetterRequest`** — dipakai `POST /letters/requests`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `template_id` | `Uuid` | ya | — |
| `requester_kind` | `String` | ya | — |
| `requester_user_id` | `Option<Uuid>` | tidak | — |
| `requester_name` | `Option<String>` | tidak | — |
| `student_id` | `Option<Uuid>` | tidak | — |
| `purpose` | `String` | ya | — |
| `needed_by` | `Option<NaiveDate>` | tidak | — |
| `note` | `Option<String>` | tidak | — |

**`CreateIncomingRequest`** — dipakai `POST /letters/incoming`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `agenda_number` | `Option<String>` | tidak | — |
| `received_on` | `NaiveDate` | ya | — |
| `letter_number` | `String` | ya | — |
| `letter_date` | `Option<NaiveDate>` | tidak | — |
| `sender` | `String` | ya | — |
| `subject` | `String` | ya | — |
| `nature` | `Option<String>` | tidak | — |
| `attachment_key` | `Option<String>` | tidak | — |
| `needs_disposition` | `Option<bool>` | tidak | — |
| `disposition` | `Option<InlineDispositionInput>` | tidak | — |

**`CreateDispositionRequest`** — dipakai `POST /letters/dispositions`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `incoming_id` | `Uuid` | ya | — |
| `to_employee_id` | `Uuid` | ya | — |
| `instruction` | `String` | ya | — |
| `note` | `Option<String>` | tidak | — |
| `due_on` | `Option<NaiveDate>` | tidak | — |

**`DispositionStatusRequest`** — dipakai `POST /letters/dispositions/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |
| `response` | `Option<String>` | tidak | — |

**`AnswerRequest`** — dipakai `POST /letters/requests/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | `PROCESSING`, `DONE`, or `REJECTED`. |
| `reply` | `Option<String>` | tidak | What the requester reads: where to pick the letter up, or why it is refused. |

**`MyLetterRequest`** — dipakai `POST /portal/letters/requests`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `template_id` | `Uuid` | ya | — |
| `student_id` | `Option<Uuid>` | tidak | The child a guardian asks for; may be left out when there is only one. |
| `purpose` | `String` | ya | — |
| `needed_by` | `Option<NaiveDate>` | tidak | — |
| `note` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`LetterRow`**: `id`, `letter_number`, `title`, `body`, `sign_document_id`?, `created_at`, `status`, `template_id`?, `recipient`?, `recipient_role`?, `recipient_address`?, `attachment`?, `classification_code`?, `letter_date`?, `letterhead_id`?, `design_json`, `signers_json`, `qr_config_json`, `header_text`?, `footer_text`?, `number_manual`, `verification_token`?, `version_no`, `revised_from_id`?, `published_at`?, `cancelled_at`?, `cancellation_reason`?, `updated_at`, `signers_status`?
- **`RevisionRow`**: `id`, `letter_id`, `version_no`, `status`, `title`, `body`, `design_json`, `signers_json`, `qr_config_json`, `change_note`?, `created_by`?, `created_at`
- **`LetterheadRow`**: `id`, `name`, `mode`, `config_json`, `is_default`, `created_at`, `updated_at`
- **`SignerProfileRow`**: `id`, `label`, `opening_phrase`?, `role_title`, `full_name`, `identity_label`?, `identity_number`?, `rank_title`?, `signature_asset_id`?, `stamp_asset_id`?, `extra_info`?, `is_default`, `created_at`, `updated_at`
- **`AssetMetaRow`**: `id`, `kind`, `name`, `mime_type`, `size_bytes`, `sha256_hex`, `storage_ref`?, `data_url`, `created_at`
- **`TemplateRow`**: `id`, `name`, `category`, `description`?, `classification_code`, `body`, `signer_role`, `requestable`, `requires_approval`, `status`, `is_favorite`, `is_default`, `access_role`?, `letterhead_id`?, `number_kind`?, `design_json`, `signers_json`, `qr_config_json`, `header_text`?, `footer_text`?
- **`RequestRow`**: `id`, `request_number`?, `template_id`, `requester_kind`, `requester_user_id`?, `requester_name`, `purpose`, `needed_by`?, `status`, `created_at`, `student_id`?, `note`?, `reply`?
- **`IncomingRow`**: `id`, `agenda_number`?, `received_on`, `letter_number`, `letter_date`?, `sender`, `subject`, `nature`, `attachment_key`?, `status`
- **`DispositionRow`**: `id`, `incoming_id`, `to_employee_id`, `instruction`, `note`?, `due_on`?, `status`, `response`?
- **`RequestableTemplate`**: `id`, `name`, `category`, `description`?
- **`ChildChoice`**: `id`, `label`

### A.5 Tabel dan kolom

**`ltr_assets`** — migrasi `20261221000118_letters_builder.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `kind` | `VARCHAR(24)` | ya | — | `LETTERHEAD`, `LOGO`, `SIGNATURE`, `STAMP`, `QR_LOGO`, `BODY_IMAGE` | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `mime_type` | `VARCHAR(64)` | ya | — | `image/png`, `image/jpeg`, `image/webp`, `image/svg+xml` | — |
| `size_bytes` | `INTEGER` | ya | — | — | — |
| `sha256_hex` | `VARCHAR(64)` | ya | — | — | — |
| `data_base64` | `TEXT` | ya | — | — | — |
| `created_by` | `UUID` | tidak | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `storage_ref` | `VARCHAR(120)` | tidak | — | — | — |

**`ltr_dispositions`** — migrasi `20261210000034_letters_workflows_sign.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `incoming_id` | `UUID` | ya | — | — | `ltr_incoming` |
| `to_employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `instruction` | `VARCHAR(24)` | ya | — | `TINDAK_LANJUTI`, `PELAJARI`, `HADIRI`, `ARSIPKAN`, `SIAPKAN_JAWABAN` | — |
| `note` | `TEXT` | tidak | — | — | — |
| `due_on` | `DATE` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'SENT' | `SENT`, `READ`, `DONE` | — |
| `response` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`ltr_incoming`** — migrasi `20261210000034_letters_workflows_sign.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `agenda_number` | `VARCHAR(50)` | tidak | — | — | — |
| `received_on` | `DATE` | ya | — | — | — |
| `letter_number` | `VARCHAR(100)` | ya | — | — | — |
| `letter_date` | `DATE` | tidak | — | — | — |
| `sender` | `VARCHAR(200)` | ya | — | — | — |
| `subject` | `VARCHAR(300)` | ya | — | — | — |
| `nature` | `VARCHAR(16)` | ya | 'BIASA' | `BIASA`, `PENTING`, `SEGERA`, `RAHASIA` | — |
| `attachment_key` | `TEXT` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'NEW' | `NEW`, `DISPOSED`, `DONE`, `ARCHIVED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`ltr_letter_revisions`** — migrasi `20261221000118_letters_builder.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `letter_id` | `UUID` | ya | — | — | `mod_letters` |
| `version_no` | `INTEGER` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | — | — | — |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `body` | `TEXT` | ya | — | — | — |
| `design_json` | `JSONB` | ya | '{}' | — | — |
| `signers_json` | `JSONB` | ya | '[]' | — | — |
| `qr_config_json` | `JSONB` | ya | '{}' | — | — |
| `change_note` | `VARCHAR(300)` | tidak | — | — | — |
| `created_by` | `UUID` | tidak | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (letter_id, version_no)`

**`ltr_letterheads`** — migrasi `20261221000118_letters_builder.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `mode` | `VARCHAR(16)` | ya | 'MANUAL' | `MANUAL`, `IMAGE` | — |
| `config_json` | `JSONB` | ya | '{}' | — | — |
| `is_default` | `BOOLEAN` | ya | FALSE | — | — |
| `created_by` | `UUID` | tidak | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, name)`

**`ltr_requests`** — migrasi `20261210000034_letters_workflows_sign.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `request_number` | `VARCHAR(50)` | tidak | — | — | — |
| `template_id` | `UUID` | ya | — | — | `ltr_templates` |
| `requester_kind` | `VARCHAR(16)` | ya | — | `SISWA`, `WALI`, `GURU`, `PEGAWAI` | — |
| `requester_name` | `VARCHAR(200)` | ya | — | — | — |
| `requester_user_id` | `UUID` | tidak | — | — | `core_users` |
| `student_id` | `UUID` | tidak | — | — | `mod_students` |
| `purpose` | `TEXT` | ya | — | — | — |
| `needed_by` | `DATE` | tidak | — | — | — |
| `letter_id` | `UUID` | tidak | — | — | `mod_letters` |
| `status` | `VARCHAR(20)` | ya | 'SUBMITTED' | `SUBMITTED`, `PROCESSING`, `APPROVED`, `SIGNED`, `DONE`, `REJECTED` | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `reply` | `TEXT` | tidak | — | — | — |

**`ltr_signer_profiles`** — migrasi `20261221000118_letters_builder.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `label` | `VARCHAR(160)` | ya | — | — | — |
| `opening_phrase` | `VARCHAR(120)` | tidak | — | — | — |
| `role_title` | `VARCHAR(160)` | ya | — | — | — |
| `full_name` | `VARCHAR(160)` | ya | — | — | — |
| `identity_label` | `VARCHAR(40)` | tidak | 'NIP' | — | — |
| `identity_number` | `VARCHAR(80)` | tidak | — | — | — |
| `rank_title` | `VARCHAR(120)` | tidak | — | — | — |
| `signature_asset_id` | `UUID` | tidak | — | — | `ltr_assets` |
| `stamp_asset_id` | `UUID` | tidak | — | — | `ltr_assets` |
| `extra_info` | `VARCHAR(240)` | tidak | — | — | — |
| `is_default` | `BOOLEAN` | ya | FALSE | — | — |
| `created_by` | `UUID` | tidak | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, label)`

**`ltr_templates`** — migrasi `20261210000034_letters_workflows_sign.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(160)` | ya | — | — | — |
| `category` | `VARCHAR(24)` | ya | — | `KETERANGAN`, `REKOMENDASI`, `TUGAS`, `UNDANGAN`, `KEPUTUSAN`, `PANGGILAN`, `PEMBERITAHUAN`, `IZIN`, `MUTASI`, `EDARAN`, `PERMOHONAN`, `BERITA_ACARA` | — |
| `classification_code` | `VARCHAR(20)` | ya | — | — | — |
| `body` | `TEXT` | ya | — | — | — |
| `signer_role` | `VARCHAR(100)` | ya | — | — | — |
| `requestable` | `BOOLEAN` | ya | FALSE | — | — |
| `requires_approval` | `BOOLEAN` | ya | TRUE | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `description` | `VARCHAR(300)` | tidak | — | — | — |
| `is_favorite` | `BOOLEAN` | ya | FALSE | — | — |
| `is_default` | `BOOLEAN` | ya | FALSE | — | — |
| `access_role` | `VARCHAR(40)` | tidak | — | — | — |
| `letterhead_id` | `UUID` | tidak | — | — | `ltr_letterheads` |
| `number_kind` | `VARCHAR(40)` | tidak | — | — | — |
| `design_json` | `JSONB` | ya | '{}' | — | — |
| `signers_json` | `JSONB` | ya | '[]' | — | — |
| `qr_config_json` | `JSONB` | ya | '{}' | — | — |
| `header_text` | `TEXT` | tidak | — | — | — |
| `footer_text` | `TEXT` | tidak | — | — | — |

**`mod_letters`** — migrasi `20261203000001_fase1_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `letter_number` | `VARCHAR(80)` | ya | — | — | — |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `body` | `TEXT` | ya | — | — | — |
| `sign_document_id` | `UUID` | tidak | — | — | `mod_sign_documents` |
| `created_by` | `UUID` | ya | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `PENDING`, `FINAL`, `APPROVED`, `SIGNED`, `PUBLISHED`, `REVOKED`, `CANCELLED` | — |
| `template_id` | `UUID` | tidak | — | — | `ltr_templates` |
| `recipient` | `VARCHAR(200)` | tidak | — | — | — |
| `classification_code` | `VARCHAR(20)` | tidak | — | — | — |
| `letter_date` | `DATE` | tidak | — | — | — |
| `letterhead_id` | `UUID` | tidak | — | — | `ltr_letterheads` |
| `attachment` | `VARCHAR(120)` | tidak | — | — | — |
| `recipient_role` | `VARCHAR(160)` | tidak | — | — | — |
| `recipient_address` | `TEXT` | tidak | — | — | — |
| `design_json` | `JSONB` | ya | '{}' | — | — |
| `signers_json` | `JSONB` | ya | '[]' | — | — |
| `qr_config_json` | `JSONB` | ya | '{}' | — | — |
| `header_text` | `TEXT` | tidak | — | — | — |
| `footer_text` | `TEXT` | tidak | — | — | — |
| `number_manual` | `BOOLEAN` | ya | FALSE | — | — |
| `verification_token` | `VARCHAR(64)` | tidak | — | — | — |
| `version_no` | `INTEGER` | ya | 1 | — | — |
| `revised_from_id` | `UUID` | tidak | — | — | `mod_letters` |
| `published_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `published_by` | `UUID` | tidak | — | — | `core_users` |
| `cancelled_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `cancelled_by` | `UUID` | tidak | — | — | `core_users` |
| `cancellation_reason` | `TEXT` | tidak | — | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `approval_request_id` | `UUID` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, letter_number)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `ltr_assets.created_by` | `core_users` | `core` | tidak |
| `ltr_dispositions.incoming_id` | `ltr_incoming` | `letters` | tidak |
| `ltr_dispositions.to_employee_id` | `mod_employees` | `employees` | ya |
| `ltr_dispositions.person_id` | `core_persons` | `core` | tidak |
| `ltr_letter_revisions.letter_id` | `mod_letters` | `letters` | tidak |
| `ltr_letter_revisions.created_by` | `core_users` | `core` | tidak |
| `ltr_letterheads.created_by` | `core_users` | `core` | tidak |
| `ltr_requests.template_id` | `ltr_templates` | `letters` | tidak |
| `ltr_requests.requester_user_id` | `core_users` | `core` | tidak |
| `ltr_requests.student_id` | `mod_students` | `students` | ya |
| `ltr_requests.letter_id` | `mod_letters` | `letters` | tidak |
| `ltr_requests.person_id` | `core_persons` | `core` | tidak |
| `ltr_signer_profiles.signature_asset_id` | `ltr_assets` | `letters` | tidak |
| `ltr_signer_profiles.stamp_asset_id` | `ltr_assets` | `letters` | tidak |
| `ltr_signer_profiles.created_by` | `core_users` | `core` | tidak |
| `ltr_templates.letterhead_id` | `ltr_letterheads` | `letters` | tidak |
| `mod_letters.sign_document_id` | `mod_sign_documents` | `sign` | ya |
| `mod_letters.created_by` | `core_users` | `core` | tidak |
| `mod_letters.template_id` | `ltr_templates` | `letters` | tidak |
| `mod_letters.letterhead_id` | `ltr_letterheads` | `letters` | tidak |
| `mod_letters.revised_from_id` | `mod_letters` | `letters` | tidak |
| `mod_letters.published_by` | `core_users` | `core` | tidak |
| `mod_letters.cancelled_by` | `core_users` | `core` | tidak |
| `mod_employees.sk_letter_id` (modul `employees`) | `mod_letters` | `letters` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ASSET_INVALID` | — | Gambar kop rusak. | PATCH /letters/letterheads/{id}; POST /letters/assets; POST /letters/letterheads |
| `ASSET_INVALID_KIND` | — | Jenis aset surat tidak dikenali. | POST /letters/assets |
| `ASSET_INVALID_MIME` | — | Format berkas gambar harus PNG, JPG, WebP, atau SVG. | PATCH /letters/letterheads/{id}; POST /letters/letterheads |
| `ASSET_NOT_FOUND` | — | Aset surat tidak ditemukan. | DELETE /letters/assets/{id}; GET /letters/assets/{id} |
| `BULK_RECIPIENTS_INVALID` | — | Kirim 1 sampai 200 penerima untuk surat massal. | POST /letters/bulk-generate |
| `CONFIG_TOO_LARGE` | — | Ukuran konfigurasi {label} terlalu besar (maksimal 512 KB). | PATCH /letters/letterheads/{id}; PATCH /letters/templates/{id}; PATCH /letters/{id}; POST /letters; POST /letters/letterheads; POST /letters/templates |
| `DATE_IN_PAST` | — | Tanggal ini sudah lewat. | POST /portal/letters/requests |
| `DISPOSITION_INCOMPLETE` | — | Lengkapi tujuan pegawai dan instruksi disposisi. | POST /letters/incoming |
| `DISPOSITION_NOT_FOUND` | — | Disposisi tidak ditemukan. | POST /letters/dispositions/{id}/status |
| `EMPLOYEE_NOT_FOUND` | — | Pegawai penerima disposisi tidak ditemukan pada ruang kerja ini. | POST /letters/dispositions; POST /letters/incoming |
| `FIELD_TOO_LONG` | — | Kolom {field} maksimal {max} karakter. | PATCH /letters/signer-profiles/{id}; POST /letters/signer-profiles |
| `INCOMING_LETTER_NOT_FOUND` | — | Surat masuk tidak ditemukan pada ruang kerja ini. | POST /letters/dispositions |
| `INVALID_CATEGORY` | — | Kategori templat surat tidak dikenal. | PATCH /letters/templates/{id}; POST /letters/templates |
| `INVALID_INSTRUCTION` | — | Instruksi disposisi tidak dikenal. | POST /letters/dispositions; POST /letters/incoming |
| `INVALID_MODE` | — | Mode kop harus MANUAL atau IMAGE. | PATCH /letters/letterheads/{id}; POST /letters/letterheads |
| `INVALID_STATUS` | — | Status surat tidak dikenali. | PATCH /letters/templates/{id}; POST /letters/dispositions/{id}/status; POST /letters/{id}/status |
| `INVALID_TRANSITION` | — | Perubahan status dari {from} ke {target} tidak diizinkan. | POST /letters/dispositions/{id}/status; POST /letters/{id}/status |
| `LETTERHEAD_EXISTS` | — | Nama kop surat sudah digunakan. | PATCH /letters/letterheads/{id}; POST /letters/letterheads |
| `LETTERHEAD_NOT_FOUND` | — | Kop surat tidak ditemukan pada ruang kerja ini. | DELETE /letters/letterheads/{id}; PATCH /letters/letterheads/{id}; POST /letters |
| `LETTER_ALREADY_SIGNED` | — | Surat ini sudah selesai ditandatangani. | POST /letters/{id}/sign |
| `LETTER_ALREADY_SUBMITTED` | — | Surat ini sudah diajukan untuk tanda tangan. | POST /letters/{id}/request-signing |
| `LETTER_APPROVAL_REQUIRED` | — | Surat dari templat ini harus disetujui atau ditandatangani sebelum diterbitkan. | POST /letters/{id}/status |
| `LETTER_BEING_SIGNED` | — | Surat ini sedang ditandatangani. Statusnya berubah setelah semua penanda tangan selesai. | POST /letters/{id}/status |
| `LETTER_BODY_TOO_LARGE` | — | Isi surat terlalu panjang. | PATCH /letters/{id}; POST /letters |
| `LETTER_DOCX_LOCKED_AFTER_SIGN` | — | Surat yang sudah diajukan atau ditandatangani tidak dapat diunduh sebagai DOCX. Unduh sebagai PDF. | GET /letters/{id}/docx |
| `LETTER_FIELD_TOO_LONG` | — | Kolom {field} maksimal {max} karakter. | PATCH /letters/{id}; POST /letters; POST /letters/requests/{id}/status; POST /portal/letters/requests |
| `LETTER_INCOMPLETE` | — | Judul dan isi surat wajib diisi. | PATCH /letters/{id}; POST /letters |
| `LETTER_NOT_DELETABLE` | — | Hanya surat berstatus draf yang belum ditandatangani yang dapat dihapus. | DELETE /letters/{id} |
| `LETTER_NOT_EDITABLE` | — | Hanya surat berstatus draf yang dapat diubah. | PATCH /letters/{id}; POST /letters/{id}/revisions/{rev_id}/restore |
| `LETTER_NOT_FOUND` | — | Surat tidak ditemukan. | GET /letters/{id}; GET /letters/{id}/docx; GET /letters/{id}/pdf; PATCH /letters/{id}; POST /letters; POST /letters/{id}/duplicate; POST /letters/{id}/request-signing; POST /letters/{id}/revise; POST /letters/{id}/revisions/{rev_id}/restore; POST /letters/{id}/sign; POST /letters/{id}/status |
| `LETTER_NOT_REQUESTABLE` | — | Surat ini tidak dapat diajukan dari portal. | POST /portal/letters/requests |
| `LETTER_NOT_SIGNABLE` | — | Surat ini tidak dapat diajukan untuk tanda tangan. | POST /letters/{id}/request-signing; POST /letters/{id}/sign |
| `LETTER_NUMBER_EXISTS` | — | Nomor surat sudah digunakan pada ruang kerja ini. | POST /letters; POST /letters/{id}/duplicate; POST /letters/{id}/revise |
| `LETTER_TEMPLATE_INCOMPLETE` | — | Nama dan isi templat wajib diisi. | POST /letters/templates |
| `LETTER_TEMPLATE_NOT_FOUND` | — | Templat surat tidak ditemukan pada ruang kerja ini. | DELETE /letters/templates/{id}; PATCH /letters/templates/{id}; POST /letters; POST /letters/bulk-generate; POST /letters/templates/{id}/duplicate |
| `MULTI_SIGNER_REQUIRES_REQUEST` | — | Surat ini melibatkan penanda tangan lain atau lebih dari satu penanda tangan. Gunakan tombol Ajukan TTD agar setiap penanda tangan memproses gilirannya. | POST /letters/{id}/sign |
| `NAME_REQUIRED` | — | Nama kop surat wajib diisi (maksimal 160 karakter). | PATCH /letters/letterheads/{id}; POST /letters/assets; POST /letters/letterheads |
| `REASON_REQUIRED` | — | Alasan pembatalan atau pencabutan wajib diisi. | POST /letters/{id}/status |
| `REPLY_REQUIRED` | — | Tulis alasan penolakan agar pemohon tahu. | POST /letters/requests/{id}/status |
| `REQUESTER_USER_INVALID` | — | Akun pemohon tidak aktif atau bukan anggota ruang kerja ini. | POST /letters/requests; POST /letters/{id}/status |
| `REVISION_NOT_FOUND` | — | Versi surat tidak ditemukan. | POST /letters/{id}/revisions/{rev_id}/restore |
| `SIGNER_EXISTS` | — | Label profil penandatangan sudah digunakan. | POST /letters/signer-profiles |
| `SIGNER_INCOMPLETE` | — | Label, jabatan, dan nama lengkap penandatangan wajib diisi. | PATCH /letters/signer-profiles/{id}; POST /letters/signer-profiles |
| `SIGNER_NOT_FOUND` | — | Profil penandatangan tidak ditemukan. | DELETE /letters/signer-profiles/{id}; PATCH /letters/signer-profiles/{id} |
| `SIGNER_REQUIRED` | — | Tambahkan minimal satu penanda tangan beserta akun penggunanya terlebih dahulu. | POST /letters/{id}/request-signing |
| `SIGNER_USER_INVALID` | — | Akun pengguna penanda tangan tidak valid. | POST /letters/{id}/request-signing; POST /letters/{id}/sign |
| `SIGNER_USER_REQUIRED` | — | Pilih akun pengguna untuk setiap penanda tangan agar proses hanya dapat dilakukan oleh yang bersangkutan. | POST /letters/{id}/request-signing; POST /letters/{id}/sign |
| `STUDENT_NOT_LINKED` | — | Akun ini belum terhubung dengan data siswa. Hubungi tata usaha. | POST /portal/letters/requests |
| `STUDENT_REQUIRED` | — | Pilih anak yang membutuhkan surat ini. | POST /portal/letters/requests |
| `TEMPLATE_EXISTS` | — | Salinan dengan nama tersebut sudah ada. Ubah nama templat terlebih dahulu. | POST /letters/templates/{id}/duplicate |

### A.8 Konfigurasi UI web generik

Judul: **Persuratan & Perizinan** — layar `/letters/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `editor` | Buat surat (editor) | `mod_letters` | ya |
| `surat` | Surat keluar | `mod_letters` | ya |
| `templat` | Templat surat | `ltr_templates` | ya |
| `ajuan` | Ajuan surat | `ltr_requests` | ya |
| `surat-masuk` | Surat masuk | `ltr_incoming` | ya |
| `disposisi` | Disposisi | `ltr_dispositions` | ya |

<!-- AUTO:END -->
