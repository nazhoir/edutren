# WP-7.3 — Federasi lintas instance (T-253)

- Tanggal: 2026-12-16
- Milestone: M7
- Task: T-253
- Status: **DONE** — modul `federation` berjalan dan teruji; batasan dicatat di §7.

## 1. Bentuk keputusan

Dua instance Edutren bertukar dataset berbagi tanpa menyatukan database. Pemilik data tetap memegang
kebijakan: tidak ada replika, tidak ada sinkronisasi dua arah, dan pencabutan berlaku pada permintaan
berikutnya karena kebijakan selalu dibaca dari sisi pemilik.

| Peran instance | Tabel/handler | Arti |
|---|---|---|
| Pemilik data | `fed_peers`, `fed_dataset_grants`, `fed_access_log`, `POST /public/federation/{dataset}` | mendaftarkan peer, memberi hibah, melayani baca, mencatat akses |
| Pemakai data | `fed_peers`, `POST /federation/pull` | menyimpan alamat+kunci peer, menarik dataset yang dihibahkan peer itu |

Alternatif yang ditolak: (a) mengimpor tabel peer secara utuh — melanggar kepemilikan data
(BR-ORG-05) dan memaksa sinkronisasi; (b) berbagi JWT pengguna lintas instance — menuntut kepercayaan
penyedia identitas dan membuat audit ambigu; (c) mTLS antar instance — rantai sertifikat dan
distribusi kunci tidak ada di jangkauan WP ini.

## 2. Skema

Migrasi `20261210000070_federation.sql`:

| Tabel | Kolom kunci | RLS |
|---|---|---|
| `fed_peers` | `base_url` unik, `secret_hash` (SHA-256 hex), `status` `ACTIVE`/`REVOKED`, `last_seen_at` | tanpa kolom tenant (registry satu instance) |
| `fed_dataset_grants` | unik (`peer_id`, `dataset_id`, `owner_scope_type`, `owner_scope_id`), `mode` `AGGREGATE`/`READ`, `mask_columns`, `status`, `revoked_by`/`revoked_at` | `ENABLE`+`FORCE` + policy `edutren_scope_allowed(owner_scope_type, owner_scope_id)` |
| `fed_access_log` | `grant_id`, `dataset_id`, `mode`, `row_count`, `masked_columns`, `ip_address` | `ENABLE`+`FORCE`; hanya ditulis lewat transaksi sistem, sehingga tidak dapat diubah/dihapus lewat jalur biasa |

Kolom pemilik dinamai `owner_scope_*` (bukan `scope_*`) karena baris hibah/log tidak dimiliki baris
itu sendiri melainkan oleh ruang kerja yang memberi hibah; predikat policy memakai fungsi yang sama
dengan modul lain sehingga isolasi tenant tetap berlaku.

## 3. Autentikasi peer

- Masuk: header `x-federation-peer` (UUID) + `x-federation-key` (kunci mentah). Server menghitung
  SHA-256 dan membandingkannya dengan `fed_peers.secret_hash` milik peer `ACTIVE`.
- Kunci salah, peer tidak ada, atau peer `REVOKED` → `401 FEDERATION_UNAUTHORIZED` (bukan `404`),
  supaya keberadaan peer tidak bocor.
- Rotasi (`POST /federation/peers/{id}/rotate`) langsung mematikan kunci lama; pencabutan
  (`POST /federation/peers/{id}/revoke`) mematikan seluruh akses peer.
- Keluar: identitas dan kunci instance ini diambil dari env `EDUTREN_FEDERATION_PEER_ID` dan
  `EDUTREN_FEDERATION_KEY`. Tidak ada kunci keluar yang disimpan di database; bila env kosong,
  `POST /federation/pull` menjawab `400 FEDERATION_NOT_CONFIGURED`.

## 4. Endpoint

| Method | Path | Guard | Audit |
|---|---|---|---|
| GET | `/api/v1/federation/peers` | `Manage` | — |
| POST | `/api/v1/federation/peers` | `Manage` | `FED_PEER_REGISTERED` |
| POST | `/api/v1/federation/peers/{id}/revoke` | `Manage` | `FED_PEER_REVOKED` |
| POST | `/api/v1/federation/peers/{id}/rotate` | `Manage` | `FED_PEER_KEY_ROTATED` |
| GET | `/api/v1/federation/grants` | `Manage` | — |
| POST | `/api/v1/federation/grants` | `Manage` | `FED_GRANT_UPSERT` |
| POST | `/api/v1/federation/grants/{id}/revoke` | `Manage` | `FED_GRANT_REVOKED` |
| POST | `/api/v1/federation/pull` | `Manage` | `FEDERATION_PULL` |
| POST | `/api/v1/public/federation/{dataset}` | kunci peer | `fed_access_log` (bukan audit) |

Rute peer dipasang di router publik karena `module_guard` menuntut JWT pengguna. Handler-nya memakai
`begin_system_tx` lalu menerapkan predikat pemilik dari hibah secara eksplisit — bukan scope dari
klaim, karena tidak ada pengguna pada permintaan itu.

## 5. Aturan baca

- Dataset harus ada di katalog `sharing` (`dataset_modes`); mode yang diminta harus dilayani dataset
  itu, selain itu `400 FEDERATION_MODE_INVALID`.
- Peringkat mode `AGGREGATE` (1) < `READ` (2). Permintaan tanpa `mode` memakai mode hibah; permintaan
  dengan mode lebih lebar dari hibah → `404 FEDERATION_NOT_GRANTED` (tidak membocorkan hibah lain).
- Kolom termasker bawaan adalah `mask_columns` hibah; bila peer mengirim daftarnya sendiri, daftar itu
  yang dipakai — tetapi selalu disaring ke `dataset.maskable` oleh `read_owner_rows`, sehingga peer
  tidak dapat memaksa kolom sensitif tampil.
- Pembacaan memakai `edutren_core::sharing::read_owner_rows` (fungsi yang sama dengan Sharing Gateway),
  jadi bentuk agregasi dan masker identik dengan `WP-7.1`.
- `row_filter` tidak diterima dari peer: nilainya adalah nama kolom yang disusun menjadi SQL, dan
  menerimanya dari luar instance berarti membuka jalur injeksi.
- Setiap baca menulis `fed_access_log` (dataset, mode, jumlah baris, kolom termasker) dan memperbarui
  `last_seen_at`.

## 6. Pemasangan

- `ModuleCode::Federation` di `edutren-shared/src/modules.rs` (36 kode modul) + entri manifest.
- `module_routes.rs`: layanan `mod-federation`, rute bergerbang `/federation`, dan rute publik
  `/public/federation` — sehingga mode sidecar memakai peta yang sama dengan embedded.
- `module-host` memasang router modul dan router publiknya; `edutren-server` me-*nest* `/federation`
  di router staf dan me-*merge* `public_router()` ke `/public`.
- `tools/analysis`: `fed_` → modul `federation` (`fkscan.py`), rute publik dikenal `inventory.py` dan
  `module_facts.py`, manifest + OpenAPI + `endpoint_guards.json` dibangkitkan ulang.
- UI web generik `/modules/federation` dengan tiga layar (peer, hibah, log akses); daftar peer dan
  hibah hanya-baca karena kunci peer bukan kolom tabel dan registrasi butuh formulir khusus.

## 7. Batasan yang diterima

| Batas | Alasan | Kapan diperbaiki |
|---|---|---|
| Uji peer sungguhan dua host belum ada | lingkungan dev satu mesin; uji memakai server stub HTTP lokal | bersama T-290 bagian B (Linux) |
| `pull` mengembalikan baris, belum menyimpannya ke tabel lokal | belum ada tabel pendaratan per dataset | saat ada pemakai nyata |
| Tidak ada pembatasan laju per peer | belum ada data beban | saat ada peer luar |
| Formulir daftar peer/rotasi/hibah belum ada di UI | kunci hanya boleh dikirim sekali, bukan kolom tabel | WP-8.x (sistem desain) |

## 8. Uji dan gerbang

| Perintah | Hasil |
|---|---|
| `cargo test -p edutren-tenant-tests --test federation -- --test-threads=1` | 3 lulus |
| `cargo test -p edutren-tenant-tests --test module_registry --test sharing_gateway --test org_reconcile --test domain_bindings --test workspace_rules` | 4+3+3+5+2 lulus |
| `cargo test -p edutren-shared -p edutren-core --lib` | 42 + 95 lulus |
| `cargo clippy -p edutren-core -p edutren-server -p edutren-shared -p edutren-module-host -p mod-federation -p edutren-tenant-tests --all-targets -- -D warnings` | bersih |
| `cargo fmt --all -- --check` | bersih |
| `python tools/analysis/db_lint.py` | OK |
| `python tools/analysis/scope_lint.py` | OK (121 temuan, baseline 122) |
| `python tools/analysis/check_endpoint_guards.py` | 207 tulis / 179 baca, semua ber-guard |
| `python tools/analysis/check_plan.py` | OK (129 tugas, 46 WP) |
| `python tools/analysis/check_module_conformance.py` | 36/36 lulus |
| `python docs/system-analysis/specs/validate_manifests.py` | OK |
| `python tools/analysis/gen_module_specs.py --check` | 36/36 modul, 0 masalah |
| `bun run check-types` | 0 error |

Uji `federation.rs` membuktikan: peer terdaftar membaca dataset yang dihibahkan (hanya baris lembaga
pemilik, kolom nama termasker), kunci salah → `401`, log akses tercatat dengan jumlah baris, hibah
`AGGREGATE` menolak permintaan `READ`, dataset tanpa hibah → `404`, pencabutan peer menolak kunci yang
sama, dan `pull` memakai kunci keluar untuk menarik data dari stub peer + audit `FEDERATION_PULL`.

Tanpa build biner server/Docker sesuai arahan pengguna; bukti perilaku berasal dari uji di atas.
