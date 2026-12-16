# Madrasah diniyah sebagai lembaga terpisah di UI demo

> Revisi taksonomi (PDF/MDT/SPM, tiga jenjang) ada di [1797098700](1797098700_DINIYAH_PDF_MDT_SPM.md). Dokumen ini mencatat versi awal (empat jenjang).

## Informasi Task
- ID: 1797098396
- WP: — (permintaan pemilik; lanjutan task 1796977994 UI demo revisi A–Z)
- Tugas terkait: T-110 (lembaga & kategori), `core_units`, `edu_grade_levels`, `edu_study_groups`
- Status: DONE
- Dibuat: 2026-12-12T17:59:56+07:00
- Agent/Pengembang: DeepSeek V4 (AI agent)

## Deskripsi Permasalahan
Permintaan pemilik (2026-12-12): "diniyah dan pondok seharusnya kelasnya berbeda. karena diniyah
secara aturan harus berbeda lembaga. karena jenjang diniyah banyak dan berbeda." Sebelumnya
madrasah diniyah dimodelkan sebagai bagian dari Pondok Pesantren Al-Hikmah (kelas Ula/Wustha/Ulya
menempel di unit pondok, berbagi lembaga, nomor induk, dan istilah). Backend belum punya model
lembaga/jenjang diniyah tersendiri.

## Solusi & Rencana
- **Lembaga baru** `unit-madin` "Madrasah Diniyah Takmiliyah Al-Hikmah" (kode `MDTAH`, NPSN
  `510032730012`, kategori baru `DINIYAH` di `InstitutionCategory`), bukan unit ber-kategori
  `PESANTREN`. Modul Asrama & Pesantren (`units: ["PESANTREN"]`) otomatis tidak muncul di madin;
  istilah/UI diniyah punya label sendiri.
- **Jenjang diniyah** 4 tingkat (Awaliyah, Ula, Wustha, Ulya) × 2 kelas (putra/putri) = 8 kelas,
  kurikulum `PESANTREN_SALAF` "Kurikulum Madrasah Diniyah Takmiliyah". Pondok kehilangan seluruh
  kelas diniyah; santri pondok `study_group_id = null`, `grade = "Pondok"`.
- **Pendaftaran lintas lembaga**: santri pondok yang sama (person/NIK sama) didaftarkan ulang sebagai
  santri madin — baris `mod_students` dan kelas sendiri, wali disalin. Rizky menjadi contoh: terdaftar
  di SMA, pondok, dan madin. Santri baru ditambah untuk jenjang Awaliyah & Ula.
- **Istilah**: `PRESET_TERMS.DINIYAH` (Santri, Ustadz/Ustadzah, Kelas diniyah, Jenjang, Kepala
  Madrasah, NIS Diniyah); label kolom `study_group_id` → "Kelas diniyah"; label nomor induk/periode
  diniyah; `getTerminology` meneruskan `DINIYAH`.
- **Modul**: `education.ts` — `SCHOOLS`/`NOT_COURSE` + `DINIYAH`; label & kolom siswa, PPDB, mapel,
  rombel, tingkat, jadwal, penilaian, kenaikan per kategori; view `kitab`/`progres-kitab` dipindah ke
  modul Akademik dengan `units: ["DINIYAH"]`.
- **Seed**: `seed/diniyah.ts` baru (`seedDiniyah(ctx, pondok)`); `seed/pondok.ts` dibersihkan dari
  diniyah (tanpa kelas, kitab, jadwal, nilai); `seed.ts` mendaftarkan madin + `rizky:unit-madin`;
  `foundation.ts` penomoran/mapel/jabatan/kalender/kenaikan diniyah + transfer ustadz madin→STAI.
- **Nav & panel**: `shell/nav.ts` cabang guru `DINIYAH` ("Mengajar diniyah", tanpa Tahfidz);
  `Workspace.svelte` opsi kategori "Madrasah diniyah"; `schema.extra.ts` label enum `DINIYAH`.
- **Filter daftar**: opsi filter ber-referensi (`EntityList.svelte`) memakai `scoped()` sehingga
  kelas/pegawai lembaga lain tidak bocor ke dropdown (mis. kelas diniyah tak muncul di pondok).

## Wujud di /demo
| Bagian | Perilaku |
|---|---|
| Switch lembaga / `?lembaga=madin` | Madrasah Diniyah Takmiliyah Al-Hikmah sebagai lembaga sendiri |
| Peserta didik madin | 84 santri, label "Santri", kolom "Nomor induk santri" & "Kelas diniyah", filter 8 kelas |
| Peserta didik pondok | 72 santri, kolom "Kelas pengajian" kosong (`—`), "Boarding status"; tanpa kelas diniyah |
| Rombel madin | 8 kelas (Awaliyah/Ula/Wustha/Ulya × putra/putri), wali kelas ustadz/ustadzah |
| Tingkat madin | 4 jenjang berurutan |
| Kitab & progres | 13 kitab + progres + sorogan, hanya di madin |
| Ruang guru madin | "Mengajar diniyah" (jadwal, kelas, presensi, nilai, progres kitab), tanpa Tahfidz |
| Portal siswa/wali | Rizky tampil di SMA, Pondok, dan Madin (pendaftaran berbeda, orang sama) |

## Kebutuhan Backend (target, belum ada)
1. Kategori lembaga `DINIYAH` pada `core_units.category` (CHECK) + label UI.
2. Model jenjang diniyah per lembaga (`edu_grade_levels` sudah cukup; perlu validasi bahwa jenjang
   diniyah tidak dipakai bersama pondok).
3. Pendaftaran lintas lembaga: satu `core_persons`/NIK dengan banyak baris `mod_students` per
   `scope_id`; nomor induk per lembaga (sudah ada di `core_number_formats`).
4. Pemisahan modul per kategori: `module_guard`/katalog modul harus menghormati kategori lembaga
   (Asrama & Pesantren hanya `PESANTREN`, kitab/sorogan hanya `DINIYAH`).
5. Istilah per kategori di server (bila label dihasilkan backend) — saat ini label hanya di UI demo.

## Verifikasi
| Perintah | Hasil |
|---|---|
| `bun run check-types` (dari `frontend/`) | 5/5 paket, svelte-check 0 galat 0 peringatan |
| `bun run build` (dari `frontend/`) | 2/2 tugas, exit 0 |
| Seed (skrip sementara) | pondok 72 siswa/0 kelas; madin 84 siswa/8 kelas/4 jenjang/96 jadwal; Rizky madin & pondok person sama, baris berbeda; pondok `grade=Pondok`, `study_group_id=null`; madin `Wustha A (putra)` |
| Uji peramban: daftar siswa | madin 84 + filter 8 kelas diniyah; pondok 72 + filter kelas kosong (`—`), tanpa kelas diniyah |
| Uji peramban: rombel & tingkat madin | 8 kelas (4 jenjang × putra/putri), 4 tingkat Awaliyah–Ulya |
| Uji peramban: kitab | 13 kitab, filter tingkat Ula/Wustha/Ulya |
| Uji peramban: ruang guru `?lembaga=madin` | Ahmad Fauzi "Ustadz Nahwu · Wali kelas Awaliyah A", nav "Mengajar diniyah", tanpa Tahfidz |
| Uji peramban: portal siswa & wali | Rizky di madin "Santri · Wustha A (putra)"; wali 5 pendaftaran (Rizky SMA/Pondok/Madin, Nadia SMA, Fajar SMP) |
| Uji peramban: nav admin | pondok punya "Asrama & Pesantren", madin tidak; madin punya label diniyah (mapel/kelas/jenjang/jadwal/nilai diniyah) |
| Deploy | Image `:demo` `697260d63ada` (rollback `:demo-prev` `964e590cfcd3`); container `postren-selfhosted-web-1` healthy; `/login`, `/demo`, `/demo/admin/modules/students/siswa?lembaga=madin`, `/demo/guru?lembaga=madin` → 200 via Tailscale |

## Catatan
- Data demo hanya di memori peramban; muat ulang mengembalikan data seed (bukan bug).
- `cargo test`/gate backend tidak dijalankan: tidak ada perubahan backend.
- Cek `=== "PESANTREN"` di ~18 komponen UI sengaja tidak diubah: diniyah memakai tampilan generik
  sekolah (jadwal pelajaran, penilaian mapel); hanya array modul, label, nav guru, dan penomoran yang
  ditambah `DINIYAH`.
