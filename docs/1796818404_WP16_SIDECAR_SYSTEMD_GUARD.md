# WP-1.6 — Sidecar, pengerasan systemd, dan `module_guard` tanpa efek tulis

Milestone: M1 (Otorisasi & Isolasi) · Tanggal: 2026-12-09
Tugas: T-290 (bagian A), T-296 (bagian yang dapat dikerjakan di repo), T-122

## Lingkup

| Tugas | Yang dikerjakan | Sisa / alasan |
|---|---|---|
| T-122 | `module_guard` berhenti menulis; dependensi kurang → `MODULE_DEPENDENCY_MISSING` | — |
| T-290 A | `env_clear()` + environment minimum, soket Unix dengan pemeriksaan UID peer, pernyataan identitas Ed25519 untuk modul (tanpa `JWT_*` gateway) | Role DB per skema modul (bagian B) di WP-5.3 setelah T-221/T-222 |
| T-296 | Direktif pengerasan baseline pada unit gateway, `RuntimeDirectory` untuk soket modul, jalur tulis eksplisit | Batas cgroup/IP dari `runtime.resources`/`runtime.network` menunggu manifest WP-3.1; `systemd-analyze security` dan uji `MemoryMax` butuh host Linux |

## Perubahan

### T-122 — `module_guard` hanya memeriksa

`postren-core/src/middleware.rs`: cabang yang memanggil `install_module` saat
prasyarat belum aktif dihapus. Bila `depends_on()` belum terpenuhi, respons
`400 MODULE_DEPENDENCY_MISSING` menyebut modul yang kurang; perbaikan data lama
menjadi urusan migrasi/skrip, bukan `GET`.

`module_guard` juga menyisipkan `AuthContext` ke extension request agar proxy
sidecar memakai identitas yang sudah diverifikasi (bukan hasil decode ulang).

### T-290 bagian A — sidecar tanpa rahasia gateway

- `postren-core/src/module_host.rs`
  - `generate_identity()`: pasangan Ed25519 (`ring`); private key PKCS#8 hex untuk
    gateway, public key 32 byte hex untuk modul.
  - `sign_internal_token()`: pernyataan identitas 60 detik, algoritma `EdDSA`.
  - `sidecar_env()`: daftar putih environment (`APP_*`, `DATABASE_URL` role
    aplikasi, `DATABASE_MAX_CONNECTIONS`, `MODULE_IDENTITY_PUBLIC_KEY`,
    `POSTREN_MODULE_SOCKET`, `POSTREN_ALLOWED_PEER_UID`, `RUST_LOG`,
    `PUBLIC_APP_URL`, `LOCAL_STORAGE_DIR`). Tidak ada `JWT_ACCESS_SECRET`,
    `JWT_REFRESH_SECRET`, atau `MIGRATION_DATABASE_URL`.
  - `start_sidecars()`: `Command::env_clear().envs(sidecar_env(..))`; bila
    `POSTREN_MODULE_SOCKET_DIR` diisi, gateway membuka jembatan TCP loopback →
    soket Unix per modul.
  - `proxy()`: header `Authorization` diganti token identitas internal; token
    akses pengguna tidak diteruskan.
- `postren-core/src/config.rs`: `MODULE_IDENTITY_PRIVATE_KEY`,
  `MODULE_IDENTITY_PUBLIC_KEY`, `POSTREN_MODULE_SOCKET_DIR`, dan `POSTREN_NO_DOTENV`
  (modul tidak memuat `.env` sekitar).
- `postren-core/src/middleware.rs`: `decode_access_claims()` — bila public key
  modul tersedia, token diverifikasi `EdDSA`; jika tidak, jatuh ke
  `JWT_ACCESS_SECRET` (gateway).
- `module-host/src/lib.rs`: bila `POSTREN_MODULE_SOCKET` diisi, modul hanya
  mendengarkan soket Unix `0660`; `PeerCheckedUnix` menolak koneksi yang UID
  peer-nya bukan `POSTREN_ALLOWED_PEER_UID`.
- `bins/postren-server/src/main.rs`: mode sidecar tanpa kunci di environment
  membuat pasangan kunci sekali per start.

### T-296 — pengerasan unit gateway

`installer.rs` `write_api_unit()` menambah `NoNewPrivileges`, `ProtectSystem=strict`,
`ProtectHome`, `PrivateTmp`, `PrivateDevices`, `ProtectKernel*`, `ProtectClock`,
`ProtectHostname`, `RestrictNamespaces`, `RestrictRealtime`, `RestrictSUIDSGID`,
`LockPersonality`, `RemoveIPC`, `CapabilityBoundingSet=` kosong,
`RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX`,
`SystemCallFilter=@system-service` + `EPERM`, `WorkingDirectory=/var/lib/postren`,
`ReadWritePaths=/var/lib/postren`, dan `RuntimeDirectory=postren` (0750).
`create_layout()` membuat `/var/lib/postren/storage` dan `/run/postren`;
`write_env_file()` menulis `POSTREN_MODULE_SOCKET_DIR=/run/postren` dan
`LOCAL_STORAGE_DIR=/var/lib/postren/storage`.

Semua direktif tersedia pada systemd ≥ 249 (Ubuntu 24.04 = 255, Debian 13 = 257).

## Bukti

Dijalankan dari `backend/`:

```
cargo fmt --all -- --check          → 0
cargo clippy --workspace --all-targets -- -D warnings → 0
cargo test -p postren-core module_host → 2 passed
cargo test --workspace -j 1         → 151 passed, 0 failed (120 suite)
```

Uji unit baru (`postren-core/src/module_host.rs`):

- `environment_modul_tanpa_rahasia_jwt` — environment sidecar tanpa kunci
  berawalan `JWT_` dan memuat `MODULE_IDENTITY_PUBLIC_KEY` yang sama.
- `pernyataan_identitas_diverifikasi_kunci_publik` — token `EdDSA` yang
  ditandatangani gateway terverifikasi dengan public key modul dan klaim
  `sub`/`institution_id` utuh.

Verifikasi statis T-122 (dari akar repo):

```
Select-String -Path backend\crates\postren-core\src\middleware.rs -Pattern 'install_module'
→ hanya definisi method di state/registry, tidak ada panggilan di module_guard
```

## Batas yang tercatat

1. Jalur soket Unix + `SO_PEERCRED` hanya dapat dijalankan di Linux; di mesin
   pengembangan Windows kode terkompilasi tetapi belum dieksekusi end-to-end.
2. `systemd-analyze security`, `MemoryMax`, `CPUQuota`, `TasksMax`, dan
   `IPAddressDeny/Allow` menunggu field `runtime.resources`/`runtime.network`
   pada manifest modul (WP-3.1) dan host Linux (WP-1.6 tidak dapat
   memverifikasinya dari Windows).
3. `DATABASE_MAX_CONNECTIONS` sidecar masih tetap `4`, belum per manifest.
4. Role DB per skema modul (T-290 bagian B) tetap di WP-5.3.
5. Modul kini bergantung pada soket Unix bila `POSTREN_MODULE_SOCKET_DIR` diisi;
   bila direktori gagal dibuat, gateway jatuh ke TCP loopback dan mencatat error.
