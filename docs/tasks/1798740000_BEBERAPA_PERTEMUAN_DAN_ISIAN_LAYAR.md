# Beberapa Pertemuan Kuliah Sepekan dan Isian di Layar Surat, Kartu, dan Jadwal

## Informasi Task
- ID: 1798740000
- Tugas: permintaan pemilik (2026-12-31), "Oke perbaiki dan periksa"
- Status: DONE (dengan catatan di bawah)
- Dibuat: 2027-01-01T01:00:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Penyebab
1. Satu kelas kuliah hanya punya satu pertemuan per pekan, padahal banyak kelas bertemu dua kali atau lebih.
2. Jadwal di portal mahasiswa dan dosen dibaca dari jadwal pelajaran rombel, sehingga kosong di perguruan tinggi.
3. Isian di editor surat, desainer kartu, dan papan jadwal belum pernah diperiksa satu per satu. Yang ditemukan:
   - Surat: tanggal bisa mundur sehari pada pagi hari WIB; isian yang dikosongkan kembali terisi setelah dibuka ulang; "Urungkan" dan simpan otomatis tidak mencakup isian di samping; surat baru membawa isian surat sebelumnya; "Akses peran" tidak dipakai.
   - Kartu: penerbitan massal melewati anggota di luar 500 pertama tanpa pesan; satu UID ganda membatalkan seluruh impor; desain contoh tidak mengikuti ukuran kartu; elemen yang terpotong tidak diberi tahu; semua kartu dicetak dengan satu desain; printer kartu diberi margin 3 mm sehingga kartunya bergeser dan terpotong; masa berlaku boleh lampau.
   - Jadwal: guru pengganti bisa dicatat pada tanggal tanpa pelajaran itu, untuk guru yang sama, atau untuk guru yang sedang mengajar.

## Perubahan
- Migrasi `20261231000166_class_more_meetings.sql`: `pt_class_offerings.more_meetings`, fungsi `pt_meetings` dan `pt_clean_meetings`, semua pemeriksaan bentrok membaca keduanya.
- Server `mod-higher-ed/src/schedule.rs`: `GET /portal/higher_ed/schedule` dan `GET /portal/higher_ed/teaching-schedule`. KRS memeriksa bentrok semua pertemuan.
- Server `mod-id-cards`: penerbitan massal, impor UID, masa berlaku, dan pencarian kartu. `mod-letters`: templat wajib lengkap dan tercatat di audit. `mod-academic`: syarat guru pengganti.
- Web: isian "Pertemuan lain dalam sepekan" (`MeetingsInput.svelte`), juga di impor Excel; "Jadwal kuliah" di portal; perbaikan `LetterEditor`, `CardDesigner`, `CardPrintSheet`, dan `EntryDialog`.
- Tanggal bawaan di halaman pegawai memakai tanggal setempat, bukan UTC.
- Data contoh: beberapa kelas kuliah bertemu dua kali sepekan.
- Keputusan: K-117 dan K-118.

## Belum dikerjakan
Kedua butir ini selesai di [1798743600](1798743600_CETAK_KARTU_SAMA_DENGAN_DESAINER.md).
- `approvals.entity_id` dan `ins_plans.invoice_ref` menunjuk banyak jenis data, sehingga tidak dijaga kunci asing.
- Uji `people_kernel::semua_baris_ber_ruang_kerja_sah_punya_person_id` menghitung seluruh isi database uji, sehingga kadang gagal bila berjalan bersamaan dengan suite lain. Penyebab pastinya belum dicari.

## Gerbang
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`: lulus.
- `cargo test` tanpa suite tenant: 599 lulus.
- Suite tenant di database baru: 313 lulus dengan superuser dan 313 lulus dengan peran produksi (`edutren_app`/`edutren_migrator`). Putaran pertama peran produksi gagal satu, di uji `people_kernel` yang disebut di atas. Setelah itu satu kueri di `schedules.rs` diberi syarat ruang kerja, lalu `timetable_board` dijalankan ulang di kedua mode: 12 dari 12 lulus.
- Web: `bun test` 583 lulus dan 2 dilewati, `check-types` 0 galat, build lulus.
- `make check`: lulus.
- Browser: surat baru, draf, tanda tangan, dan QR; desain kartu tegak dan ukuran sendiri; terbit massal, impor chip, dan PDF cetak di A4 serta printer kartu; guru pengganti di papan jadwal; kelas dengan dua pertemuan (baris tidak lengkap dan ruang bentrok ditolak); kelas di KRS; jadwal kuliah mahasiswa dan dosen, termasuk lebar 390 px.
