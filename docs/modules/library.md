# Perpustakaan (e-Perpus) — `library`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `library` |
| Nama tampil | Perpustakaan |
| Tier / kategori | Plugin / Web & Pembelajaran |
| Prefix API | `/api/v1/library` |
| Crate | `mod-library` |
| Rute web | `/modules/library/catalog`, `/modules/library/circulation` (custom), `/modules/library/loans` (ada); `/modules/library/ebook`, `/modules/library/reports` (target, belum ada di kode); OPAC siswa `/student/library` (ada) |
| Menu | Plugin › Web & Pembelajaran › Perpustakaan |
| Prasyarat (informasi) | `students` |
| Status implementasi | Backend: katalog buku, eksemplar ber-barcode, pinjam/kembali dengan denda (sen), e-book PDF/EPUB, log baca. UI web: **belum ada**. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Katalog dan sirkulasi perpustakaan sekolah/kampus, e-book, serta statistik baca siswa.

**Termasuk.** Katalog (judul, pengarang, penerbit, tahun, ISBN, DDC), eksemplar + barcode, peminjaman,
pengembalian, denda, e-book, log baca, OPAC, anggota (siswa; GTK target).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Katalog | Judul wajib; tahun 1400–2200; ISBN unik per ruang kerja (bila diisi); DDC. | Ada | FR-EDU-12 |
| F-02 | Eksemplar | Barcode unik; AVAILABLE/LOANED/LOST/DAMAGED. | Ada | FR-EDU-12 |
| F-03 | Pinjam | Siswa di scope + eksemplar AVAILABLE → LOANED; tenggat. | Ada | FR-EDU-12 |
| F-04 | Kembali & denda | Tanggal kembali, denda dalam sen (`fine_amount_minor`), eksemplar kembali AVAILABLE. | Ada | T-100, K-20 |
| F-05 | E-book | PDF/EPUB dengan kunci berkas, opsional terkait judul katalog. | Ada | — |
| F-06 | Log baca | Siswa mencatat membaca e-book (identitas token). | Sebagian (rute di router staf, lihat G-02) | — |
| F-07 | Denda otomatis | Denda dihitung dari tarif per hari keterlambatan. | Belum (nominal diketik) | — |
| F-08 | Anggota GTK | Pegawai juga dapat meminjam. | Belum (hanya siswa) | — |
| F-09 | OPAC & reservasi | Pencarian katalog oleh siswa, reservasi eksemplar. | Belum | — |
| F-10 | Eksemplar hilang/rusak | Ubah status + tagihan penggantian. | Belum | — |
| F-11 | Tagihan denda | Denda menjadi tagihan `invoicing` atau debit dompet. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Buku (katalog) | `lib_catalog_books` | ISBN unik bila ada | — |
| Eksemplar | `lib_book_copies` | unik `(scope_id, barcode)` | `AVAILABLE`, `LOANED`, `LOST`, `DAMAGED` |
| Peminjaman | `lib_circulations` | — | aktif (`returned_on` kosong) / kembali |
| E-book | `lib_ebooks` | — | format `PDF`/`EPUB` |
| Log baca | `lib_ebook_read_logs` | — | append-only |

Relasi: eksemplar → buku; peminjaman → eksemplar, `mod_students`; e-book → buku (opsional); log → e-book,
`mod_students`. Kolom `fine_amount` (NUMERIC) masih ditulis berdampingan sampai tugas CONTRACT K-20.

```mermaid
erDiagram
    lib_catalog_books ||--o{ lib_book_copies : eksemplar
    lib_book_copies ||--o{ lib_circulations : pinjam
    mod_students ||--o{ lib_circulations : peminjam
    lib_catalog_books ||--o{ lib_ebooks : ebook
    lib_ebooks ||--o{ lib_ebook_read_logs : dibaca
```

## 5. Halaman dan UI

Semua **Belum**.

| ID | Rute web | Jenis | Izin lihat |
|---|---|---|---|
| H-01 | `/modules/library/catalog` | list katalog (cari judul/pengarang/ISBN, filter DDC) | `AcademicRead` |
| H-02 | `/modules/library/catalog/{id}` (rute generik `[view]/[id]`; isi detail belum diverifikasi) | detail (eksemplar + status, riwayat pinjam, e-book) | `AcademicRead` |
| H-03 | `/modules/library/circulation` | custom (meja sirkulasi: pindai kartu siswa → pindai barcode → pinjam/kembali) + daftar aktif/terlambat | `AcademicWrite` |
| H-04 | `/modules/library/ebook` (target, belum ada di kode) | list + form unggah | `AcademicRead` |
| H-05 | `/student/library` | OPAC + e-book + riwayat pinjam saya | `SelfService` |
| H-06 | `/modules/library/reports` (target, belum ada di kode) | report (sirkulasi, terlambat, denda, buku populer) | `AcademicRead` |

**H-03:** dua langkah dengan pemindai: siswa (kartu/NIS) lalu eksemplar (barcode); otomatis menentukan
pinjam atau kembali; saat kembali menampilkan keterlambatan dan denda usulan; tombol **Simpan**.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Buku | `POST /library/books` | Judul (ya, ≤200), Pengarang, Penerbit, Tahun (1400–2200), ISBN, DDC | `LIB_TITLE_INVALID`, `LIB_YEAR_INVALID`, `LIB_ISBN_DUPLICATE` (FR-EDU-12) | Ada (API) |
| FM-02 Eksemplar | `POST /library/books/{id}/copies` | Barcode (tidak wajib, ≤40; dari pemindai; kosong = `BK-0001` dan seterusnya) | `LIB_BARCODE_INVALID`, `LIB_BOOK_NOT_FOUND`, `LIB_BARCODE_DUPLICATE` | Ada (API) |
| FM-03 Pinjam | `POST /library/circulations` | Eksemplar (`copy_id`, pindai barcode; ya), Siswa (picker/kartu; ya), Tenggat (ya; default +7 hari) | `LIB_STUDENT_NOT_FOUND`, `LIB_COPY_NOT_AVAILABLE` | Ada (API) |
| FM-04 Kembali | `POST /library/circulations/{id}/return` | Tanggal kembali (default hari ini), Denda (`fine_amount_minor`, `MoneyInput`) | `LIB_LOAN_NOT_ACTIVE`, `LIB_FINE_INVALID` | Ada (API) |
| FM-05 E-book | `POST /library/ebooks` | Judul (ya), Format (PDF/EPUB; ya), Berkas (`file_key`, `FileUploader`; ya), Buku katalog | `LIB_TITLE_INVALID`, `LIB_FILE_KEY_INVALID`, `LIB_FORMAT_INVALID`, `LIB_BOOK_NOT_FOUND` | Ada (API) |
| FM-06 Log baca | `POST /library/ebooks/{id}/read` | Siswa (= milik akun) | identitas siswa | Ada (API, rute staf) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Lihat/tambah buku | login / `AcademicWrite` | `GET /library/books`, `POST /library/books` | Ada (API) |
| A-02 | Lihat/tambah eksemplar | login / `AcademicWrite` | `GET /library/books/{id}/copies`, `POST /library/books/{id}/copies` | Ada (API) |
| A-03 | Lihat/catat peminjaman | login / `AcademicWrite` | `GET /library/circulations`, `POST /library/circulations` | Ada (API) |
| A-04 | Kembalikan | `AcademicWrite` | `POST /library/circulations/{id}/return` | Ada (API) |
| A-05 | Lihat/unggah e-book | login / `AcademicWrite` | `GET /library/ebooks`, `POST /library/ebooks` | Ada (API) |
| A-06 | Baca e-book (catat) | `SelfService` | `POST /library/ebooks/{id}/read` | Sebagian (rute staf) |
| A-07 | Tandai hilang/rusak | `AcademicWrite` | target `POST /library/copies/{id}/status` | Belum |
| A-08 | Ubah buku | `AcademicWrite` | target `PATCH /library/books/{id}` | Belum |
| A-09 | Portal siswa: katalog (OPAC) | `PortalSelf` | `GET /portal/library/catalog` | API Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Impor katalog | CSV/MARC: judul, pengarang, ISBN, DDC, jumlah eksemplar (barcode otomatis). | Belum |
| B-02 | Cetak label barcode | Eksemplar terpilih → lembar label. | Belum |
| B-03 | Ekspor laporan | Sirkulasi, keterlambatan, denda per periode. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Buku | Ada | Ada | Belum | Belum | arsip Belum |
| Eksemplar | Ada | Ada (per buku) | — | status Belum | Tidak boleh setelah pernah dipinjam |
| Peminjaman | Ada | Ada | Belum | kembali Ada | **Tidak boleh** |
| E-book | Ada | Ada | Belum | Belum | Belum |
| Log baca | Ada | Belum | — | Tidak boleh | Tidak boleh |

## 10. Alur Status

Eksemplar: `AVAILABLE → LOANED` (pinjam) `→ AVAILABLE` (kembali); `→ LOST`/`DAMAGED` (target).
Peminjaman: aktif → kembali (`returned_on`); terlambat bila hari ini > `due_on` (tampilan).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | ISBN & barcode unik per ruang kerja. | `LIB_ISBN_DUPLICATE`, `LIB_BARCODE_DUPLICATE` (FR-EDU-12) | Ada |
| R-02 | Hanya eksemplar AVAILABLE yang dapat dipinjam. | `LIB_COPY_NOT_AVAILABLE` | Ada |
| R-03 | Pengembalian hanya untuk peminjaman aktif; denda ≥ 0 dalam sen. | `LIB_LOAN_NOT_ACTIVE`, `LIB_FINE_INVALID` (K-20) | Ada |
| R-04 | Batas jumlah pinjam per anggota. | target `LIB_LOAN_LIMIT` | Belum |

## 12. Hak Akses

Pustakawan: `AcademicWrite`. Siswa: `SelfService` (log baca, OPAC — lewat `/portal`, target). Baca: kode hanya login.

## 13. Integrasi, Audit, dan Notifikasi

`students` (peminjam), `id_cards` (kartu anggota), `invoicing`/`wallet` (denda, target). Audit gateway.
Notifikasi (target): siswa/wali — tenggat & keterlambatan.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI pustakawan & OPAC belum ada. | Perpustakaan tidak dapat dipakai. | P1 | T-111 (urutan keempat WP-8.3) |
| G-02 | `POST /library/ebooks/{id}/read` mewajibkan identitas siswa tetapi berada di router staf. | Siswa tidak dapat mencatat baca. | P2 | pola `/portal/*` |
| G-03 | Denda manual, anggota GTK, batas pinjam, hilang/rusak belum ada. | — | P2 | — |
| G-04 | Tugas CONTRACT kolom `fine_amount` belum. | Dua kolom denda. | P3 | K-20 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `library` |
| Nama manifest | e-Perpus |
| Tier | Plugin |
| Kategori | Web & Pembelajaran (`WebAndLearning`) |
| Crate | `mod-library` |
| Prefix API | `/api/v1/library`, `/api/v1/portal/library` |
| Prasyarat (informasi, tidak ditegakkan) | `students` |
| Peran terkait | `LIBRARIAN` (Pustakawan) |
| UI web generik `/modules/library` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/web/screens/LibraryCirculation.svelte` |
| Jumlah endpoint / tabel | 11 / 5 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/library/books` | `list_books` | staff | AcademicRead | KeysetQuery | halaman `BookRow` | — | — |
| POST | `/library/books` | `create_book` | staff | AcademicWrite | CreateBookRequest | `BookRow` | gateway | — |
| GET | `/library/books/{id}/copies` | `list_copies` | staff | AcademicRead | KeysetQuery | halaman `CopyRow` | — | — |
| POST | `/library/books/{id}/copies` | `create_copy` | staff | AcademicWrite | CreateCopyRequest | `CopyRow` | gateway | — |
| GET | `/library/circulations` | `list_circulations` | staff | AcademicRead | KeysetQuery | halaman `CirculationRow` | — | — |
| POST | `/library/circulations` | `borrow` | staff | AcademicWrite | BorrowRequest | `CirculationRow` | gateway | — |
| POST | `/library/circulations/{id}/return` | `return_copy` | staff | AcademicWrite | ReturnRequest | `CirculationRow` | gateway | — |
| GET | `/library/ebooks` | `list_ebooks` | staff | AcademicRead | KeysetQuery | halaman `EbookRow` | — | — |
| POST | `/library/ebooks` | `create_ebook` | staff | AcademicWrite | CreateEbookRequest | `EbookRow` | gateway | — |
| POST | `/library/ebooks/{id}/read` | `log_read` | staff | SelfService; identitas: require_self_student | LogReadRequest | `Value` | gateway | — |
| GET | `/portal/library/catalog` | `portal_catalog` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | Response | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /library/books`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateBookRequest`** — dipakai `POST /library/books`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `author` | `Option<String>` | tidak | — |
| `publisher` | `Option<String>` | tidak | — |
| `published_year` | `Option<i16>` | tidak | — |
| `isbn` | `Option<String>` | tidak | — |
| `ddc` | `Option<String>` | tidak | — |

**`CreateCopyRequest`** — dipakai `POST /library/books/{id}/copies`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `barcode` | `String` | tidak | Left empty, the next code of the workspace is used. |

**`BorrowRequest`** — dipakai `POST /library/circulations`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `copy_id` | `Uuid` | ya | — |
| `student_id` | `Uuid` | ya | — |
| `due_on` | `String` | ya | — |

**`ReturnRequest`** — dipakai `POST /library/circulations/{id}/return`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `returned_on` | `Option<String>` | tidak | — |
| `fine_amount_minor` | `Option<i64>` | tidak | — |

**`CreateEbookRequest`** — dipakai `POST /library/ebooks`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `book_id` | `Option<Uuid>` | tidak | — |
| `title` | `String` | ya | — |
| `format` | `String` | ya | — |
| `file_key` | `String` | ya | — |

**`LogReadRequest`** — dipakai `POST /library/ebooks/{id}/read`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `student_id` | `Uuid` | ya | — |

### A.4 DTO response

- **`BookRow`**: `id`, `title`, `author`?, `publisher`?, `published_year`?, `isbn`?, `ddc`?, `created_at`
- **`CopyRow`**: `id`, `book_id`, `barcode`, `status`, `created_at`
- **`CirculationRow`**: `id`, `copy_id`, `student_id`, `borrowed_on`, `due_on`, `returned_on`?, `fine_amount_minor`, `created_at`, `status`
- **`EbookRow`**: `id`, `book_id`?, `title`, `format`, `file_key`, `created_at`

### A.5 Tabel dan kolom

**`lib_book_copies`** — migrasi `20261209000100_fase4_library.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `book_id` | `UUID` | ya | — | — | `lib_catalog_books` |
| `barcode` | `VARCHAR(40)` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'AVAILABLE' | `AVAILABLE`, `LOANED`, `LOST`, `DAMAGED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, barcode)`

**`lib_catalog_books`** — migrasi `20261209000100_fase4_library.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `author` | `VARCHAR(160)` | tidak | — | — | — |
| `publisher` | `VARCHAR(160)` | tidak | — | — | — |
| `published_year` | `SMALLINT` | tidak | — | — | — |
| `isbn` | `VARCHAR(20)` | tidak | — | — | — |
| `ddc` | `VARCHAR(20)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`lib_circulations`** — migrasi `20261209000100_fase4_library.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `copy_id` | `UUID` | ya | — | — | `lib_book_copies` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `borrowed_on` | `DATE` | ya | CURRENT_DATE | — | — |
| `due_on` | `DATE` | ya | — | — | — |
| `returned_on` | `DATE` | tidak | — | — | — |
| `fine_amount` | `NUMERIC(12, 2)` | ya | 0 | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `fine_amount_minor` | `BIGINT` | ya | 0 | — | — |
| `status` | `VARCHAR(16)` | ya | 'LOANED' | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`lib_ebook_read_logs`** — migrasi `20261209000100_fase4_library.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `ebook_id` | `UUID` | ya | — | — | `lib_ebooks` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `read_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`lib_ebooks`** — migrasi `20261209000100_fase4_library.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `book_id` | `UUID` | tidak | — | — | `lib_catalog_books` |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `format` | `VARCHAR(10)` | ya | — | `PDF`, `EPUB` | — |
| `file_key` | `VARCHAR(200)` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `lib_book_copies.book_id` | `lib_catalog_books` | `library` | tidak |
| `lib_circulations.copy_id` | `lib_book_copies` | `library` | tidak |
| `lib_circulations.student_id` | `mod_students` | `students` | ya |
| `lib_circulations.person_id` | `core_persons` | `core` | tidak |
| `lib_ebook_read_logs.ebook_id` | `lib_ebooks` | `library` | tidak |
| `lib_ebook_read_logs.student_id` | `mod_students` | `students` | ya |
| `lib_ebook_read_logs.person_id` | `core_persons` | `core` | tidak |
| `lib_ebooks.book_id` | `lib_catalog_books` | `library` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `LIB_BARCODE_DUPLICATE` | FR-EDU-12 | Barcode eksemplar sudah dipakai. | POST /library/books/{id}/copies |
| `LIB_BARCODE_INVALID` | FR-EDU-12 | Barcode maksimal 40 karakter. | POST /library/books/{id}/copies |
| `LIB_BOOK_NOT_FOUND` | — | Buku tidak ditemukan pada ruang kerja ini. | POST /library/books/{id}/copies; POST /library/ebooks |
| `LIB_COPY_NOT_AVAILABLE` | FR-EDU-12 | Eksemplar tidak ditemukan atau sedang tidak tersedia. | POST /library/circulations |
| `LIB_DUE_PAST` | FR-EDU-12 | Tanggal harus kembali tidak boleh sebelum hari ini. | POST /library/circulations |
| `LIB_FILE_KEY_INVALID` | FR-EDU-12 | file_key wajib diisi, maksimal 200 karakter. | POST /library/ebooks |
| `LIB_FINE_INVALID` | FR-EDU-12 | fine_amount_minor tidak boleh negatif. | POST /library/circulations/{id}/return |
| `LIB_FORMAT_INVALID` | FR-EDU-12 | format harus PDF atau EPUB. | POST /library/ebooks |
| `LIB_ISBN_DUPLICATE` | FR-EDU-12 | Buku dengan ISBN itu sudah ada pada ruang kerja ini. | POST /library/books |
| `LIB_LOAN_NOT_ACTIVE` | FR-EDU-12 | Peminjaman tidak ditemukan atau sudah dikembalikan. | POST /library/circulations/{id}/return |
| `LIB_STUDENT_NOT_FOUND` | — | Siswa tidak ditemukan pada ruang kerja ini. | POST /library/circulations; POST /library/ebooks/{id}/read |
| `LIB_TITLE_INVALID` | FR-EDU-12 | Judul buku wajib diisi, maksimal 200 karakter. | POST /library/books; POST /library/ebooks |
| `LIB_YEAR_INVALID` | FR-EDU-12 | published_year harus 1400-2200. | POST /library/books |

### A.8 Konfigurasi UI web generik

Judul: **e-Perpus** — layar `/library/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `sirkulasi` | Sirkulasi | `lib_circulations` | ya |
| `peminjaman` | Riwayat peminjaman | `lib_circulations` | ya |
| `katalog` | Katalog | `lib_catalog_books` | ya |
| `eksemplar` | Eksemplar | `lib_book_copies` | ya |
| `ebook` | E-book | `lib_ebooks` | ya |

<!-- AUTO:END -->
