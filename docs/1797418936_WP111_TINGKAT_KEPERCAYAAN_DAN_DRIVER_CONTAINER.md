# WP-11.1 - Tingkat Kepercayaan dan Driver Container (T-297, T-295)

- **Tanggal**: 2026-12-16
- **Milestone**: M11
- **Tugas**: T-297 (DONE), T-295 (BLOCKED)
- **Keputusan terkait**: D-01, D-10, K-43

## Tujuan

Aturan tingkat kepercayaan manifest (0 resmi, 1 mitra, 2 tidak tepercaya) ditegakkan
sejak preflight pemasangan sampai runtime, sehingga modul tingkat 2 tidak dapat
berjalan sebagai proses lokal dan tidak pernah menerima kredensial DB gateway.

## Solusi T-297

| Berkas | Perubahan |
|---|---|
| `backend/crates/postren-core/src/module_catalog.rs` | `CatalogManifest.trust_tier` (`Option<u8>`) dan `Runtime` mem-parse `isolation`, `data_access`, `resources`, `network`, `image` (`ResourcesInfo`, `NetworkInfo`, `ImageInfo`) sesuai `module-manifest.schema.json`; uji `builtin_manifests_pass_trust_tier_rules` memvalidasi seluruh manifest bawaan |
| `backend/crates/postren-core/src/module_trust.rs` | Modul baru: `validate` (aturan tiap tingkat), `database_credentials_allowed`, `requires_container`, `runner_allowed`; pesan galat menyebut field yang melanggar |
| `backend/crates/postren-core/src/module_artifacts.rs` | `validate_package_manifest` memanggil `module_trust::validate`, jadi `POST /system/modules/packages/install` menolak paket yang melanggar aturan tingkat sebelum menyentuh katalog |
| `backend/crates/postren-core/src/module_placement.rs` | `PUT /system/placements` menolak runner yang tidak cocok dengan manifest layanan (`MODULE_TRUST_TIER_RUNNER`) |
| `backend/crates/postren-core/src/module_host.rs` | `sidecar_env` tidak menyuntikkan `DATABASE_URL`/`DATABASE_MAX_CONNECTIONS` untuk layanan tingkat 2 atau `data_access: api_only`; layanan ber-`isolation: container` tidak pernah masuk daftar proses lokal meski belum ada baris penempatan (`ModuleTargets::require_container`) |

### Aturan yang ditegakkan

- **Tingkat 0**: `runtime.model: embedded` hanya boleh tingkat 0 dengan `isolation: none`.
- **Tingkat 1**: sidecar wajib `isolation` (`os_sandbox`/`container`), `data_access`
  (`db_role`/`api_only`), dan `resources`.
- **Tingkat 2**: wajib `isolation: container`, `data_access: api_only`, `image.reference`
  bersematan `@sha256:<64 hex>`, `network.egress_mode` `none`/`allowlist`, dan tidak
  mendeklarasikan `sharing`.
- **Runtime**: tingkat 2 hanya `CONTAINER`; manifest ber-`isolation: container` tidak
  boleh `PROCESS`/`REMOTE`; kredensial DB hanya untuk tingkat < 2 dengan `db_role`.

## Solusi T-295 - BLOCKED

Driver container Podman rootless tetap belum diimplementasikan. Yang sudah tersedia
dari sisi lintas-platform: validasi manifest (image digest, network, resources),
pelarangan runner proses untuk manifest container, dan peniadaan kredensial DB.
`ContainerRunner` di `runner.rs` masih menolak dengan `MODULE_RUNNER_UNSUPPORTED`.

**Penghalang**: kriteria penerimaan menuntut pembuktian di host Linux Ubuntu 24.04+/
Debian 13 dengan Podman rootless, `--read-only`, batas cgroup, Quadlet/systemd, dan
verifikasi bahwa gateway tidak memegang `podman.sock`/`docker.sock`. Mesin dev Windows
tidak dapat menjalankan maupun membuktikan hal itu. Penandatanganan image juga menunggu
T-298 yang masih terbuka. Bukti tambahan: `postren-agent` hanya punya tujuh operasi tetap
tanpa `CONTAINER_START`, dan `POSTREN_AGENT_SOCKET` belum menguji jalur start container.

## Uji

- Unit `module_trust`: 2 lulus - `accepts_valid_tiers_and_rejects_each_violation`
  (tiap pelanggaran tingkat 0/1/2 ditolak, termasuk image tanpa digest, network terbuka,
  `db_role` pada tingkat 2, dan `sharing`), `credentials_and_runner_follow_trust_tier`.
- Unit `module_host`: `environment_modul_tanpa_rahasia_jwt` memastikan `api_only` tanpa
  `DATABASE_URL`, `runner_berpindah_tanpa_ubah_kode_atau_data` memastikan layanan wajib
  container tidak menjadi proses lokal.
- Unit `module_artifacts`: preflight paket menerima manifest tingkat 0 yang sah dan
  menolak paket tingkat 2 tanpa aturan container.
- Unit `module_catalog`: seluruh manifest bawaan lulus `module_trust::validate`.
- Tenant `module_packages` 1/1 lulus (fixture manifest kini menyertakan `trust_tier` +
  `isolation`/`data_access`/`resources`; blok baru memastikan paket tingkat 2 tanpa
  container/digest ditolak `MODULE_MANIFEST_INVALID` sebelum tersimpan).
- `cargo test -p postren-core --lib`: **109 lulus**, 0 gagal.
- `cargo fmt --all -- --check` bersih; `cargo clippy -p postren-core --lib --tests -- -D warnings` bersih.
- Gate analisis: `check_endpoint_guards` 217 tulis (216 ber-guard)/181 baca,
  `db_lint` OK, `scope_lint` 119 = baseline, `fkscan` OK, `check_plan` 129 tugas/46 WP,
  `gen_module_manifests` 0 perubahan tak terduga, `check_module_conformance` 36/36,
  `gen_module_specs.py --check` 36/36 (0 masalah), `validate_manifests` OK.
- Tanpa build sesuai arahan pengguna.

## Celah yang diterima

- T-295 BLOCKED sampai ada host Linux dengan Podman rootless; verifikasi Quadlet,
  `--read-only`, cgroup, dan ketiadaan soket daemon belum ada.
- Penandatanganan/verifikasi image menunggu T-298.
- Tingkat 1 dengan `data_access: db_role` masih memakai kredensial DB gateway; role DB
  per modul menunggu T-290 bagian B (PostgreSQL Linux).
