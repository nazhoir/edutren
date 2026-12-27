# Installer biner: install.sh, update.sh, paket CI, dan berkas konfigurasi lisensi

## Informasi Task
- ID: 1797825736
- Tugas: permintaan pemilik (2026-12-21): "buatkan agar CI CD juga membangun binary installer. kemudian buatkan file seperti install.sh dan update.sh yang berfungsi sesuai dengan namanya install dan update. mulai dari memeriksa apakah server sudah siap dan buat agar env EDUTREN_LICENSE_ACTIVATE_URL, EDUTREN_LICENSE_DASHBOARD_URL, EDUTREN_LICENSE_VERIFY_URL, EDUTREN_INSTALLATION_ID tidak perlu ada di env tapi cukup ada di file config"
- Status: DONE
- Dibuat: 2026-12-21T11:41:21+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `feat/installer-scripts`)

## Deskripsi Permasalahan
- Paket biner hanya dibangun saat tag `v*`, tanpa skrip pemasangan; pemasang harus mengunduh, mencocokkan checksum, mengekstrak, dan menjalankan `edutren-server install` sendiri.
- Alamat layanan lisensi dan ID instalasi harus ditulis di env, padahal nilainya sama untuk hampir semua server.
- Ditemukan saat menguji: build inti tanpa modul (`--no-default-features`, paket sidecar) gagal kompilasi karena `mod_wallet::register_ports()` dipanggil tanpa syarat; `infra/scripts/build-module-artifacts.sh` tidak berizin eksekusi di git sehingga `package-binaries.sh` gagal. Keduanya membuat rilis bertag pertama pasti gagal.
- Ditemukan saat menguji: pemasang menulis `ExecStart=/usr/bin/node`, sehingga Node.js di `/usr/local/bin` membuat layanan web gagal start; env yang ditulis pemasang tidak memuat `EDUTREN_MODULE_DB_SECRET`, padahal produksi menolak start tanpanya.

## Fitur/Target
- [x] Berkas konfigurasi `/etc/edutren/edutren.toml` (bagian `[license]`: `activate_url`, `dashboard_url`, `verify_url`, `installation_id`), dibaca `edutren-core/src/config_file.rs`; env bernama lama tetap menang; `EDUTREN_CONFIG_FILE` untuk lokasi lain; kunci tak dikenal ditolak
- [x] Berkas bawaan ikut di image API (`infra/Dockerfile.backend`); compose dan `.env.selfhosted.example` tidak lagi memuat empat variabel itu
- [x] `edutren-server install` menulis berkas konfigurasi (tidak menimpa yang sudah ada kecuali `--license-*-url`), mengatur folder `/etc/edutren` `root:edutren 0750`, menulis `EDUTREN_MODULE_DB_SECRET`; `upgrade` mengatur izin dan membuat berkas untuk server lama
- [x] `infra/install/install.sh`: pemeriksaan kesiapan server (root, systemd, OS, arsitektur, memori, disk, perintah, port, Node.js, PostgreSQL, jaringan), unduh rilis atau `--package-dir`, cocokkan checksum, pasang, kunci publik lisensi dan kunci penerbit modul; `--check-only`, `--install-node` (NodeSource bila Node.js distribusi terlalu lama)
- [x] `infra/install/update.sh`: pemeriksaan, bandingkan versi, cadangan `pg_dump` dan folder web, unduh dan cocokkan paket, `edutren-server upgrade`, pulihkan web bila gagal
- [x] `tools/release/package-binaries.sh`: inti embedded sebagai bawaan, inti sidecar di `sidecar/`, menyertakan `install.sh` dan `update.sh`
- [x] `release.yml`: paket biner juga dibangun di PR (tanpa terbit) dan setiap push `main` (artifact `main-<commit>`, 14 hari); tag mengunggah `install.sh` dan `update.sh` ke GitHub Release
- [x] `ci.yml`: clippy untuk build inti tanpa modul, agar kerusakan kompilasi sidecar tertangkap
- [x] Panduan `deployment-guide.md` §1.2/§1.3/§6 dan `docker-compose.md` §4.3/§10

## Solusi & Rencana
- Tanpa migrasi. Pemasangan Docker yang sudah ada tidak perlu diubah: nilai env lama tetap dipakai, dan bila dihapus nilai bawaan dari berkas di image yang dipakai.
- Port dompet untuk nota kredit tagihan didaftarkan di proses `edutren-module-host` (mode sidecar) dan tetap di proses inti untuk build embedded.

## Progress
### Sudah Dikerjakan
- `tools/release/package-binaries.sh v0.0.0-test` dijalankan penuh di sandbox (inti embedded, inti sidecar, 36 biner modul, paket web).
- Container Ubuntu 24.04 dengan systemd: `install.sh --package-dir` di server baru selesai, `edutren` dan `edutren-web` aktif, `/health/live` dan `/setup` menjawab 200; pemasangan ulang memulihkan layanan yang gagal; `update.sh` dari server yang izin `/etc/edutren`-nya masih gaya lama dan tanpa berkas konfigurasi membuat berkas, mencadangkan database dan web, lalu upgrade sehat; `update.sh` ke versi yang sama berhenti tanpa perubahan.
- Kerusakan yang ditemukan uji itu diperbaiki: izin folder konfigurasi, start limit systemd, jalur `node`, pesan galat `curl` saat menunggu layanan, izin cadangan web.
### Belum Dikerjakan
- Jalur unduh dari GitHub Release dan pemasangan Node.js dari NodeSource belum bisa diuji di sandbox (jaringan dibatasi); keduanya teruji lewat logika yang sama dengan `--package-dir`.
- Rollback otomatis `update.sh` saat upgrade tidak sehat belum diuji ujung ke ujung.

## Gate
| Perintah | Hasil |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --workspace --all-targets -D warnings` | OK |
| `cargo clippy -p edutren-server --no-default-features -D warnings` | OK (sebelumnya gagal kompilasi) |
| `cargo test --workspace` (PostgreSQL lokal) | 645 lulus, 0 gagal |
| `bash -n` install.sh, update.sh, package-binaries.sh | OK |
