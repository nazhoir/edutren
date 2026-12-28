# Perapian UI/UX dan papan jadwal

## Informasi Task
- ID: 1797991909
- Tugas: permintaan pemilik; terkait F4.02
- Keputusan terkait: K-77
- Status: DONE
- Dibuat: 2026-12-23T09:11:49+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
- Form tambah dan ubah yang panjang muncul di atas tabel pada halaman yang sama, di semua modul.
- Jadwal diisi per baris lewat form 14 isian, termasuk dua isian JSON. Jam mengajar, jam pelajaran, dan jadwal terpisah di layar yang berbeda.
- Jadwal semester lama memblokir guru yang sama di semester baru.
- Temuan audit lain: konfirmasi bawaan peramban, istilah teknis di layar, halaman server sangat panjang, tabel yang membuat halaman bergeser di HP, warna rusak di tema gelap, serta log aktivitas yang selalu tertulis "Api post · Inti".

## Fitur/Target
- [x] Papan jadwal: taruh, seret, tukar, isi otomatis, batalkan, salin semester lalu, cetak per kelas.
- [x] Jam mengajar per kelas dalam satu tabel, beserta hari hadir guru.
- [x] Jam pelajaran dengan susunan berbeda untuk hari tertentu.
- [x] Peran guru hanya melihat papan, Daftar jadwal, dan guru pengganti.
- [x] Form modul, periode rapor, berbagi data, pegawai, dan dokumen tanda tangan dibuka sebagai dialog.
- [x] 16 `confirm()` peramban diganti dialog konfirmasi.
- [x] Halaman server dibagi lima tab.
- [x] Perbaikan tampilan HP dan tema gelap pada halaman yang diperiksa.
- [x] Satu ruang satu kelas pada jam yang sama; berbagi ruang harus disetujui, lapangan dan masjid bebas.
- [x] Tidak ada lagi isian JSON: modul ajar, soal, asesmen BK, SKPI, mesin pencari, dan blok halaman punya isian biasa.
- [x] Peran fungsional pegawai dipilih menurut nama; peran di luar daftar diketik biasa.
- [x] Form Ubah dan Tambah hanya mengirim kolom yang diterima server.

## Solusi & Rencana
- Migrasi `20261223000131_timetable_board.sql`; endpoint `/api/v1/academic/timetable`.
- Nama guru dibaca lewat port `edutren_core::people`, bukan SQL lintas modul.
- Isian baru pada form modul: `showWhen`, `weeks`, dan `dates`, menggantikan JSON di daftar jadwal.
- Migrasi `20261223000132_schedule_room_clash.sql`: kolom `room_shared` dan trigger `edu_enforce_room_free`. Nama ruang dibandingkan tanpa membedakan huruf besar dan spasi.
- Jenis isian `parts`, `pairs`, dan `answers` (`structured.ts`, `question.ts`) menggantikan kotak JSON. Kolom teknis (`dc_metadata`, `sister_payload`, `ledger`, muatan PDDikti) tidak ditampilkan.
- Tabel tanpa `GET /{id}` memakai baris daftar untuk dialog rincian, sehingga isi modul ajar dan asesmen dapat dibaca kembali.
- `GENERIC_WRITABLE_COLUMNS` di `capabilities.ts` dibangkitkan dari `writable_columns.rs`. Kolom di luar daftar tidak dikirim: disembunyikan saat menambah, hanya baca saat mengubah. Form Ubah pada jalur generik memuat baris lengkap, jadi kolom yang tidak ada di daftar tidak terhapus.
- `auditSubject.ts` menerjemahkan `entity_table` menjadi nama modul dan data.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
### Belum Dikerjakan
- Tidak ada dari target di atas.
- Tiga temuan yang tersisa (harga dan kuota terkunci, modul ajar dan soal, siswa kelompok) diselesaikan di [1798022314](1798022314_ISIAN_TERKUNCI_DAN_UJI_KLIK.md).

## Gate
| Perintah | Hasil |
|---|---|
| `cargo test --workspace --no-fail-fast` | 200 berkas uji, 718 lulus, 0 gagal |
| `cargo clippy --workspace --all-targets -- -D warnings` | bersih |
| `cargo fmt --all -- --check` | bersih |
| `bun run check-types` | 0 galat |
| `bun test` (`apps/web`) | 340 lulus, 0 gagal |
| `bun run build` | berhasil |
| Gate Python CI (guard, scope, db, plan, manifest, OpenAPI, event, spesifikasi, ikon) | semua lulus |
| Uji klik Chromium: papan jadwal (13 langkah), seret (9 langkah), akun guru | lulus |
| Uji klik Chromium: form modul, periode rapor, berbagi data, server, pegawai, tanda tangan, audit, beranda | lulus di 1280 px; sebagian besar juga di 375 px dan tema gelap |
| Uji klik Chromium: bentrok ruang (8), modul ajar, soal, dan asesmen (9), situs dan halaman (12), peran pegawai (8) | lulus; blok halaman, soal, asesmen, dan situs juga di 375 px tema gelap |
| Uji klik Chromium: buka Ubah lalu simpan tanpa mengubah pada 9 layar jalur generik | tersimpan; data produk kasir sama persis sebelum dan sesudah |

Uji klik terakhir menemukan dua cacat yang langsung diperbaiki: seret untuk memindah atau menukar pelajaran dibatalkan peramban, dan kolom Guru di Daftar jadwal berisi ID bagi akun guru (`employee_name` kini ikut dikirim).

Putaran kedua menemukan cacat lama yang ikut diperbaiki:
- Form Ubah di 89 dari 154 layar jalur generik dan form Tambah di 8 layar selalu ditolak `COLUMN_NOT_WRITABLE`, karena ikut mengirim kolom seperti `status`. `ui-conformance.test.ts` kini memeriksa semua layar.
- Pilihan relasi tampak kosong saat mengubah bila tabel rujukannya tidak punya `GET /{id}`.
- Rincian data menampilkan UUID ruang kerja, dan halaman situs publik menempel ke tepi layar.

## Riwayat Pengerjaan
- 2026-12-23T09:11:49+07:00 — backend, layar web, dan dokumen; bukti: tabel Gate.
- 2026-12-23T10:32:55+07:00 — seret papan dan nama guru di Daftar jadwal diperbaiki, penambahan jadwal oleh guru ditutup, gate diulang.
- 2026-12-23T10:54:42+07:00 — pencatatan guru pengganti dibatasi ke peran penyusun jadwal (persetujuan pemilik); uji backend penuh diulang.
- 2026-12-23T11:29:39+07:00 — bentrok ruang, isian JSON, peran pegawai, dan form Ubah jalur generik; gate dan uji klik diulang.
