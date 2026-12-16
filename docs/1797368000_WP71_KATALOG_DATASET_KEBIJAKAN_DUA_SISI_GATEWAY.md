# WP-7.1 — Katalog dataset, kebijakan dua sisi, dan Sharing Gateway (T-250, T-251, T-252)

- Tanggal: 2026-12-16
- Milestone: M7
- Task: T-250, T-251, T-252
- Status: **DONE** — katalog dari manifest, kebijakan dua sisi (RLS), gateway baca dengan masker/agregasi dan log akses; gerbang uji lulus.

## 1. Yang dibangun

### 1.1 T-250 — Katalog dataset dari manifest

- `tools/analysis/gen_module_manifests.py` memegang daftar `SHARING` (sumber kebenaran; manifest
  dibangkitkan, bukan diedit tangan) lalu menulis `sharing.datasets` ke manifest modul prioritas:
  `students.directory`, `employees.directory`, `invoicing.receivable_summary`,
  `academic.enrollment_stats` (klasifikasi `personal`/`internal`, mode `AGGREGATE`/`READ`,
  `default_mode: OFF`).
- `edutren-core/src/module_catalog.rs` mem-parse `sharing` manifest (`SharingInfo`, `SharingDataset`)
  dan menyediakan `sharing_datasets()` untuk UI kebijakan.
- Read model hanya hidup di gateway (`edutren-core/src/sharing.rs`, tabel `DATASETS`): kolom, tabel,
  dan SQL agregat ditulis di kode, bukan dari masukan pengguna. Dataset manifest tanpa read model
  tampil `supported: false`, bukan gagal diam-diam.
- Unit test `dataset_manifest_dan_read_model_sama` mengunci agar manifest dan read model tidak
  menyimpang.

### 1.2 T-251 — Kebijakan dengan persetujuan dua sisi

- Migrasi `20261210000068_sharing_policies.sql`: `core_sharing_policies`
  (dataset, sisi pemilik/penerima, mode, masker, filter baris, masa berlaku, dua kolom persetujuan,
  pencabutan). RLS + FORCE; kedua sisi melihat baris yang menyebutnya.
- Relasi `core_foundation_institution_links.sharing_policy` (JSON lama) dimigrasikan: relasi
  `ACTIVE` dengan `share_person_directory`/`share_finance_reports` menjadi kebijakan `READ` dengan
  dua tanda persetujuan terisi (relasi itu sendiri sudah disetujui dua pihak).
- Endpoint: `GET /api/v1/sharing/datasets`, `GET|POST /api/v1/sharing/policies`,
  `POST /api/v1/sharing/policies/{id}/approve`, `POST /api/v1/sharing/policies/{id}/revoke`
  (semua `Permission::Manage`).
- Pasangan kebijakan **tidak** diambil dari body: hanya mitra yang punya relasi yayasan–lembaga
  `ACTIVE`. Yayasan boleh memilih lembaga mitra (`grantee_scope_id`); lembaga selalu ke yayasannya.
  Pengaju adalah pemilik data dan langsung memberi persetujuan sisinya; sisi lain harus menyetujui.
  Pencabutan boleh dilakukan pemilik **atau** penerima dan berlaku seketika.
- UI `/sharing`: daftar dataset (klasifikasi, mode, kolom masker), form usulan, status dua sisi, tombol
  Setujui/Cabut. Tautan "Berbagi data" di navigasi ruang kerja admin.

### 1.3 T-252 — Sharing Gateway, masker, log

- `GET /api/v1/shared/{dataset}`:
  1. dataset dikenal + izin baca sesuai klasifikasi (`AcademicRead`, `HrRead`, `FinanceRead`);
  2. satu transaksi `begin_system_tx` (baris pemilik dibaca dengan predikat `scope_type`/`scope_id`
     eksplisit — satu-satunya syarat adalah kebijakan aktif di transaksi yang sama);
  3. resolusi kebijakan: kebijakan langsung ke pemanggil; bila pemilik kebijakan yayasan dan yayasan
     menerima dataset yang sama dari lembaga, pemilik asli itu yang dibaca (**dua rantai**), mode
     efektif = yang paling sempit, masker = gabungan;
  4. mode `READ` mengembalikan baris ber-`LIMIT 500` dengan masker diterapkan (nilai diganti `***`,
     hanya kolom yang dideklarasikan dataset); `AGGREGATE` menjalankan SQL agregat tetap;
  5. `core_sharing_access_log` (append-only, hanya INSERT+SELECT) mencatat dataset, kedua sisi,
     pelaku, mode, jumlah baris, kolom termasker, IP — ditulis di transaksi yang sama.
- Tanpa kebijakan aktif: **404 `SHARING_POLICY_NOT_FOUND`** tanpa menyebut pemilik data. Lembaga lain
  tidak bisa membaca langsung; hanya lewat dua rantai yang disetujui yayasan.
- Audit kebijakan: `SHARING_POLICY_PROPOSED`, `SHARING_POLICY_APPROVED`, `SHARING_POLICY_REVOKED`.

## 2. Bukti

```
cargo test -p edutren-tenant-tests -j 1 --test sharing_gateway -- --test-threads=1
  → 3 passed (katalog + 404 tanpa izin + isolasi lembaga; dua sisi + masker + log + cabut seketika;
    lembaga→lembaga lewat dua rantai + mode terlarang ditolak)
cargo test -p edutren-core --lib -j 1                       → 95 passed (2 baru: manifest↔read model, mode tersempit)
cargo test -p edutren-tenant-tests -j 1 --test service_accounts -- --test-threads=1 → 3 passed
cargo test -p edutren-tenant-tests -j 1 --test mfa_totp -- --test-threads=1         → 2 passed
cargo test -p edutren-tenant-tests -j 1 --test sso_provider -- --test-threads=1     → 5 passed
cargo test -p edutren-tenant-tests -j 1 --test sso_upstream -- --test-threads=1     → 4 passed
cargo test -p edutren-tenant-tests -j 1 --test domain_bindings -- --test-threads=1  → 5 passed
cargo test -p edutren-tenant-tests -j 1 --test workspace_rules -- --test-threads=1  → 2 passed
cargo fmt --all -- --check                                  → bersih
cargo clippy -p edutren-core -p edutren-server -p edutren-tenant-tests \
  --all-targets -j 1 -- -D warnings                         → bersih
python tools/analysis/db_lint.py                            → OK
python tools/analysis/scope_lint.py                         → OK (121 < baseline 122)
python tools/analysis/check_endpoint_guards.py              → 200/200 tulis ber-guard, 177/177 baca
python tools/analysis/check_plan.py                         → 129 tugas / 46 WP
python tools/analysis/check_module_conformance.py           → 35/35 modul lulus
python docs/system-analysis/specs/validate_manifests.py     → tanpa galat (1 peringatan lama: sha256 pddikti placeholder)
bun run check-types (frontend/, termasuk apps/web)          → 5 paket sukses
```

`cargo build`/`bun run build` sengaja tidak dijalankan pada sesi ini (arahan pengguna "test tanpa
build").

## 3. Batas yang tercatat

- `shortcut: LIMIT 500 tanpa paginasi; tambahkan kursor bila dataset tumbuh besar`.
- Filter baris hanya dihormati pada mode `READ` (dibandingkan sebagai teks per kolom dataset).
- Read model baru tersedia untuk empat dataset prioritas; dataset lain di manifest akan tampil
  `supported: false` sampai read model-nya ditulis.
- Log akses belum punya job retensi (masih milik WP retensi arsip M5).
- UI memakai pilihan mitra otomatis bila yayasan tidak memilih lembaga.
