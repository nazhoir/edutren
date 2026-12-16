# WP-4.2 (bagian 3) — Unit runtime gabungan (T-293)

- Tanggal: 2026-12-16
- Milestone: M4
- Task: T-293
- Status: **SEBAGIAN** — kemampuan satu proses melayani beberapa modul sudah ada dan diuji; pengelompokan otomatis oleh gateway menunggu keputusan T-294 (angka benchmark), dan kriteria "memori/koneksi lebih rendah" belum bisa dibuktikan di Windows.

## 1. Yang dikerjakan

`backend/crates/module-host/src/lib.rs`:

- `run_services(&[&str])` menjalankan satu proses untuk beberapa layanan: satu pool DB (`create_pg_pool`), satu `AppState`, satu router berisi semua rute anggota, satu `/health/live`, satu soket Unix (`POSTREN_MODULE_SOCKET`) dengan pemeriksaan UID yang sama.
- `run(service)` tetap ada dan kini memanggil `run_services(&[service])`, jadi 33 bin `postren-mod-*` tidak berubah.
- `parse_services(&str)` membaca `POSTREN_MODULE_SERVICES` (dipisah koma): hanya nama yang ada di `MODULE_ROUTES`, duplikat dibuang, daftar kosong/asing ditolak dengan pesan.
- `run_from_env()` titik masuk unit gabungan.

`backend/crates/module-host/src/bin/postren-module-unit.rs`: bin baru yang memanggil `run_from_env()`; artefaknya ditambahkan ke `infra/scripts/build-module-artifacts.sh` (`postren-module-unit-<arch>-linux` + `.sha256`).

## 2. Uji

| Perintah | Hasil |
|---|---|
| `cargo test -p postren-module-host --lib -j 1` | **3 lulus** (baru) |
| `cargo clippy -p postren-module-host --all-targets -j 1 -- -D warnings` | 0 |
| `cargo fmt --all -- --check` | 0 |
| `bash -n infra/scripts/build-module-artifacts.sh` | 0 |

Uji yang membuktikan perilaku:

- `layanan_gabungan_dibaca_dan_diduplikasi_dibuang` — `" mod-academic , mod-cbt ,mod-academic"` → dua layanan, urutan tetap.
- `layanan_asing_atau_kosong_ditolak` — `mod-tidak-ada`, `""`, `" , "` ditolak.
- `semua_layanan_resmi_bisa_digabung` — 34 layanan `MODULE_SERVICES` dapat digabung sekaligus, dan setiap `MODULE_ROUTES` menunjuk layanan resmi.

## 3. Belum selesai

- **Pengelompokan di gateway**: `ModuleTargets`/`start_sidecars` masih satu unit per layanan; kolom `unit` di `core_module_placements` sudah ada tetapi belum dipakai untuk menggabungkan proses. Ini sengaja menunggu T-294: keputusan "unit gabungan menjadi bawaan sidecar" butuh angka RSS/koneksi.
- **Port dan soket**: unit gabungan memakai satu port; `service_port_offset` per layanan dan jalur soket `<layanan>.sock` belum dipetakan ke port/soket unit, jadi anggota belum bisa diproksi ke satu proses.
- **Role DB gabungan**: satu pool dipakai bersama, sehingga role DB unit harus mencakup skema semua anggota; pembuatan role oleh agen (`CREATE_DB_ROLE`) masih per modul.
- **Tingkat kepercayaan**: manifest belum membatasi penggabungan lintas tingkat kepercayaan (`runtime.trust_tier`); harus divalidasi saat pengelompokan diimplementasikan.
