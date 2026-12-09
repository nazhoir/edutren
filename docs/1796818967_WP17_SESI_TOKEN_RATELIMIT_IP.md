# WP-1.7 — Sesi HttpOnly, revokasi token, rate limit, dan IP proxy tepercaya

Milestone: M1 (Otorisasi & Isolasi) · Tanggal: 2026-12-09
Tugas: T-060, T-061, T-062, T-063

## Lingkup

| Tugas | Hasil |
|---|---|
| T-060 | Token hanya di cookie `HttpOnly` yang dipasang proksi SvelteKit; `localStorage` dan penulisan cookie dari JS dihapus; token dikosongkan dari body respons; CSRF lewat pemeriksaan `Origin` |
| T-061 | `core_users.token_version`; `AuthContext` memeriksa `is_active` + versi token per request; `POST /auth/logout` mencabut seluruh refresh token dan menaikkan versi; refresh memeriksa akun aktif |
| T-062 | Lockout login 5 gagal/akun dan 20 gagal/IP (15 menit, `429 LOGIN_LOCKED`); PIN dompet 5 gagal → `FROZEN` + kunci PIN (`429 WALLET_PIN_LOCKED`) |
| T-063 | `TRUSTED_PROXIES`; `X-Forwarded-For` hanya dipercaya dari soket proxy terdaftar; proksi web menulis ulang header dari alamat soket |

## Perubahan

### T-060 — cookie sesi dari server

- `frontend/apps/web/src/routes/api/[...path]/+server.ts`:
  - Menyisipkan `Authorization: Bearer` dari cookie `postren_access_token`.
  - Untuk `auth/login`, `auth/refresh`, `auth/switch-context`, `auth/activate`,
    `auth/register`, dan `setup`: memasang `postren_access_token` (15 menit) dan
    `postren_refresh_token` (30 hari) sebagai cookie `HttpOnly; SameSite=Lax;
    Secure` (bila HTTPS), lalu mengosongkan token di body respons.
  - `auth/logout`: menghapus kedua cookie. `Domain` diambil dari
    `GET /api/v1/public/domain-cookie?host=…` sehingga mode subdomain tetap jalan.
  - Permintaan non-GET dengan `Origin` berbeda ditolak `403 CSRF_ORIGIN_MISMATCH`.
  - `auth/refresh` mengisi body `refresh_token` dari cookie, bukan dari JS.
- `session.svelte.ts`: tidak lagi membaca/menulis cookie atau `localStorage`;
  status sesi memakai `authenticated` yang diisi `hydrate()`/`me()`. `logout()`
  memanggil `POST /auth/logout` lalu membersihkan state.
- `packages/api-client`: `logout()`; `/auth/logout` dikecualikan dari percobaan
  refresh agar tidak rekursif.
- `login`, `setup`, `activate`, `pengguna` memakai `session.authenticated`.

### T-061 — revokasi

- Migrasi `20261210000012_session_security.sql`: `core_users.token_version`.
- `JwtClaims.token_version` dan `AuthContext.token_version`.
- `AuthContext::from_request_parts`: bila `revalidate_sessions` (default `true`),
  satu query `core_users` memeriksa `is_active` dan versi token; akun nonaktif
  `403 ACCOUNT_DISABLED`, token lama `401 TOKEN_REVOKED`. `core_users` tidak
  ber-RLS sehingga aman tanpa konteks tenant. Flag hanya dimatikan harness uji
  tanpa database.
- `refresh_token`: menolak akun nonaktif dan menerbitkan access token dengan
  versi terbaru; konteks peran dibaca ulang dari `core_user_context_memberships`.
- `logout`: `revoked_at` untuk semua refresh token user + `token_version + 1`.

### T-062 — rate limit & lockout

- Migrasi: tabel `core_login_attempts (key_kind, key_value, failed_count,
  locked_until)`.
- `login`: sebelum verifikasi kredensial memeriksa kunci akun/IP; kegagalan
  (email tidak dikenal atau kata sandi salah) menaikkan hitungan; sukses
  menghapus hitungan akun. Ambang 5/akun, 20/IP, kunci 15 menit.
- `mod-wallet`: kolom `pin_failed_count`/`pin_locked_until`;
  `authorize_debit_checked` memeriksa kunci, menulis kegagalan lewat pool sendiri
  (agar tidak ikut rollback transaksi pemanggil), membekukan dompet pada
  kegagalan ke-5, dan mereset hitungan saat PIN benar atau PIN diganti.
- `AppError::TooManyRequests` → HTTP 429.

### T-063 — IP klien

- `AppConfig.trusted_proxies` dari `TRUSTED_PROXIES` (default `127.0.0.1,::1`).
- `middleware::client_ip()` dipakai ekstraktor `AuthContext` dan `login`;
  header hanya dibaca bila peer soket ada di daftar.
- Proksi web menulis `X-Forwarded-For` dari `getClientAddress()` dan membuang
  `X-Real-IP` kiriman browser; unit web produksi memakai
  `ADDRESS_HEADER=X-Forwarded-For` + `XFF_DEPTH=1` di belakang Caddy lokal.

## Bukti

```
cargo fmt --all -- --check                          → 0
cargo clippy --workspace --all-targets -- -D warnings → 0
cargo test --workspace -j 1                         → 151 passed, 0 failed (120 suite)
bun run check-types                                 → 0 error (5 paket)
bun run build                                       → 0
APP_MODE=migrate cargo run --quiet --bin postren-server → 39 migrasi
```

Verifikasi database `postren_dev`:

```
SELECT count(*) FROM _sqlx_migrations;                       → 39
token_version pada core_users                                → ada
core_login_attempts                                          → ada
kolom pin_failed_count/pin_locked_until pada mod_wallets      → 2
```

## Batas yang tercatat

1. Verifikasi runtime login→cookie lewat browser belum dijalankan karena tidak
   ada kredensial akun dev yang diketahui; bukti T-060 adalah tipe, build, dan
   alur kode (token tidak pernah dikembalikan ke JS).
2. Lockout login memakai tabel (bukan per-IP di memori); hitungan per IP
   bergantung pada `X-Forwarded-For` yang benar dari proksi.
3. Kunci PIN tidak dapat dibuka sendiri oleh pengguna; pembukaan manual lewat
   admin (belum ada endpoint reset PIN khusus di WP ini).
4. `TRUSTED_PROXIES` menerima daftar IP, bukan CIDR.
5. Pencatatan PIN gagal memakai koneksi pool kedua agar tidak ikut rollback
   transaksi penjualan POS; dengan begitu `DATABASE_MAX_CONNECTIONS` harus ≥ 2
   (default 20).
6. Logout hanya mencabut refresh token bila access token masih valid; bila sudah
   kedaluwarsa proksi tetap menghapus cookie, refresh token mati sendiri saat TTL.
