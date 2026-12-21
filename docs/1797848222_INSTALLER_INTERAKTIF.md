# install.sh interaktif dan pemasangan ulang yang rapi

## Informasi Task
- ID: 1797848222
- Tugas: permintaan pemilik (2026-12-21): "install.sh belum interaktif seharusnya ketika jalankan bash install.sh langsung meminta key dan lain-lain tanpa perlu isi manual", ditambah log pemasangan di server AWS (Debian 13): alamat terdeteksi `http://172.31.10.127:3000` (IP privat) dan "Error: DATABASE_URL tidak ditemukan di /etc/edutren/edutren.env".
- Status: DONE
- Dibuat: 2026-12-21T17:17:23+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `feat/interactive-installer`)

## Deskripsi Permasalahan
- `install.sh` tidak bertanya apa pun; Node.js, alamat, dan admin pertama harus lewat opsi atau langkah manual, dan `/setup` terbuka untuk siapa pun yang lebih dulu membukanya.
- Alamat bawaan diambil dari `hostname -I`; di server cloud itu IP privat.
- Berkas env yang sudah ada tetapi tidak lengkap membuat `edutren-server install` berhenti.
- Pemasangan ulang mencetak `useradd: user 'edutren' already exists` dan peringatan modul embedded/sidecar yang tidak relevan, serta `Failed to reset failed state` pada pemasangan baru.
- Ditemukan saat uji: `--license-public-key` menolak bentuk PASERK `k4.public.…` yang justru diterbitkan layanan lisensi, jadi pemasangan baru dari rilis v0.1.0 gagal di langkah itu; pemasangan ulang saat layanan berjalan gagal dengan "Text file busy".

## Fitur/Target
- [x] `install.sh` bertanya dari terminal (`/dev/tty`): pasang ulang, Node.js, alamat publik, kunci publik lisensi bila tidak bisa diambil (wajib, divalidasi), akun admin pertama (kata sandi tanpa gema, diulang, dicek panjang dan tidak sama dengan email/NIK), ringkasan sebelum memasang
- [x] Admin pertama dibuat lewat `POST /api/v1/setup` di `127.0.0.1:8080` setelah API siap; jawaban API (berisi token login) tidak ditampilkan; kata sandi ditolak API → ditanya ulang (maks 3 kali)
- [x] Mode non-interaktif: `-y`/`--non-interactive`, `--admin-name`, `--admin-email`, `--admin-nik`, `--no-admin`, `EDUTREN_ADMIN_PASSWORD` (kata sandi tidak pernah lewat opsi)
- [x] IP publik: IP publik di kartu jaringan, lalu metadata cloud (AWS IMDSv2, Google Cloud, Azure, DigitalOcean, Alibaba), lalu `checkip.amazonaws.com`/`api.ipify.org`; rentang privat, CGNAT, link-local, dan dokumentasi diabaikan
- [x] `edutren-server install`: baris env wajib yang hilang atau kosong ditambahkan dengan nilai baru (`complete_env_file`), baris lain tidak disentuh; pesan alamat menandai "(IP privat)"
- [x] `edutren-server install`: useradd dilewati bila pengguna ada; peringatan sidecar hanya bila env berisi `EDUTREN_MODULES=sidecar`; `reset-failed` tanpa pesan; biner dipasang lewat salin lalu rename
- [x] `--license-public-key` menerima `k4.public.…`, base64url, atau hex 32 byte (sama dengan gateway)
- [x] Panduan deploy diperbarui

## Solusi & Rencana
- Tanpa migrasi. Token lisensi tetap diisi di web (langkah Ruang kerja) karena pembuatan ruang kerja memerlukan data lembaga dan pilihan modul.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x]. Gate: `cargo fmt --check`, `cargo clippy -p edutren-server --all-targets -D warnings`, uji installer 14 lulus (3 baru), `bash -n`. Uji di container Ubuntu 24.04 ber-systemd dari paket lokal: pasang baru interaktif (NIK salah, kata sandi pendek, kunci salah ditolak lalu diulang; admin dibuat dan bisa login), env tanpa `DATABASE_URL`/`MIGRATION_DATABASE_URL`/`JWT_ACCESS_SECRET` dilengkapi dan layanan aktif dengan data tetap, pasang ulang interaktif saat layanan berjalan, pasang baru non-interaktif `-y` dengan admin dari opsi dan env.
### Belum Dikerjakan
- Belum diuji di Debian 13 dan di server cloud sungguhan (metadata AWS tidak tersedia di sandbox).
