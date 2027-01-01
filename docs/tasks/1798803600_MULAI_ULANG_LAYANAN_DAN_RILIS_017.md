# Mulai Ulang Layanan dari Web dan Rilis 0.1.7

## Informasi Task
- ID: 1798803600
- Tugas: permintaan pemilik (2027-01-01), menaikkan versi ke 0.1.7 dan memperbaiki tombol "Mulai ulang layanan" dalam satu PR
- Status: DONE
- Dibuat: 2027-01-01T18:40:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Penyebab
- Server menjalankan `sudo systemctl restart edutren`, sedangkan `NoNewPrivileges=yes` di unitnya melarang sudo. Layar tetap melaporkan "sedang dimulai ulang".
- Tombol di halaman Server tidak pernah tampil: perubahan penempatan modul sudah berlaku langsung, jadi server selalu menjawab `restart_required: false`.
- Pada mode sidecar tidak ada pengguna yang dapat masuk: gateway memeriksa tokennya sendiri dengan kunci publik modul, sehingga setiap token ditolak (`INVALID_OR_EXPIRED_TOKEN`).

## Hasil (K-125)
- Mulai ulang tidak lagi butuh hak root, dan halaman menunggu sampai server menjawab lagi.
- Tombol tetap di Server → Kesiapan dengan konfirmasi. Banner Katalog modul memakai alur yang sama.
- Siapa yang memulai ulang tercatat di log audit (`SYSTEM_RESTARTED`); sebelumnya tidak.
- Masuk pada mode sidecar bekerja.
- Versi workspace 0.1.7. Tag `v0.1.7` dibuat pemilik.

## Gerbang
- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, dan `cargo clippy -p edutren-server --no-default-features`: bersih.
- Uji selain tenant: 617 lulus, 0 gagal.
- Suite tenant dari database kosong, peran produksi dan peran biasa: masing-masing 340 lulus, 0 gagal. Uji baru `sidecar_gateway.rs` gagal (401) sebelum perbaikan.
- `bun run check-types`: 0 galat. `bun test src/lib`: 621 lulus. Build web lulus. `make check`: lulus.
- Browser (Chromium, 1280 px dan 360 px) dengan skrip pengganti systemd yang menyalakan lagi API saat keluar dengan kode 75: konfirmasi, menunggu, lalu tersambung sendiri.
- Systemd asli diuji di CI lewat `infra/install/test-web-restart.sh`, dengan unit yang ditulis pemasang.

## Di luar lingkup
- Di layar 360 px, nama env yang panjang di daftar Kesiapan keluar dari kotaknya. Belum diubah.
