# WP-9.1 — Bootstrap mobile, kebijakan fitur, OTA terkontrol, negosiasi kapabilitas (T-270, T-272, T-273)

Tanggal: 2026-12-16. Milestone M9.

## 1. Kondisi awal

- Aplikasi Expo (`frontend/apps/mobile`) punya 7 layar native statis yang disaring dari `enabled_modules` di `/auth/me`; tidak ada bootstrap terpusat, negosiasi kapabilitas native, maupun kebijakan fitur per merek.
- `expo-updates` dan channel per merek (`brand-<slug>`) sudah dikonfigurasi (Fase 6), tetapi belum ada kendali server atas rollout/rollback dan belum ada penandatanganan kode.
- Belum ada tabel `core_mobile_feature_policies`, `core_mobile_ota_channels`, maupun endpoint `/api/v1/mobile/*`.

## 2. Perubahan

| Berkas | Perubahan |
|---|---|
| `backend/migrations/20261210000071_mobile_bootstrap.sql` | `core_mobile_feature_policies` (unik per lingkup+merek+modul+fitur+peran+channel; `rollout_percent`, `min_app_version`, `enabled`) dan `core_mobile_ota_channels` (unik per lingkup+merek+platform+channel; `runtime_version`, `rollout_percent`, `is_active`, `release_notes`); keduanya RLS + FORCE dengan `edutren_scope_allowed` |
| `backend/crates/edutren-core/src/mobile.rs` | `GET /api/v1/mobile/bootstrap` (fitur/layar kompatibel, `hidden_screens` beralasan `MODULE_NOT_INSTALLED`/`CAPABILITY_MISSING`/`FEATURE_DISABLED`/`MIN_APP_VERSION`/`ROLLOUT`, tema, terminologi, manifest JWS EdDSA, kebijakan update/OTA); admin `GET/PUT/DELETE /feature-policies` dan `/ota-channels` (guard admin, scope token, transaksi tenant, audit `MOBILE_*`); 6 unit test |
| `backend/crates/edutren-core/src/sso.rs` | `sign_jws()` memakai `EDUTREN_SSO_SIGNING_KEY`/`EDUTREN_SSO_KEY_ID` yang sama dengan IdP |
| `backend/crates/edutren-core/src/lib.rs` | modul `mobile`, nest `/mobile`, path OpenAPI |
| `backend/tests/tenant/tests/mobile_bootstrap.rs` | 3 uji DB: kebijakan merek menonaktifkan fitur + rollout + cabut + audit; OTA wajib/rollout/rollback + audit; manifest bertanda tangan |
| `frontend/apps/web/src/routes/mobile/+page.svelte` | halaman Admin → Aplikasi mobile untuk menyimpan/menarik kebijakan fitur dan kanal OTA |
| `frontend/apps/web/src/lib/app/liveNav.ts` | tautan menu "Aplikasi mobile" |
| `frontend/apps/mobile/lib/bootstrap.ts` | `loadBootstrap()` mengirim versi/runtime/platform/channel/kapabilitas/`install_id`/merek, cache SecureStore, tema terakhir, dan pembersihan cache saat keluar |
| `frontend/apps/mobile/app/index.tsx` | layar dari `bootstrap.screens`, pesan fitur tidak tersedia, pemberitahuan pembaruan, fallback `/auth/me` |
| `frontend/apps/mobile/app/_layout.tsx` | warna header/konten dari tema bootstrap |
| `frontend/apps/mobile/app.config.ts` | `extra.mobileCapabilities` dari `EXPO_PUBLIC_MOBILE_CAPABILITIES`; `updates.codeSigningCertificate`/`codeSigningMetadata` dari env |
| `.github/workflows/whitelabel-mobile-factory.yml` | input `capabilities`, decode secret sertifikat penanda tangan OTA, verifikasi config |
| `docs/07-deployment/mobile-ota-pipeline.md` | dokumentasi pipeline tiga tingkat, rollout/rollback, penandatanganan, kapabilitas |
| `frontend/apps/web/src/lib/app/ui-conformance.test.ts` | 2 uji konformansi `aplikasi mobile (T-270/T-272/T-273)` |

Keputusan teknis: kebijakan paling spesifik menang (merek + peran + modul > lebih umum); rollout deterministik `SHA-256(install_id) % 100`; bootstrap berupa GET sehingga tidak menambah endpoint tulis, sedangkan endpoint admin tetap ber-guard admin, scope token, transaksi tenant, dan audit. Kanal OTA nonaktif = rollback tanpa menghapus riwayat.

## 3. Gerbang

| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | bersih |
| `cargo clippy -p edutren-core --all-targets -j 1 -- -D warnings` | selesai tanpa peringatan |
| `cargo test -p edutren-core --lib mobile -j 1` | 7 lulus, 0 gagal |
| `cargo test -p edutren-tenant-tests --test mobile_bootstrap -j 1` | 3 lulus, 0 gagal |
| `bun test src/lib/app/ui-conformance.test.ts` | 54 lulus, 0 gagal, 73 `expect()` |
| `bun run test` (turbo, web) | 71 lulus, 0 gagal, 99 `expect()` (4 berkas) |
| `bun run check-types` (frontend) | 5 tugas sukses, `svelte-check` 0 galat 0 peringatan |
| `bun run check-types` (`frontend/apps/mobile`) | `tsc --noEmit` 0 galat |
| `python tools/analysis/check_endpoint_guards.py` | OK (207 tulis/207 baseline, 179 baca ber-guard) |
| `python tools/analysis/db_lint.py` | OK |
| `python tools/analysis/check_plan.py` | 129/129 tugas, 46 WP — OK |

Tanpa build sesuai arahan pengguna.

## 4. Celah

1. Verifikasi tanda tangan JWS manifest di klien (kunci publik `kid` → JWKS) adalah T-271/WP-9.2; klien baru menolak manifest tanpa tanda tangan bila server mengirim `kid`.
2. Renderer SDUI, migrasi layar (`approvals`/`expenses`/`wallet`/`operasional`), cache offline berversi + ETag/TTL, dan tinjauan kebijakan toko D-08 adalah WP-9.2 (T-271/T-274/T-275).
3. Kebijakan fitur/OTA dibaca dari lingkup ruang kerja aktif (`active_module_scope`), belum diwarisi dari yayasan ke lembaga; admin yayasan yang ingin kebijakan lembaga perlu mengatur pada lingkup lembaga.
4. Eksekusi build EAS, unggah `EXPO_UPDATES_CODE_SIGNING_CERTIFICATE_BASE64`/`EXPO_TOKEN`/`EAS_PROJECT_ID`, dan uji perangkat nyata (GPS/NFC/OTA) butuh CI dan kredensial operator.
5. Sesuai arahan, tidak ada build; langkah CI/workflow diverifikasi lewat typecheck dan pemeriksaan config lokal, bukan pada runner GitHub.
