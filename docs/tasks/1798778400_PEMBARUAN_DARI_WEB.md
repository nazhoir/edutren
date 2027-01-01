# Pembaruan Versi dari Web

## Informasi Task
- ID: 1798778400
- Tugas: permintaan pemilik (2027-01-01), "menambahkan fungsi untuk melakukan update versi terbaru dengan cara klik tombol atau fungsi update di website secara langsung jadi tidak perlu buka server secara langsung"
- Status: DONE
- Dibuat: 2027-01-01T11:40:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Hasil (K-124)
- **Server → Versi & pembaruan** punya tombol "Perbarui ke x.y.z" dengan konfirmasi, langkah kemajuan, sebab kegagalan, log teknis, dan riwayat. Halaman tersambung sendiri setelah server dimulai ulang.
- Pemasangan systemd: `edutren-update.path` dan `edutren-update.service`, dipasang oleh `install` dan `upgrade`, dihapus oleh `uninstall`. Perintah baru: `edutren-server apply-update` (dipanggil layanan) dan `enable-web-update`.
- Dokploy dan Coolify: `EDUTREN_UPDATE_WEBHOOK_URL`, `_TOKEN`, `_BODY`, dan `EDUTREN_PULL_POLICY`.
- Docker Compose biasa: perintah siap salin.

Migrasi: `20270101000170_update_runs.sql`.

## Gerbang
- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, dan `cargo clippy -p edutren-server --no-default-features`: bersih.
- Uji selain tenant: 616 lulus, 0 gagal.
- Suite tenant dari database kosong, peran produksi dan peran biasa: masing-masing 339 lulus, 0 gagal.
- `bun run check-types`: 0 galat. `bun test src/lib`: 618 lulus. Build web lulus. `make check`: lulus.
- Browser (Chromium, 1280 px dan 360 px) dengan `edutren-server apply-update` asli dan `update.sh` tiruan: belum terpasang, gagal dengan sebabnya, dan berhasil setelah API dimatikan lalu dinyalakan lagi.

## Batas uji
- Rangkaian unit systemd diuji di CI pada systemd asli (`infra/install/test-web-update.sh`) dengan `update.sh` tiruan. Pembaruan dari satu rilis asli ke rilis berikutnya belum dicoba; itu bagian F6.07.
- Panggilan ke Dokploy dan Coolify diuji terhadap server tiruan, bukan panel asli.

## Temuan di luar lingkup
- Tombol "Mulai ulang layanan" (`/system/restart`) memakai `sudo`, sedangkan unit `edutren.service` memakai `NoNewPrivileges=yes`, sehingga di pemasangan systemd kemungkinan besar selalu ditolak. Belum diperbaiki.
