# F6.01 — Pemasang biner systemd: upgrade, rollback, dan uninstall

- **Status**: SEBAGIAN. `install` sudah ada sebelumnya. Tahap ini menambahkan `upgrade`, `rollback`, dan `uninstall`, lalu menguji logika penukaran biner. Kriteria "instal bersih → setup → upgrade → rollback teruji di dua distro (VM bersih)" belum bisa dipenuhi: di lingkungan ini hanya ada Debian 13 dan tidak ada VM Ubuntu 24.04.
- **Waktu**: 2026-12-21T02:46:40+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F6.01. Lingkup: `edutren-server install|upgrade|rollback|uninstall`, pengguna sistem, direktori, unit gateway + agen + modul, pengerasan systemd, PostgreSQL lokal/eksternal, reverse proxy rujukan. Uji di Ubuntu 24.04 dan Debian 13.

## Yang dikerjakan
- `backend/bins/edutren-server/src/lifecycle.rs` (baru), dipanggil dari `main.rs` untuk `upgrade`, `rollback`, `uninstall`.
  - **upgrade** (root, dijalankan dari biner baru): menyalin biner aktif ke `/usr/local/bin/edutren-server.prev`, memasang biner baru lewat berkas sementara lalu ganti nama, me-restart `edutren` (dan `edutren-web` bila aktif), lalu menunggu `http://127.0.0.1:8080/health/live` sampai 30 detik. Bila tidak sehat, biner lama dikembalikan otomatis dan layanan di-restart.
  - **rollback** (root): menukar biner aktif dengan `.prev`, restart, dan menunggu health. Galat bila tidak ada `.prev`.
  - **uninstall [--purge]** (root): menghentikan dan menonaktifkan `edutren-web`, `edutren`, `edutren-agent`; menghapus unit (`edutren*.service`, `edutren-module@.service`), sudoers restart, biner, dan `.prev`. Tanpa `--purge`, data dan berkas env di `/etc/edutren`, `/var/lib/edutren`, `/opt/edutren`, `/usr/lib/edutren` dipertahankan. Basis data tidak pernah dihapus otomatis.
- Fungsi `replace_binary` dan `swap_binaries` dipisah agar bisa diuji tanpa systemd.

## Batasan yang disengaja
- Migrasi basis data bersifat maju. Rollback tidak membalik migrasi. Pesan keluaran menyarankan pemulihan dari cadangan (`docs/07-deployment/backup-restore-runbook.md`).
- Upgrade memerlukan `curl` di server untuk pemeriksaan health.

## Perintah dan hasil
- `infra/dev-rust.sh cargo test -p edutren-server lifecycle`: **4 lulus, 0 gagal** (ganti biner aktif, salin dan jadikan bisa dieksekusi, tukar isi dua berkas, tukar gagal tanpa menghilangkan biner aktif). Uji parsing `uninstall --purge` juga lulus.
- `infra/dev-rust.sh cargo test -p edutren-server`: **22 lulus, 0 gagal** (termasuk uji `install` yang sudah ada).
- `infra/dev-rust.sh cargo clippy -p edutren-server --all-targets -- -D warnings`: exit 0.
- `infra/dev-rust.sh cargo fmt --all -- --check`: exit 0.

## Belum dikerjakan
- **Uji systemd nyata**: `install → upgrade → rollback → uninstall` di VM bersih Ubuntu 24.04 dan Debian 13. Belum dijalankan. Dibutuhkan VM (atau kontainer dengan systemd).
- **Pengerasan**: unit API sudah diperkeras di `installer.rs`. Batas cgroup (`MemoryMax`, `CPUQuota`) dan reverse proxy rujukan belum ada.
- **PostgreSQL eksternal**: `install` menyiapkan PostgreSQL lokal. Jalur eksternal belum diuji.
- **Pemasang `infra/systemd/install-systemd.sh`** terpisah untuk agen dan template modul tidak diubah.
