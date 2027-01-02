# Transfer ke Rekening Sekolah dengan Bukti

## Informasi Task
- ID: 1798891200
- Tugas: permintaan pemilik (2027-01-02), memperjelas modul payment gateway, menambah rekening bank selama gateway belum diatur, mewajibkan bukti transfer, dan mencari bug sejenis
- Status: DONE
- Dibuat: 2027-01-02T19:00:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Penyebab
- Modul Pembayaran Online hanya berisi riwayat tagihan gateway, sedangkan penyedia gateway belum ada. Isinya selalu kosong dan tidak ada yang bisa diatur.
- Dari portal, tagihan hanya bisa dibayar dari dompet. Transfer dicatat tanpa bukti.

## Bug lain yang ditemukan dan diperbaiki
- Cicilan menawarkan Virtual account dan QRIS walaupun gateway belum terhubung. Server juga menerimanya.
- Biaya formulir SPMB ditampilkan ke pendaftar tanpa cara membayar dan tanpa tempat mencatat pelunasannya.
- Biaya program kursus tidak pernah menjadi tagihan. Pendaftaran peserta lewat jalur generik melewati kuota angkatan.
- Jurnal PKL tidak bisa divalidasi: server meminta token yang tidak pernah dikirim ke siapa pun, dan layar tidak punya tombolnya.
- Data contoh mencatat pembayaran QRIS tanpa gateway.
- Di ponsel, nama env yang panjang di daftar Kesiapan keluar dari kotaknya.

## Hasil (K-126)
- Pembayaran Online berisi Konfirmasi transfer, Rekening tujuan, dan Tagihan gateway. Halaman Rekening tujuan menjelaskan alurnya dan keadaan gateway.
- Wali dan peserta didik membayar lewat transfer dari portal dengan bukti; bendahara menerima atau menolak dengan alasan; kedua pihak dikabari.
- Transfer di loket dan cicilan wajib disertai bukti, dan buktinya dapat dibuka dari daftar pembayaran.
- Pendaftar membayar biaya formulir dari halaman statusnya; panitia memeriksa atau mencatat pembayaran tunai.

## Gerbang
- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, dan `cargo clippy -p edutren-server --no-default-features`: bersih.
- Uji selain tenant: 619 lulus, 0 gagal.
- Suite tenant dari database kosong, peran produksi dan peran biasa: 343 uji. Putaran terakhir 342 lulus dan 1 gagal karena alamat yang salah di uji baru `one_foundation`; setelah dibetulkan, berkas uji itu diulang di kedua peran dan lulus 9 dari 9.
- `bun run check-types`: 0 galat. `bun test`: 624 lulus. Build web lulus. `make check`: lulus.
- Browser (Chromium, 1280 px dan 360 px): wali mengirim bukti, bendahara menerima, rekening ditambah, loket dan cicilan dengan bukti, pendaftar membayar biaya formulir, panitia menolak lalu mencatat tunai, jurnal PKL divalidasi.

## Di luar lingkup
- Penyedia payment gateway belum dipilih (K-10), jadi VA dan QRIS belum tersedia.
- Tagihan induk Yayasan (`/invoicing/parent-invoices`) hanya ada di API, belum punya layar.
- Peserta PKL belum dapat menulis jurnalnya sendiri dari portal; petugas yang mencatat.
