# Kuitansi, cetak jadwal, lupa kata sandi, Google Workspace, dan daftar modul situs

## Informasi Task
- ID: 1798062513
- Tugas: permintaan pemilik
- Keputusan terkait: K-85, K-86, K-87, K-88
- Status: DONE
- Dibuat: 2026-12-24T04:48:33+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
- Pembayaran tagihan tidak punya kuitansi bernomor yang bisa dicetak bendahara atau diunduh wali.
- Jadwal hanya bisa dicetak per kelas dan tanpa kop.
- Pengguna yang lupa kata sandi harus dibuatkan akun ulang oleh admin.
- Email Google siswa dan pegawai dikelola di luar aplikasi.
- Daftar modul di edutren-website berbeda dengan aplikasi: kode, nama, bidang, dan 28 tanda "segera hadir" yang tidak diperbarui.

## Fitur/Target
- [x] Kuitansi bernomor per pembayaran: A4, A5, struk 58 dan 80 mm, terbilang, sisa tagihan, QR verifikasi; bendahara mencetak, wali mengunduh dari portal.
- [x] Cetak jadwal satu lembaga (nama atau kode), per kelas, dan per guru, semuanya berkop. Kode guru otomatis dan bisa diubah admin.
- [x] Lupa kata sandi lewat email, dan reset oleh admin lewat link sekali pakai.
- [x] Modul Google Workspace untuk yayasan dan lembaga.
- [x] Daftar modul kedua repo sama dan dijaga uji.

## Solusi & Rencana
- Kuitansi: `mod-invoicing/src/receipts.rs`, `lib/app/screens/invoicing/`, `lib/print/terbilang.ts`, `routes/(public)/verify/[id]/`, migrasi `20261224000147`.
- Jadwal: `mod-academic/src/timetable.rs`, `lib/app/screens/timetable/`, migrasi `20261224000148`.
- Kata sandi: `edutren-core/src/{mailer.rs,auth/password_reset.rs}`, `routes/forgot-password`, `routes/reset-password/[token]`, `routes/users/[id]`, migrasi `20261224000149`.
- Google Workspace: crate `mod-google-workspace`, `edutren-core/src/secret_box.rs`, `lib/app/screens/google-workspace/`, migrasi `20261224000150`, [google_workspace.md](../modules/google_workspace.md).
- Daftar modul: `tools/analysis/gen_module_catalog.py`, `docs/modules/catalog.json`; di edutren-website `packages/data/`.
- Uji: `receipts.rs`, `timetable_board.rs`, `password_reset.rs`, `google_workspace.rs`, `invoiceReceipt.test.ts`, `terbilang.test.ts`, `timetablePrint.test.ts`, `google-workspace/api.test.ts`.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
- Pemeriksaan 28 modul bertanda "segera hadir" di situs: 22 sudah bisa dipakai. Enam tetap "segera hadir":

  | Modul | Sebab |
  |---|---|
  | Pembayaran Online | Baru adapter uji (sandbox); belum ada penyedia pembayaran sungguhan |
  | Anjungan Mandiri | Layar anjungannya belum ada |
  | API & Webhook | Kiriman webhook berhenti di antrean |
  | Konektor Dapodik & EMIS, Notifikasi WhatsApp, Asisten AI | Layanan luarnya belum tersambung |
- Data Google Workspace (koneksi tanpa kunci, domain, izin, pengaturan, akun, grup, pengajuan) ikut cadangan terjadwal dalam kelompok "Persuratan, TTE & modul lain".

- Cadangan otomatis dilengkapi (K-89): semua skema modul, tabel rincian tanpa `scope_id` lewat induknya, dan tabel inti menurut daftar `CORE_TABLES`. Isinya dialirkan ke ZIP; batas 250 MB berlaku pada ukuran ZIP.

- Tindak lanjut tinjauan PR #27: di mode sidecar, `/api/v1/portal/<modul>` (22 modul, termasuk Google Workspace) dan rute publik `payments` (webhook pembayaran dan verifikasi kuitansi) kini diteruskan ke proses modulnya. Layanan `mod-id-cards` juga bisa dijalankan lagi, dan rahasia gateway pembayaran hanya diteruskan ke `mod-invoicing`. Uji di `module-host` menjaga agar rute sidecar sama dengan server tertanam.

### Belum Dikerjakan
- Pemulihan dari ZIP cadangan ruang kerja lewat aplikasi; pemulihan penuh server tetap memakai `pg_dump`.
- Uji dengan Google Workspace sungguhan.

### Kendala & Solusi
- Klaim jadwal cadangan dapat mengunci beberapa ruang kerja tetapi hanya mengerjakan satu, karena subkueri `LIMIT 1 FOR UPDATE` dijalankan ulang per baris. Klaim cadangan, penjadwal, dan outbox kini memakai CTE `MATERIALIZED`.
- Cadangan otomatis lembaga selalu gagal karena membaca kolom `core_institutions.level` yang tidak ada, lalu galatnya ditelan dan membatalkan transaksi. Kolomnya dibetulkan, galat profil tidak lagi ditelan, dan tiap tabel diekspor dalam savepoint; tabel yang gagal tercatat di `skipped_tables` pada `manifest.json`.
- Layanan Google tidak tersedia untuk pengembangan: uji backend dan uji klik memakai tiruan layanan Google di komputer yang sama.

### Hasil Pengujian
- Backend: `cargo fmt` dan `cargo clippy --workspace -D warnings` bersih; `cargo test --workspace` 813 lulus, 0 gagal.
- Web: `check-types` 0 galat, `bun test src/lib` 469 lulus, `bun run build` berhasil. Semua gerbang `tools/analysis` lulus.
- edutren-website: typecheck, uji, dan build berhasil; `apps/api` 63 uji lulus, termasuk migrasi 0016.
- Uji klik pada server lokal, komputer dan HP, terang dan gelap: kuitansi A4, A5, 58 mm, 80 mm (satu halaman), unduhan wali, halaman verifikasi, jadwal per lembaga/kelas/guru, kode guru, lupa kata sandi, link dari admin, dan semua layar Google Workspace.
- Cacat yang ditemukan uji klik dan sudah diperbaiki: bendahara tidak bisa membuka daftar Pembayaran (rute baru `GET /invoicing/payments`); halaman yang dibuka dengan sesi yang sudah dicabut diam kosong, bukan pindah ke `/login`; contoh alamat kop ikut tercetak bila kop belum diisi; hari tanpa pelajaran memakan kertas; pratinjau cetak menempel ke tepi kanan.
- Cadangan terjadwal: ZIP memuat akun milik lembaga itu saja dan tidak memuat kunci akun layanan (`google_workspace.rs`).
- Isi cadangan (`backups.rs`): setiap tabel ikut atau dikecualikan dengan sengaja, satu ruang kerja saja, tanpa rahasia; lulus juga dengan peran `edutren_app` yang tunduk RLS. 400 ribu baris menjadi ZIP 29 MB dengan memori puncak 81 MB.
- Belum diuji: Google Workspace sungguhan dan printer termal.
