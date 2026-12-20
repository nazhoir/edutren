# F2.08 — Hapus data contoh dan sisa demo di web

- **Status**: SEBAGIAN. Data contoh Yayasan/lembaga dihapus dari kode produksi. Sisa: peta peran demo di `liveNav.ts`
  masih menjadi cadangan saat izin belum dimuat.
- **Waktu**: 2026-12-20T18:04:58+07:00
- **Pelaksana**: Claude (AI agent)
- **Dependensi**: F0.11 (DONE).

## Masalah awal
`lib/shared/schema/units.ts` berisi lembaga contoh ("SMA Al-Hikmah", NPSN, alamat contoh) dan diimpor oleh
`lib/shared/core/permissions.ts` dan `lib/shared/modules/registry.ts`.

## Yang diubah
- `frontend/apps/web/src/lib/shared/schema/units.ts`: **dihapus**. Satu-satunya pengimpor adalah dua berkas di atas.
- `lib/shared/core/permissions.ts`: impor `ALL_UNITS` dihapus (tidak dipakai).
- `lib/shared/modules/registry.ts`: impor units dihapus; fungsi `moduleAvailableIn`, `viewAvailableIn`,
  `viewLabel`, dan `unitsUsing` dihapus. Tidak ada pemanggil di luar berkas itu (diperiksa dengan grep di seluruh
  `frontend/apps/web/src`), jadi perilaku aplikasi tidak berubah.

## Perintah dan hasil
| Perintah | Hasil |
|---|---|
| `infra/dev-web.sh check` (check-types + test) | svelte-check 0 error, 0 warning; test 166 lulus, 0 gagal |
| `grep -rn "schema/units" frontend` | tidak ada sisa |

## Sisa
1. **Peta peran demo** di `lib/app/liveNav.ts` (`roleByCode` dari `lib/shared/core/permissions.ts`): dipakai bila
   izin efektif (`permissions`) belum dimuat. Menghapusnya berarti menu kosong hingga `/auth/me` selesai; perlu
   dipastikan dulu server selalu mengirim izin, lalu uji `moduleNav.test.ts` diperbarui.
2. Tidak ada gerbang otomatis yang mencegah impor data contoh kembali ke kode produksi.
