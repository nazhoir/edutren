# Dosen PA, Bentrok Jadwal Kuliah, dan Prasyarat KRS

## Informasi Task
- ID: 1798697100
- Tugas: permintaan pemilik (2026-12-31), menutup sisa pekerjaan [1798694400](1798694400_PILIH_KELAS_KRS.md)
- Status: DONE (dengan catatan di bawah)
- Dibuat: 2026-12-31T13:25:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Penyebab
1. Dosen PA tersimpan di data mahasiswa, tetapi tidak dipakai saat KRS disetujui. Setiap pemegang izin akademik bisa menyetujui KRS siapa pun.
2. Jadwal kelas kuliah berupa teks bebas, jadi bentrok dosen, ruang, dan mahasiswa tidak bisa diperiksa.
3. Prasyarat hanya diperingatkan, karena mata kuliah yang lulus sebelum memakai Edutren tidak punya tempat.
4. Ditemukan saat uji browser: jalur `/rows` menolak formulir yang mengirim ulang kolom terkunci walau nilainya sama, sehingga jadwal kelas yang sudah punya peserta tidak bisa diubah.

## Perubahan
- Migrasi `20261231000163_class_schedule_and_prior_courses.sql`: hari, jam, dan ruang bersama di `pt_class_offerings` (teks "Senin 08.00–09.40" dipindahkan sendiri); trigger bentrok dua arah dengan jadwal rombel; tabel `pt_prior_courses` ber-RLS.
- Server `mod-students/src/advisors.rs`: daftar dosen PA dan penautan banyak mahasiswa sekaligus, dengan audit.
- Server `mod-higher-ed`: `krs.rs` (pemutus KRS, bentrok, prasyarat, `GET /krs/{id}`, `mine=true`), `prior.rs` (mata kuliah yang sudah lulus), `marks.rs` (IPK menghitungnya), `siakad.rs` (jadwal terstruktur).
- Server `edutren-core`: `require_academic_office` di `permissions.rs`; `generic_crud.rs` hanya menolak kolom terkunci yang nilainya berubah.
- Web: layar Dosen PA dan Mata kuliah yang sudah lulus (dengan Impor Excel); formulir kelas kuliah berisi hari dan jam; Pilih kelas menolak bentrok dan prasyarat; aksi status KRS mengikuti siapa pemutusnya; menu perwalian dosen hanya berisi bimbingannya; semester pada data baru mengikuti semester yang sedang ditampilkan.
- Keputusan: K-113.

## Belum dikerjakan
- Mahasiswa belum memilih kelas sendiri di portalnya.
- Satu kelas punya satu pertemuan pekanan; pertemuan kedua hanya bisa ditulis sebagai catatan dan tidak diperiksa bentroknya.

## Gerbang
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`: lulus.
- `cargo test` tanpa suite tenant: 592 lulus.
- Suite tenant: 303 lulus dengan superuser dan 303 lulus dengan peran produksi (`edutren_app`/`edutren_migrator`), termasuk `krs_classes.rs` (9).
- Web: `bun test` 547 lulus, `check-types` 0 galat, build lulus.
- `make check`: lulus.
- Browser (data contoh, lembaga diubah menjadi perguruan tinggi): admin mengatur bimbingan, membuka kelas berjadwal, ditolak karena bentrok dosen, memilih kelas dengan bentrok dan prasyarat tertutup, mencatat mata kuliah lulus, mengajukan KRS, dan mengubah jadwal kelas yang sudah berpeserta; dosen PA menyetujui dari ponsel; admin tidak punya aksi pada KRS yang disetujui. Layar 390 px tidak melebar.
