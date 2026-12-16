# WP-3.4 — Manajer Siklus Hidup Modul dan Grup Modul

- **Tanggal**: 2026-12-15
- **Milestone**: M3
- **Tugas**: T-213, T-216
- **Keputusan terkait**: D-03 (wewenang pemasangan), K-28 (matriks kecocokan), K-29 (grup = data, operasi = catatan)

## Tujuan

Setiap perubahan status modul menjadi **operasi tercatat** yang dapat dipratinjau dan diulang,
dan **grup modul** (paket/kelompok menu) dapat dipasang atau dicopot sebagai satu kesatuan.

## Yang dikerjakan

### T-213 — Manajer siklus hidup dengan pratinjau dan log operasi

- Migrasi `20261210000050_module_lifecycle_groups.sql`:
  - `core_module_operations` (lingkup, modul/grup, `action`, `status` `RUNNING|SUCCEEDED|FAILED`,
    `steps` JSONB berisi status per modul, `skipped`, `error`, pelaku, waktu mulai/selesai), RLS + `FORCE`.
  - `core_module_groups` (+ `kind` `BUNDLE|SUITE`, kategori, urutan), `core_module_group_members`
    (wajib/opsional, urutan), `core_workspace_groups` (grup terpasang per ruang kerja), RLS + `FORCE`.
  - Seed empat paket (formal, pesantren, non_formal, higher_ed) — data yang sama dengan saran
    T-282 agar tidak ada dua sumber.
- `postren-core/src/lifecycle/mod.rs` (baru):
  - `POST /api/v1/apps/operations/preview` — **dry-run**: urutan langkah, modul saran,
    kapabilitas opsional tanpa penyedia, modul yang terblokir beserta alasannya, kapabilitas
    yang disediakan, dan skema data yang tersentuh. Tidak menulis apa pun (diuji).
  - `GET /api/v1/apps/operations` — riwayat 50 operasi terakhir ruang kerja aktif.
  - `registry.plan_install` (rencana tanpa menulis, prasyarat dan target digabung dalam satu
    rencana) dan `install_many` (semua langkah dalam **satu transaksi**; gagal satu langkah =
    tidak ada baris tertulis → kompensasi otomatis).
  - Kunci operasi per ruang kerja: `pg_try_advisory_lock(hashtext('postren:module_ops:<scope>'))`;
    operasi kedua di ruang kerja yang sama ditolak `MODULE_OPERATION_IN_PROGRESS` (409).
  - Setiap operasi menulis baris `core_module_operations` **dan** audit domain
    (`MODULE_GROUP_INSTALLED`/`MODULE_GROUP_DISABLED`) dengan pelaku dan IP dari token.
  - Idempoten/dapat dilanjutkan: baris yang sudah `ACTIVE` tidak ditulis ulang
    (`ON CONFLICT … DO UPDATE`), sehingga mengulang operasi yang gagal melanjutkan sisa langkah.
- Akses: semua rute wajib izin `Manage` (ADMIN) dan memakai konteks ruang kerja dari token.

### T-216 — Grup modul

- `GET /api/v1/apps/groups` — daftar grup beserta anggota (wajib/opsional) dan status pemasangan.
- `POST /api/v1/apps/groups/{code}/install` — memasang seluruh anggota **wajib** dalam satu
  transaksi (all-or-nothing), lalu menandai grup terpasang.
- `POST /api/v1/apps/groups/{code}/disable` — mencopot anggota; anggota yang masih dibutuhkan
  modul aktif lain dilewati dan dilaporkan di `skipped` (tidak menggagalkan seluruh operasi),
  grup ditandai lepas.
- `registry.plan_disable`/`disable_many` memisahkan perencanaan dari eksekusi agar pratinjau dan
  eksekusi memakai aturan yang sama.
- UI Apps Manager: kartu "Grup modul" (label, jenis, jumlah anggota belum terpasang, tombol
  Pratinjau/Pasang/Copot), dialog pratinjau (langkah, saran, kapabilitas, skema data, blokir),
  dan daftar "Riwayat operasi modul".

## Gate (tanpa build)

| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --workspace --all-targets -j 1 -- -D warnings` | 0 |
| `cargo test --workspace --lib -j 1` | ok (postren-core 52 — 3 baru; postren-shared 42) |
| `cargo test -p postren-tenant-tests --test lifecycle` | 2/2 (pasang grup atomik + lewati dependen, seed grup ⊇ paket T-282) |
| `bun run check-types` | 5 paket ok, 0 error |
| `inventory.py` + `check_endpoint_guards.py` | 200/200 tulis ber-guard+audit, 177/177 baca ber-guard |
| `db_lint.py` | OK (3 tabel baru ber-RLS + FORCE) |
| `scope_lint.py` | sesuai baseline |
| `check_plan.py` | 129/129 tugas, 46 WP |

## Catatan dan batasan

- Pratinjau menampilkan langkah, saran, kapabilitas, dan skema data. **Domain dan menu**
  per modul baru tersedia setelah katalog menu (T-245) dan pengikatan domain (T-230);
  pratinjau memakai kemampuan manifest yang ada, bukan tebakan.
- Kunci operasi memakai advisory lock sesi database; bila proses mati, koneksi putus dan kunci
  lepas otomatis (tidak ada baris `RUNNING` menggantung yang memblokir selamanya — baris
  `RUNNING` menjadi jejak operasi yang tidak selesai).
- Grup `kind` `SUITE` (kelompok runtime satu menu, domain bersama) baru dimodelkan sebagai data;
  perilaku runtime-nya menyusul di T-230.
- Endpoint `/apps/*` berada di inti, di luar pemindaian `check_endpoint_guards.py`; auditnya
  ditulis eksplisit di handler (`AuditRecorder::record`) karena inti tidak melewati
  `module_guard`. Ini pola yang sama dengan `/institutions/{id}/capabilities`.
- Paket T-282 (`POST /apps/bundle/install`) tetap "sebisanya" (melewati modul yang gagal);
  grup T-216 yang atomik. Perbedaannya disengaja: paket = saran, grup = operasi.
