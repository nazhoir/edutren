# Isian yang Jelas dan Relasi Data yang Sesuai

## Informasi Task
- ID: 1798691187
- Tugas: permintaan pemilik (2026-12-31): periksa ulang seluruh kode, tidak ada isian yang tidak jelas, semua relasi data sesuai
- Status: DONE (dengan catatan di bawah)
- Dibuat: 2026-12-31T11:26:27+07:00
- Agent/Pengembang: Claude (AI agent)

## Penyebab
1. Kunci asing mengabaikan RLS, sehingga beberapa endpoint menerima id milik lembaga lain. Keputusan: K-111.
2. Dua pilihan dalam satu data bisa bertentangan (terbitan dari jurnal lain, jadwal dari kelas lain).
3. Formulir memakai `novalidate`: format dan batas angka hanya tertulis di layar, tidak pernah diperiksa saat disimpan.
4. Nama orang dan mata pelajaran diketik ulang padahal datanya sudah ada.

## Perubahan
- Server: `ensure_reference` pada kursus, asrama, konseling, surat, tanda tangan, kartu, cuti, PDDIKTI, website, jurnal, modul ajar, perkuliahan, SK pegawai, alumni, koperasi, transportasi, cicilan, buku tamu, dan pesanan toko; `ensure_matches` untuk pilihan yang harus cocok (`REFERENCE_MISMATCH`).
- Server: kuota peserta kursus (`BATCH_FULL`), jenis kelamin asrama (`BOARDING_DORM_GENDER`), siswa hanya mengumpulkan tugasnya sendiri (`NOT_YOUR_RECORD`), nilai dalam batas tugas (`INVALID_SCORE`), waktu selesai tidak mendahului waktu mulai (`ENDS_BEFORE_START`).
- Server: nama alumni, anggota koperasi, dan penumpang diambil dari orang yang dipilih bila tidak diketik.
- Web: `app/data/fieldGuides.ts` menyimpan petunjuk, contoh, saran, dan batas angka per kolom untuk semua layar; `formProblems` memeriksa isian sebelum dikirim. Nilai lama yang tidak diubah tidak menghalangi penyimpanan.
- Web: label dan pilihan yang masih berupa kode diberi nama Indonesia; tanggal kejadian terisi hari ini.
- Uji: `reference_choices.rs` (6), `fieldGuides.test.ts` (10); data uji `cms_sign_builders` dan `print_documents` dilengkapi (keanggotaan dan pemilik data).

## Belum dikerjakan
- Peserta kelas kuliah (`pt_krs_items`) hanya bisa dibaca; belum ada layar atau endpoint untuk memilih kelas pada KRS, sehingga nilai mata kuliah yang membutuhkannya juga belum bisa diisi dari nol.
- `approvals.entity_id` dan `ins_plans.invoice_ref` menunjuk ke banyak jenis data dan belum diperiksa.

## Gerbang
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`: lulus.
- `cargo test` tanpa suite tenant: 586 lulus.
- Suite tenant: 294 lulus dengan superuser dan 294 lulus dengan peran produksi (`edutren_app`/`edutren_migrator`).
- Web: `bun test` 536 lulus, `check-types` 0 galat, build lulus.
- `make check`: lulus.
- Browser (data contoh): tambah alumni, anggota koperasi, tamu, templat kartu, cicilan, dan pelamar tersimpan; NIK salah ditolak. Kelas daring tidak dicoba sampai simpan karena data contoh belum punya rombel.
