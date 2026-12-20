# F1.10 — Tinjauan keamanan OWASP ASVS L2 dan uji penetrasi internal

- **Status**: DONE (lihat Gate)
- **Mulai/selesai**: 2026-12-20T09:58+07:00 / 2026-12-20T10:40+07:00
- **Pelaksana**: Claude (AI agent)
- **Instalasi uji**: gateway dev `edutren.service` (:8080) + web `edutren-web.service` (:3096) di host dev; DB uji
  `edutren_test` untuk uji tenant (superuser dan peran produksi `edutren_app`).

## Metode
1. Tinjauan kode terarah per bab ASVS 4.0.3 L2 (rujukan berkas di tabel).
2. Pemindaian dinamis pasif OWASP ZAP baseline (`ghcr.io/zaproxy/zaproxy:stable`, `zap-baseline.py -t
   http://127.0.0.1:3096/ -m 3`).
3. Uji penetrasi otomatis lewat suite tenant/authz (HTTP router sungguhan + PostgreSQL + RLS): lintas tenant, IDOR,
   unggah berkas, SSRF, sesi. Temuan baru diberi uji regresi.

## Temuan

| ID | Bab ASVS | Temuan | Tingkat | Status |
|---|---|---|---|---|
| PT-01 | V12.6 / V5.2.6 SSRF | `mod-pddikti` menerima `endpoint_url` HTTPS apa pun dari admin lembaga (`Manage`) dan `reqwest` mengikuti redirect: `https://127.0.0.1/…`, alamat LAN, metadata cloud `169.254.169.254` (langsung atau lewat 302) dapat dijangkau; status HTTP tercatat di `last_error` (oracle). | **Tinggi** | **Diperbaiki**: `edutren-core/src/outbound.rs` — HTTPS saja, tanpa kredensial, tolak IP internal (RFC1918, loopback, link-local, CGNAT, ULA, IPv4-mapped, dll.), resolusi DNS dicek lalu **dipin** ke klien (anti DNS-rebinding), redirect dimatikan. Host internal hanya lewat `EDUTREN_OUTBOUND_ALLOW_HOSTS` milik operator. Uji: `outbound::tests` (3), `mod_pddikti::tests::dispatch_never_reaches_internal_addresses`. |
| PT-02 | V3.5 / V3.3 sesi | Rotasi refresh token tidak atomik (SELECT lalu UPDATE): dua refresh paralel dengan token sama sama-sama mendapat token baru. Token yang sudah dirotasi dan dipakai lagi tidak memicu pencabutan (tanpa deteksi pencurian). | Sedang | **Diperbaiki**: klaim atomik `UPDATE … WHERE revoked_at IS NULL`; token yang dipakai ulang > 30 dtk setelah dirotasi mencabut semua sesi pengguna + audit `REFRESH_TOKEN_REUSE` (jendela 30 dtk untuk tab paralel). Uji: `auth_policy::pemakaian_ulang_refresh_token_mencabut_semua_sesi`. |
| PT-03 | V12.1 / V12.2 unggah | `POST /api/v1/files` hanya memeriksa MIME yang dideklarasikan; HTML/SVG dapat disimpan sebagai `image/png`. Teredam `Content-Disposition: attachment` + `nosniff` + `no-store`. | Sedang | **Diperbaiki**: pencocokan tanda tangan isi (PDF/JPEG/PNG/WebP) → `400 FILE_CONTENT_MISMATCH`. Uji: `files::tests::content_signature_must_match_declared_type`, `personal_data` (SVG mengaku PNG). |
| PT-04 | V14.4 header | Aset statis `/_app/immutable/*` disajikan adapter-node sebelum hook SvelteKit: tanpa `nosniff`, `Permissions-Policy`, `CORP` (ZAP 10021, 10063, 90004). Redirect yang dilempar di `handle` juga tanpa header. | Rendah | Diterima: berkas JS/CSS hash milik sendiri dengan `Content-Type` benar, tanpa data pengguna. Produksi di balik proksi (Caddy) dapat menambah header global; dicatat untuk F6 (paket pemasangan). |
| PT-05 | V14.4.3 CSP | CSP web memuat `img-src https:` dan `style-src 'unsafe-inline'` (ZAP 10055). `script-src` memakai nonce per permintaan, `object-src 'none'`, `frame-ancestors` lewat `X-Frame-Options: DENY`. | Rendah | Diterima beralasan: gaya inline dipakai transisi Svelte; gambar logo/berkas object storage lintas domain. |
| PT-06 | V5.1 / V12.6 | URL yang hanya diatur superadmin/env (artefak modul `EDUTREN_MODULE_ARTIFACT_BASE`, placement `REMOTE`, lisensi, SSO, penyedia notifikasi, resolver DoH) tidak melewati penjaga SSRF. | Info | Diterima: kepercayaan operator; artefak modul tetap wajib bertanda tangan Ed25519. |

Tidak ada temuan **tinggi/kritis terbuka**: PT-01 (tinggi) ditutup dengan uji regresi.

## Checklist ASVS L2 (ringkas)

| Bab | Kontrol yang diperiksa | Hasil | Bukti |
|---|---|---|---|
| V2 Autentikasi | Argon2id; kebijakan sandi (panjang, daftar umum, identitas); lockout akun+IP dari setelan; MFA TOTP + lockout tebakan; pesan galat login generik | Lulus | `auth/mod.rs`, `security.rs`, `mfa.rs`; uji `auth_policy`, `mfa_totp` (F1.07) |
| V3 Sesi | Access token 900 dtk, HS256 dipin (`Validation::default`), EdDSA untuk modul; `token_version` mencabut token saat peran/sandi berubah; refresh dirotasi atomik + deteksi pemakaian ulang (PT-02); cookie web HttpOnly | Lulus setelah PT-02 | `middleware.rs::decode_access_claims`, F1.08 |
| V4 Kontrol akses | 221 endpoint tulis ber-guard + teraudit; scope dari token, bukan body; RLS `FORCE` + peran non-owner, tanpa `BYPASSRLS` (cek saat start produksi) | Lulus | `check_endpoint_guards.py`, `scope_lint.py` (hutang 0), uji `cross_tenant`, `invoicing_cross_tenant_http`, `module_scope`, `time_off_scope`, `db_role`, `authz/matrix` |
| V5 Validasi/sanitasi | sqlx terparameter (tanpa interpolasi masukan); kolom tulis di-allowlist (`writable_columns`); SSRF (PT-01); sidik jari tanpa template (K-68) | Lulus setelah PT-01 | `db_lint.py`, `generic_crud.rs` |
| V6 Kriptografi | HMAC-SHA256 tautan berkas (uji vektor RFC 4231); Ed25519 lisensi/paket modul; token bridge PDDIKTI terenkripsi; rahasia hanya dari env | Lulus | `files.rs`, `license.rs`, `module_artifacts.rs` |
| V7 Log/galat | Galat internal/DB dibalas pesan generik + `trace_id`; log tanpa data pribadi (gerbang `pii_log_lint.py`); span HTTP hanya method+path; audit append-only | Lulus | `edutren-shared/src/error.rs`, F1.06 |
| V8 Data | Masker NIK/telepon/email + audit `PII_VIEWED`; berkas privat di luar web, tautan ≤ 10 menit; retensi/anonimisasi terjadwal | Lulus | F1.06 |
| V9 Komunikasi | HSTS; TLS di proksi/on-demand TLS; klien keluar rustls | Lulus | `main.rs::apply_security_headers` |
| V10 Kode berbahaya / V14.2 dependensi | `cargo deny` (advisori, lisensi, sumber), `bun audit`, SBOM CycloneDX, gitleaks di CI | Lulus | F1.09 |
| V12 Berkas | Allowlist MIME + tanda tangan isi (PT-03); batas 5 MiB; nama penyimpanan acak tanpa nama asli; unduhan `attachment` | Lulus setelah PT-03 | `files.rs` |
| V13 API | CORS dari `CORS_ALLOWED_ORIGINS` (wajib di produksi); CSRF origin check di web; webhook pembayaran HMAC waktu konstan (`ring::hmac::verify`) | Lulus | `main.rs`, `mod-invoicing/src/gateway.rs` |
| V14 Konfigurasi | Produksi menolak start tanpa kunci wajib / dengan peran DB superuser; Swagger mati di produksi; header keamanan API & web (PT-04/05 Rendah) | Lulus | F1.01, F1.05 |

## Uji dinamis
- ZAP baseline web (:3096): `FAIL-NEW: 0, WARN-NEW: 5, PASS: 63` — seluruh WARN dibahas di PT-04/PT-05.
  Laporan mentah di scratchpad sesi (tidak disimpan di repo).

## Perubahan kode
- Baru `backend/crates/edutren-core/src/outbound.rs` (+ `pub mod outbound`).
- `backend/crates/modules/mod-pddikti/src/lib.rs`: `check_url_shape` saat simpan, `resolve_public_https` + klien
  terpin saat kirim; uji SSRF.
- `backend/crates/edutren-core/src/auth/mod.rs`: rotasi atomik, `revoke_all_after_reuse`, `REFRESH_REUSE_GRACE_SECS`.
- `backend/crates/edutren-core/src/files.rs`: `content_matches_mime` + uji.
- Uji: `tests/tenant/tests/auth_policy.rs` (+1), `tests/tenant/tests/personal_data.rs` (probe SVG).
- Konfigurasi/dokumen: `EDUTREN_OUTBOUND_ALLOW_HOSTS` di `backend/.env.example` dan
  `docs/07-deployment/deployment-guide.md` §6.

## Gate
| Perintah | Hasil |
|---|---|
| `infra/dev-rust.sh cargo fmt --all -- --check` | OK (setelah `cargo fmt --all` merapikan `outbound.rs`, `auth_policy.rs`) |
| `infra/dev-rust.sh cargo clippy -j 2 --workspace --all-targets -- -D warnings` | OK |
| `infra/dev-test.sh cargo test -j 2 --workspace --no-fail-fast` | 538 lulus, 0 gagal |
| `cargo test -p edutren-tenant-tests` peran produksi (`edutren_app` + `edutren_migrator`) | 139 lulus, 0 gagal |
| `check_endpoint_guards.py`, `scope_lint.py`, `db_lint.py`, `pii_log_lint.py` | semua OK |
