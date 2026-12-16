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
| Prefix API | `/api/v1/sign` (staf); verifikasi publik dirancang di `/api/v1/public/sign`, **tetapi router publiknya belum dipasang di gateway** (G-01) |
| Crate | `mod-sign` |
| Rute web | `/modules/sign` (dokumen), halaman verifikasi publik (target `/verifikasi/{id}`); mobile `sign.tsx` |
| Menu | Plugin › Tata Kelola › Tanda Tangan |
| Dipakai oleh | `letters` (`issue_document`; `mod_letters.sign_document_id`) |
| Status implementasi | Backend: segel dokumen (PDF + SHA-256 + QR verifikasi + IP/UA penanda tangan), unduh PDF, cabut dengan berita acara. Handler verifikasi publik + cek berkas **ada tetapi tidak terjangkau**: `mod_sign::public_router()` tidak di-*merge* ke `/public` (embedded) dan tidak ada di `MODULE_ROUTES` publik (sidecar). UI web: generik (buat + kolom PDF). Mobile: `sign.tsx`. |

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
| F-03 | Verifikasi publik | Siapa pun membuka URL QR: judul, waktu, penanda tangan (termasker), status (sah/dicabut). | Sebagian (handler ada, rute tidak terpasang; halaman web `/verify/{id}` yang dituju QR tidak ada) | TC-GOV-02 |
| F-04 | Cek berkas | Unggah PDF → dibandingkan hash segel; satu byte berbeda = "BERKAS_TIDAK_COCOK". | Sebagian (handler ada, rute tidak terpasang) | TC-GOV-02 |
| F-05 | Cabut dokumen | Admin mencabut dengan alasan wajib (berita acara); verifikasi menampilkan dicabut. | Ada | — |
| F-06 | Unggah PDF eksternal | Menyegel PDF yang diunggah (bukan hanya teks). | Belum | — |
| F-07 | Multi penanda tangan | Urutan penanda tangan; segel final setelah semua. | Belum | — |
| F-08 | Halaman verifikasi web | Halaman publik yang membaca `GET /public/sign/verify/{id}` dan formulir cek berkas. | Belum (API saja) | — |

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
| H-03 | `/verify/{id}` (publik; alamat ini yang tertanam di QR: `${PUBLIC_APP_URL}/verify/{id}?sha256=…`) | custom (status dokumen + form unggah cek berkas) | publik | Belum |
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
| FM-03 Cek berkas (publik) | `POST /public/sign/verify/{id}/check-file` | Berkas PDF (body biner; ya) | dokumen ada (`DOCUMENT_NOT_FOUND`) | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Konfirmasi | Endpoint | Status |
|---|---|---|---|---|---|
| A-01 | Lihat dokumen | `HrRead` | — | `GET /sign` | Ada (tanpa izin baca khusus) |
| A-02 | Segel dokumen | peran `HR_ROLES` (ADMIN, HR, SDM, HEAD, KEPALA) | ya: "Isi tidak dapat diubah setelah disegel." | `POST /sign` | Ada |
| A-03 | Unduh PDF | login | — | `GET /sign/{id}/pdf` | Ada |
| A-04 | Cabut | peran `ADMIN_ROLES` | ya + alasan | `POST /sign/{id}/revoke` | Ada (API) |
| A-05 | Verifikasi (publik) | publik | — | `GET /public/sign/verify/{id}` | Sebagian (handler ada; rute belum dipasang) |
| A-06 | Periksa berkas (publik) | publik | — | `POST /public/sign/verify/{id}/check-file` | Sebagian (handler ada; rute belum dipasang) |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Segel massal | Banyak dokumen dari `letters` (lihat `letters` B-02). | Belum |
| B-02 | Ekspor register dokumen | Judul, hash, penanda tangan, status per periode. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Dokumen bersegel | Ada `POST /sign` | Ada `GET /sign` | PDF `GET /sign/{id}/pdf`; publik `GET /public/sign/verify/{id}` | **Tidak boleh** (segel) | **Tidak boleh**; cabut `POST /sign/{id}/revoke` |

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
| G-01 | Rute verifikasi publik tidak terpasang (`mod_sign::public_router()` tidak di-merge; tidak ada di `MODULE_ROUTES` publik) dan halaman `/verify/{id}` tujuan QR tidak ada. | Keaslian dokumen bersegel **tidak dapat diverifikasi siapa pun**; QR pada SK/surat mengarah ke halaman 404. | P0 | — (perbaikan kecil di `main.rs` + `module_routes.rs` + halaman web) |
| G-01b | Detail dokumen belum ada. | — | P2 | T-110 |
| G-02 | Segel PDF unggahan & multi penanda tangan belum ada. | Hanya dokumen teks yang dapat disegel. | P2 | — |
| G-03 | Daftar & unduh tanpa izin baca khusus. | Dokumen internal terbaca semua pengguna login. | P2 | §10 standar |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `sign` |
| Nama manifest | Sign (E-Signature) |
| Tier | Plugin |
| Kategori | Tata Kelola (`Governance`) |
| Crate | `mod-sign` |
| Prefix API | `/api/v1/public/sign`, `/api/v1/sign` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/sign` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/mobile/app/index.tsx`, `frontend/apps/mobile/app/sign.tsx` |
| Jumlah endpoint / tabel | 6 / 1 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/sign` | `list` | staff | HrRead + LetterProcess | — | daftar `DocumentRow` | — | — |
| POST | `/sign` | `create` | staff | peran HR_ROLES | CreateRequest | `DocumentRow` | domain + gateway | — |
| GET | `/sign/{id}/pdf` | `pdf` | staff | HrRead + LetterProcess | path:Uuid | Response | — | — |
| POST | `/sign/{id}/revoke` | `revoke` | staff | peran ADMIN_ROLES | RevokeRequest | `Value` | domain + gateway | — |
| GET | `/public/sign/verify/{id}` | `public_verify` | unmounted | TIDAK TERPASANG di gateway (handler ada, rute tidak terdaftar) | path:Uuid | `Value` | — | — |
| POST | `/public/sign/verify/{id}/check-file` | `public_check_file` | unmounted | TIDAK TERPASANG di gateway (handler ada, rute tidak terdaftar) | path:Uuid, bytes:Bytes | `Value` | — | — |

### A.3 DTO request

**`CreateRequest`** — dipakai `POST /sign`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `content` | `String` | ya | — |

**`RevokeRequest`** — dipakai `POST /sign/{id}/revoke`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `reason` | `String` | ya | — |

### A.4 DTO response

- **`DocumentRow`**: `id`, `title`, `sha256_hex`, `verification_url`, `status`, `signed_at`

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

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_sign_documents.signed_by` | `core_users` | `core` | tidak |
| `mod_sign_documents.revoked_by` | `core_users` | `core` | tidak |
| `mod_letters.sign_document_id` (modul `letters`) | `mod_sign_documents` | `sign` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `DOCUMENT_INCOMPLETE` | — | Judul dan isi dokumen wajib diisi. | POST /sign |
| `DOCUMENT_NOT_FOUND` | — | Dokumen tidak ditemukan. | GET /public/sign/verify/{id}; GET /sign/{id}/pdf; POST /public/sign/verify/{id}/check-file |
| `DOCUMENT_NOT_REVOCABLE` | — | Dokumen tidak ditemukan atau sudah dicabut. | POST /sign/{id}/revoke |
| `REVOCATION_REASON_REQUIRED` | — | Alasan pencabutan wajib diisi untuk Berita Acara. | POST /sign/{id}/revoke |

### A.8 Konfigurasi UI web generik

Judul: **Tanda Tangan Elektronik** — layar `/sign/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `dokumen` | Dokumen bertanda tangan | `mod_sign_documents` | ya |

<!-- AUTO:END -->
