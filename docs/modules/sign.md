# Tanda Tangan Elektronik — `sign`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `sign` |
| Nama tampil | Tanda Tangan Elektronik |
| Tier / kategori | Plugin / Tata Kelola |
| Prefix API | `/api/v1/sign` (staf); verifikasi publik di `/api/v1/public/verify/{id}` dan `/api/v1/public/verify/token/{token}` |
| Crate | `mod-sign` |
| Rute web | `/modules/sign` (dokumen), halaman verifikasi publik `/verify/{id}` dan `/verify/token/{token}`; mobile `sign.tsx` |
| Menu | Plugin › Tata Kelola › Tanda Tangan |
| Dipakai oleh | `letters` (`issue_document` / `issue_document_with_options` / `sealed_pdf_bytes`; `mod_letters.sign_document_id`) |
| Status implementasi | Backend: segel dokumen (PDF + SHA-256 + QR verifikasi + IP/UA penanda tangan), unggah PDF eksternal (`POST /sign/upload-pdf`), unduh PDF, cabut dengan berita acara, dan router publik `/public/verify/*` terpasang di gateway & manifest sidecar. Web: layar verifikasi publik `/verify/{id}` dan `/verify/token/{token}` lengkap dengan cek berkas PDF. Mobile: `sign.tsx`. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menerbitkan dokumen PDF bersegel kriptografis (SHA-256) dengan QR verifikasi publik,
sehingga keaslian dokumen lembaga dapat dicek siapa pun tanpa login.

**Termasuk.** Segel dokumen, PDF, verifikasi publik (status + hash), cek berkas unggahan terhadap
segel, pencabutan dengan alasan (berita acara), riwayat penanda tangan.

**Tidak termasuk.** Isi surat dan penomoran (`letters`), persetujuan (`approvals`), sertifikat
elektronik tersertifikasi (PSrE) — target integrasi.

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Segel dokumen | PDF dibangkitkan dari judul+isi, hash SHA-256 isi & PDF, QR menuju URL verifikasi, catat penanda tangan + IP + user agent. | Ada | FR-GOV-02, NFR segel |
| F-02 | Unduh PDF | PDF asli bersegel. | Ada | — |
| F-03 | Verifikasi publik | Siapa pun membuka URL QR (`/verify/{id}` atau `/verify/token/{token}`): judul, nomor surat, penerbit, waktu, penanda tangan, status (sah/dicabut). | Ada | TC-GOV-02 |
| F-04 | Cek berkas | Unggah PDF → dibandingkan hash segel; satu byte berbeda = "BERKAS_TIDAK_COCOK". | Ada | TC-GOV-02 |
| F-05 | Cabut dokumen | Admin mencabut dengan alasan wajib (berita acara); verifikasi menampilkan dicabut. | Ada | — |
| F-06 | Unggah PDF eksternal | Menyegel PDF yang diunggah (validasi magic `%PDF-`, maks. 5 MB, SHA-256 + token verifikasi). | Ada (`POST /sign/upload-pdf`) | — |
| F-07 | Multi penanda tangan | Urutan penanda tangan berurutan di `mod_sign_signers`; verifikasi publik menampilkan `MENUNGGU_TANDA_TANGAN` hingga semua selesai lalu `SAH_DAN_TERSEGEL` (atau `DITOLAK_PENANDA_TANGAN` bila ada penolakan). | Ada (`GET/POST /sign/{id}/signers`, `POST /sign/{id}/sign`) | — |
| F-08 | Halaman verifikasi web | Halaman publik `/verify/{id}` dan `/verify/token/{token}` lengkap dengan formulir cek berkas PDF (`check-file`). | Ada | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci | Siklus |
|---|---|---|---|
| Dokumen bersegel | `mod_sign_documents` | PK `id` (dipakai di URL verifikasi) | `status` default `SEALED`; dicabut ditandai `revoked_at`, `revoked_by`, `revocation_note` |

Relasi: `signed_by`, `revoked_by` → `core_users`; masuk dari `mod_letters.sign_document_id`.

```mermaid
erDiagram
    core_users ||--o{ mod_sign_documents : penanda_tangan
    mod_sign_documents ||--o| mod_letters : sign_document_id
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/sign` | list | `HrRead` | Sebagian |
| H-02 | `/modules/sign/{id}` | detail (pratinjau PDF, hash, QR, status, riwayat) | `HrRead` | Belum |
| H-03 | `/verify/{id}` & `/verify/token/{token}` (publik) | custom (status dokumen, metadata non-sensitif, pencocokan `?sha256=`, form unggah cek berkas PDF) | publik | Ada |
| H-04 | mobile `sign.tsx` | custom | penanda tangan | Ada |

**H-01:** cari judul/hash; filter status (sah/dicabut), penanda tangan, tanggal; kolom Judul, SHA-256
(dipendekkan + salin), Penanda tangan, Ditandatangani, Status; aksi **Unduh PDF**, **Cabut**, **Lihat**.
Kondisi kode: kolom judul, SHA-256, waktu; kolom PDF.

**H-03:** menampilkan "Dokumen SAH" atau "Dokumen DICABUT pada … karena …", judul, waktu, penanda
tangan termasker; formulir "Periksa berkas" mengunggah PDF dan menampilkan cocok/tidak cocok.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Segel dokumen | `POST /sign` | Judul (`title`; ya), Isi (`content`, editor; ya), Berkas PDF (target) | `DOCUMENT_INCOMPLETE` | Ada |
| FM-02 Cabut | `POST /sign/{id}/revoke` | Alasan (`reason`, area teks; ya) | `REVOCATION_REASON_REQUIRED`, `DOCUMENT_NOT_REVOCABLE` | Ada (API) |
| FM-03 Cek berkas (publik) | `POST /public/verify/{id}/check-file` | Berkas PDF (body biner; ya) | dokumen ada (`DOCUMENT_NOT_FOUND`) | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Konfirmasi | Endpoint | Status |
|---|---|---|---|---|---|
| A-01 | Lihat dokumen | `HrRead` | — | `GET /sign` | Ada (tanpa izin baca khusus) |
| A-02 | Segel dokumen | peran `HR_ROLES` (ADMIN, HR, SDM, HEAD, KEPALA) | ya: "Isi tidak dapat diubah setelah disegel." | `POST /sign` | Ada |
| A-03 | Unduh PDF | login | — | `GET /sign/{id}/pdf` | Ada |
| A-03b | Buka PDF dari HP | `HrRead`/`LetterProcess` | tautan 10 menit tanpa sesi | `POST /sign/{id}/pdf-link`, `GET /public/verify/pdf/{token}` | Ada |
| A-04 | Cabut | peran `ADMIN_ROLES` | ya + alasan | `POST /sign/{id}/revoke` | Ada (API) |
| A-05 | Verifikasi (publik) | publik | — | `GET /public/verify/{id}` | Ada |
| A-06 | Periksa berkas (publik) | publik | — | `POST /public/verify/{id}/check-file` | Ada |
| A-07 | Verifikasi publik berbasis token tak tertebak | publik | — | `GET /public/verify/token/{token}` (web `/verify/token/{token}`) | Ada |
| A-08 | Periksa berkas PDF berbasis token (publik) | publik | — | `POST /public/verify/token/{token}/check-file` | Ada |
| A-09 | Unggah & segel PDF eksternal | peran `HR_ROLES` | ya | `POST /sign/upload-pdf` | Ada |
| A-10 | Lihat daftar penanda tangan | `HrRead` atau `LetterProcess` | — | `GET /sign/{id}/signers` | Ada |
| A-11 | Tambah penanda tangan berurutan | peran `HR_ROLES` | — | `POST /sign/{id}/signers` | Ada |
| A-12 | Tanda tangan / tolak slot multi-penanda tangan | penanda tangan tertunjuk / `HR_ROLES` | ya | `POST /sign/{id}/sign` | Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Segel massal | Banyak dokumen dari `letters` (lihat `letters` B-02). | Belum |
| B-02 | Ekspor register dokumen | Judul, hash, penanda tangan, status per periode. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Dokumen bersegel | Ada `POST /sign` | Ada `GET /sign` | PDF `GET /sign/{id}/pdf`; publik `GET /public/verify/{id}` | **Tidak boleh** (segel) | **Tidak boleh**; cabut `POST /sign/{id}/revoke` |

## 10. Alur Status

`SEALED` → dicabut (`revoked_at` terisi) — final. Verifikasi publik membaca keduanya.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Judul dan isi wajib. | `DOCUMENT_INCOMPLETE` | Ada |
| R-02 | Segel = SHA-256 isi & PDF; perubahan satu byte terdeteksi. | `pdf_sha256`, cek berkas | Ada |
| R-03 | Pencabutan wajib alasan; hanya sekali. | `REVOCATION_REASON_REQUIRED`, `DOCUMENT_NOT_REVOCABLE` | Ada |
| R-04 | Data penanda tangan di verifikasi publik dimasker (IP). | `public_view` | Ada |

## 12. Hak Akses

Lihat: login (target `HrRead`). Segel: `HR_ROLES`. Cabut: `ADMIN_ROLES`. Verifikasi & cek berkas: publik
tanpa token (target: rute `/public/sign` di bawah `public_scope`, bypass RLS terbatas; GUIDELINE §7.5 sudah
mencantumkannya padahal belum terpasang).

## 13. Integrasi, Audit, dan Notifikasi

`letters` (tanda tangan surat), `employees` (SK via `letters`). Audit domain `SIGN`, `REVOKE` + gateway.
Notifikasi (target): pemilik dokumen — dokumen dicabut.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | ~~Halaman web `/verify/{id}` dan `/verify/token/{token}` belum ada.~~ Sudah tersedia lengkap dengan cek berkas PDF (`check-file`). | Selesai | P0 | — |
| G-01b | Panel detail verifikasi tersedia (`SignVerificationPanel`); pratinjau PDF sebaris penuh opsional. | Rendah | P2 | T-110 |
| G-02 | ~~Segel PDF unggahan & multi penanda tangan belum ada.~~ Keduanya sudah tersedia (`POST /sign/upload-pdf`, `GET/POST /sign/{id}/signers`, `POST /sign/{id}/sign`). | Selesai | P2 | — |
| G-03 | Daftar/unduh menggunakan guard `require_read_permission` dan scope tenant. | Selesai | P2 | §10 standar |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `sign` |
| Nama manifest | Tanda Tangan Elektronik |
| Tier | Plugin |
| Kategori | Tata Kelola (`Governance`) |
| Crate | `mod-sign` |
| Prefix API | `/api/v1/public`, `/api/v1/sign` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/sign` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/governance/letters/LetterEditor.svelte`, `frontend/apps/web/src/lib/modules/governance/letters/LetterPrintPanel.svelte`, `frontend/apps/web/src/lib/modules/governance/panels/SignVerificationPanel.svelte`, `frontend/apps/web/src/lib/modules/governance/screens/SignDocumentsScreen.svelte` |
| Jumlah endpoint / tabel | 14 / 2 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/sign` | `list` | staff | HrRead + LetterProcess | KeysetQuery | halaman `DocumentRow` | — | — |
| POST | `/sign` | `create` | staff | peran HR_ROLES | CreateRequest | `DocumentRow` | domain + gateway | — |
| POST | `/sign/upload-pdf` | `upload_external_pdf` | staff | peran HR_ROLES | UploadExternalPdfRequest | `DocumentRow` | domain + gateway | — |
| GET | `/sign/{id}/pdf` | `pdf` | staff | HrRead + LetterProcess | path:Uuid | Response | — | — |
| POST | `/sign/{id}/pdf-link` | `pdf_link` | staff | HrRead + LetterProcess | path:Uuid | `Value` | domain + gateway | — |
| POST | `/sign/{id}/revoke` | `revoke` | staff | peran ADMIN_ROLES | RevokeRequest | `Value` | domain + gateway | — |
| GET | `/sign/{id}/signers` | `list_signers` | staff | HrRead + LetterProcess | path:Uuid | daftar `SignerRow` | — | — |
| POST | `/sign/{id}/signers` | `add_signer` | staff | peran HR_ROLES | AddSignerRequest | `SignerRow` | domain + gateway | — |
| POST | `/sign/{id}/sign` | `co_sign` | staff | peran HR_ROLES | CoSignRequest | `Value` | domain + gateway | — |
| GET | `/public/verify/{id}` | `public_verify` | public | publik (tanpa token) | path:Uuid | `Value` | — | — |
| POST | `/public/verify/{id}/check-file` | `public_check_file` | public | publik (tanpa token) | path:Uuid, bytes:Bytes | `Value` | — | — |
| GET | `/public/verify/token/{token}` | `public_verify_by_token` | public | publik (tanpa token) | path:String | `Value` | — | — |
| POST | `/public/verify/token/{token}/check-file` | `public_check_file_by_token` | public | publik (tanpa token) | path:String, bytes:Bytes | `Value` | — | — |
| GET | `/public/verify/pdf/{token}` | `pdf_by_link` | public | publik (tanpa token) | path:String | Response | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /sign`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateRequest`** — dipakai `POST /sign`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `content` | `String` | ya | — |

**`UploadExternalPdfRequest`** — dipakai `POST /sign/upload-pdf`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `pdf_base64` | `String` | ya | Base64 PDF payload (with or without `data:application/pdf;base64,` prefix). |
| `signers` | `Option<Vec<ExternalSignerSpec>>` | tidak | — |
| `qr_placement` | `Option<QrPlacement>` | tidak | — |
| `paper` | `Option<String>` | tidak | — |
| `orientation` | `Option<String>` | tidak | — |
| `note` | `Option<String>` | tidak | — |
| `document_meta_json` | `Option<serde_json::Value>` | tidak | — |

**`RevokeRequest`** — dipakai `POST /sign/{id}/revoke`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `reason` | `String` | ya | — |

**`AddSignerRequest`** — dipakai `POST /sign/{id}/signers`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `signer_user_id` | `Option<Uuid>` | tidak | — |
| `signer_name` | `String` | ya | — |
| `signer_role` | `Option<String>` | tidak | — |
| `step_order` | `Option<i32>` | tidak | — |

**`CoSignRequest`** — dipakai `POST /sign/{id}/sign`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `signer_id` | `Option<Uuid>` | tidak | — |
| `decision` | `Option<String>` | tidak | — |
| `note` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`DocumentRow`**: `id`, `title`, `sha256_hex`, `verification_url`, `status`, `signed_at`, `document_meta_json`
- **`SignerRow`**: `id`, `document_id`, `signer_user_id`?, `signer_name`, `signer_role`?, `step_order`, `status`, `signed_at`?, `note`?

### A.5 Tabel dan kolom

**`mod_sign_documents`** — migrasi `20261203000001_fase1_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `sha256_hex` | `VARCHAR(64)` | ya | — | — | — |
| `verification_url` | `TEXT` | ya | — | — | — |
| `pdf_bytes` | `BYTEA` | ya | — | — | — |
| `signed_by` | `UUID` | ya | — | — | `core_users` |
| `signed_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `status` | `VARCHAR(20)` | ya | 'SEALED' | — | — |
| `ip_address` | `VARCHAR(64)` | tidak | — | — | — |
| `user_agent` | `TEXT` | tidak | — | — | — |
| `revoked_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `revoked_by` | `UUID` | tidak | — | — | `core_users` |
| `revocation_note` | `TEXT` | tidak | — | — | — |
| `pdf_sha256` | `VARCHAR(64)` | tidak | — | — | — |
| `verification_token` | `VARCHAR(64)` | tidak | — | — | — |
| `document_meta_json` | `JSONB` | ya | '{}' | — | — |

**`mod_sign_signers`** — migrasi `20261222000121_sign_multisigner.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `document_id` | `UUID` | ya | — | — | `mod_sign_documents` |
| `signer_user_id` | `UUID` | tidak | — | — | `core_users` |
| `signer_name` | `VARCHAR(160)` | ya | — | — | — |
| `signer_role` | `VARCHAR(120)` | tidak | — | — | — |
| `step_order` | `INT` | ya | 1 | — | — |
| `status` | `VARCHAR(20)` | ya | 'PENDING' | `PENDING`, `SIGNED`, `DECLINED` | — |
| `signed_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `ip_address` | `VARCHAR(64)` | tidak | — | — | — |
| `user_agent` | `TEXT` | tidak | — | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_sign_documents.signed_by` | `core_users` | `core` | tidak |
| `mod_sign_documents.revoked_by` | `core_users` | `core` | tidak |
| `mod_sign_signers.document_id` | `mod_sign_documents` | `sign` | tidak |
| `mod_sign_signers.signer_user_id` | `core_users` | `core` | tidak |
| `mod_letters.sign_document_id` (modul `letters`) | `mod_sign_documents` | `sign` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `DOCUMENT_INCOMPLETE` | — | Judul dan isi dokumen wajib diisi. | POST /sign; POST /sign/upload-pdf |
| `DOCUMENT_NOT_FOUND` | — | Dokumen tidak ditemukan. | GET /public/verify/pdf/{token}; GET /public/verify/token/{token}; GET /public/verify/{id}; GET /sign/{id}/pdf; POST /public/verify/token/{token}/check-file; POST /public/verify/{id}/check-file; POST /sign/{id}/pdf-link; POST /sign/{id}/signers |
| `DOCUMENT_NOT_REVOCABLE` | — | Dokumen tidak ditemukan atau sudah dicabut. | POST /sign/{id}/revoke |
| `DOCUMENT_NOT_SIGNABLE` | — | Dokumen sudah dicabut sehingga penanda tangan baru tidak dapat ditambahkan. | POST /sign/{id}/signers |
| `DOCUMENT_SIGN_DECLINED` | — | Dokumen ini sudah ditolak oleh salah satu penanda tangan. | POST /sign/{id}/sign |
| `FILE_LINK_EXPIRED` | — | Tautan dokumen sudah kedaluwarsa. Buka lagi dari aplikasi. | GET /public/verify/pdf/{token} |
| `INVALID_SIGN_DECISION` | — | Keputusan tanda tangan harus SIGNED atau DECLINED. | POST /sign/{id}/sign |
| `PDF_INVALID` | — | Isi PDF base64 tidak valid. | POST /sign/upload-pdf |
| `PDF_INVALID_MAGIC` | — | Berkas yang diunggah bukan dokumen PDF yang valid. | POST /sign/upload-pdf |
| `PDF_INVALID_SIZE` | — | Ukuran PDF harus antara 1 byte sampai 5 MB. | POST /sign/upload-pdf |
| `REVOCATION_REASON_REQUIRED` | — | Alasan pencabutan wajib diisi untuk Berita Acara. | POST /sign/{id}/revoke |
| `SIGNER_LIMIT_EXCEEDED` | — | Maksimal 12 penanda tangan per dokumen. | POST /sign/upload-pdf |
| `SIGNER_NAME_INVALID` | — | Nama penanda tangan wajib diisi (maksimal 160 karakter). | POST /sign/upload-pdf; POST /sign/{id}/signers |
| `SIGNER_NOT_AUTHORIZED` | — | Anda tidak memiliki slot tanda tangan tertunda pada dokumen ini. | POST /sign/{id}/sign |
| `SIGNER_NOT_FOUND` | — | Daftar penanda tangan belum diatur untuk dokumen ini. | POST /sign/{id}/sign |
| `SIGNER_OUT_OF_ORDER` | — | Penanda tangan tahap sebelumnya belum menyelesaikan tanda tangan. | POST /sign/{id}/sign |
| `SIGNER_USER_INVALID` | — | Akun penanda tangan untuk '{name}' tidak aktif atau bukan anggota ruang kerja ini. | POST /sign/upload-pdf |

### A.8 Konfigurasi UI web generik

Judul: **Tanda Tangan Elektronik** — layar `/sign/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `dokumen` | Dokumen bertanda tangan | `mod_sign_documents` | ya |

<!-- AUTO:END -->
