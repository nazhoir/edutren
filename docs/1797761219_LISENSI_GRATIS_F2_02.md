# F2.02 — Lisensi gratis wajib tanpa batas modul

- **Status**: DONE
- **Mulai/selesai**: 2026-12-20T17:00+07:00 / 2026-12-20T17:07+07:00
- **Pelaksana**: Claude (AI agent)
- **Keputusan**: K-67 (semua modul gratis; token lisensi gratis tetap wajib).

## Temuan
- `LicenseLimits` (`backend/crates/edutren-core/src/license.rs`) hanya memuat `workspaces` dan `institutions`.
  Tidak ada penghitung modul, dan tidak ada gerbang jumlah/jenis modul di `registry.rs`, `apps/mod.rs`, atau
  `module_catalog.rs`.
- Halaman setup (`frontend/apps/web/src/lib/app/WorkspaceSetup.svelte`) sudah menautkan pendaftaran token gratis
  ke `${license_console_url}/register` (dua tempat, tampil bila URL console diisi).
- Pembatas nyata saat memasang modul hanya kategori dan kapabilitas lembaga (`MODULE_NOT_APPLICABLE`), bukan lisensi.

## Perubahan
- `backend/tests/tenant/tests/module_free_license.rs` (baru), 2 uji:
  - `klaim_lisensi_tanpa_batas_modul_tidak_membawa_kolom_modul`: struktur `limits` tanpa kolom modul.
  - `lisensi_gratis_memasang_seluruh_modul_yang_berlaku`: setiap modul bawaan diperiksa dengan `plan_install`;
    penolakan harus `MODULE_NOT_APPLICABLE`; modul yang berlaku dipasang sekaligus dan semuanya aktif.
    Uji pertama versi saya gagal karena memasang seluruh katalog ke lembaga FORMAL tanpa kapabilitas; itu aturan
    kategori yang benar, sehingga uji dipisah dari urusan lisensi.
- Tidak ada perubahan kode produksi. Gerbang tanpa batas modul sudah benar secara struktur.

## Gate
| Perintah | Hasil |
|---|---|
| `infra/dev-test.sh cargo test -j 2 -p edutren-tenant-tests --test module_free_license` | 2 lulus |
| peran produksi: `--test module_free_license --test module_uninstall` | 2 + 2 lulus |
| `infra/license-contract-test.sh` | 6 lulus, 0 gagal |
| `infra/dev-rust.sh cargo fmt --all -- --check` | OK |
| `infra/dev-rust.sh cargo clippy -p edutren-tenant-tests --all-targets -- -D warnings` | OK |
