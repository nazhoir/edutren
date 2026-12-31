# Pilih Kelas di KRS dan Isi Nilai Mata Kuliah

## Informasi Task
- ID: 1798694400
- Tugas: permintaan pemilik (2026-12-31): layar pemilihan kelas di KRS, lanjutan dari [1798691187](1798691187_ISIAN_JELAS_DAN_RELASI.md)
- Status: DONE (dengan catatan di bawah)
- Dibuat: 2026-12-31T12:20:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Penyebab
1. Kelas di KRS (`pt_krs_items`) hanya bisa dibaca. Tanpa isinya, nilai mata kuliah, IPS, dan IPK tidak bisa diisi dari nol.
2. Total SKS diketik tangan dan batasnya tidak dicek.
3. Di portal pengajar, menu "Kelas kuliah" dan "Nilai mata kuliah" membuka rombel dan nilai rapor sekolah.

## Perubahan
- Migrasi `20261231000162_krs_classes.sql`: butir KRS menunjuk ke KRS-nya; data lama ditautkan lewat mahasiswa dan semester; total SKS boleh nol.
- Server `mod-higher-ed/src/krs.rs`: `GET/PUT /higher_ed/krs/{id}/classes`; total SKS, batas SKS, kuota, mata kuliah ganda, dan urutan status diperiksa.
- Server `mod-higher-ed/src/marks.rs`: `GET/POST /higher_ed/class-offerings/{id}/grades` dan `POST /higher_ed/grades/{id}/revise`; hanya dosen pengampu; IPS dan IPK dihitung saat nilai dikunci atau direvisi.
- Server `generic_crud.rs`: jalur `/rows` tidak bisa memindah semester atau mata kuliah selama kelasnya dipakai.
- Web: layar Pilih kelas, Isi nilai, dan Revisi nilai; pilihan status KRS hanya langkah yang diizinkan; keempat aksi itu juga terbuka di portal pengajar (`RowAction.portal`), yang selain itu tetap hanya-baca.
- Keputusan: K-112.

## Belum dikerjakan
- Mahasiswa belum memilih kelas sendiri di portalnya; kelas dipilihkan staf atau dosen PA.
- Bentrok jadwal tidak diperiksa karena jadwal kelas kuliah berupa teks bebas.
- Dosen PA belum ditautkan per mahasiswa, jadi setiap pemegang izin akademik bisa menyetujui KRS.

## Gerbang
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`: lulus.
- `cargo test` tanpa suite tenant: 591 lulus.
- Suite tenant: 298 lulus dengan superuser dan 298 lulus dengan peran produksi (`edutren_app`/`edutren_migrator`), termasuk `krs_classes.rs` (4).
- Web: `bun test` 544 lulus, `check-types` 0 galat, build lulus.
- `make check`: lulus.
- Browser (data contoh, lembaga diubah menjadi perguruan tinggi): buka kelas, buat KRS, pilih kelas, ajukan, setujui, isi dan kunci nilai, revisi, KHS; kelas penuh dan nilai di luar batas ditolak; akun dosen mengisi nilai dari portalnya; tampilan 390 px tidak melebar.
