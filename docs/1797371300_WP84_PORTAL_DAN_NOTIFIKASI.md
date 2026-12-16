# WP-8.4 — Portal wali/peserta didik dan pusat notifikasi (T-112, T-113)

Tanggal: 2026-12-16. Milestone M8. Lingkup: T-112 (portal wali/siswa) dan T-113 (pusat notifikasi).

## 1. Kondisi awal

- Portal wali (`/guardian`) dan peserta didik (`/student`) sudah punya kerangka sendiri (`LivePortalShell`, navigasi mobile-first, beranda pengumuman + notifikasi) dan peta menu → endpoint di `lib/app/portalRoutes.ts`; isi halaman dirender `PortalScreen`/`PortalList` memakai endpoint `/api/v1/portal/*` (WP-2.3), bukan endpoint staf.
- Pusat notifikasi `/notifications` (`LiveNotifications.svelte`) sudah punya lonceng, daftar, tandai satu, dan tandai semua — tetapi panel "Kanal pemberitahuan" hanya state lokal yang tidak pernah tersimpan, dan backend sudah menyediakan `GET/PUT /api/v1/notifications/preferences`.

## 2. Perubahan

| Berkas | Perubahan |
|---|---|
| `lib/app/portalRoutes.ts` | rute baru `/student/rapor` dan `/guardian/rapor` → `/api/v1/portal/academic/report-cards` (rapor + dispensasi BR-RPT-01) |
| `lib/app/liveNav.ts` | tautan **Rapor** pada menu portal peserta didik (FORMAL) dan wali (semua jenis lembaga) |
| `lib/app/LiveNotifications.svelte` | preferensi kanal dibaca dari server (`IN_APP`, `EMAIL`, `PUSH`) dan disimpan lewat `PUT`; kanal palsu `wa`/`digest` dihapus |
| `lib/app/ui-conformance.test.ts` | blok `portal dan notifikasi (T-112/T-113)`: setiap tautan portal wajib punya rute isi; preferensi notifikasi wajib memakai endpoint server |

Pembatasan "wali hanya melihat anaknya" tetap ditegakkan server pada rute `/portal/*`; UI hanya memanggil rute portal.

## 3. Gerbang

| Perintah | Hasil |
|---|---|
| `bun test src/lib/app/ui-conformance.test.ts` | 52 lulus, 0 gagal, 62 `expect()` |
| `bun run test` (turbo) | 69 lulus, 0 gagal |
| `bun run check-types` (turbo) | 5 tugas sukses; `svelte-check` 0 galat 0 peringatan |
| `python tools/analysis/check_plan.py` | 129 tugas terjadwal/129, 46 WP — OK |

Tanpa build.

## 4. Celah

1. Kanal WhatsApp dan ringkasan harian tidak ada di backend; hanya tiga kanal nyata yang ditampilkan.
2. Preferensi kanal berada di panel notifikasi, belum halaman preferensi tersendiri.
3. Rapor portal memakai endpoint `/portal/academic/report-cards`; tampilan tab rapor untuk jenis lembaga non-formal mengikuti menu yang ada (santri/mahasiswa memakai Nilai/KHS).
