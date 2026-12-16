# WP-0.3 — Swagger Non-Produksi, Batas Body, Timeout, Header Keamanan

## Informasi Task
- ID: 1796809735
- WP: WP-0.3
- Tugas: T-003
- Status: DONE
- Dibuat: 2026-12-09T16:48:54+07:00
- Agent/Pengembang: AI agent (OpenCode)

## Deskripsi Permasalahan
Terverifikasi sebelum perubahan:
- `bins/edutren-server/src/main.rs:157` selalu memasang `SwaggerUi` dan `/api/docs/openapi.json`, termasuk di produksi.
- Tidak ada `DefaultBodyLimit` eksplisit, `TimeoutLayer`, atau header keamanan pada respons gateway.
- Web (`apps/web`) tidak memasang header keamanan/CSP.
- Rujukan: `TASKS.md` T-003 (M-10), `GUIDELINE.md` §8.

## Fitur/Target
- [x] `GET /swagger-ui` di produksi → 404; tidak ada `/api/docs/openapi.json` di produksi.
- [x] Di non-produksi Swagger dan OpenAPI tetap tersedia.
- [x] Request body > batas ditolak 413.
- [x] Timeout request dipasang (408).
- [x] Header `X-Content-Type-Options`, `Referrer-Policy`, `X-Frame-Options` pada gateway.
- [x] Web memasang header yang sama + CSP.

## Solusi & Rencana
1. `AppConfig` mendapat field `env` dari `APP_ENV` dan `is_production()`; Swagger hanya di-merge bila bukan produksi.
2. Gateway: `DefaultBodyLimit::max(2 MiB)`, `TimeoutLayer::with_status_code(408, 60 dtk)`, middleware `security_headers`.
3. Web: `hooks.server.ts` memasang tiga header; CSP `mode: "auto"` di `vite.config.ts` (`script-src 'self'`, `object-src 'none'`, `frame-ancestors 'none'`, `connect-src 'self'`).
4. Kompatibilitas: endpoint yang butuh body > 2 MiB harus memasang `DefaultBodyLimit` sendiri; belum ada endpoint seperti itu.
5. Pembatalan: hapus layer/konfigurasi; tidak ada perubahan data/skema.

## Progress
### Sudah Dikerjakan
- Semua target di atas beserta verifikasi runtime.

### Belum Dikerjakan
- Tidak ada untuk T-003. Aturan CSP ketat untuk aset eksternal baru harus ditinjau saat menambah domain aset.

## Riwayat Pengerjaan
- 2026-12-09T16:48:54+07:00 — Build produksi (`APP_ENV=production`, port 8099): `GET /swagger-ui` → **404**; `GET /health/live` → **200** dengan `x-content-type-options: nosniff`, `referrer-policy: no-referrer`; `POST /api/v1/auth/login` body 3 MiB → **413**.
- 2026-12-09T16:48:54+07:00 — Build non-produksi (`APP_ENV=development`, port 8098): `GET /swagger-ui` → **200**; `GET /api/docs/openapi.json` → **200**, 34.271 byte.
- 2026-12-09T16:48:54+07:00 — Web hasil build (`node build/index.js`): `GET /` → 200; header `x-content-type-options: nosniff`, `referrer-policy: no-referrer`, `x-frame-options: DENY`, `content-security-policy: default-src 'self'; connect-src 'self'; ...`.
- 2026-12-09T16:48:54+07:00 — Gate setelah perubahan: `cargo fmt --all -- --check` → 0; `cargo clippy --workspace --all-targets -- -D warnings` → 0; `cargo test --workspace -j 1` → 133 lulus/0 gagal; `bun run check-types` → 0 error; `bun run build` → sukses.
