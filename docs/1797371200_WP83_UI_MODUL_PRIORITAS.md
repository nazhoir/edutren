# WP-8.3 — UI modul prioritas (T-111)

Tanggal: 2026-12-16. Milestone M8. Lingkup: T-111 — daftar, buat, ubah status, state kosong/memuat/gagal, dan hak akses untuk modul prioritas: academic → elearning → cbt → library → counseling → student_affairs → boarding.

## 1. Kondisi awal

Renderer generik sudah menjadi satu-satunya jalur UI modul: `DynamicModuleView` (daftar + pencarian/saringan + form bertipe + aksi baris) dan `RecordDetail` (detail + tab anak + riwayat), dengan konfigurasi tampilan per modul di `apps/web/src/lib/demo/modules/*` dan aksi alur kerja terpusat di `lib/app/actions.ts` (hanya aksi yang rutenya ada yang tampil). State kosong/memuat/gagal dan izin baca/tulis sudah dipakai bersama (WP-8.1).

Karena itu pekerjaan T-111 adalah **audit + kunci**, bukan menulis ulang layar per modul.

## 2. Audit cakupan

Jumlah tabel modul / tabel tanpa tampilan:

| Modul | Tabel | Tanpa tampilan |
|---|---|---|
| academic | 46 | 0 |
| elearning | 7 | 0 |
| cbt | 8 | 0 |
| library | 5 | 0 |
| counseling | 12 | 0 |
| student_affairs | 7 | 1 (`saf_evote_ballots`) |
| boarding | 14 | 0 |

`saf_evote_ballots` sengaja tidak punya tampilan data: isi kertas suara rahasia; hasil dibaca lewat panel `student_affairs/results` pada pemilihan.

## 3. Uji konformansi baru (`modul prioritas (T-111)`)

Tiga uji di `apps/web/src/lib/app/ui-conformance.test.ts`:

1. Setiap modul prioritas punya minimal satu tampilan daftar (non-custom) dan satu tampilan tulis (izin tulis, tidak `readonly`).
2. Setiap tabel modul prioritas (kecuali kertas suara) tampil sebagai tampilan atau tab anak di salah satu modul.
3. Setiap kolom `status`/`stage` dapat diubah lewat form tulis atau aksi alur kerja. Pengecualian tercatat karena status ditetapkan alur server:
   - `rpt_cards` — terbit dari proses periode rapor,
   - `cbt_student_attempts` — dinilai/timeout di server,
   - `lms_submissions` — dinilai lewat `PATCH /submissions/{id}/grade`.

## 4. Gerbang

| Perintah | Hasil |
|---|---|
| `bun test src/lib/app/ui-conformance.test.ts` | 50 lulus, 0 gagal |
| `bun run test` (turbo) | 67 lulus, 0 gagal |
| `bun run check-types` (turbo) | 5 tugas sukses; `svelte-check` 0 galat 0 peringatan |
| `python tools/analysis/check_plan.py` | 129 tugas terjadwal/129, 46 WP — OK |

Tanpa build.

## 5. Celah

Mekanisme aksi daftar memakai `POST /{id}/<kunci>`, sehingga aksi berbasis `PATCH /{id}/grade` (penilaian tugas LMS) belum bisa dipasang sebagai tombol aksi; penilaian tetap lewat form/edit. Dicatat untuk WP modul terkait, tidak diperbaiki di sini.
