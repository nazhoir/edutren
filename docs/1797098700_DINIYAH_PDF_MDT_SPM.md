# Diniyah: PDF, MDT, dan SPM (revisi taksonomi)

## Informasi Task
- ID: 1797098700
- WP: — (permintaan pemilik; lanjutan task 1797098396 & 1797098600)
- Tugas terkait: T-110 (lembaga & kategori), `core_units`, `edu_grade_levels`, `edu_study_groups`
- Status: DONE
- Dibuat: 2026-12-12T20:05:00+07:00
- Agent/Pengembang: DeepSeek V4 (AI agent)

## Deskripsi Permasalahan
Versi awal memakai satu kategori `DINIYAH` dengan empat jenjang (Awaliyah, Ula, Wustha, Ulya).
Permintaan pemilik (2026-12-12): bedakan **Pendidikan Diniyah Formal (PDF)** dan **Madrasah Diniyah
Takmiliyah (MDT)**; keduanya tiga jenjang (Ula, Wustha, Ulya); tambahkan **Satuan Pendidikan
Mu'adalah (SPM)** tiga jenjang di pesantren. PDF wajib berada di pesantren; MDT boleh berdiri
sendiri; SPM berada di pesantren.

## Solusi & Rencana
- **Kategori tetap `DINIYAH`** (istilah, modul, dan penomoran diniyah tidak dipecah), ditambah dua
  dimensi baru pada `core_units`:
  - `diniyah_type` enum `PDF | MDT | SPM` (kolom target).
  - `parent_unit_id` UUID ke `core_units` (kolom target) — induk pondok pesantren.
- **Helper** `data/units.ts`: `DiniyahType`, `DINIYAH_TYPE_LABEL`, `diniyahTypeLabel()`,
  `requiresPesantren()` (PDF & SPM wajib di pesantren).
- **Tiga lembaga** (semua kategori `DINIYAH`, kalender Hijriah, tiga jenjang):
  | Lembaga | Kode | Jenis | Identitas | Induk |
  |---|---|---|---|---|
  | Pendidikan Diniyah Formal Al-Hikmah | `PDFAH` | PDF | NSM 510032730013 | Pondok Pesantren Al-Hikmah |
  | Satuan Pendidikan Mu'adalah Al-Hikmah | `SPMAH` | SPM | NSM 510032730014 | Pondok Pesantren Al-Hikmah |
  | Madrasah Diniyah Takmiliyah Al-Hikmah | `MDTAH` | MDT | NSMD 510032730012 | — (mandiri) |
- **Seed** `seed/diniyah.ts` menjadi satu generator berparameter `unitId`; jenjang Awaliyah dihapus,
  kurikulum/usia/kelas menyesuaikan tiga jenjang. Santri pondok yang sama (NIK sama) didaftarkan
  ulang di ketiga lembaga; Rizky kini punya baris di SMA, Pondok, PDF, SPM, dan MDT.
- **Ruang kerja** `Workspace.svelte`: pilihan jenis diniyah + pondok induk saat menambah lembaga;
  validasi menolak PDF/SPM tanpa induk pesantren; kartu lembaga menampilkan jenis dan induk.
- **Data lintas lembaga** `foundation.ts`: ruang, kalender, jabatan, nomor syahadah per kode lembaga,
  dan mapel tiga jenjang untuk ketiga lembaga.
- **Alias URL**: `?lembaga=pdf`, `?lembaga=spm`, `?lembaga=madin`/`mdt`.

## Kebutuhan Backend (target, belum ada)
1. Migrasi `core_units`: `diniyah_type` (VARCHAR/ENUM `PDF`/`MDT`/`SPM`, nullable) dan
   `parent_unit_id` (UUID, FK `core_units`, nullable).
2. Validasi endpoint lembaga: `diniyah_type` hanya untuk kategori `DINIYAH`; PDF & SPM wajib punya
   `parent_unit_id` yang ber-kategori `PESANTREN`; MDT boleh tanpa induk.
3. Endpoint lembaga mengembalikan `diniyah_type` dan `parent_unit_id` agar UI/istilah menyesuaikan.
4. Bila kelak PDF/SPM punya kurikulum/penomoran resmi berbeda, tambahkan profil per jenis diniyah
   (saat ini masih berbagi modul dan istilah `DINIYAH`).

## Verifikasi
| Perintah | Hasil |
|---|---|
| `bun run check-types` (dari `frontend/`) | 5/5 paket, svelte-check 0 galat 0 peringatan |
| `bun run build` (dari `frontend/`) | 2/2 tugas, exit 0 |
| Seed (skrip sementara) | PDF/SPM/MDT masing-masing 90 santri, 6 kelas, 3 jenjang (Ula/Wustha/Ulya), 72 jadwal, 16 mapel; `diniyah_type` & `parent_unit_id` terisi; Rizky terdaftar di 5 lembaga |
| SSR lokal (`node build`, port 4199) | 9 halaman demo (admin/guru/siswa, PDF/SPM/MDT, ruang kerja) → 200; ruang kerja memuat ketiga jenis + induk; tingkat PDF/SPM/MDT hanya Ula/Wustha/Ulya (tanpa Awaliyah); nav guru diniyah tanpa Tahfidz |
| Deploy | Image `:demo` `70ae19c41901` (rollback `:demo-prev` `f95bc9cc58c7`); container `postren-selfhosted-web-1` healthy; `/demo`, ruang kerja, admin PDF/SPM, guru PDF, siswa SPM → 200 via Tailscale |

## Catatan
- Data demo hanya di memori peramban; muat ulang mengembalikan data seed.
- Tidak ada perubahan backend; `cargo` tidak dijalankan.
- Dokumen 1797098396 (versi empat jenjang) bersifat historis dan direvisi oleh task ini.
