# UI lengkap semua modul dan persona dengan data contoh (tanpa server)

## Informasi Task
- ID: 1796941466
- WP: — (permintaan pemilik; mendahului WP-8.1–WP-8.4 UI dengan data contoh)
- Tugas terkait: T-110, T-111, T-112, T-113, T-260, T-261 (UI ini menjadi rujukan implementasinya)
- Status: DONE
- Dibuat: 2026-12-11T05:24:26+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
Pemilik meminta UI lengkap tanpa akses server: semua modul, semua status, semua kondisi, untuk
panel admin, guru, siswa, dan wali. Spesifikasi per modul ada di `docs/modules/` (task 1796934112).

## Fitur/Target
- [x] Skema UI dibangkitkan dari kode: `tools/analysis/gen_demo_schema.py` → `frontend/apps/web/src/lib/demo/data/schema.generated.ts` (34 modul, 133 tabel).
- [x] Data contoh berelasi dan deterministik (SSR = klien), status lengkap per entitas.
- [x] Alur status + aksi baris untuk 63 tabel bertatus (izin per aksi mengikuti `ROLE_GRANTS`, efek lintas modul lewat persetujuan).
- [x] Halaman generik: daftar (tab status, cari, filter, seleksi massal, muat berikutnya, impor, ekspor, arsip), detail (aksi, alur status, tab anak, riwayat audit), form (validasi, galat per field, konfirmasi keluar).
- [x] Semua kondisi via `?kondisi=` dan panel demo: memuat, kosong, galat, tanpa izin, luring, modul nonaktif, lambat.
- [x] 19 layar khusus modul + 19 panel detail.
- [x] Halaman inti admin (ruang kerja, pengguna, peran, katalog modul, domain + Cloudflare, server, audit, notifikasi, pengaturan, profil).
- [x] Ruang guru, portal siswa, portal wali, halaman publik, alur akun, galeri kondisi.
- [x] Gerbang: `bun run check-types`, `bun run build`, uji SSR semua rute, uji peramban klien `/demo`.

## Solusi & Rencana
- UI berada di `frontend/apps/web` rute `/demo/*` agar memakai dependensi dan CSP yang sama serta langsung
  dapat diakses lewat deploy yang ada. Layout root melewati header/hidrasi sesi untuk `/demo`
  (`src/routes/+layout.svelte`); halaman lama tidak berubah.
- Data diakses lewat `src/lib/demo/data/api.ts` (bentuk mengikuti endpoint target); mengganti ke API nyata
  cukup di lapisan ini. `createQuery` menerima hasil sinkron maupun `Promise`.
- Kolom/tabel yang belum ada di database ditandai `target` (`schema.extra.ts`): `mod_students` (NISN, NIS,
  jenis kelamin, agama, alamat, rombel, tanggal masuk), `mod_employees` (NIP, NUPTK, jenis kepegawaian,
  kontak), status untuk surat/peminjaman/penempatan/jurnal PKL/penjualan/penilaian, `mod_invoices`
  (judul, jatuh tempo), tabel `ppdb_waves`, `ppdb_applications`, `lms_submissions`, `core_notifications`,
  `core_announcements`. Ini daftar kerja backend untuk WP-8.x.
- Dokumentasi teknis: `frontend/apps/web/src/lib/demo/README.md`.

## Isi yang dibangun (ringkas)
- 88 halaman rute + 6 layout di `src/routes/demo/`; 191 berkas (~18,6 ribu baris) di `src/lib/demo/`.
- 150 layar modul (124 di menu, 26 tab anak) mencakup 132 dari 133 tabel modul. `saf_evote_ballots`
  sengaja tanpa daftar (surat suara anonim; hanya rekap hasil).
- Layar khusus: tagihan massal, laporan keuangan, loket dompet, saldo stok, kasir (tunai/QRIS/kartu/sidik
  jari, mode luring), pipeline rekrutmen, kalender cuti, kotak persetujuan, desainer & cetak kartu,
  sirkulasi perpustakaan, jadwal pekanan, buku nilai, rekap presensi, hunian asrama, generator modul ajar,
  dasbor PDDIKTI, BKD dosen, papan naskah jurnal.
- Portal: ruang ujian siswa (token, tata tertib, navigasi soal, ragu-ragu, timer, anti-curang, kirim/hasil),
  bilik e-vote, alur bayar wali (VA/QRIS/dompet; berhasil, belum bayar, kedaluwarsa, gagal, PIN salah,
  saldo kurang), izin sakit/izin & izin asrama ber-QR, PPDB 5 langkah + cek status, verifikasi dokumen.

## Progress
### Sudah Dikerjakan
- Semua target di atas.

### Belum Dikerjakan / catatan
- Kolom/tabel `target` perlu migrasi dan endpoint di WP-8.x sebelum UI dihubungkan ke API.
- Uji peramban memakai skrip CDP sendiri (`cdp-monkey.mjs`, Chrome headless), bukan Playwright.

## Riwayat Pengerjaan
- 2026-12-11T05:24:26+07:00 — Fondasi dan rute generik; check-types 0 galat; SSR smoke 200.
- 2026-12-11T10:39:14+07:00 — Layar khusus, panel, admin inti, guru, siswa, wali, publik, akun, galeri. Gerbang:
  - `bunx svelte-check` (apps/web) → `COMPLETED 723 FILES 0 ERRORS 0 WARNINGS`.
  - `bun run check-types` (frontend) → `Tasks: 5 successful, 5 total`.
  - `bun run build` (frontend) → `Tasks: 2 successful, 2 total`.
  - Uji SSR (`node build` + penjelajah tautan `/demo`, maks. 2 contoh per pola): 763 halaman, 533 pola
    rute unik, semuanya HTTP 200; satu-satunya temuan adalah `/demo/kondisi` yang sengaja menampilkan
    state galat.
  - Matriks kondisi 9 halaman × 7 kondisi: semua lolos (form tambah + `kosong` tetap menampilkan form, benar).
  - Halaman lama (`/`, `/login`, `/activate`, `/setup`, `/apps`, `/modules/students`) tetap 200 dengan header.
  - `python tools/analysis/gen_module_specs.py --check` → `34/34 modul; 0 masalah`.
  - Tab detail lewat `?tab=` (19 panel, riwayat, tab anak) untuk satu baris per layar generik: 210 tab,
    semuanya HTTP 200 tanpa galat; log server bersih.
- 2026-12-11T15:05:00+07:00 — Uji peramban klien (Chrome headless + CDP, 4 worker) terhadap build produksi:
  590 uji halaman, 5667 klik tombol/dialog/navigasi, **0 galat runtime**, 0 dialog bawaan peramban.
  5 halaman sempat ditandai "tidak terhidrasi" karena jeda 80 ms terlalu pendek saat 4 worker berjalan;
  kelimanya diuji ulang sendiri-sendiri dan semuanya terhidrasi normal (0 galat).
- 2026-12-11T15:05:00+07:00 — Image `localhost/edutren-selfhosted-web:demo` dibangun dan container
  `edutren-selfhosted-web-1` dipasang ke image itu (rollback: `:pre-demo`). Health check diganti
  `wget -q -O /dev/null http://127.0.0.1:3000/login` karena bentuk `node -e` sebelumnya salah kutip.
  `/demo`, `/demo/admin`, `/demo/guru`, `/demo/siswa`, `/demo/wali`, `/demo/publik`, `/login` → 200.
- 2026-12-11T15:20:00+07:00 — Akses Tailscale: `tailscale serve` memetakan `/` → web (3096) dan
  `/api` → `http://127.0.0.1:8095/api` (API). Tanpa pemetaan `/api`, seluruh path `/api/*` jatuh ke
  container web dan 404, sehingga aplikasi nyata tidak bisa memanggil API dari peramban.
  Diverifikasi: `/demo*`, `/login`, dan `/api/v1/setup` semua 200 lewat
  `https://desktop-8ipfilb.tailc45f49.ts.net`.
