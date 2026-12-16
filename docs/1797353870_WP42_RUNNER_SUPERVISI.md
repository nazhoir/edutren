# WP-4.2 (bagian 1) — Runner penempatan + supervisi sidecar (T-292, T-291)

- Tanggal: 2026-12-15
- Milestone: M4
- Task: T-292 (abstraksi `Runner`), T-291 (supervisi sidecar, jangka pendek)
- Status: **IN_PROGRESS** — T-292 selesai; T-291 jangka pendek selesai. Sisa WP-4.2: T-304 (`edutren-agent`), T-293 (unit runtime multi-modul), dan penggantian supervisi proses-anak dengan unit systemd.

## 1. Yang dikerjakan

### T-292 — driver runner dari penempatan

`backend/crates/edutren-core/src/runner.rs` (baru):

| Driver | Perilaku |
|---|---|
| `EmbeddedRunner` | modul ikut proses inti; `start`/`stop` no-op, status `RUNNING` |
| `ProcessRunner` | anak proses dengan pengawasan (T-291) |
| `ContainerRunner` | sengaja menolak dengan `MODULE_RUNNER_UNSUPPORTED` sampai T-295 |
| `RemoteRunner` | `start`/`stop` no-op; status dari `GET {base_url}/health/live` (2 dtk) |

`trait Runner` (`kind`, `start`, `stop`, `status`) memakai `BoxFuture` manual agar `dyn`-safe tanpa menambah dependensi. `UnitSpec` membawa `unit`, daftar `services`, program/argumen/env, direktori kerja, soket Unix, dan port.

Pilihan driver murni dari konfigurasi penempatan, bukan kode modul:

- `core_module_placements` (migrasi `000055`): `base_url` boleh kosong, ditambah `runner`, `unit`, `resources`, `status`, `status_reason`, dan CHECK silang (`REMOTE` wajib `base_url`, runner lokal wajib kosong).
- Tanpa baris: `PROCESS` di mode sidecar, `EMBEDDED` di mode embedded; `EDUTREN_MODULE_NODES` tetap dibaca untuk node lama.
- `PUT /api/v1/system/placements` menerima `runner` opsional (bawaan: `REMOTE` bila `base_url` diisi, `PROCESS` bila tidak) dan menolak `EMBEDDED` (diatur lewat `EDUTREN_MODULES`), `REMOTE` tanpa URL, serta runner lokal dengan URL.
- `GET /api/v1/system/placements` dan `GET /api/v1/system/modules` kini memuat `runner`, `unit`, `status`, `status_reason`.

### T-291 — supervisi (jangka pendek)

`ProcessRunner` menyimpan `ProcessState` per unit (anak proses, status, alasan, jumlah percobaan). Supervisor memantau keluar proses tiap 250 ms, menghidupkan ulang dengan backoff eksponensial 1 dtk → 60 dtk, maksimum 5 percobaan, lalu menandai `FAILED` + alasan dan menulis `tracing::error`. Saat gateway berhenti, `Drop` membatalkan supervisor dan membunuh anak proses (sama seperti `kill_on_drop` sebelumnya).

Status dibaca panel modul lewat `AppState.runners` (`Arc<ProcessRunner>`); baris penempatan tetap menyimpan status untuk driver `REMOTE`/`CONTAINER`.

## 2. Perubahan pendukung

- `state.rs`: `pub runners: Arc<ProcessRunner>` di `AppState`.
- `module_host.rs`: `Sidecars` membungkus `ProcessRunner` (bukan `Vec<Child>`); `start_sidecars(&AppState, &ModuleTargets)` hanya menjalankan unit `PROCESS`; kesiapan tetap menunggu 20 dtk lewat soket/TCP.
- `module_artifacts.rs`: unduhan binary hanya dilewati untuk baris `runner = 'REMOTE'` (baris `PROCESS` baru tidak boleh dianggap remote).

## 3. Gate

| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --workspace --all-targets -j 1 -- -D warnings` | 0 |
| `cargo test -p edutren-core --lib -j 1` | 67 lulus (sebelumnya 60; +7: 5 `runner`, 1 `module_placement`, 1 `module_host`) |
| `cargo test -p edutren-tenant-tests --test time_off_scope -- --test-threads=1` | 1/1; migrasi `000055` ikut dijalankan |
| `\d core_module_placements` (psql, DB dev) | kolom `runner`/`unit`/`resources`/`status`/`status_reason` + 3 CHECK ada |

Uji yang membuktikan perilaku:

- `runner::tests::proses_gagal_berulang_ditandai_failed_dengan_alasan` — proses keluar terus → `FAILED` dengan alasan berisi jumlah percobaan.
- `runner::tests::proses_hidup_dilaporkan_running_lalu_stopped` — proses hidup → `RUNNING`, `stop()` → `STOPPED`.
- `runner::tests::remote_memakai_health_live` — server uji axum: `/health/live` 200 → `RUNNING`, port tertutup → `FAILED`.
- `module_host::tests::runner_berpindah_tanpa_ubah_kode_atau_data` — layanan yang sama `PROCESS` → `REMOTE` → `CONTAINER` hanya dengan mengubah baris penempatan; basis URL lokal tetap sama.

## 4. Batasan / sisa

- Supervisi masih proses anak gateway; penggantian dengan unit systemd + `edutren-agent` (T-304) belum ada, jadi memasang/mencopot modul masih butuh restart gateway (kriteria T-291 belum penuh).
- `ContainerRunner` baru kerangka: eksekusi Podman rootless menunggu T-295.
- Status pengawasan disimpan di memori proses; hanya driver `REMOTE`/`CONTAINER` yang statusnya persisten di tabel.
- Unit gabungan beberapa modul (T-293) belum: satu unit masih satu layanan.
- Semua uji di atas berjalan di Windows; jalur soket Unix dan `SO_PEERCRED` baru terbukti di Linux saat T-304 diuji.
