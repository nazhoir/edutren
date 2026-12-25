# F1.05 — Header keamanan HTTP dan kebijakan cookie

- **Tugas:** F1.05
- **Status:** SEBAGIAN
- **Fase:** F1
- **Tanggal:** 2026-12-20 (sesi lanjutan)

## Kondisi sebelum

`bins/edutren-server/src/main.rs` (`security_headers`) hanya mengirim `X-Content-Type-Options: nosniff`,
`Referrer-Policy: no-referrer`, dan `X-Frame-Options: DENY`. Cookie sesi di web (`frontend/apps/web/src/routes/api/[...path]/+server.ts`)
sudah `httpOnly`, `sameSite: lax`, dan `secure` untuk HTTPS.

## Perubahan

`apply_security_headers(path, headers)` (fungsi murni) menambahkan:
- `Strict-Transport-Security: max-age=31536000`. Browser mengabaikan HSTS yang diterima lewat HTTP, sehingga aman dikirim tanpa cek produksi.
- `Content-Security-Policy: default-src 'none'; frame-ancestors 'none'` untuk respons API. Jalur `/swagger-ui` (hanya di luar produksi) dikecualikan karena memerlukan skrip inline.
- `Permissions-Policy: camera=(), microphone=(), payment=()`.

## Gerbang yang dijalankan

- `infra/dev-rust.sh cargo test -p edutren-server security_header` → 2 lulus
  (`api_response_mendapat_header_keamanan_lengkap`, `swagger_ui_dikecualikan_dari_csp_ketat`).
- `infra/dev-rust.sh cargo clippy -p edutren-server --all-targets -- -D warnings` → OK.
- `infra/dev-rust.sh cargo fmt --all -- --check` → exit 0.

## Yang belum

- **Uji integrasi HTTP** (kriteria): uji di atas memeriksa fungsi header, bukan respons router penuh.
- **CSP web (SvelteKit)**: belum ada. Penetapan domain skrip dan gaya perlu keputusan pemilik dan pengujian UI.
- **Pemindaian OWASP ZAP baseline**: belum dijalankan (tidak ada di host).
- **Kebijakan cookie**: sudah sesuai di web. Belum ada uji otomatis.
- **CORS hanya origin terdaftar**: sudah dibatasi lewat `CORS_ALLOWED_ORIGINS` (lihat F1.01).

## Verifikasi HTTP (2026-12-20)

- Gateway dev (`edutren.service`) berjalan. `GET /health/ready` mengembalikan `nosniff`, `no-referrer`, `DENY`,
  tetapi tanpa `Strict-Transport-Security`, `Content-Security-Policy`, dan `Permissions-Policy`.
- Biner terpasang (`~/.local/share/edutren/bin/edutren-server` dan `.prev`) tidak memuat string header baru
  (`camera=()`, `max-age=31536000` nihil). Jadi verifikasi HTTP untuk perubahan ini belum mungkin dilakukan.
- Untuk verifikasi: bangun ulang di container (`infra/dev-rust.sh`), pasang biner baru sesuai runbook
  AGENTS §6 (simpan `.prev`), lalu `infra/dev-gateway-unit.sh restart`. Belum dilakukan: merestart layanan dev
  bersama butuh persetujuan pemilik.

## Penerapan dan verifikasi (2026-12-20, disetujui pemilik)

- Biner rilis dibangun ulang (`infra/dev-rust.sh cargo build --release -p edutren-server`, 8m 06s).
  Biner lama disimpan sebagai `~/.local/share/edutren/bin/edutren-server.prev`; biner baru dipasang
  (ganti via berkas sementara, karena biner lama sedang berjalan) lalu `infra/dev-gateway-unit.sh restart`.
- Verifikasi live `GET /health/ready`: `strict-transport-security: max-age=31536000`,
  `permissions-policy: camera=(), microphone=(), payment=()`, `content-security-policy: default-src 'none'; frame-ancestors 'none'`,
  plus `nosniff`, `no-referrer`, `DENY`.
- Belum: header web (CSP di frontend), uji HTTP terotomasi, dan pemindaian ZAP.
- Temuan: `GET /swagger-ui/` (200) tidak memuat header keamanan apa pun, termasuk HSTS dan CSP. Rute ini tampaknya
  dilayani di luar lapisan `security_headers`. Dicatat untuk F1.05 berikutnya; belum diperbaiki.

## Perbaikan `/swagger-ui` (2026-12-20)

- Penyebab: `SwaggerUi` di-`merge` setelah semua `.layer(...)` di `bins/edutren-server/src/main.rs`, jadi rutenya
  tidak melewati `security_headers`. Kini digabung sebelum layer (hanya di luar produksi, seperti sebelumnya);
  `/swagger-ui` tetap dikecualikan dari CSP ketat tetapi mendapat nosniff, Referrer-Policy, X-Frame-Options, HSTS,
  dan Permissions-Policy.
- Gerbang: fmt exit 0, clippy `-D warnings` exit 0, `cargo test --workspace` 507/0.
- Belum: biner dev belum dibangun ulang/dipasang, jadi verifikasi live `/swagger-ui/` belum dilakukan
  (butuh restart `edutren.service`). Belum juga: CSP web dan ZAP.

## Verifikasi live `/swagger-ui` (2026-12-20, disetujui pemilik)

- Biner rilis dibangun ulang (`cargo build -j 2 --release -p edutren-server`, 11m 37s), biner lama disimpan
  `.prev`, `infra/dev-gateway-unit.sh restart`.
- `GET /swagger-ui/` 200 dengan `nosniff`, `no-referrer`, `DENY`, `strict-transport-security: max-age=31536000`,
  `permissions-policy: camera=(), microphone=(), payment=()`; tanpa CSP (sesuai pengecualian).
  `GET /health/ready` tetap membawa CSP ketat. `/api/docs/openapi.json` 200; halaman publik lewat tunnel 200.
- Belum: CSP web (SvelteKit) dan pemindaian ZAP.

## Penyelesaian (2026-12-20, sesi lanjutan)

### Koreksi kondisi web

Catatan "CSP web belum ada" di atas keliru: `frontend/apps/web/vite.config.ts` sudah memasang CSP SvelteKit
`mode: "auto"` (nonce per permintaan). Yang kurang di web: HSTS, Permissions-Policy, dan direktif `form-action`
(tidak punya fallback ke `default-src`).

### Perubahan

- Gateway (`bins/edutren-server/src/main.rs`): perakitan router dipisah ke `assemble_app(state, api, cors, docs)` dan
  `cors_layer(&config)`; `main` memakai keduanya sehingga uji memakai rangkaian layer yang sama dengan produksi.
  `tower` ditambahkan sebagai dev-dependency.
- Uji integrasi router `router_security_tests` (4 uji, `oneshot` ke router penuh, pool DB malas):
  `/health/live`, rute `/api/v1`, dan 404 membawa seluruh header + CSP ketat; `/swagger-ui/` membawa header tanpa CSP
  ketat; tanpa dokumen, `/swagger-ui/` tidak dipasang; CORS preflight hanya menggemakan origin terdaftar.
  Uji mutasi (Swagger digabung setelah layer, bug semula): `swagger_ui_membawa_header_keamanan_tanpa_csp_ketat` GAGAL;
  berkas dipulihkan.
- Web: `src/lib/server/security-headers.ts` (`applySecurityHeaders`, dipakai `hooks.server.ts`) memasang nosniff,
  Referrer-Policy, X-Frame-Options, HSTS, Permissions-Policy, COOP `same-origin`, CORP `same-origin`; uji
  `security-headers.test.ts` (2 uji). CSP ditambah `form-action 'self'` (alur SSO memakai `window.location`, satu-satunya
  form adalah pencarian GET ke halaman sendiri). Tidak ada pemakaian kamera/mikrofon/pembayaran/iframe di web.
- Web dev dibangun ulang dan dipasang (`infra/dev-web.sh build && up`; build lama disimpan
  `~/.local/share/edutren/web/apps/web/build.prev`). Verifikasi live `/login` dan `/`: semua header di atas tampil,
  tunnel 200.

### Pemindaian OWASP ZAP baseline (`ghcr.io/zaproxy/zaproxy:stable`, `zap-baseline.py`, pasif)

Laporan JSON mentah tidak disimpan di repo (K-97; masih ada di riwayat Git: `web.json` akhir, `web-awal.json` sebelum COOP/CORP, `api.json`).

| Target | FAIL | High | Medium | Low | Info |
|---|---|---|---|---|---|
| Web `http://127.0.0.1:3096` (akhir) | 0 | 0 | 2 | 4 | 2 |
| API `http://127.0.0.1:8080/health/live` | 0 | 0 | 0 | 1 | 1 |

Temuan yang diterima (tidak ada risiko tinggi; kriteria terpenuhi):
- Medium — `img-src https:` ("wildcard"): foto/berkas dapat berasal dari object storage di domain lain yang ditetapkan
  saat runtime. Dipersempit bila domain storage menjadi konfigurasi tetap.
- Medium — `style-src 'unsafe-inline'`: atribut `style=` Svelte membutuhkannya; skrip tetap ber-nonce.
- Low — COEP tidak dipasang: `require-corp` memblokir gambar lintas origin.
- Low — aset statis `/_app/immutable/*` dan `favicon.png` tanpa nosniff/Permissions-Policy/CORP: adapter-node
  melayani berkas statis sebelum hook. Untuk produksi, tambahkan header di reverse proxy (Caddy) — dicatat sebagai
  tindak lanjut dokumen deployment; nilainya rendah untuk berkas JS bertipe benar.
- Low — API tanpa CORP; Informational — cache. Pemindaian API baseline hanya menjangkau `/health/live` (spider tidak
  menemukan halaman HTML); uji aktif berbasis OpenAPI masuk F1.10.

### Gerbang

- `infra/dev-rust.sh cargo fmt --all -- --check`: exit 0.
- `infra/dev-rust.sh cargo clippy -j 2 --workspace --all-targets -- -D warnings`: exit 0.
- `infra/dev-test.sh cargo test -j 2 --workspace --no-fail-fast`: 512 lulus, 0 gagal.
- `infra/dev-web.sh check`: svelte-check 0 galat/0 peringatan; 166 uji lulus, 0 gagal.

### Belum

- Gateway dev belum dipasang ulang dengan biner yang memuat refaktor `assemble_app` (perilaku header sama dengan
  yang sudah live).
- Uji otomatis atribut cookie sesi (kode sudah `httpOnly`, `sameSite: lax`, `secure` untuk HTTPS).

Status F1.05: **DONE** (uji integrasi header ada; ZAP baseline tanpa temuan tinggi).
