# WP-4.4 — Runtime Modul Dinamis: Pasang/Copot Paket `.pmod` Tanpa Rebuild atau Restart Gerbang (T-217)

- **Tanggal**: 2026-12-16
- **Milestone**: M4
- **Tugas**: T-217
- **Keputusan terkait**: D-03 (pasang hanya superadmin), T-125 (tanda tangan Ed25519), WP-4.2 (penempatan runtime)

## Tujuan

Modul sidecar baru dapat dipasang dari paket `.pmod` bertanda tangan Ed25519 dan langsung
melayani rute `/api/v1/<prefix>` (staf ber-guard serta publik), lalu dicopot tanpa membangun
ulang biner gerbang dan tanpa restart.

## Deskripsi Masalah

Sebelumnya rute, prefix, guard, idempotensi, dan layanan sidecar berasal dari konstanta
statis `postren-shared/src/module_routes.rs` (`MODULE_ROUTES`, `MODULE_SERVICES`) dan
`module_host.rs`; penambahan modul sidecar baru menuntut rebuild gateway. Port dialokasikan
dari offset statis.

## Solusi

| Berkas | Perubahan |
|---|---|
| `tools/analysis/gen_module_manifests.py` + `module_manifest.schema.json` + `module_manifests.json` | Manifest modul mendeklarasikan `runtime.service` dan `runtime.routes` (`prefix`, `guard`, `public`, `idempotent`); 36 manifest dibangkitkan ulang |
| `postren-shared` (`module_routes.rs`, `module_manifest`/runtime route) | Tipe `RuntimeRoute`/`Runtime::services`; daftar layanan modul dibaca dari manifest |
| `postren-core/src/module_catalog.rs` | Invariant layanan/rute manifest diuji |
| `backend/migrations/20261210000072_module_service_ports.sql` | Tabel `core_module_ports` untuk alokasi port layanan dinamis |
| `postren-core/src/module_host.rs` | `ModuleRuntime` dibangun dari katalog + penempatan + `core_module_ports` (cache TTL 2 dtk di `AppState`); fallback dinamis `staff_fallback`/`public_fallback` menggantikan tabel proksi statis; `proxy_to` memakai `OriginalUri`; `start_runtime_service`/`stop_runtime_service`; `staff_fallback` menerapkan guard modul, idempotensi, audit tulis, dan meneruskan token identitas internal ke sidecar; `ensure_service_ports` memakai advisory lock dan memindai port bebas mulai setelah offset bawaan |
| `postren-core/src/module_placement.rs` | Penempatan layanan/port dinamis; `PUT /api/v1/system/placements` menyegarkan runtime tanpa restart (`restart_required=false`) |
| `postren-core/src/module_artifacts.rs` | `POST /api/v1/system/modules/packages/install` (unggah `.pmod`, header `x-module-signature` = Ed25519 atas digest SHA-256 mentah; batas body 50 MB, baca `module.json` di dalam zip dibatasi 1 MB; validasi id/versi/jenis/publisher/kategori/nama/ringkasan/data.schema/runtime.service/rute/prefix/guard; tolak id bawaan `409 MODULE_BUILTIN_CONFLICT`, tabrakan rute `409 MODULE_ROUTE_CONFLICT`, guard tak dikenal; simpan `package_sha256` + `signature` di `core_module_versions`; upsert `core_module_catalog`/`core_instance_modules`; alokasi port; audit `MODULE_PACKAGE_INSTALL`; segarkan runtime dan nyalakan layanan baru) dan `POST /api/v1/system/modules/packages/{id}/uninstall` (tolak modul bawaan; hapus `core_workspace_modules`, penempatan/port layanan, `core_instance_modules`, `core_module_versions`, `core_module_catalog`; audit `MODULE_PACKAGE_UNINSTALL`; segarkan runtime lalu hentikan layanan lama sehingga rute langsung 404) |
| `postren-core/src/middleware.rs`, `module_guard.rs`, `write_audit.rs`, `idempotency.rs` | `authorize_module` memakai id modul mentah dari manifest; guard/audit/idempotensi dapat dipanggil dari fallback dinamis |
| `postren-core/src/state.rs`, `lib.rs`, `bins/postren-server/src/main.rs` | Cache runtime per `AppState`, `runtime()`/`invalidate_runtime()`, pendaftaran path OpenAPI, pemasangan `api` + `public` fallback dinamis di gateway |
| `postren-core/Cargo.toml`, `backend/Cargo.toml`, `backend/tests/tenant/Cargo.toml` | Dependensi `zip 9.9.0` (`deflate`) |

## Fitur/Target

- [x] Rute, prefix, guard, idempotensi, dan layanan dibaca dari manifest di registri, bukan konstanta.
- [x] Port sidecar dialokasikan dinamis (tabel `core_module_ports`).
- [x] Gateway menambah/mencabut proksi saat runtime tanpa restart.
- [x] Verifikasi paket `.pmod` (Ed25519 + checksum SHA-256, T-125/D-03).
- [x] Modul uji baru dipasang dari paket dan melayani `/api/v1/<prefix>` tanpa membangun ulang gerbang; dicopot tanpa restart.

## Progress

### Sudah Dikerjakan

- Manifest `runtime.service`/`runtime.routes` + generator + skema + regenerasi manifest.
- Runtime dinamis (`ModuleRuntime`, fallback staf/publik, alokasi port, start/stop layanan), migrasi `000072`.
- Endpoint pasang/copot paket superadmin dengan validasi lengkap, transaksi, audit, dan penyegaran runtime.
- Uji unit `module_artifacts` (zip/manifest/tanda tangan) dan uji DB `module_packages` (403 admin, tanda tangan hilang/salah, bentrok bawaan, pasang sah + baris DB + port + audit, bentrok rute, proksi staf ber-guard + publik + idempotensi + audit tulis, modul nonaktif 403, copot → 404 tanpa restart, audit copot, sisa tabel bersih).
- Gate: `cargo fmt --all -- --check` 0; `cargo clippy -p postren-core -p postren-tenant-tests --all-targets -- -D warnings` 0; `cargo check -p postren-server` 0; `cargo test -p postren-core --lib module_` 21 lulus; `cargo test -p postren-tenant-tests --test module_packages` 1 lulus; `gen_module_manifests.py --check` 0 basi (36 + 4 platform); `validate_manifests.py` OK; `check_plan.py` 129/129 tugas, 46 WP; `db_lint.py` OK; `check_endpoint_guards.py` 207/207 tulis (206 ber-guard + 3 jalur generik), 179/179 baca, OK.

### Belum Dikerjakan

- Tidak ada untuk T-217. Supervisi systemd menggantikan `ProcessRunner` tetap di WP-4.2 (T-293); paket `.deb`/apt tetap di WP-4.3 (T-298/299/303, butuh host Linux/CI).

## Riwayat Pengerjaan

- 2026-12-16 — Selesai implementasi + uji + gate T-217 (WP-4.4); bukti perintah di atas.
