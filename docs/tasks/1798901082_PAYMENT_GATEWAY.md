# Payment Gateway: Midtrans, Xendit, dan DOKU

## Informasi Task
- ID: 1798901082
- Tugas: permintaan pemilik (2027-01-02), ketiga penyedia dapat dipakai dan kanal pembayarannya dapat diatur
- Status: DONE
- Dibuat: 2027-01-02T21:44:42+07:00
- Agent/Pengembang: Claude (AI agent)

## Hasil (K-127)
- **Payment gateway** (`/modules/payments/gateway`): sekolah menghubungkan satu, dua, atau ketiga penyedia dengan kuncinya sendiri, lalu menyalakan kanal satu per satu dan memilih penyedianya. Kunci dicoba sebelum disimpan dan tidak pernah ditampilkan lagi.
- **Bayar online** di portal wali dan peserta didik: pilih nominal dan cara bayar, lalu dibawa ke halaman penyedia. Halaman yang belum dibayar bisa dilanjutkan, diperiksa, atau diganti.
- **Buat tautan bayar online** di daftar tagihan untuk dikirim bendahara.
- **Pembayaran online** (`/modules/payments/online-payments`): riwayat dan aksi Periksa status. Uang yang masuk tetapi tidak cocok berstatus Perlu dicocokkan dan bendahara dikabari.
- Adapter sandbox HMAC lama beserta env dan webhook-nya dihapus. VA dan QRIS tidak bisa dicatat manual lagi.

## Bug yang ditemukan saat uji browser dan diperbaiki
- Pesan berhasil tidak muncul setelah penyedia dihubungkan.
- Pilihan kanal yang belum disimpan hilang bila koneksi diperiksa.
- Daftar pembayaran menampilkan kode mentah (`VA_MANDIRI`, `MIDTRANS`).

## Gerbang
- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, dan `cargo clippy -p edutren-server --no-default-features`: bersih.
- Uji selain tenant: 628 lulus, 0 gagal. Suite tenant dari database kosong: 348 lulus, 0 gagal di peran produksi dan di peran biasa. `payment_gateways.rs` memakai server tiruan ketiga penyedia.
- `bun run check-types`: 0 galat. `bun test`: 630 lulus. Build web lulus. `make check`: lulus.
- Browser (Chromium, 1280 px dan 360 px) dengan penyedia tiruan: kunci salah ditolak, ketiga penyedia dihubungkan, kanal dipilih, wali membayar sebagian lewat GoPay dan tagihannya berubah, bendahara membuat tautan, status diperiksa, penyedia diputuskan.

## Di luar lingkup
- Belum dicoba dengan akun penyedia asli: jaringan sesi memblokirnya dan kuncinya milik sekolah. Coba dengan kunci uji coba sebelum memakai kunci sungguhan.
- Biaya layanan penyedia tidak dijurnal; pengembalian uang dilakukan di dashboard penyedia.
- Biaya formulir SPMB, tagihan induk Yayasan, dan isi saldo dompet belum bisa dibayar online.
- Xendit memakai Invoice API, yang oleh Xendit disebut versi lama.
