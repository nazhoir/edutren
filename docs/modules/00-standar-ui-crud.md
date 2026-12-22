# Standar Bersama: Halaman, UI, Form, Tombol, CRUD, dan Operasi Massal

Berlaku untuk **semua 63 modul**. Dokumen modul (`<kode>.md`) hanya menulis hal yang khusus
modul itu; semua yang tidak disebut di dokumen modul mengikuti standar ini.

Rujukan yang diselaraskan: `DESIGN.md` (arah visual, aksesibilitas), `GUIDELINE.md` §7 API,
§8 keamanan, §10 frontend, blueprint `docs/system-analysis/08-modular-platform-blueprint.md`
§9.2–9.4, dan skema manifest `docs/system-analysis/specs/module-manifest.schema.json`
(`ui.web.pages[].type`). Bila standar ini bertentangan dengan kode, **kode benar** dan dokumen
ini diperbaiki (AGENTS.md §4).

---

## 0. Cara Membaca Spesifikasi Modul

| Istilah | Arti |
|---|---|
| **Ketentuan** | Perilaku yang wajib ada pada modul (target produk). Bagian 1–14 dokumen modul. |
| **Status Ada** | Sudah ada di kode dan terverifikasi lewat Lampiran A (dibangkitkan dari kode). |
| **Status Sebagian** | Backend ada tetapi UI belum, atau sebaliknya, atau baru sebagian aturan. |
| **Status Belum** | Ketentuan belum dibangun. Setiap baris Belum adalah gap yang dirangkum di bagian 14. |
| **Tidak boleh** | Operasi sengaja dilarang (mis. menghapus transaksi keuangan); alasannya ditulis. |
| **Lampiran A** | Fakta kode (endpoint, DTO, tabel, enum, FK, kode galat, UI generik) dibangkitkan `tools/analysis/gen_module_specs.py`. Tidak diedit manual. |

Penamaan endpoint di dokumen memakai `METHOD /path` tanpa prefix `/api/v1`
(mis. `POST /invoicing/{id}/pay` = `POST /api/v1/invoicing/{id}/pay`). Endpoint berstatus Belum
ditulis dengan awalan "target" dan mengikuti konvensi §8.

ID lokal per dokumen: `F-nn` fitur, `H-nn` halaman, `FM-nn` form, `A-nn` aksi, `B-nn` operasi
massal, `R-nn` aturan bisnis, `G-nn` gap.

---

## 1. Navigasi dan Shell

1. Menu kiri dikelompokkan **Modul Inti** lalu **Plugin**, di dalamnya per kategori dengan urutan
   `ModuleCategory::rank()` (Keuangan → Operasional → SDM → Tata Kelola → Web & Pembelajaran →
   Pendidikan → Perguruan Tinggi). Hanya modul yang aktif di ruang kerja yang tampil
   (`GET /auth/me` → `enabled_modules`).
2. Rute web modul: `/modules/<kode>` (beranda modul atau daftar entitas utama),
   `/modules/<kode>/<entitas>` (daftar), `/modules/<kode>/<entitas>/baru` (form tambah bila tidak
   memakai drawer), `/modules/<kode>/<entitas>/<id>` (detail), `/modules/<kode>/<entitas>/<id>/ubah`.
   Rute portal wali/siswa: `/portal/<kode>/...`. Rute publik: `/situs/...` (website) dan halaman
   verifikasi dokumen.
3. Breadcrumb: `Beranda › <Kategori> › <Nama Modul> › <Entitas> › <judul data>`.
4. Judul halaman 20px, satu keputusan utama per layar (DESIGN §Komposisi).
5. Terminologi mengikuti jenis lembaga (siswa/santri/mahasiswa/peserta) lewat
   `@edutren/i18n-terms` dan `terminology` di `GET /auth/me` (T-263). Dokumen modul memakai istilah
   baku "siswa" dan "pegawai/GTK".
6. Navigasi hanya ke halaman yang benar-benar ada; menu modul tanpa UI tidak boleh menuju tautan mati.

## 2. Jenis Halaman

Jenis sama dengan manifest `ui.web.pages[].type`.

| Jenis | Kegunaan | Anatomi wajib |
|---|---|---|
| `list` | Daftar entitas | judul + tombol primer, FilterBar, pencarian, DataTable, aksi baris, bar aksi massal, paginasi keyset, state kosong/memuat/gagal |
| `detail` | Satu data dan relasinya | header (judul, StatusBadge, metadata), tombol aksi kontekstual, tab Ringkasan, tab relasi, tab **Riwayat** (audit), tab Lampiran bila ada berkas |
| `form` | Tambah/ubah | field berlabel, validasi klien = server, tombol Simpan/Batal, peringatan keluar bila ada perubahan |
| `dashboard` | Ringkasan angka + pintasan | kartu angka (label + nilai), daftar tugas tertunda, tautan ke list terfilter |
| `report` | Laporan/cetak | parameter laporan, pratinjau, unduh PDF/CSV/XLSX |
| `custom` | Kasus khusus (kanvas kartu, jadwal, kanban, kasir) | tetap memakai komponen baku dan aturan aksesibilitas |

## 3. Komponen Baku (`@edutren/ui`, T-260)

`DataTable`, `FilterBar`, `SearchBox`, `EntityPicker`, `FormField`, `MoneyInput`, `DateInput`,
`StatusBadge` (teks, bukan hanya warna), `ConfirmDialog`, `Drawer`, `Timeline` (audit),
`FileUploader`, `ApprovalPanel`, `ImportWizard`, `ExportMenu`, `BulkActionBar`, `EmptyState`,
`LoadingState`, `ErrorState`, `Notice`. Komponen yang sudah ada saat ini: `EmptyState`,
`LoadingState`, `ErrorState` (Ada); sisanya Belum (T-260).

## 4. Halaman Daftar (list)

| Elemen | Ketentuan |
|---|---|
| Kolom | Urut: identitas utama (nomor/kode/nama) → relasi (nama, bukan UUID) → nilai → status → tanggal. Maksimal 7 kolom di layar lebar; sisanya di detail. |
| Format | Uang `Rp 1.500.050,50` dari kolom `*_minor` ÷ 100; tanggal `11 Des 2026`; waktu zona lembaga (`core_institutions.timezone`); NIK dimasker bila pengguna tidak berizin melihat (§11). |
| Pencarian | Satu kotak cari (debounce 300 ms, minimal 2 karakter) atas kolom identitas yang disebut dokumen modul. Target API: parameter `q`. |
| Filter | Minimal filter status (bila entitas punya status) dan rentang tanggal; filter relasi memakai `EntityPicker`. Filter aktif tampil sebagai chip yang dapat dihapus. Target API: parameter bernama sama dengan kolom. |
| Urutan | Default terbaru dulu (`id` UUIDv7 menurun). Kolom yang dapat diurut disebut dokumen modul. |
| Paginasi | Keyset: `?cursor=<id>&limit=`; UI meminta 50 baris dan menampilkan tombol "Muat berikutnya" selama `meta.has_more` (T-103). Tidak ada `OFFSET`. |
| Pilih baris | Checkbox per baris + "pilih semua di halaman"; memunculkan `BulkActionBar` (§9). |
| Aksi baris | Maksimal dua tombol terlihat (aksi paling sering), sisanya di menu "Lainnya". |
| State | Kosong: menyebut alasan + tombol tindakan ("Belum ada tagihan. Tambah tagihan pertama."). Memuat: kerangka tabel. Gagal: pesan `AppError.message` + tombol "Coba lagi". |
| Responsif | < 640px tabel berubah menjadi kartu (identitas, status, nilai utama, aksi). |

## 5. Halaman Detail

1. Header: judul (nomor/nama), `StatusBadge`, metadata (dibuat oleh/pada, relasi utama sebagai tautan).
2. Tombol aksi kontekstual sesuai status (§7); aksi yang tidak berlaku pada status saat ini tidak tampil.
3. Tab **Ringkasan**: semua field entitas yang dapat dibaca.
4. Tab relasi: anak entitas (mis. item tagihan, pembayaran) sebagai DataTable mini.
5. Tab **Riwayat**: `Timeline` dari `GET /audit-logs?entity_id=<id>` (T-070; khusus izin `Manage`),
   pengguna tanpa izin melihat riwayat status saja.
6. Slot ekstensi: modul lain dapat menambah tab (mis. `student.detail.tabs`) bila kedua modul aktif (T-262).

## 6. Form dan Input

| Tipe input | Dipakai untuk | Ketentuan |
|---|---|---|
| Teks | nama, judul, kode | `maxlength` = batas kolom DB; kode otomatis huruf kapital bila kolom kode. |
| Area teks | catatan, isi, alasan | batas karakter tampil di bawah field. |
| Angka | skor, jumlah unit | `min`/`max` sesuai aturan; bilangan bulat bila kolom integer. |
| Uang (`MoneyInput`) | semua `*_minor` | pengguna mengetik rupiah; dikirim sebagai sen (`i64`). Tidak memakai `f64` (GUIDELINE §5, T-100). |
| Tanggal/waktu | `*_date`, `*_on`, `*_at` | tanggal ISO `YYYY-MM-DD`, waktu RFC 3339 dengan zona lembaga. Validasi rentang (selesai > mulai). |
| Pilihan (select) | kolom ber-`CHECK ... IN (...)` | opsi = nilai yang diizinkan DB (Lampiran A.5), label berbahasa Indonesia. |
| `EntityPicker` | semua kolom `*_id` relasi | cari nama/NIK/kode; **tidak pernah meminta UUID mentah** (GUIDELINE §10.6, T-110). |
| Berkas (`FileUploader`) | `*_key`, nota, lampiran | unggah ke penyimpanan, kirim kunci; tipe & ukuran dibatasi; pratinjau. |
| JSON terstruktur | `options`, `answer_key`, `result`, `layout` | editor terstruktur (daftar opsi, tabel nilai), bukan teks JSON mentah. |
| Saklar | boolean | label menyatakan keadaan aktif ("Bagikan ke wali"). |

Ketentuan umum form:
1. Form tambah memakai `Drawer` bila ≤ 8 field, halaman `form` bila lebih.
2. Field wajib ditandai `*` dan `aria-required`; urutan field mengikuti urutan baca dokumen sumber.
3. Validasi klien memakai skema Zod di `@edutren/schemas` yang **identik** dengan aturan server.
   Galat server (`AppError` + `FieldError`) ditampilkan di field terkait; galat umum di atas form.
4. Tombol: **Simpan** (primer), **Batal** (sekunder). Tombol nonaktif dan berlabel "Menyimpan…"
   selama permintaan. Operasi uang mengirim `Idempotency-Key` (GUIDELINE §7.4).
5. Peringatan keluar halaman bila ada perubahan belum disimpan.
6. Form ubah menampilkan nilai saat ini dan hanya mengirim field yang berubah (`PATCH`).
7. Data orang (siswa, pegawai, wali) tidak diketik ulang: pilih orang lewat NIK (§11).

## 7. Tombol dan Aksi

| Tombol baku | Lokasi | Ketentuan |
|---|---|---|
| **Tambah** | kanan atas list | izin tulis modul; membuka form tambah. |
| **Impor** | menu list | izin tulis; membuka `ImportScreen` (§9.1). |
| **Ekspor** | menu list | izin baca; mengikuti filter aktif (§9.2). |
| **Ubah** | detail, aksi baris | hanya pada status yang dapat diubah. |
| **Arsipkan / Pulihkan** | detail, aksi baris, massal | data master; konfirmasi. |
| **Hapus** | detail (hanya draft) | konfirmasi menyebut nama data; tidak tersedia untuk transaksi final. |
| **Transisi status** (Ajukan, Setujui, Tolak, Buka, Tutup, Batalkan, Terbitkan) | detail, aksi baris | label kata kerja; konfirmasi bila tidak dapat dibalik; alasan wajib untuk Tolak/Batalkan. |
| **Cetak / Unduh PDF** | detail | dokumen bersegel memakai `sign`. |

Aturan tampil:
1. Tombol **tidak tampil** bila pengguna tidak punya izin; **tampil nonaktif dengan alasan** bila
   izin ada tetapi status data tidak mengizinkan.
2. Izin diketahui dari peran aktif. Target: `GET /auth/me` mengembalikan `permissions` hasil
   `ROLE_GRANTS` (Belum, lintas modul) agar UI tidak menebak dari kode peran.
3. Aksi berisiko (uang, penghapusan, keputusan final) memakai `ConfirmDialog` yang menyebut objek
   dan akibatnya, mis. "Bayar Rp 150.000 untuk INV-2026-0001?".
4. Setelah aksi berhasil: `Notice` singkat, data dimuat ulang, fokus kembali ke baris terkait.

## 8. CRUD dan Penghapusan

Konvensi endpoint (untuk status Belum; endpoint yang sudah ada tidak diganti, GUIDELINE §7):

| Operasi | Endpoint | Ketentuan |
|---|---|---|
| Daftar | `GET /<prefix>/<entitas>` | keyset, `q`, filter; izin baca modul. |
| Detail | `GET /<prefix>/<entitas>/{id}` | 404 bila di luar scope tenant. |
| Buat | `POST /<prefix>/<entitas>` | izin tulis; audit. |
| Ubah | `PATCH /<prefix>/<entitas>/{id}` | parsial; hanya status yang mengizinkan; audit `before/after`. |
| Arsip | `POST /<prefix>/<entitas>/{id}/archive`, `.../restore` | kolom `archived_at`; data arsip tidak tampil di daftar bawaan (filter "Tampilkan arsip"). |
| Hapus | `DELETE /<prefix>/<entitas>/{id}` | **hanya** draft yang belum pernah diajukan/dipakai; selain itu 409. |
| Aksi | `POST /<prefix>/<entitas>/{id}/<aksi>` | transisi status; `UPDATE … WHERE status = <asal>` agar aman dari balapan. |

Kebijakan per jenis data:
1. **Data master** (siswa, pegawai, buku, barang, akun): tidak dihapus fisik; arsip.
2. **Transaksi keuangan** (tagihan, pembayaran, jurnal, dompet, POS, gaji): **tidak boleh** diubah
   atau dihapus setelah final; koreksi lewat transaksi balik (void, credit note, jurnal balik,
   refund) — BR-FIN-01.
3. **Dokumen resmi** (SK, surat bernomor, dokumen bertanda tangan, rapor terbit): tidak boleh diubah;
   koreksi = terbitkan ulang dengan nomor baru dan tandai yang lama dicabut.
4. **Catatan sensitif** (BK, kesehatan, pelanggaran): tidak dihapus; akses dibatasi (K-19).
5. **Draft**: boleh diubah dan dihapus sampai diajukan.

Setiap tulis dicatat audit gateway (`module_guard`, T-070); dokumen modul menyebut aksi audit
domain tambahan bila ada.

## 9. Operasi Massal (Bulk)

### 9.1 Impor
1. Format XLSX dan CSV UTF-8 (pemisah `,` atau `;` dideteksi). Judul kolom = label Indonesia pada
   templat; nama field API juga diterima.
2. Tombol **Unduh templat Excel** menghasilkan tiga lembar: **Panduan** (cara mengisi, arti tiap
   kolom, contoh), **Data** (tabel kosong dengan daftar pilihan di sel), **Referensi** (pilihan tetap
   dan data yang sudah ada, mis. rombel atau pegawai).
3. Relasi ditulis dengan **nama** dari lembar Referensi, bukan ID. Nama ganda diberi pembeda.
4. Alur `ImportScreen`: unduh templat → unggah dan periksa per baris (belum menyimpan) → simpan
   baris yang benar. Baris bermasalah bisa diunduh dengan kolom "Keterangan impor", diperbaiki, lalu
   diunggah lagi.
5. Impor hanya **menambah** data. Data yang sudah ada tidak diubah.
6. Batas 5.000 baris per berkas. Tabel dengan endpoint massal (`batch`) dikirim 500 baris per
   transaksi; tabel lain disimpan baris per baris lewat endpoint tambah biasa dengan kunci
   idempoten, jadi melanjutkan unggahan yang terputus tidak menggandakan data.
7. Tabel didaftarkan di `frontend/apps/web/src/lib/app/import/specs.ts`. Kolomnya diambil dari
   formulir tambah; kolom yang tidak disimpan server saat membuat data wajib masuk `omit`.
   `import.test.ts` memeriksa setiap tabel terdaftar.
8. API massal: `POST /<prefix>/<entitas>/import?dry_run=true|false`, body `{"rows": [...]}`, jawaban
   `ImportReport` (`edutren_core::bulk_import`). Satu baris salah membatalkan seluruh batch.

### 9.2 Ekspor
1. Format CSV, XLSX, dan PDF (untuk cetak). Mengikuti filter + pencarian aktif.
2. Kolom = kolom tabel + kolom tambahan yang disebut dokumen modul; relasi diekspor sebagai nama/kode.
3. Nama berkas `<kode-modul>-<entitas>-<YYYYMMDD>.csv`. NIK dan data sensitif dimasker sesuai izin.
4. > 10.000 baris diproses di latar (pekerjaan + notifikasi unduhan, T-113).
5. Target API: `GET /<prefix>/<entitas>/export?format=csv|xlsx|pdf&<filter>`.

### 9.3 Aksi massal
1. Dipicu dari `BulkActionBar` setelah memilih baris (maksimal 500 baris per aksi).
2. Konfirmasi menyebut jumlah dan akibat ("Arsipkan 12 barang?").
3. Diproses per baris: hasil "berhasil N, gagal M" + daftar alasan gagal; satu baris gagal tidak
   membatalkan yang lain kecuali dokumen modul menyatakan semua-atau-tidak-sama-sekali.
4. Target API: `POST /<prefix>/<entitas>/bulk` dengan `{action, ids[], payload}`.

## 10. Hak Akses di UI

1. Izin backend: `Permission` (`edutren-core/src/permissions.rs`): `Manage`, `Approve`, `FinanceRead`,
   `FinanceWrite`, `HrRead`, `HrWrite`, `AcademicRead`, `AcademicWrite`, `CounselingRead`,
   `CounselingWrite`, `ContentPublish`, `PortalSelf`, `SelfService`. Peran → izin: `ROLE_GRANTS`.
2. Peran yang dapat diberikan mengikuti modul aktif (`GET /roles`, `edutren-shared/src/roles.rs`).
3. Konteks wali/siswa hanya `PortalSelf`/`SelfService` dan hanya rute `/portal/*`.
4. Endpoint baca yang saat ini hanya butuh login (tanpa izin baca khusus) ditandai di dokumen modul;
   ketentuannya: baca memakai izin `*Read` modul terkait (gap lintas modul, lihat bagian 14 tiap modul).

## 11. Data Orang dan NIK

1. Keputusan pemilik 2026-12-11: **NIK wajib untuk setiap pengguna** dan menjadi kunci orang lintas
   modul (`core_users.nik`, `core_persons`, migrasi `20261210000023_user_nik.sql`).
2. Form modul yang menyangkut orang (siswa, pegawai, wali, pelamar, penerima kartu, pemilik dompet)
   memakai `EntityPicker` **cari berdasarkan NIK atau nama** dan menyinkronkan data dari data orang;
   nama dan tanggal lahir tidak diketik ulang di tiap modul.
3. Bila NIK belum ada: tombol "Daftarkan orang baru" membuka form data orang (NIK, nama, tempat/tanggal
   lahir, jenis kelamin) sekali saja.
4. NIK ditampilkan termasker (`3201********0001`) bagi pengguna tanpa izin `Manage`/`HrRead`/
   `AcademicRead` sesuai konteks; helper masking terpusat masih Belum (GUIDELINE §8.4).

## 12. Uang, Angka, dan Waktu

1. Uang disimpan sebagai `BIGINT` satuan sen (`*_minor`). UI menampilkan rupiah.
2. Skor/nilai memakai `NUMERIC`; ditampilkan maksimal dua desimal.
3. Semua tanggal disimpan UTC (`TIMESTAMPTZ`) atau `DATE`; tampil di zona lembaga.

## 13. Audit dan Notifikasi

1. Semua tulis sukses diaudit gateway (`API_<METHOD>`, `api:<modul>`) dengan pelaku, IP, payload
   tersensor, dan data sesudah (T-070). Audit domain (dengan nama aksi khusus) disebut per modul.
2. Tab Riwayat di halaman detail menampilkan audit entitas.
3. Notifikasi in-app/e-mail/push: **Belum** (T-113). Dokumen modul menyebut kejadian yang harus
   memicu notifikasi bila pusat notifikasi tersedia.

## 14. Aksesibilitas dan Responsif

Mengikuti `DESIGN.md`: elemen semantik, nama yang dapat diakses, fokus teal 2px, target sentuh
44px, status berbasis teks, state kosong/memuat/gagal menyebut alasan dan tindakan.

## 15. Mobile dan Portal

1. Layar mobile hanya untuk kerja lapangan (presensi, dompet, kasir, persetujuan, e-card, nota).
   Target: layar dirender dari manifest (SDUI, T-271).
2. Portal wali/siswa (`/portal/*`): hanya data milik sendiri/anak, tanpa aksi staf (T-112).

## 16. Definisi Selesai UI Modul

Sebuah modul dinyatakan selesai di UI bila:
1. Semua halaman berstatus Belum di bagian 5 dokumen modul sudah ada.
2. Setiap entitas memenuhi baris matriks CRUD (bagian 9) kecuali yang bertanda Tidak boleh.
3. Tidak ada input UUID mentah; semua relasi memakai `EntityPicker`.
4. Daftar punya pencarian, filter status, paginasi keyset, ekspor; data master punya impor.
5. Tombol mengikuti izin (§7, §10); aksi berisiko memakai konfirmasi.
6. State kosong/memuat/gagal dan aksesibilitas lulus uji konformansi UI (T-264).
7. `python tools/analysis/gen_module_specs.py --check` lulus.
