# Data Contoh per Jenis Lembaga dan Foto Profil

## Informasi Task
- ID: 1798716000
- Tugas: permintaan pemilik (2026-12-31)
- Status: DONE (dengan catatan di bawah)
- Dibuat: 2026-12-31T18:20:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Penyebab
1. Data contoh hanya berisi beberapa pegawai, siswa, dan satu periode, sama untuk semua jenis lembaga. Sebagian besar layar tetap kosong.
2. Foto profil hanya bisa diunggah sebagai salah satu "berkas pribadi" oleh admin, disimpan sebagai teks di basis data, dan tidak tampil di layar lain. Siswa, wali, dan guru tidak punya jalannya.
3. Ditemukan saat mengerjakan: berkas dokumen identitas yang diganti atau dihapus tetap tersimpan, dan ikut tertinggal setelah data orangnya dianonimkan. Orang yang tercatat di dua lembaga tidak bisa punya dokumen di keduanya.

## Perubahan
- Server `edutren-core/src/dev_seed/`: dipecah menjadi `names`, `plan`, `people`, `school`, `campus`, `dormitory`, `office`, `writer`. 36 peserta didik, orang tua, dan guru sesuai jenisnya; kelas dan jadwal tanpa bentrok; nilai, tujuan pembelajaran, ekskul, kokurikuler; KRS, IPS, dan IPK; asrama, tahfidz, dan dompet; program kursus dan sertifikat; SPMB, perpustakaan, BK, kedisiplinan, tagihan dan pembayaran.
- Setiap bagian ditulis dalam SAVEPOINT; yang berbenturan dilewati dan dilaporkan di `skipped`.
- Server `edutren-core/src/photos.rs`: `PUT`/`DELETE /persons/{id}/photo` dan `GET /persons/photos?ids=`.
- Server `documents.rs`, `files.rs`, `scheduler/jobs.rs`: berkas yang tidak dirujuk lagi dihapus, juga saat anonimisasi; perubahan dokumen masuk audit; hanya orang yang tercatat di ruang kerja yang bisa diberi dokumen.
- Migrasi `20261231000164_person_documents_per_workspace.sql`: satu dokumen per jenis per ruang kerja.
- Web: potong dan geser foto sebelum disimpan (`lib/app/people/`), di profil sendiri, portal siswa/wali/guru, detail pengguna, siswa, dan pegawai; foto tampil di kepala halaman, daftar pengguna, dan kartu identitas.
- Keputusan: K-114.

## Belum dikerjakan
- Data contoh tidak menerbitkan rapor, kenaikan kelas, SK pegawai, dan gaji, karena itu alur yang dijalankan pengguna.
- Mahasiswa belum memilih kelas sendiri di portalnya (pekerjaan berikutnya).

## Gerbang
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`: lulus.
- `cargo test` tanpa suite tenant: 599 lulus.
- Suite tenant: 306 lulus dengan superuser dan 306 lulus dengan peran produksi (`edutren_app`/`edutren_migrator`). Data contoh diuji untuk 19 jenis lembaga (dua kali jalan) dan pada lima tanggal berbeda, tanpa jadwal bentrok, saldo tidak cocok, atau bagian yang dilewati.
- Web: `bun test` 553 lulus, `check-types` 0 galat, build lulus.
- `make check`: lulus.
- Browser: "Isi data contoh" lewat layar (isi pertama 1,4 detik, isi ulang tidak menambah apa pun); layar SMK, pondok, LKP, dan universitas berisi; foto diunggah, dimuat ulang, dan dihapus di profil admin dan portal siswa (390 px, tidak melebar), serta diunggah di portal wali, detail pengguna, siswa, dan pegawai.
