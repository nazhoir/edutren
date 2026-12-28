# Layar kustom yang masih daftar baca diberi form tambah, ubah, dan hapus

## Informasi Task
- ID: 1797830139
- Tugas: permintaan pemilik (2026-12-21): "Layar daftar baca dulu" (pilihan dari empat gap yang tersisa: 35 layar diberi form tambah, ubah, dan hapus sesuai izin tiap peran)
- Status: DONE
- Dibuat: 2026-12-21T12:15:39+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `feat/custom-screen-forms`)

## Deskripsi Permasalahan
38 tampilan menu memakai layar kustom (`custom`), tetapi hanya 3 yang sudah dibuat (`letters/editor`, `id_cards/designer`, `id_cards/print`). Sisanya, 35 kunci layar di 40 menu, jatuh ke daftar yang dipaksa hanya baca (`DynamicModuleView`: `readonly: true`), sehingga pengguna harus pindah ke layar lain untuk menambah atau mengubah data, mis. dari "Buku nilai" ke "Nilai".

## Fitur/Target
- [x] `fallbackView` (`frontend/apps/web/src/lib/app/customScreens.ts`): layar kustom yang belum dibuat memakai kolom, form, dan aturan tulis tampilan biasa untuk tabel yang sama, dengan nama, letak menu, dan izin baca tampilan kustom
- [x] Tombol tambah, ubah, hapus tetap mengikuti izin peran (`MANAGE`), akses fitur per peran, rute API yang tersedia, dan kunci data Yayasan; aturan seperti nilai final terkunci ikut terbawa
- [x] 12 layar ringkasan tetap hanya baca (`SUMMARY_SCREENS`): KHS & transkrip, laporan keuangan, rekap presensi, hunian asrama, rekap hafalan, beranda dan laporan BK, rekap kompetensi, saldo stok, BKD dosen, dasbor sinkron PDDIKTI, laporan toko
- [x] Beranda modul menulis "Kelola …" untuk layar entri dan "Ringkasan data (hanya baca)" hanya untuk layar ringkasan
- [x] Uji `customScreens.test.ts`

23 layar entri yang kini bisa menambah, mengubah, dan menghapus: tagihan massal, penugasan lintas lembaga, kotak masuk persetujuan, pindah lembaga & mutasi, pengaturan akademik, beban mengajar, kalender akademik, kebijakan penilaian, jadwal pekanan, penilaian per mapel, buku nilai, periode rapor, kenaikan kelas & kelulusan, loket isi saldo, layar kasir, stok & opname toko, kalender cuti, pipeline rekrutmen, sirkulasi perpustakaan, absensi ibadah, papan angkatan kursus, generator AI modul ajar, papan naskah jurnal.

## Solusi & Rencana
- Tanpa perubahan backend dan migrasi; izin tulis tetap ditegakkan API seperti pada layar biasa.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
### Belum Dikerjakan
- Layar khusus untuk tiap kunci (mis. grid buku nilai, layar kasir dengan keranjang, kalender bulanan, papan kanban, laporan keuangan dengan agregat) belum dibuat; layar-layar itu kini memakai daftar dan form umum.
- Belum diuji di peramban dengan backend berjalan; logika tombol sama dengan layar biasa dan diuji lewat `customScreens.test.ts`.

## Gate
| Perintah | Hasil |
|---|---|
| web `check-types` | 0 galat |
| web `bun test` | 197 lulus, 0 gagal |
| `biome check` berkas baru | OK |
