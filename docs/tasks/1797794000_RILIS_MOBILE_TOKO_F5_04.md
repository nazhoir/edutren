# F5.04 — Aplikasi mobile resmi terbit (audit prasyarat)

- **Status**: TODO. Tidak ada rilis yang dikerjakan. Tugas ini bergantung pada akun dan kunci yang hanya dimiliki pemilik.
- **Waktu**: 2026-12-21T02:13:20+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F5.04. Kriteria: aplikasi lolos peninjauan toko dan dapat dipasang publik.

## Yang diverifikasi
- `bun run check-types` (`tsc --noEmit`) di `frontend/apps/mobile`: **exit 0**.
- Identitas: `app.json` memakai `id.edutren.mobile` (Android dan iOS). Profil EAS: `development`, `production`, dan `whitelabel` (`distribution: store`, `channel: whitelabel`).
- Pipeline OTA dan tinjauan keamanan ada di `docs/07-deployment/mobile-ota-pipeline.md` dan `mobile-security-review.md`. Status tinjauan: "disetujui untuk pengembangan". Daftar periksa operator belum ditandatangani.

## Yang memblokir (perlu pemilik)
1. **Akun dan kredensial**: `EXPO_TOKEN`, `EAS_PROJECT_ID`, akun Google Play dan Apple Developer, serta kunci unggah. Tidak ada di lingkungan ini.
2. **Sertifikat penandatanganan OTA** (`EXPO_UPDATES_CODE_SIGNING_CERTIFICATE`) dan `EDUTREN_SSO_SIGNING_KEY` untuk produksi. Keduanya butuh kunci dari pemilik (lihat `docs/07-deployment/kunci-penandatanganan-offline.md`).
3. **Build EAS dan uji perangkat nyata**: belum dijalankan (tidak ada build di lingkungan ini).
4. **Tinjauan hukum/operator** atas kebijakan privasi dan klasifikasi usia (`mobile-security-review.md` butir 4).

## Celah dari tugas prasyarat
- **F5.03** (portal wali, siswa, guru) baru SEBAGIAN. Fitur portal di mobile belum diaudit.
- **Offline-first** untuk presensi dan nilai belum ada. Cache offline hanya menyimpan bootstrap dan manifest (`mobile-security-review.md` butir 2). Ini masuk lingkup F5.04 dan belum dikerjakan.
- **F2.10** masih SEBAGIAN (login di instalasi uji belum dijalankan).

## Yang bisa dikerjakan tanpa pemilik
- Audit fitur portal mobile dan kesesuaiannya dengan web (F5.03 di mobile).
- Implementasi cache offline untuk presensi dan nilai, dengan TTL dan pengosongan saat keluar.
- Uji login mobile di instalasi uji (F2.10).
