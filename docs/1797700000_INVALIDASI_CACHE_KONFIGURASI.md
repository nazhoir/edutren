# F1.08 — Invalidasi cache saat konfigurasi berubah

- **Tugas:** F1.08
- **Status:** SEBAGIAN
- **Fase:** F1
- **Tanggal:** 2026-12-20 (sesi lanjutan)

## Kondisi sebelum

- `AppState.brand_slugs` (TTL 60 dtk) tidak dibersihkan saat merek berubah.
- Cache runtime modul dan cache host sudah dibersihkan oleh jalur yang ada (`invalidate_runtime`, `invalidate_host_cache`).
  Cache aktivasi modul (`registry.rs`) juga sudah membuang entri.

## Perubahan

- `backend/crates/edutren-core/src/apps/mod.rs` (`update_mobile_branding`): setelah upsert `core_mobile_brand_configs`,
  memanggil `state.brand_slugs.invalidate_all()`. Slug lembaga dapat diwarisi dari yayasan induk, sehingga
  seluruh cache dibersihkan.

## Gerbang yang dijalankan

- `infra/dev-rust.sh cargo clippy -p edutren-core --all-targets -- -D warnings` → OK.
- `infra/dev-rust.sh cargo fmt --all -- --check` → exit 0.

## Yang belum

- **Uji yang membuktikan perubahan berlaku seketika** (kriteria selesai): belum ada uji endpoint `update_mobile_branding`.
  Uji perlu: membaca merek (mengisi cache), mengubah merek lewat endpoint, lalu membaca lagi tanpa menunggu TTL.
- **Peran dan izin**: izin diambil dari token, bukan cache (tidak ada cache izin terpisah), sehingga tidak ada yang perlu dibersihkan. Perlu dikonfirmasi di F1.07.

## Uji endpoint (2026-12-20)

- `backend/tests/tenant/tests/mobile_bootstrap.rs::merek_baru_berlaku_tanpa_menunggu_ttl`: mengisi cache merek
  lewat `load_brand_slug`, lalu `PUT /api/v1/settings/mobile-branding` sebagai admin lembaga, lalu membaca ulang;
  merek baru harus langsung terlihat.
- Perintah: `infra/dev-test.sh cargo test -p edutren-tenant-tests --test mobile_bootstrap` → 4 lulus, 0 gagal.
- Belum dilakukan: uji mutasi (menghapus `invalidate_all` untuk memastikan uji gagal) dan uji sebagai `edutren_app`
  (menunggu keputusan F1.04).

## Uji mutasi (2026-12-20)

- `invalidate_all()` di `apps/mod.rs::update_mobile_branding` dihapus sementara: `merek_baru_berlaku_tanpa_menunggu_ttl`
  GAGAL (mengembalikan merek lama `merek-…`, bukan `baru-…`). Setelah dipulihkan: `mobile_bootstrap` 4 lulus.
- Yang tersisa: uji sebagai `edutren_app` (menunggu keputusan F1.04).

## Status cache (2026-12-20)

- Cache di `AppState`: `brand_slugs` (dibersihkan oleh `update_mobile_branding`), `host_bindings` (dibersihkan
  `invalidate_host_cache` di domains.rs), cache registry (`registry.rs:578` dan `:608`), dan runtime
  (`invalidate_runtime` di module_artifacts.rs dan module_placement.rs). Tidak ada cache izin terpisah di `AppState`.
- Uji merek: `merek_baru_berlaku_tanpa_menunggu_ttl` lulus sebagai pemilik dan sebagai `edutren_app` (suite penuh).
  Mutasi (tanpa invalidasi) gagal.
- Belum: uji endpoint untuk perubahan modul yang langsung terlihat (install/disable), dan uji runtime. Status tetap SEBAGIAN.

## Uji modul seketika (2026-12-20)

- `module_scope.rs::pasang_dan_nonaktifkan_modul_berlaku_seketika`: rute uji yang dijaga `authorize_module`
  (cache `enabled_ids` yang sama dengan guard modul). Urutan: probe → 403 `MODULE_NOT_ENABLED` (cache terisi),
  `POST /apps/academic/install` → probe 204, `POST /apps/academic/disable` → probe 403.
- Lulus sebagai pemilik (127/0) dan sebagai `edutren_app` dengan migrator (127/0).
- Uji mutasi: `self.cache.invalidate(...)` di `registry.rs::changed` dikomentari → uji GAGAL
  ("setelah pasang: MODULE_NOT_ENABLED"). Berkas dipulihkan (`cmp` identik dengan salinan sebelum mutasi).
- Sisa: uji cache runtime modul (`invalidate_runtime` di `module_artifacts.rs`/`module_placement.rs`). Tidak ada
  cache izin terpisah di `AppState`. Status tetap SEBAGIAN.

## Penyelesaian (2026-12-20, sesi lanjutan)

### Cache runtime modul

Uji `module_packages.rs::pasang_paket_dilayani_tanpa_restart_lalu_copot_404` sudah melewati ketiga titik
`invalidate_runtime` lewat endpoint (pasang paket, `PUT /system/placements`, copot paket). Uji mutasi:
- `invalidate_runtime` di `module_placement.rs::update_placements` dikomentari → GAGAL (503 `MODULE_SIDECAR_DOWN`
  untuk rute yang baru diarahkan).
- `invalidate_runtime` di `module_artifacts.rs` (pasang) dikomentari → GAGAL ("port layanan paket harus dialokasikan").
- Keduanya dipulihkan (`cmp` identik). Sisa fixture dua putaran mutasi (`uji_01a290c5d2`, `uji_01a290c610` di
  `core_module_catalog`/`core_workspace_modules`) dihapus dari `edutren_test` karena membuat
  `manifest_setiap_modul_mendeklarasikan_skala_sah` gagal.

### "Cache izin": peran di token akses

- Tidak ada cache izin di `AppState` (hanya registri, merek, host, runtime). Override akses fitur
  (`core_role_feature_grants`) dibaca dari DB per permintaan. Peran kustom hanya dibuat (belum punya pemegang) atau
  dihapus (ditolak bila dipakai), jadi izin kustom di token tidak bisa basi.
- Celah: peran dan izin dibawa token akses 15 menit. `update_membership_role` dan `remove_membership` tidak menaikkan
  `token_version`, sehingga anggota yang perannya diubah/dicabut tetap memakai peran lama sampai token kedaluwarsa.
- Perbaikan: `auth/mod.rs::revoke_access_tokens` (naikkan `core_users.token_version` dalam transaksi yang sama)
  dipanggil kedua handler. Token lama langsung `401 TOKEN_REVOKED`; klien (`api-client` `request`) me-refresh sekali,
  dan `refresh` menerbitkan token dengan versi dan konteks terbaru dari DB, jadi pengguna tidak perlu login ulang.
  Efek samping: konteks aktif setelah refresh kembali ke konteks pertama pengguna.
- Uji `membership_roles.rs::ubah_dan_cabut_peran_mencabut_token_akses_lama`: token versi lama 204 sebelum perubahan,
  401 `TOKEN_REVOKED` setelah ubah peran, token versi baru 204, lalu 401 lagi setelah cabut peran. Lulus sebagai
  pemilik (workspace 512/0) dan sebagai `edutren_app` + migrator (128/0). Uji mutasi untuk perbaikan ini tidak
  dijalankan; asersi `token_version == before + 1` gagal langsung tanpa pemanggilan itu.

### Gerbang

fmt exit 0; clippy `-D warnings` exit 0; `cargo test --workspace` 512/0; suite tenant mode `--prod-roles` 128/0.

Status F1.08: **DONE** (merek, modul aktif, runtime, dan peran di token berlaku seketika; masing-masing teruji).
Gateway dev belum dipasang ulang dengan perbaikan token peran.

## Pemasangan ke gateway dev (2026-12-20, disetujui pemilik)

- `infra/dev-rust.sh cargo build -j 2 --release -p edutren-server` (9m 33s, tanpa ICE/LLVM). Tidak ada migrasi
  baru (dev dan berkas terakhir sama-sama `20261210000095`), jadi restart tidak mengubah skema.
- Biner lama disimpan `~/.local/share/edutren/bin/edutren-server.prev`, biner baru dipasang,
  `infra/dev-gateway-unit.sh restart`. `edutren.service` aktif, `/health/ready` 200, header `/swagger-ui/` tetap,
  tunnel `/login` 200, tidak ada galat/panic di jurnal.
- `edutren_dev` kini berisi data pemilik (admin global, satu yayasan, satu lembaga, dibuat lewat `/setup` mulai
  2026-12-20 06:54 WIB), sehingga `/api/v1/setup` menjawab `needs_setup: false`. Perbaikan token peran aktif untuk
  data ini: mengubah/mencabut peran anggota langsung mencabut token akses lama anggota tersebut.

## Catatan 2026-12-23
Pengubahan merek dari instalasi dihapus (K-74). Cache merek kini dibersihkan di `branding.rs::sync`; ujinya `license_console_flow.rs::brand_follows_the_license_report`.
