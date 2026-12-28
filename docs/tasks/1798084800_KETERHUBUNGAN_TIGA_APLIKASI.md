# Keterhubungan edutren, edutren-website, dan edutren-mobile

## Informasi Task
- ID: 1798084800
- Tugas: permintaan pemilik
- Keputusan terkait: K-90, K-91, K-92, K-93, K-94
- Status: DONE
- Dibuat: 2026-12-24T11:00:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
Kajian dengan menjalankan ketiga aplikasi menemukan 18 sambungan yang ada kodenya tetapi tidak berfungsi, antara lain:
- Aplikasi HP: menu sama untuk semua peran sehingga banyak yang ditolak server, presensi tidak tercatat, formulir memuat isian kode, push tidak pernah terkirim.
- Web: masuk dengan Google, Microsoft, dan Akun Edutren hanya tampil pada domain khusus; pendaftar daring tidak pernah menjadi siswa.
- Situs: demo mengirim alamat rekaan; modul berbayar dan izin aplikasi mitra tidak berpengaruh di instalasi.
- Webhook hanya dicatat, tidak dikirim.

## Fitur/Target
- [x] HP: menu per peran, presensi dengan pemeriksaan jarak, klaim dengan foto, cuti, persetujuan, isi saldo, kartu QR, PDF tanda tangan, pindah ruang kerja, push.
- [x] Web: penyedia masuk diatur dari Pengaturan tanpa domain khusus, lokasi presensi, pencarian NIK, tombol sesuai peran.
- [x] PPDB: gelombang bisa dibuka, pendaftar menerima kabar status, diterima menjadi siswa dengan satu tombol.
- [x] Lisensi: modul berbayar ditegakkan saat memasang; API baca untuk aplikasi mitra.
- [x] Webhook terkirim dengan tanda tangan dan pengulangan.
- [x] Demo berisi data contoh menurut jenis lembaga, atau dicatat bila server demo belum ada.
- [x] Pemasang membuat kunci tanda tangan sendiri.

## Solusi & Rencana
- Backend: `mod-attendance/src/self_service.rs`, `mod-students/src/{admission,ppdb}.rs`, `mod-services/src/open_api.rs`, `edutren-core/src/{partner_api,license,notifications,mobile,sso,dev_seed}.rs`, `bins/edutren-server/src/{notifications,installer,seed}.rs`, migrasi `20261224000151` sampai `20261224000153`.
- Web: `lib/app/{AttendanceLocationCard,SignInProvidersCard,AdmissionForm}.svelte`, `lib/server/native-client.ts`, `routes/(public)/admission`.
- edutren-mobile: `components/SduiScreen.tsx`, `app/`, `lib/`.
- edutren-website: `apps/api/src/{license,settings}.rs`, `apps/api/src/routes/info.rs`, halaman demo dan pengaturan fitur.
- Uji: `tests/tenant/tests/connected_flows.rs`, `mobile_bootstrap.rs`, `sso_upstream.rs`, `native-client.test.ts`; di edutren-mobile `format`, `qr`, `sdui`.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
- Data contoh: tiap akun staf punya data pegawai, dan akun wali terhubung ke siswa yang punya tagihan.

### Belum Dikerjakan
- Uji di HP sungguhan. Alat emulator tidak bisa dijalankan pada sesi ini.
- Push ke HP sungguhan: butuh `google-services.json` dan kredensial push di EAS milik pemilik.
- Server demo, DNS, dan `DEMO_SANDBOX_*`.
- Masuk dengan Google dan Microsoft memakai kredensial sungguhan.

### Kendala & Solusi
- Perpanjangan sesi web tiap 15 menit memindahkan pengguna ke ruang kerja pertamanya. Ruang kerja kini ikut dikirim saat memperpanjang.
- Gelombang PPDB tidak punya cara dibuka. Ditambah rute dan tombol status.
- Galat 500 tidak muncul di log karena saringan bawaan. Saringannya kini mencakup `warn` dari semua bagian.
- Izin mitra untuk lembaga di bawah yayasan tidak ikut dalam laporan lisensi. Kini ikut lewat token yayasan.
- Pencarian NIK gagal bila tempat lahir kosong. Kolomnya kini boleh kosong.

### Hasil Pengujian
- Backend: `cargo fmt` dan `cargo clippy --workspace --all-targets -D warnings` bersih, juga tanpa kode modul; `cargo test --workspace` 845 lulus, 0 gagal.
- Web: `check-types` 0 galat, 473 uji lulus, build berhasil. Semua gerbang `tools/analysis` lulus.
- edutren-mobile: 25 uji lulus, pemeriksaan tipe bersih.
- edutren-website: uji API 65 lulus, dashboard 21, admin 17.
- Uji nyata dengan server, basis data, dan peramban:
  - 9 peran di aplikasi HP (versi web dari kode yang sama) tanpa akses ditolak dan tanpa galat; 32 langkah alur HP lulus.
  - PPDB dari formulir publik sampai menjadi siswa; masuk dengan Akun Edutren dari situs.
  - Modul berbayar ditolak, dibayar di situs, lalu terpasang tanpa menunggu; kunci mitra hanya membaca data yang diizinkan.
  - Demo untuk lima jenis lembaga; permintaan tanpa server demo tercatat dan emailnya terkirim.
  - Push sampai ke penerima tiruan hanya untuk penyetuju, dan token HP yang hilang terhapus.
- Webhook: antrean, percobaan ulang, dan pencatatan galat diuji di server; pengiriman dan tanda tangannya diuji ke penerima lokal lewat uji unit.
