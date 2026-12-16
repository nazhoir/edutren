# WP-4.2 (bagian 2) — `edutren-agent` dan template unit (T-304)

- Tanggal: 2026-12-16
- Milestone: M4
- Task: T-304
- Status: **SEBAGIAN** — crate agen, template unit, dan klien agen di gateway selesai dan diuji; supervisi harian masih `ProcessRunner` dan unit systemd belum menggantikannya. Lihat §6.

## 1. Yang dibangun

Crate baru `backend/bins/edutren-agent` (bin `edutren-agent`, Linux saja):

| Berkas | Isi |
|---|---|
| `src/main.rs` | daemon soket Unix; `SO_PEERCRED` via `tokio::net::UnixStream::peer_cred()`, tolak UID selain `--allowed-uid`; satu permintaan = satu baris JSON maks 8 KiB; menolak start bila bukan root dan bila `--public-key` bukan hex Ed25519 32 bita |
| `src/protocol.rs` | `Request`/`Response`, `Operation` tetap (`INSTALL`, `REMOVE`, `START`, `STOP`, `STATUS`, `LOGS`, `CREATE_DB_ROLE`), validasi nama modul dan versi |
| `src/config.rs` | konfigurasi hanya dari argumen unit (`--socket`, `--public-key`, `--allowed-uid`, `--repository`, `--modules-dir`, `--systemd-dir`, `--credentials-dir`, `--psql`, `--systemctl`, `--journalctl`, `--arch`) |
| `src/paths.rs` | jalur tetap diturunkan dari nama modul tervalidasi; repositori hanya `<akar>/<versi>` |
| `src/package.rs` | verifikasi `index.json` bertanda tangan Ed25519 publisher (ring), nama artefak wajib `edutren-mod-*`, checksum SHA-256 |
| `src/ops.rs` | implementasi tujuh operasi dengan `Command` ber-argumen tetap (tanpa shell), tulis via berkas sementara lalu `rename`, `0o755` binary, kredensial `0o640` |

Template systemd di `infra/systemd/`:

- `edutren-module@.service`: satu instance per layanan (`edutren-module@mod-academic`), `User=edutren`, `EnvironmentFile=-/etc/edutren/credentials/%i.env`, soket `/run/edutren/%i.sock`, `Restart=on-failure` + `StartLimitBurst=5`, pengerasan (`ProtectSystem=strict`, `ProtectHome`, `PrivateTmp`, `NoNewPrivileges`, `CapabilityBoundingSet=` kosong, `SystemCallFilter=@system-service`).
- `edutren-agent.service`: satu-satunya proses Edutren sebagai root; `EnvironmentFile=/etc/edutren/agent.env`, `RuntimeDirectory=edutren`, `ProtectSystem=strict` + `ReadWritePaths` hanya untuk binary modul, kredensial, dan repositori paket.
- `install-systemd.sh`: memasang kedua unit, membuat direktori jalur tetap dengan pemilik `edutren`, `daemon-reload`, `enable --now edutren-agent`, lalu restart gateway.

## 2. Alur operasi

`INSTALL(module, version)`:

1. `validate_version` → `<repository>/<versi>` (tanpa `..`, tanpa `/`); baca `index.json` + `index.json.sig`.
2. Tanda tangan kosong → `AGENT_UNSIGNED_PACKAGE`; tanda tangan salah/kunci lain → `AGENT_SIGNATURE_INVALID`; `format != 1` → `AGENT_INDEX_INVALID`.
3. Nama artefak `edutren-mod-<modul>-<arch>-linux`; tidak tercantum → `AGENT_ARTIFACT_NOT_LISTED`; bukan `edutren-mod-*` → `AGENT_ARTIFACT_NAME_INVALID`.
4. Ukuran > 200 MB → `AGENT_PACKAGE_TOO_LARGE`; SHA-256 beda → `AGENT_CHECKSUM_MISMATCH` dan binary lama tidak disentuh.
5. Tulis `.<nama>.part` → `chmod 0755` → `rename` ke `/usr/lib/edutren/modules/edutren-mod-<modul>`, lalu `systemctl daemon-reload`.

`REMOVE` menghentikan + menonaktifkan unit, menghapus binary, drop-in, dan kredensial. `CREATE_DB_ROLE` membuat kata sandi acak 24 bita (ring), `CREATE`/`ALTER ROLE` lewat `psql --set role/password` (tanpa string SQL yang dirangkai), lalu menulis `/etc/edutren/credentials/mod-<modul>.env` (`0o640`) yang dibaca unit modul.

## 3. Gate

| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --workspace --all-targets -j 1 -- -D warnings` | 0 |
| `cargo clippy -p edutren-agent --all-targets -j 1 -- -D warnings` | 0 |
| `cargo test -p edutren-agent -j 1` | **16 lulus** (config 3, paths 2, protocol 6, package 4; `ops` 2 hanya di Linux) |
| `cargo test -p edutren-core --lib -j 1` | **69 lulus** (sebelumnya 67; +2 `agent`) |
| `cargo test -p edutren-tenant-tests --test time_off_scope -- --test-threads=1` | 1/1 |
| `check_endpoint_guards.py` / `db_lint.py` / `scope_lint.py` / `check_plan.py` | 200/200 tulis + 177/177 baca, OK, 121 (baseline 122), 129/129 |
| `bash -n infra/systemd/install-systemd.sh` | 0 |

Uji keamanan yang diminta kriteria T-304 ada di `protocol::tests`:

- `fuzz_nama_modul_tidak_bisa_keluar_jalur` — `../etc/passwd`, `academic/../../x`, `academic;rm -rf /`, `$(id)`, `` `id` ``, `academic\0`, huruf besar, spasi, 41 karakter, `mod-academic`: semua ditolak.
- `fuzz_versi_tidak_bisa_traversal` — `../0.1.0`, `0.1.0/../../x`, `..`, `0.1.0\n`, 33 karakter: ditolak.
- `permintaan_dengan_kolom_asing_ditolak` — `deny_unknown_fields` menolak `{"path":"/etc/shadow"}`.
- `paket_tanpa_tanda_tangan_ditolak`, `katalog_diubah_atau_kunci_lain_ditolak`, `artefak_asing_atau_checksum_salah_ditolak` — memakai kunci Ed25519 yang dibuat saat uji.
- `paths::repositori_menolak_versi_traversal`.

## 4. Klien di gateway

`backend/crates/edutren-core/src/agent.rs`:

- `AgentClient::from_config(&AppConfig)` aktif bila `EDUTREN_AGENT_SOCKET` diisi; mengirim satu baris JSON `{op, module, version?}` dan membaca balasan maks 64 KiB.
- Nama layanan dipetakan ke id manifest (`mod-academic` → `academic`); balasan `ok=false` menjadi `409 MODULE_AGENT_REJECTED` dengan kode agen di pesan.
- Di luar Linux: `MODULE_AGENT_UNSUPPORTED` (soket Unix tidak ada).
- Konfigurasi baru: `EDUTREN_AGENT_SOCKET` dan `EDUTREN_MODULE_PACKAGE_VERSION` (kosong = segmen terakhir `EDUTREN_MODULE_ARTIFACT_BASE`, mis. `https://host/edutren/0.1.0` → `0.1.0`; tanpa keduanya `409 MODULE_PACKAGE_VERSION_MISSING`).

Alur panel dengan agen aktif:

| Endpoint | Tanpa agen | Dengan agen |
|---|---|---|
| `POST /system/modules/{service}/install` | unduh binary ke `EDUTREN_MODULES_DIR`, `restart_required: true` | agen `INSTALL` (paket bertanda tangan dari repositori), `restart_required: false` |
| `POST /system/modules/{service}/uninstall` | hapus binary lokal | agen `REMOVE` (stop + disable unit, hapus binary/drop-in/kredensial), `restart_required: false` |

## 6. Supervisi lewat systemd (T-291 penuh)

`module_host::start_sidecars` kini memilih pengawas:

| `EDUTREN_AGENT_SOCKET` | Perilaku |
|---|---|
| kosong | `ProcessRunner` menjalankan anak proses seperti sebelumnya (dev/Windows) |
| diisi | gateway memanggil agen `START` per layanan `PROCESS`; systemd yang mengawasi restart/backoff/cgroup, dan permintaan `GET /system/modules` tetap membaca status dari `ProcessRunner`/kolom penempatan |

Syarat produksi: `EDUTREN_MODULE_SOCKET_DIR=/run/edutren` (unit systemd tidak menerima `APP_PORT` dari gateway; tanpa soket, proxy tidak menemukan modul — gateway mencatat `warn`), `/etc/edutren/modules.env` berisi `DATABASE_URL`, `RUST_LOG`, `PUBLIC_APP_URL`, `LOCAL_STORAGE_DIR`, dan `EnvironmentFile` kredensial per unit sudah ditulis `CREATE_DB_ROLE`.

## 7. Batasan platform

- Crate hanya aktif di `cfg(unix)`: di Windows bin kosong (exit 1 dengan pesan) agar `cargo test --workspace` tetap jalan; modul murni (protokol, jalur, paket, konfigurasi) dikompilasi di semua platform supaya ujinya ikut berjalan.
- Jalur soket, `SO_PEERCRED`, dan `systemctl`/`journalctl` baru terbukti di Linux; uji ini belum dijalankan di host Linux.
- `psql` dipanggil tanpa argumen koneksi: agen mengandalkan `PG*` di `/etc/edutren/agent.env` (perlu `PGHOST=/run/postgresql` agar peer auth root→postgres).

## 8. Belum selesai (lanjutan WP-4.2)

- **`installed` di `GET /system/modules`** masih memeriksa `EDUTREN_MODULES_DIR` milik gateway, padahal agen memasang ke `/usr/lib/edutren/modules`; status unit tetap terbaca dari kolom penempatan/`ProcessRunner`.
- **Status unit systemd** belum dibaca langsung dari agen (`STATUS`/`LOGS`), jadi panel belum menampilkan `journalctl` dan status live systemd.
- **Pengguna OS per unit** (`edutren-m-<unit>`) belum dibuat; sementara semua unit berjalan sebagai `edutren` dengan pengerasan systemd. Pembuatan pengguna per unit menunggu T-295/T-299 (`.deb`).
- **Aktivasi soket** belum: agen membuat soket sendiri; `edutren-module@.socket` tidak dipakai.
- **Audit** operasi hanya ke journald (`tracing::info`), belum ke `core_audit_logs` — agen sengaja tidak memegang kredensial DB.
- Unit gabungan beberapa modul (T-293) belum dipakai gateway: satu instance = satu layanan.
- Jalur soket dan `systemctl`/`journalctl` baru terbukti di Linux; uji soket di `edutren-core` diberi `#[cfg(unix)]`.
