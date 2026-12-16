# WP-9.2 — Renderer SDUI, verifikasi JWS, migrasi layar, cache offline, tinjauan keamanan/kebijakan toko (T-271, T-274, T-275)

Tanggal: 2026-12-16. Milestone M9.

## 1. Kondisi awal

- Bootstrap WP-9.1 sudah mengirim manifest JWS EdDSA, tetapi `payload` hanya berisi daftar kunci layar dan klien belum memverifikasi tanda tangan.
- Aplikasi Expo masih punya layar native statis; `approvals`, `expenses`, `wallet`, `operasional` belum server-driven.
- Cache bootstrap hanya JSON mentah di SecureStore (`postren_bootstrap_v1`), tanpa ETag/TTL, dan belum ada tinjauan keamanan/kebijakan toko tertulis.

## 2. Perubahan

| Berkas | Perubahan |
|---|---|
| `backend/crates/postren-core/src/mobile_manifest.json` | Definisi seluruh layar SDUI/native (key, judul, tipe, renderer, fitur, kapabilitas, allowlist, form+schema, loads+row_actions); termasuk layar baru `my_invoices` ("Tagihan Anak") yang membaca `GET /portal/invoicing` tanpa rilis toko |
| `backend/crates/postren-core/src/mobile.rs` | `include_str!` manifest, `RENDERER_VERSION=1`, `MANIFEST_TTL_SECONDS=300`; query `renderer_version` (selain 1 ditolak `RENDERER_UNSUPPORTED`); payload manifest memuat `renderer_version`, `ttl_seconds`, fitur diizinkan, dan definisi layar terfilter; fitur baru `my_invoices` (modul `invoicing`); `ETag` + `Cache-Control: private, max-age=300` + `304` untuk `If-None-Match`; unit test validasi manifest + filter fitur |
| `backend/tests/tenant/tests/mobile_bootstrap.rs` | Fixture modul `invoicing`; uji manifest bertanda tangan memverifikasi layar SDUI (`wallet`, dsb.) + `my_invoices`, ETag/304, dan penolakan `renderer_version=2` |
| `frontend/apps/mobile/lib/sdui.ts` | Helper murni: decode base64url/UTF-8, `verifyManifest` (EdDSA via `tweetnacl`, `kid` + JWKS, payload harus sama dengan `manifest.payload`, validasi bentuk + versi renderer), allowlist `METHOD /path` dengan `{id}` satu segmen, `resolvePath` ber-encode, koersi nilai form, validasi skema JSON (wajib/tipe/minimum/minLength/format uuid/pattern), amplop cache + TTL |
| `frontend/apps/mobile/lib/api.ts` | `requestMeta()` mengembalikan `{notModified, data, etag}` dan mengirim `If-None-Match`; `request()` memakai jalur yang sama; `fetchPublicJson()` untuk JWKS |
| `frontend/apps/mobile/lib/bootstrap.ts` | Cache berversi `postren_bootstrap_v2` (bootstrap + manifest terverifikasi + ETag + `expires_at`), kirim `renderer_version`, `If-None-Match` → 304 memperpanjang TTL, verifikasi JWS lewat JWKS sebelum simpan, fallback offline ke cache terverifikasi, bersihkan cache v1/v2 saat keluar |
| `frontend/apps/mobile/components/SduiScreen.tsx` | Renderer SDUI v1: memuat layar dari manifest terverifikasi, merender form (teks/angka/date/uuid/gambar via ImagePicker), submit dan aksi baris dengan cek allowlist + validasi skema + konfirmasi + refresh, menangani state kosong/memuat/tidak tersedia, hasil feeder PDDIKTI, penanda mode offline |
| `frontend/apps/mobile/app/sdui/[key].tsx` | Rute generik layar SDUI |
| `frontend/apps/mobile/app/{approvals,expenses,wallet,operasional}.tsx` | Berkas tipis yang mendelegasikan ke `SduiScreen` (paritas fungsi lama: setujui/tolak, klaim nota, top up, cutoff gaji/balik jurnal/kirim feeder) |
| `frontend/apps/mobile/app/index.tsx` | Menu dibangun dari `manifestData.screens` terverifikasi; layar SDUI ke `/sdui/<key>`, native tetap `/<key>`; fallback lama tetap ada sebelum bootstrap |
| `frontend/apps/mobile/package.json`, `bun.lock` | Dependensi `tweetnacl@1.0.3` untuk verifikasi Ed25519 |
| `frontend/apps/mobile/lib/sdui.test.ts` | 11 uji `bun test` (54 expect): verifikasi JWS sah/salah/payload dipalsukan/tanpa tanda tangan/kunci tak dikenal/renderer asing, base64url/UTF-8, allowlist & resolvePath, validasi/koersi form, TTL cache, validasi berkas manifest + kecocokan allowlist semua aksi |
| `docs/07-deployment/mobile-security-review.md` | Tinjauan keamanan (JWS, allowlist, versi renderer, otorisasi server, pencabutan fitur, cache offline, ETag) + kebijakan Apple/Google (D-08) + risiko tersisa & daftar periksa operator |
| `docs/07-deployment/mobile-ota-pipeline.md` | Bagian SDUI/JWS/allowlist/ETag/TTL/offline + rujukan tinjauan keamanan |

Keputusan teknis: manifest layar adalah data JSON di inti yang difilter berdasarkan fitur yang lolos kebijakan lalu ditandatangani; klien memverifikasi terhadap JWKS dan menolak manifest yang gagal verifikasi tanpa menimpa cache layar terverifikasi. ETag dihitung dari DTO tanpa `server_time` agar stabil antarpermintaan. Tanpa kunci tanda tangan server mengirim manifest dev tanpa tanda tangan (dilarang di produksi; tercatat di tinjauan).

## 3. Gerbang

| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | bersih |
| `cargo clippy -p postren-core --all-targets -j 1 -- -D warnings` | selesai tanpa peringatan |
| `cargo test -p postren-core --lib mobile -j 1` | 9 lulus, 0 gagal |
| `cargo test -p postren-tenant-tests --test mobile_bootstrap -j 1` | 3 lulus, 0 gagal |
| `bun test lib/sdui.test.ts` (`frontend/apps/mobile`) | 11 lulus, 0 gagal, 54 `expect()` |
| `bun run check-types` (`frontend/apps/mobile`) | `tsc --noEmit` 0 galat |
| `bun run test` (turbo, web) | 71 lulus, 0 gagal, 99 `expect()` (4 berkas) |
| `python tools/analysis/check_endpoint_guards.py` | OK (207 tulis/207 baseline, 179 baca ber-guard) |
| `python tools/analysis/db_lint.py` | OK |
| `python tools/analysis/check_plan.py` | 129/129 tugas, 46 WP — OK |

Tanpa build sesuai arahan pengguna.

## 4. Celah

1. Data daftar/form tidak di-cache offline (hanya bootstrap + manifest); layar tampil offline tetapi memuat data tetap butuh koneksi. Cache respons per layar dicatat sebagai lanjutan bila diminta.
2. Build EAS, sertifikat penandatanganan OTA, dan uji perangkat nyata (GPS/kamera/NFC/OTA) butuh CI + kredensial; tidak dijalankan sesuai arahan tanpa build.
3. Manifest dev tanpa `POSTREN_SSO_SIGNING_KEY` tidak bertanda tangan; produksi wajib mengatur kunci (tercatat di tinjauan keamanan §3).
4. Payload manifest ditandatangani tetapi tidak dienkripsi — hanya memuat metadata layar/allowlist yang memang boleh dilihat pengguna terautentikasi.
