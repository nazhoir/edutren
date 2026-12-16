# WP-6.2 — Spike SSO (T-247) dan penyedia OIDC `sso` (T-240, T-241, T-243, T-242, T-244, T-246)

- Tanggal: 2026-12-16
- Milestone: M6
- Task: T-247 (spike), lalu T-240, T-241, T-243, T-242, T-244, T-246
- Status: **DONE** — T-247 spike (rekomendasi A), T-240/T-241/T-243/T-242/T-244/T-246 selesai dengan uji; celah yang tersisa tercatat di §2.

## 1. T-247 — Hasil spike

### 1.1 Ruang lingkup dan metode

Spike menilai tiga jalur yang diminta TASKS.md: (a) IdP OIDC minimal bawaan di atas identitas inti,
(b) IdP Rust ringan pihak lain sebagai modul, (c) hanya klien ke IdP eksternal. Metode: matriks
kelengkapan protokol terhadap kebutuhan Postren, penelusuran ketergantungan yang sudah ada di
workspace (offline), dan pengukuran yang bisa dilakukan di host pengembangan (Windows 11, PostgreSQL
17 di Podman).

Batas yang jujur: angka RAM saat beban login dan ukuran biner rilis **belum terukur** di host Linux.
Angka itu butuh host Ubuntu 24.04/Debian 13 seperti WP-4.1. Harness pengukur sudah ada
(`infra/loadtest/bench-runtime.sh`); spike ini tidak mengklaim angka yang belum dijalankan.

### 1.2 Matriks kelengkapan protokol

| Kebutuhan Postren | (a) Minimal bawaan `sso` | (b) Rauthy/Kanidm | (c) Klien saja |
|---|---|---|---|
| Satu akun, banyak konteks (yayasan/lembaga/wali/siswa) | langsung dari `core_users` + `core_person_roles` | butuh tabel pemetaan + sinkronisasi | tidak menyelesaikan SSO |
| Authorization Code + PKCE | dibangun, cakupan sempit | tersedia | klien saja |
| Refresh token + pencabutan sesi (T-061) | `token_version`/sesi inti dipakai ulang | perlu jembatan ke sesi inti | bergantung IdP |
| `aud` per modul/domain | diturunkan dari `core_domain_bindings` | perlu pendaftaran ganda | tersedia |
| White-label & merek mobile (`X-Brand-App-Id`) | halaman login inti | halaman IdP sendiri | halaman IdP |
| Offline/self-hosted | ya | ya (biner tunggal) | tidak |
| Operasi bagi sekolah | satu proses, tanpa JVM | satu biner tambahan + skema sendiri | nol |

### 1.3 Pengukuran yang tersedia tanpa build

| Ukuran | Nilai | Catatan |
|---|---|---|
| Ukuran biner gateway (profil `debug`, sudah ada di `backend/target/debug/postren-server.exe`) | 48.884.736 byte (46,6 MiB) | **bukan** angka rilis; hanya bukti bahwa gateway membawa `sqlx`+`axum`+`jsonwebtoken`+`ring` sekaligus |
| Pustaka kriptografi yang sudah ada | `jsonwebtoken` 9.3 (EdDSA), `ring` 0.17, `sha2` 0.10, `base64` 0.22 | tidak menambah ketergantungan baru untuk menandatangani `id_token`/JWKS |
| Ketergantungan baru untuk opsi (a) | **nol** (di atas pustaka yang sudah terpasang) | opsi (b) menambah proses + skema database baru |
| Anggaran RAM profil lite | 350 MB untuk seluruh gateway | dari blueprint §7.0; opsi (b)(c) memakan jatah terpisah |

### 1.4 Rekomendasi

**Opsi (a): IdP OIDC minimal bawaan, ditambah klien ke IdP eksternal (T-242).** Alasan:

1. Identitas Postren bersifat kontekstual (satu akun, banyak peran per yayasan/lembaga). IdP
   terpisah selalu memerlukan lapisan pemetaan yang harus diaudit; memakai `core_users` langsung
   menghapus satu sumber kebenaran kedua.
2. Cakupan dapat dijaga sempit: Authorization Code + PKCE, discovery, JWKS, token, userinfo,
   back-channel logout. Tanpa SAML/LDAP sehingga permukaan serangan terkendali.
3. Tidak ada ketergantungan baru: `jsonwebtoken` + `ring` + `sha2` + `base64` sudah dipakai untuk
   identitas internal modul (T-290).
4. Offline/self-hosted tetap berjalan, dan white-label tidak keluar dari halaman login inti.

Risiko yang diterima: kode keamanan sendiri. Pengendalian: cakupan sempit di atas, `id_token` hanya
EdDSA dengan `kid` yang dipublikasikan, uji unit untuk PKCE/`aud`/redirect, dan uji kesesuaian OIDC
(OpenID Conformance Suite) dijalankan pada WP rilis (butuh host Linux/CI).

### 1.5 Penempatan kode (keputusan tambahan)

Penyedia OIDC ditempatkan di **inti** (`postren-core/src/sso.rs`), bukan sebagai modul yang dapat
dicopot. Alasan: IdP yang bisa dicopot akan memutus login seluruh modul dan pengelolaan klien harus
membaca `core_domain_bindings` + `core_users`. Modul `sso` (bila nanti dibuat) hanya memuat UI
pengelolaan klien dan tampilan audit SSO.

## 2. Status WP-6.2

| Task | Status |
|---|---|
| T-247 spike | DONE (bagian ini) |
| T-240 penyedia OIDC | DONE (§3.1) |
| T-241 klien per domain + logout | DONE (§3.1) |
| T-243 login mobile PKCE | DONE (§3.2) |
| T-242 IdP eksternal | DONE (§3.3) |
| T-244 akun layanan/API key | DONE (§3.4) |
| T-246 MFA | DONE (§3.5) |

Sisa yang tercatat sebagai celah, bukan penghalang WP:

- Uji OpenID Conformance Suite belum dijalankan (butuh internet/CI).
- Angka RAM/beban login IdP tetap menunggu host Linux seperti WP-4.1.
- Klien mobile belum punya layar MFA (MFA bawaan mati, jadi login tetap berjalan; lihat §3.5).

## 3. Catatan implementasi

### 3.1 T-240/T-241 — penyedia OIDC di inti

- Migrasi `20261210000064_sso_provider.sql`: `core_sso_clients` (per ruang kerja, satu per
  `core_domain_bindings`), `core_sso_codes`, `core_sso_sessions`.
- `postren-core/src/sso.rs`: discovery (`/.well-known/openid-configuration`), JWKS EdDSA dengan `kid`,
  `/authorize` (Authorization Code + PKCE), `/token`, `/userinfo`, `/logout`, CRUD klien admin,
  `verify_access_token`, `generate_signing_key`.
- `domains::create_binding` memanggil `sso::ensure_client_for_binding`, jadi domain baru otomatis
  menjadi klien OIDC. Klien hasil auto-daftar tidak punya secret ⇒ publik ⇒ wajib PKCE `S256`;
  `plain` hanya untuk klien rahasia.
- Audit: `SSO_CLIENT_CREATED`, `SSO_AUTHORIZATION_ISSUED`, `SSO_TOKEN_ISSUED`,
  `SSO_SESSION_REVOKED`, `SSO_SESSION_EXCHANGED`.
- Bukti: `cargo test -p postren-tenant-tests -j 1 --test sso_provider -- --test-threads=1`
  → **5 passed** (alur lengkap PKCE+logout, klien publik mobile, klien ruang kerja lain + secret
  salah, metadata/JWKS konsisten, domain baru otomatis jadi klien).

### 3.2 T-243 — login mobile OIDC + PKCE

- Backend: `auth::issue_session` dipakai bersama login kata sandi dan SSO; rute publik
  `POST /api/v1/public/sso/session` menukar kode menjadi sesi platform (hanya klien publik).
- Mobile (`frontend/apps/mobile`): `lib/sso.ts` (PKCE S256 lewat `expo-crypto`,
  `WebBrowser.openAuthSessionAsync` — bukan WebView, pemeriksaan `state`), `lib/api.ts` (token di
  `expo-secure-store`, `renewSession` lewat `/auth/refresh`, `exchangeSsoCode`, `logout`),
  tombol SSO di `app/login.tsx`, status masuk + keluar di `app/index.tsx`.
- Web: halaman serah-terima `/sso/authorize` (memilih ruang kerja lalu memulai alur), `/sso`
  dilindungi di `+layout.svelte`, dan `next` mempertahankan query.
- Bukti: `bun run check-types` di `frontend/` → 5 paket sukses (termasuk `web`), dan
  `frontend/apps/mobile` → 0 galat.

### 3.3 T-242 — IdP eksternal (Google/Microsoft)

- Migrasi `20261210000065_sso_upstreams.sql`: `core_sso_upstream_policies` (per ruang kerja:
  provider, `allowed_domains`, `auto_provision`, aktif/tidak) + `core_sso_login_tickets`
  (tiket sekali pakai 120 dtk, RLS + FORCE).
- `sso.rs` menambah `Upstream` (`GOOGLE`, `MICROSOFT`) dengan `endpoints()`/`expected_issuer()`;
  `POSTREN_SSO_UPSTREAM_BASE_URL` mengalihkan seluruh endpoint ke IdP uji lokal sehingga CI berjalan
  offline. Rahasia provider hanya di env (`POSTREN_SSO_GOOGLE_*`, `POSTREN_SSO_MICROSOFT_*`), DB
  hanya menyimpan kebijakan.
- `state` ditandatangani HS256 dengan `jwt_access_secret` (10 menit, tanpa tabel), `id_token`
  diverifikasi lewat JWKS berdasarkan `kid` + `aud` + `iss`. Login dijembatani tiket sekali pakai:
  `POST /public/sso/upstream/{provider}/start|callback` → `POST /public/sso/upstreams/redeem`.
- Web: `/api/v1/public/sso/upstreams/redeem` menerbitkan cookie sesi; halaman `/login` menampilkan
  tombol provider yang aktif untuk Host tersebut dan menukar `?ticket=` di `onMount`.
- Bukti: `cargo test -p postren-tenant-tests -j 1 --test sso_upstream -- --test-threads=1`
  → **4 passed** (login penuh + tukar tiket, tiket sekali pakai + provider nonaktif, domain/email/
  akun tak dikenal ditolak, kebijakan hanya admin).

### 3.4 T-244 — akun layanan dan API key

- Migrasi `20261210000066_service_accounts.sql`: `core_service_accounts` + `core_api_keys`
  (RLS + FORCE; kunci dibaca lewat subquery ke akunnya).
- `postren-core/src/service_accounts.rs`: kunci `pk_<24 byte heksadesimal>`, hanya hash SHA-256 yang
  disimpan, nilai mentah muncul sekali saat dibuat/dirotasi; masa berlaku bawaan 365 hari
  (1–730); rotasi mencabut kunci lama dalam transaksi yang sama; nonaktifkan mencabut semua kunci.
- Izin mengikuti `role_code`, dan peran yang memuat izin `manage` (admin) **ditolak**
  (`SERVICE_ACCOUNT_ROLE_NOT_ALLOWED`), begitupun kode peran asing.
- Middleware: token `pk_...` diautentikasi lewat hash di DB menjadi `AuthContext` dengan
  `is_superadmin = false` dan scope dari akun; `token_version` 0.
- Audit: `SERVICE_ACCOUNT_CREATED`, `SERVICE_ACCOUNT_KEY_ROTATED`, `SERVICE_ACCOUNT_REVOKED`
  (kunci mentah tidak pernah masuk audit).
- Bukti: `cargo test -p postren-tenant-tests -j 1 --test service_accounts -- --test-threads=1`
  → **3 passed** (buat/daftar + peran admin ditolak + non-admin 403, kunci berperan terbatas +
  rotasi langsung berlaku + cabut, kunci kedaluwarsa ditolak).

### 3.5 T-246 — MFA opsional (TOTP + kode pemulihan + kebijakan per peran)

- Migrasi `20261210000067_mfa_totp.sql`: `core_user_mfa` (rahasia base32 + `confirmed_at`),
  `core_mfa_recovery_codes` (hash SHA-256, sekali pakai), `core_mfa_role_policies`
  (RLS + FORCE, per ruang kerja + peran).
- TOTP diimplementasikan sendiri di `postren-core/src/mfa.rs` di atas `ring` (HMAC-SHA1),
  standar RFC 6238: 6 digit, langkah 30 dtk, toleransi ±1 langkah; base32 RFC 4648.
- Alur login: kata sandi benar → bila MFA aktif **atau** peran pengguna diwajibkan kebijakan,
  respons berisi `mfa_challenge` (JWT 5 menit, `purpose = "mfa"`) dan `access_token` kosong;
  `mfa_enrollment_required` menandai pengguna yang wajib mendaftar. Tantangan itu juga menjadi bukti
  untuk `/auth/mfa/enroll`, sehingga tidak ada jalan buntu; pengguna yang sudah punya sesi bisa
  mendaftar sukarela tanpa tantangan.
- `POST /auth/mfa/verify` menerima kode TOTP atau kode pemulihan (sekali pakai), mengonfirmasi
  pendaftaran bila belum, lalu menerbitkan sesi. `POST /auth/mfa/disable` butuh kata sandi **dan**
  kode sah. `GET/PUT /auth/mfa/policy` hanya admin ruang kerja aktif.
- Audit: `MFA_ENROLLED`, `MFA_LOGIN_VERIFIED`, `MFA_DISABLED`, `MFA_POLICY_UPDATED`.
- Web: halaman `/login` menampilkan langkah verifikasi (dan tombol "Siapkan aplikasi
  autentikator" untuk yang diwajibkan), `/api/v1/auth/mfa/verify` menerbitkan cookie sesi.
- `shortcut`: kebijakan hanya diperiksa saat login — sesi yang sudah aktif tidak diputus, dan klien
  mobile belum punya layar MFA (MFA bawaan mati sehingga login mobile tetap berjalan). Keduanya
  perlu ditutup bila kebijakan MFA dijadikan wajib secara luas.
- Bukti: `cargo test -p postren-tenant-tests -j 1 --test mfa_totp -- --test-threads=1`
  → **2 passed** (kebijakan peran memaksa pendaftaran, kode pemulihan sekali pakai, kode salah
  ditolak, nonaktifkan butuh sandi + kode, kebijakan tetap berlaku setelah nonaktif; pendaftaran
  sukarela lewat sesi aktif). Unit: `cargo test -p postren-core --lib` → **93 passed**, termasuk
  vektor RFC 6238 (8 digit) dan base32 RFC 4648.

### 3.6 Gerbang yang dijalankan

```
cargo fmt --all -- --check                                  → bersih
cargo clippy -p postren-core -p postren-tenant-tests --all-targets -j 1 -- -D warnings → bersih
cargo test -p postren-core --lib -j 1                       → 93 passed
cargo test -p postren-tenant-tests -j 1 --test sso_provider -- --test-threads=1  → 5 passed
cargo test -p postren-tenant-tests -j 1 --test sso_upstream -- --test-threads=1  → 4 passed
cargo test -p postren-tenant-tests -j 1 --test service_accounts -- --test-threads=1 → 3 passed
cargo test -p postren-tenant-tests -j 1 --test mfa_totp -- --test-threads=1      → 2 passed
cargo test -p postren-tenant-tests -j 1 --test domain_bindings -- --test-threads=1 → 5 passed
bun run check-types (frontend/, termasuk apps/web)          → 5 paket sukses
python tools/analysis/db_lint.py                            → OK
python tools/analysis/fkscan.py                             → daftar hutang FK (tanpa FK baru)
python tools/analysis/scope_lint.py                         → OK (temuan 121 < baseline 122)
python tools/analysis/check_endpoint_guards.py              → 200/200 tulis ber-guard, 177/177 baca
python tools/analysis/check_plan.py                         → 129 tugas / 46 WP terjadwal
python tools/analysis/check_module_conformance.py           → 35/35 modul lulus
```

Catatan gate: `cargo build`/`bun run build` sengaja tidak dijalankan pada sesi ini (arahan pengguna
"test tanpa build"); angka benchmark tetap milik WP-4.1 di host Linux.

