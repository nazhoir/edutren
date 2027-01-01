# Yang Tampil Harus Berfungsi

## Informasi Task
- ID: 1798750800
- Tugas: permintaan pemilik (2027-01-01), "Cek kembali agar seluruh fungsi dan code benar benar berfungsi sesuai dengan fungsinya. Jangan hanya sekedar ada"
- Status: DONE
- Dibuat: 2027-01-01T04:00:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Yang dulu ada tetapi tidak berfungsi
### Guru, siswa, wali
- Ruang Pengajar hanya bisa dilihat: tidak ada tombol tambah atau isi, dan guru tidak punya jalan ke layar modul. Kini menu guru membuka layar modul sesuai izinnya.
- Kelas daring: kuis tidak punya soal, siswa tidak bisa membuka kelas, mengumpulkan tugas, atau melampirkan berkas, dan wali tidak bisa melihatnya. Semuanya kini berjalan. Anggota rombel otomatis menjadi peserta.
- Pemilihan: calon hanya teks bebas dan siswa tidak punya bilik suara. Kini ada daftar calon, daftar pemilih per rombel, dan hasil yang memuat semua calon.
- Toko wali: tidak ada halaman pesan di portal. Kini wali memesan, membatalkan, dan mendapat kabar.
- Kenaikan kelas: proses yang diterapkan tidak memindahkan siswa.
- Jadwal ujian lintas hari tampil "02.02 sampai 02.02" tanpa tanggal akhirnya.

### Kantor
- Katalog modul kini ditulis dalam satu transaksi saat server menyala; sebelumnya permintaan pada detik pertama bisa melihat katalog separuh jadi.
- Anjungan mandiri: perangkat bisa didaftarkan tetapi tidak ada layarnya. Kini `/kiosk` menerima kartu, menampilkan saldo dan jadwal, dan mencatat kehadiran.
- Persetujuan: surat tidak mengikuti keputusan di Kotak masuk; permintaan yang ditarik tetap menunggu di modul asalnya; perbaikan yang diajukan ulang dianggap kiriman ganda.
- Notifikasi: ringkasan harian tidak pernah dikirim, dan pemberitahuan untuk satu peran hilang bagi semua orang setelah dibaca satu orang. Wali kini mendapat kabar alpa, tagihan jatuh tempo, izin, kunjungan kesehatan, panggilan, dan antar jemput.
- Pengumuman: belum ada tempat menulisnya. Kini ada, per penerima.
- Pengaturan yang disimpan tetapi tidak dipakai: batas diam sesi dan pesan pemeliharaan.
- Status yang tidak pernah berubah: buku yang sudah kembali, aset rusak atau dipinjam, dompet yang dibekukan, serta catatan biasa di banyak modul (`status_steps.rs`).
- Petugas yang boleh menambah data tidak boleh membetulkannya. Izin jalur umum `/rows` kini per tabel (`row_grants.rs`).
- Kasus konseling tidak bisa diubah atau ditutup.
- Modul WhatsApp, Asisten AI, serta Dapodik dan EMIS bisa dipasang padahal layanannya belum tersambung. Kini "Belum tersedia" dan tidak bisa dipasang.
- Log audit menampilkan sekitar 100 tindakan dalam bahasa Inggris. Semua kini berlabel, dijaga uji `auditLabels.test.ts`.

### Tanggal
- Server menghitung "hari ini" dalam UTC. Antara pukul 00.00 dan 07.00 WIB, tanggal bawaan, laporan, keterlambatan, dan pesanan memakai tanggal kemarin, siswa yang masuk hari ini ditolak sebagai "tanggal di depan", dan nomor dokumen tanggal 1 memakai bulan atau tahun sebelumnya. Kini semuanya memakai hari di Indonesia.
- Migrasi berjalan dalam UTC (`create_migration_pool`) agar potongan bulanan log audit tetap bersambung.

Migrasi: `20261231000168_functions_that_work.sql`. Keputusan: K-121.

## Gerbang
- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`: bersih.
- Uji selain tenant: 603 lulus, 0 gagal.
- Suite tenant, peran produksi (`edutren_app` dan `edutren_migrator`): 330 lulus, 0 gagal.
- Suite tenant, peran biasa: 329 lulus, 1 gagal. Yang gagal adalah `personal_data`, karena dua ujinya menjalankan retensi bersamaan. Setelah dibuat bergantian: 7 dari 7, diulang delapan kali.
- `bun run check-types`: 0 galat. `bun test src/lib`: 602 lulus. Build web lulus.
- `make check`: lulus (514 endpoint tulis dan 390 baca ber-guard, 0 temuan scope, 64 dari 64 modul).
- Browser (Chromium): kelas, kuis, tugas, pemilihan, toko, anjungan, pengumuman, log audit, dan Katalog Modul sebagai admin, guru, siswa, dan wali.

## Belum dikerjakan
- Sambungan WhatsApp, Asisten AI, serta Dapodik dan EMIS menunggu keputusan pemilik.
- Endpoint tanpa layar web, antara lain laporan kepegawaian (`/employees/reports/*`), ketersediaan wisma, impor sidik jari, dan ekspor arsip lembaga. Tidak ada tombol di web yang menjanjikannya.
- Firefox dan Safari tidak diperiksa; hanya Chromium.
