# Lisensi: verifikasi PASETO v4.public (opsi A, bagian kriptografi)

- **Status**: SEBAGIAN. Verifikasi tanda tangan token console sudah ada dan diuji. Pemetaan klaim dan protokol aktivasi belum dikerjakan, karena menyentuh pembatasan lisensi dan perlu keputusan pemilik.
- **Waktu**: 2026-12-21T05:10:00+07:00
- **Dasar**: keputusan pemilik "gunakan A" (platform memverifikasi PASETO v4), menindaklanjuti blokir F6.02 (lihat `docs/tasks/1797797000_IMAGE_DOCKER_F6_02.md`).

## Yang dikerjakan
- `backend/crates/edutren-core/src/paseto_v4.rs` (baru): `verify_v4_public(token, public_key_32, implicit)`.
  - Menerima `v4.public.<body>[.<footer>]`; memisahkan payload dan tanda tangan 64 byte; menghitung PAE `["v4.public.", payload, footer, implicit]` (LE64 dengan bit tertinggi dikosongkan); memverifikasi Ed25519 lewat `ring`.
  - Menolak bentuk salah (header lain, body pendek, base64 rusak, footer kosong, titik berlebih) dan tanda tangan salah.
- `crates/edutren-core/src/lib.rs`: `pub mod paseto_v4;`.
- Kunci publik console: `vqKq9F8XM1FnmBT2kZH-o1PWOD4aeE65hDuNIdR8v_s` (base64url 32 byte, status `active`, dari `GET https://api.edutren.com/v1/licenses/public-key`). Implicit assertion: `edutren-license-v1`.

## Perintah dan hasil
- `infra/dev/rust.sh cargo test -p edutren-core paseto_v4`: **5 lulus** (tanda tangan sah dengan dan tanpa footer; tanda tangan salah; implicit berbeda; footer diubah; bentuk salah), 1 diabaikan (uji token nyata).
- Uji token console nyata (`#[ignore]`, token dan kunci lewat env, tidak disimpan): `infra/dev/rust.sh env EDUTREN_PASETO_SAMPLE_TOKEN=… EDUTREN_PASETO_SAMPLE_PUBLIC_KEY=… cargo test -p edutren-core paseto_v4 -- --ignored`: **lulus**. Tanda tangan token console sah.
- `cargo clippy -p edutren-core --all-targets -- -D warnings`: exit 0. `cargo fmt --all -- --check`: exit 0.

## Yang belum (perlu keputusan pemilik)
Payload token console tidak cocok dengan `LicenseClaims` di platform:

| Platform (`LicenseClaims`) | Token console |
|---|---|
| `v: u8` | `ver: 1` |
| `iat`, `exp` (i64 detik) | string RFC 3339 |
| `sub` (ID organisasi) | `sub` = ID token; organisasi di `ent` |
| `org_name`, `org_type` | tidak ada |
| `limits.workspaces`, `limits.institutions` | tidak ada |
| — | `env: "development"`, `aud`, `jti`, `nbf` |

Pertanyaan yang perlu dijawab:
1. Dari mana `org_name` dan `org_type` diambil? Console tidak menerbitkannya.
2. Apakah pembatasan `limits` masih berlaku (K-67: semua modul gratis)? Bila tidak, klaim ini dihapus; bila ya, console harus menerbitkannya.
3. Apakah token `env: "development"` diterima di produksi?
4. Protokol aktivasi: platform mengirim `ActivationRequest` ke `EDUTREN_LICENSE_ACTIVATE_URL`, sedangkan console memakai `installation_id` dan `token_stale`/`bound_to_other_installation`. Perlu disepakati kontraknya.

Setelah keempat hal ini diputuskan, verifier dihubungkan ke `verify_offline`, `K-46` di DECISIONS.md diperbarui, dan kontrak diuji dengan `infra/license-contract-test.sh`.

## Kontrak aktivasi (2026-12-21T05:40:00+07:00)
Dari contoh pemilik: `POST /v1/licenses/activate` dengan body `{token, installation_id, domain, app_version}`; token development menjawab `environment: development`.
- Platform sebelumnya mengirim `{token, server_ip, hostname}`. Sekarang mengirim `{token, installation_id, domain, app_version}` (`activation_payload` di `license.rs`).
- `installation_id` diambil dari `EDUTREN_INSTALLATION_ID` (baru, di `config.rs`). Wajib saat aktivasi diaktifkan; kosong = galat `LICENSE_INSTALLATION_ID_MISSING` (fail closed). Operator menetapkan nilai ini sekali per instalasi.
- `domain` = host dari `PUBLIC_APP_URL`. `app_version` = versi crate.
- Uji: `infra/dev/rust.sh cargo test -p edutren-core activation_contract`: 3/3 lulus. `cargo test -p edutren-core`: 183 lulus, 0 gagal. `cargo clippy -p edutren-core --all-targets -D warnings`: exit 0. `cargo test -p edutren-authz-tests --no-run`: kompilasi OK (literal `AppConfig` diperbarui).
- Respons: platform membaca `data.status` (console: `active`) dan `bound_ip` opsional. Galat `{error:{code,message}}` sudah sesuai.

Belum: verifier PASETO belum dihubungkan ke `verify_offline` (lihat daftar keputusan di atas). Token console tetap ditolak saat membuat ruang kerja sampai klaim (`org_name`, `org_type`, `limits`, `env`) diputuskan.
