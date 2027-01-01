# Periksa Layar dan Masuk Sebagai Pengguna Lain

## Informasi Task
- ID: 1798754400
- Tugas: permintaan pemilik (2027-01-01), "Cek lagi seluruh form, UI, button, dropdown, input dan seluruh komponen" (responsif, perbaiki, otomatiskan, perjelas) dan "tambahkan agar admin bisa impersonate user baik pegawai, siswa, wali"
- Status: DONE
- Dibuat: 2027-01-01T05:00:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Masuk sebagai pengguna lain (K-122)
- Tombol "Masuk sebagai" ada di halaman Pengguna, detail pengguna, detail pegawai, serta data siswa dan wali. Alasan wajib dipilih atau ditulis.
- Admin melihat layar persis seperti pemilik akun. Spanduk di atas layar menyebut akun siapa yang dibuka, sisa waktu, dan tombol Akhiri. Tab lain ikut berpindah.
- Batas 60 menit, pemilik akun diberi tahu, dan log audit mencatat kedua nama. Hal yang hanya boleh dilakukan pemiliknya ditolak server (`OWNER_ONLY`).
- Log audit kini membawa nama pelaku dari server, sehingga akun siswa dan wali tidak lagi tampil sebagai "Pengguna lain".

## Layar
### Responsif
- Tabel menjadi kartu di ponsel, tombol dan tautan kecil diperbesar, dan dialog tidak melebar.
### Otomatis (K-123)
- Kode aset, nomor anggota koperasi, barcode buku, SKU, nomor sertifikat, dan nomor agenda terbit sendiri bila dikosongkan.
- Semester berjalan, pilihan tunggal, kode dan alamat halaman dari nama, tanggal lahir dan jenis kelamin dari NIK, tanggal hari ini, dan saran nama surah.
### Lebih jelas
- Setiap tindakan punya penjelasan di dialognya. Tombol yang belum bisa dipakai menyebut alasannya, juga saat diketuk di ponsel.
- Kode mentah diganti kata biasa di Katalog Modul, Peran, Nomor induk, Log audit, surat, dan pemilih data.
- Undang pengguna tidak lagi memilih Admin Lembaga secara bawaan; peran harus dipilih.
### Diperbaiki
- Panel nilai satu asesmen rusak ("Cannot read properties of undefined") saat dibuka admin.
- Formulir yang dikirim sebelum halaman siap (jaringan lambat) memuat ulang halaman dan menghapus isian, termasuk di halaman Masuk. Kini ditahan lalu dikirim sendiri.
- Isian kosong pada data baru dikirim sebagai `null` dan ditolak oleh kolom yang punya nilai bawaan di server. Kini tidak dikirim.
- Konfirmasi hapus menampilkan potongan ID bila nama belum termuat.
- Detail surat menampilkan tag HTML dan data desain mentah.
- Portal siswa dan wali tidak lagi meminta antrean persetujuan yang pasti ditolak (403).

Migrasi: `20270101000169_impersonation.sql`. Keputusan: K-122, K-123.

## Gerbang
- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, dan `cargo clippy -p edutren-server --no-default-features`: bersih.
- Uji selain tenant: 607 lulus, 0 gagal.
- Suite tenant dari database kosong, peran produksi (`edutren_app` dan `edutren_migrator`) dan peran biasa: masing-masing 338 lulus, 0 gagal. Pada putaran sebelumnya `keyset_cbt_banks` gagal karena tidak menjalankan migrasi sendiri; sudah diperbaiki.
- `bun run check-types`: 0 galat. `bun test src/lib`: 613 lulus. Build web lulus.
- `make check`: lulus. Generator `module_facts.py` dan `gen_ui_capabilities.py` kini membaca atribut serde yang ditulis beberapa baris.
- Browser (Chromium): penelusuran lebar 360 px sebagai admin (336 halaman), guru (133), siswa (28), dan wali (25), ditambah admin pada 1280 px. Tidak ada halaman yang melebar. Masuk sebagai guru, wali, dan siswa, isian otomatis, dan pengiriman formulir sebelum halaman siap dicoba langsung.

## Belum dikerjakan
- Sambungan WhatsApp, Asisten AI, serta Dapodik dan EMIS menunggu keputusan pemilik.
- Aplikasi mobile tidak ditelusuri. Firefox dan Safari tidak diperiksa; hanya Chromium.
