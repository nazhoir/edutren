# Federasi Lintas Instance — `federation`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-16).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `federation` |
| Nama tampil | Federasi Lintas Instance |
| Tier / kategori | Plugin / Tata Kelola |
| Prefix API | `/api/v1/federation` (staf); peer masuk di `/api/v1/public/federation/{dataset}` |
| Crate | `mod-federation` |
| Rute web | `/modules/federation` (peer, hibah, log akses) |
| Menu | Plugin › Tata Kelola › Federasi |
| Dipakai oleh | `sharing` (dataset dan aturan mode/masker dipakai bersama) |
| Status implementasi | Backend: registrasi peer, rotasi/pencabutan kunci, hibah dataset per ruang kerja, baca lintas instance dengan verifikasi kunci + log akses, dan tarik data dari peer. UI web: generik (tiga layar, baca/tulis `MANAGE`, log akses hanya baca). |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Dua instance Edutren (mis. yayasan dan lembaga mitra) bertukar dataset berbagi tanpa
menyatukan database: pemilik data tetap memegang kebijakan, peer hanya membaca apa yang dihibahkan.

**Termasuk.** Registry peer (alamat + hash kunci), rotasi dan pencabutan kunci, hibah dataset per
ruang kerja dengan mode dan masker, baca lintas instance, log setiap akses, tarik data dari sisi peer.

**Tidak termasuk.** Sinkronisasi dua arah atau replika tabel, pertukaran identitas pengguna lintas
instance (rekonsiliasi sudah ada di `org_reconcile`), antrean pesan/outbox federasi, penandatanganan
paket antar instance.

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Registry peer | Daftarkan instance peer: nama, alamat dasar (`http://`/`https://`), kunci. Hanya hash SHA-256 kunci yang disimpan. | Ada | K-38 |
| F-02 | Rotasi kunci | Ganti kunci peer; kunci lama langsung tidak berlaku. | Ada | — |
| F-03 | Pencabutan peer | Peer `REVOKED` ditolak pada permintaan berikutnya. | Ada | BR-ORG-03 |
| F-04 | Hibah dataset | Pemilik (lembaga/yayasan dari token) memberi satu peer akses ke satu dataset berbagi dengan mode `AGGREGATE`/`READ` dan daftar kolom termasker. | Ada | K-37 |
| F-05 | Pencabutan hibah | Hibah `REVOKED` berlaku seketika karena kebijakan selalu dibaca dari sisi pemilik. | Ada | — |
| F-06 | Baca lintas instance | Peer memanggil `POST /public/federation/{dataset}` dengan header peer + kunci; jawaban berisi baris yang sudah dimasker. | Ada | — |
| F-07 | Log akses | Setiap baca peer menulis `fed_access_log` (dataset, mode, jumlah baris, kolom termasker) dan memperbarui `last_seen_at` peer. | Ada | — |
| F-08 | Tarik dari peer | Instance pemakai menarik dataset dari peer (`POST /federation/pull`) memakai identitas keluar dari env. | Ada | — |
| F-09 | Halaman log akses web | Daftar akses per dataset dan peer. | Ada (layar generik, hanya baca) | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci | Siklus |
|---|---|---|---|
| Instance peer | `fed_peers` | PK `id`, unik `base_url` | `status` `ACTIVE` → `REVOKED`; `secret_hash` diganti lewat rotasi |
| Hibah dataset | `fed_dataset_grants` | PK `id`, unik (`peer_id`, `dataset_id`, `owner_scope_type`, `owner_scope_id`) | `ACTIVE` → `REVOKED` (+ `revoked_by`, `revoked_at`) |
| Log akses | `fed_access_log` | PK `id` | Hanya tambah; tidak diubah/dihapus lewat aplikasi |

`fed_peers` tidak berkolom tenant (satu instance punya satu registry peer). `fed_dataset_grants` dan
`fed_access_log` menyimpan `owner_scope_type`/`owner_scope_id` sebagai pemilik data dan ber-RLS `FORCE`
dengan `edutren_scope_allowed(owner_scope_type, owner_scope_id)`.

```mermaid
erDiagram
    fed_peers ||--o{ fed_dataset_grants : hibah
    fed_peers ||--o{ fed_access_log : akses
    fed_dataset_grants ||--o{ fed_access_log : grant_id
    core_users ||--o{ fed_peers : created_by
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/federation/peer` | list | `MANAGE` | Ada (hanya baca; daftar/rotasi/cabut lewat API) |
| H-02 | `/modules/federation/hibah` | list | `MANAGE` | Ada (hanya baca; hibah lewat API) |
| H-03 | `/modules/federation/log` | list | `MANAGE` | Ada |

**H-01:** kolom Nama, Alamat, Status, Terakhir terlihat, Dibuat; cari nama/alamat; filter status.
Registrasi, rotasi, dan pencabutan peer belum punya formulir di UI generik karena kunci hanya boleh
dikirim sekali (bukan kolom tabel).

**H-02:** kolom Dataset, Pemilik (jenis + id), Mode, Kolom termasker, Status, Dibuat; filter status,
dataset, mode.

**H-03:** kolom Waktu, Dataset, Peer, Mode, Jumlah baris; filter dataset dan mode; urut terbaru.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Daftar peer | `POST /federation/peers` | Nama (`name`; ya), Alamat dasar (`base_url`; ya), Kunci (`secret`; ya) | `FEDERATION_URL_INVALID`, `FEDERATION_PEER_EXISTS` | Ada (API) |
| FM-02 Rotasi kunci | `POST /federation/peers/{id}/rotate` | Kunci baru (`secret`; ya) | `FEDERATION_KEY_REQUIRED`, `FEDERATION_PEER_NOT_FOUND` | Ada (API) |
| FM-03 Hibah dataset | `POST /federation/grants` | Peer (`peer_id`; ya), Dataset (`dataset_id`; ya), Mode (`mode`; ya), Kolom termasker (`mask_columns`; tidak) | `FEDERATION_DATASET_UNKNOWN`, `FEDERATION_MODE_INVALID` | Ada (API) |
| FM-04 Tarik data | `POST /federation/pull` | Peer (`peer_id`; ya), Dataset (`dataset_id`; ya), Mode (`mode`; tidak), Kolom termasker (`mask_columns`; tidak) | `FEDERATION_PEER_NOT_FOUND`, `FEDERATION_PEER_REVOKED`, `FEDERATION_NOT_CONFIGURED`, `FEDERATION_NOT_GRANTED` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Konfirmasi | Endpoint | Status |
|---|---|---|---|---|---|
| A-01 | Lihat peer | `MANAGE` | — | `GET /federation/peers` | Ada |
| A-02 | Daftarkan peer | `MANAGE` | ya: "Kunci hanya ditampilkan sekali." | `POST /federation/peers` | Ada (API) |
| A-03 | Rotasi kunci | `MANAGE` | ya | `POST /federation/peers/{id}/rotate` | Ada (API) |
| A-04 | Cabut peer | `MANAGE` | ya: "Peer langsung tidak dapat membaca data." | `POST /federation/peers/{id}/revoke` | Ada (API) |
| A-05 | Lihat hibah | `MANAGE` | — | `GET /federation/grants` | Ada |
| A-06 | Beri/ubah hibah | `MANAGE` | ya bila menaikkan mode | `POST /federation/grants` | Ada (API) |
| A-07 | Cabut hibah | `MANAGE` | ya | `POST /federation/grants/{id}/revoke` | Ada (API) |
| A-08 | Tarik dataset | `MANAGE` | — | `POST /federation/pull` | Ada (API) |
| A-09 | Baca sebagai peer | kunci peer | — | `POST /public/federation/{dataset}` | Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Cabut semua hibah satu peer | Sekali klik, semua hibah `ACTIVE` peer itu → `REVOKED`. | Belum |
| B-02 | Tarik banyak dataset | Beberapa dataset dari satu peer dalam satu permintaan. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Peer | Ada `POST /federation/peers` | Ada `GET /federation/peers` | — (baris daftar sudah lengkap) | rotasi kunci `POST /federation/peers/{id}/rotate` | **Tidak boleh**; cabut `POST /federation/peers/{id}/revoke` |
| Hibah dataset | Ada `POST /federation/grants` (naik-turun versi) | Ada `GET /federation/grants` | — | `POST /federation/grants` (upsert) | **Tidak boleh**; cabut `POST /federation/grants/{id}/revoke` |
| Log akses | otomatis `POST /public/federation/{dataset}` | `fed_access_log` lewat UI | — | **Tidak boleh** | **Tidak boleh** |

## 10. Alur Status

Peer: `ACTIVE` → `REVOKED` (final; daftarkan ulang bila perlu). Hibah: `ACTIVE` → `REVOKED`;
hibah yang dicabut dapat diaktifkan lagi lewat upsert yang sama (status kembali `ACTIVE`, `revoked_at`
dibersihkan). Log akses tidak berstatus.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Alamat peer wajib diawali `http://` atau `https://` dan unik. | `FEDERATION_URL_INVALID`, `FEDERATION_PEER_EXISTS` (BR-ORG-03) | Ada |
| R-02 | Kunci peer hanya disimpan sebagai hash SHA-256. | `secret_hash` | Ada |
| R-03 | Kunci salah atau peer dicabut → `401`, bukan `404` (tidak membocorkan keberadaan peer). | `FEDERATION_UNAUTHORIZED` | Ada |
| R-04 | Pemilik hibah selalu ruang kerja token, bukan nilai badan permintaan. | `active_module_scope()` | Ada |
| R-05 | Dataset dan mode hibah harus dikenal katalog berbagi. | `FEDERATION_DATASET_UNKNOWN`, `FEDERATION_MODE_INVALID` | Ada |
| R-06 | Permintaan mode lebih lebar dari hibah ditolak `404`. | peringkat mode `AGGREGATE` < `READ` | Ada |
| R-07 | Masker yang diminta peer disaring ke `dataset.maskable` milik pemilik. | `read_owner_rows` | Ada |
| R-08 | Pencabutan berlaku pada permintaan berikutnya (tanpa sinkronisasi). | grant dibaca setiap permintaan | Ada |
| R-09 | Identitas dan kunci keluar instance hanya dari env (`EDUTREN_FEDERATION_PEER_ID`, `EDUTREN_FEDERATION_KEY`). | `FEDERATION_NOT_CONFIGURED` | Ada |

## 12. Hak Akses

Semua endpoint staf (`/federation/...`) memakai `Permission::Manage`. Endpoint peer
(`POST /public/federation/{dataset}`) tanpa token: diautentikasi header `x-federation-peer` +
`x-federation-key`, lalu membaca lewat transaksi sistem dengan predikat pemilik dari hibah. Log akses
hanya ditulis aplikasi; tidak ada peran yang dapat menulisnya.

## 13. Integrasi, Audit, dan Notifikasi

`sharing` (katalog dataset, mode, dan masker). Audit domain `FED_PEER_REGISTERED`,
`FED_PEER_KEY_ROTATED`, `FED_PEER_REVOKED`, `FED_GRANT_UPSERT`, `FED_GRANT_REVOKED`, `FEDERATION_PULL`
+ audit gateway untuk endpoint tulis. Notifikasi (target): pemilik data diberi tahu saat peer gagal
autentikasi berulang.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Formulir daftar peer/rotasi kunci/hibah belum ada di UI generik. | Admin memakai API langsung. | P2 | — |
| G-02 | Tarik data mengembalikan baris ke pemanggil tetapi belum menyimpannya ke tabel lokal. | Peer harus mengolah hasilnya sendiri. | P2 | — |
| G-03 | Uji peer sungguhan lintas host (dua instance) belum ada; uji memakai stub HTTP lokal. | Perbedaan konfigurasi jaringan/TLS baru terlihat saat dipasang. | P2 | T-290 bagian B |
| G-04 | Tidak ada pembatasan laju per peer. | Peer yang salah kunci dapat membebani instance. | P3 | — |
| G-05 | Operasi massal (cabut semua hibah, tarik banyak dataset) belum ada. | Klik berulang. | P3 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `federation` |
| Nama manifest | Federasi Lintas Instance |
| Tier | Plugin |
| Kategori | Tata Kelola (`Governance`) |
| Crate | `mod-federation` |
| Prefix API | `/api/v1/federation`, `/api/v1/public` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/federation` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 9 / 3 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/federation/peers` | `list_peers` | staff | Manage | — | daftar `PeerRow` | — | — |
| POST | `/federation/peers` | `register_peer` | staff | Manage | RegisterPeerRequest | `PeerRow` | domain + gateway | — |
| POST | `/federation/peers/{id}/revoke` | `revoke_peer` | staff | Manage | path:Uuid | `Value` | domain + gateway | — |
| POST | `/federation/peers/{id}/rotate` | `rotate_peer_key` | staff | Manage | RotateKeyRequest | `Value` | domain + gateway | — |
| GET | `/federation/grants` | `list_grants` | staff | Manage | — | daftar `GrantRow` | — | — |
| POST | `/federation/grants` | `upsert_grant` | staff | Manage | GrantRequest | `GrantRow` | domain + gateway | — |
| POST | `/federation/grants/{id}/revoke` | `revoke_grant` | staff | Manage | path:Uuid | `Value` | domain + gateway | — |
| POST | `/federation/pull` | `pull` | staff | Manage | PullRequest | `RemoteDataset` | domain + gateway | — |
| POST | `/public/federation/{dataset}` | `read_for_peer` | public | publik (tanpa token) | path:String | `RemoteDataset` | — | — |

### A.3 DTO request

**`RegisterPeerRequest`** — dipakai `POST /federation/peers`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `base_url` | `String` | ya | — |
| `secret` | `String` | ya | Kunci yang nanti dipakai peer untuk memanggil instance ini; hanya hash-nya disimpan. |

**`RotateKeyRequest`** — dipakai `POST /federation/peers/{id}/rotate`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `secret` | `String` | ya | — |

**`GrantRequest`** — dipakai `POST /federation/grants`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `peer_id` | `Uuid` | ya | — |
| `dataset_id` | `String` | ya | — |
| `mode` | `String` | ya | — |
| `mask_columns` | `Vec<String>` | tidak | — |

**`PullRequest`** — dipakai `POST /federation/pull`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `peer_id` | `Uuid` | ya | — |
| `dataset_id` | `String` | ya | — |
| `mode` | `Option<String>` | tidak | — |
| `mask_columns` | `Vec<String>` | tidak | — |

### A.4 DTO response

- **`PeerRow`**: `id`, `name`, `base_url`, `status`, `last_seen_at`?, `created_at`
- **`GrantRow`**: `id`, `peer_id`, `dataset_id`, `owner_scope_type`, `owner_scope_id`, `mode`, `mask_columns`, `status`, `created_at`
- **`RemoteDataset`**: `dataset`, `mode`, `masked_columns`, `rows`

### A.5 Tabel dan kolom

**`fed_access_log`** — migrasi `20261210000070_federation.sql`; RLS: ya; Log baca lintas instance. Ditulis hanya lewat transaksi sistem (bypass RLS), sehingga kebijakan di bawah menutup jalur baca biasa: log tidak dapat diubah atau dihapus oleh tenant.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `peer_id` | `UUID` | ya | — | — | `fed_peers` |
| `grant_id` | `UUID` | ya | — | — | `fed_dataset_grants` |
| `dataset_id` | `VARCHAR(80)` | ya | — | — | — |
| `owner_scope_type` | `VARCHAR(20)` | ya | — | — | — |
| `owner_scope_id` | `UUID` | ya | — | — | — |
| `mode` | `VARCHAR(20)` | ya | — | — | — |
| `row_count` | `INTEGER` | ya | — | — | — |
| `masked_columns` | `TEXT[]` | ya | '{}' | — | — |
| `ip_address` | `INET` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`fed_dataset_grants`** — migrasi `20261210000070_federation.sql`; RLS: ya; Izin dataset yang diberikan pemilik data kepada satu peer. Pencabutan berlaku seketika (`revoked_at`), bukan menunggu sinkronisasi.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `peer_id` | `UUID` | ya | — | — | `fed_peers` |
| `dataset_id` | `VARCHAR(80)` | ya | — | — | — |
| `owner_scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `owner_scope_id` | `UUID` | ya | — | — | — |
| `mode` | `VARCHAR(20)` | ya | — | `AGGREGATE`, `READ` | — |
| `mask_columns` | `TEXT[]` | ya | '{}' | — | — |
| `status` | `VARCHAR(20)` | ya | 'ACTIVE' | `ACTIVE`, `REVOKED` | — |
| `created_by` | `UUID` | tidak | — | — | `core_users` |
| `revoked_by` | `UUID` | tidak | — | — | `core_users` |
| `revoked_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (peer_id, dataset_id, owner_scope_type, owner_scope_id)`

**`fed_peers`** — migrasi `20261210000070_federation.sql`; RLS: tidak

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `base_url` | `VARCHAR(300)` | ya | — | — | — |
| `secret_hash` | `VARCHAR(64)` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'ACTIVE' | `ACTIVE`, `REVOKED` | — |
| `created_by` | `UUID` | tidak | — | — | `core_users` |
| `last_seen_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (base_url)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `fed_access_log.peer_id` | `fed_peers` | `federation` | tidak |
| `fed_access_log.grant_id` | `fed_dataset_grants` | `federation` | tidak |
| `fed_dataset_grants.peer_id` | `fed_peers` | `federation` | tidak |
| `fed_dataset_grants.created_by` | `core_users` | `core` | tidak |
| `fed_dataset_grants.revoked_by` | `core_users` | `core` | tidak |
| `fed_peers.created_by` | `core_users` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `FEDERATION_DATASET_UNKNOWN` | — | Dataset itu tidak dikenal gateway berbagi. | POST /federation/grants; POST /public/federation/{dataset} |
| `FEDERATION_GRANT_NOT_FOUND` | — | Hibah tidak ditemukan atau sudah dicabut. | POST /federation/grants/{id}/revoke |
| `FEDERATION_MODE_INVALID` | — | Mode hibah tidak dilayani dataset tersebut. | POST /federation/grants; POST /public/federation/{dataset} |
| `FEDERATION_NOT_CONFIGURED` | — | Kunci keluar federasi belum diatur pada instance ini. | POST /federation/pull |
| `FEDERATION_NOT_GRANTED` | — | Peer tidak memberi hibah untuk dataset itu. | POST /federation/pull; POST /public/federation/{dataset} |
| `FEDERATION_PEER_EXISTS` | BR-ORG-03 | Instance dengan alamat itu sudah terdaftar sebagai peer. | POST /federation/peers |
| `FEDERATION_PEER_NOT_FOUND` | — | Peer tidak ditemukan atau sudah dicabut. | POST /federation/peers/{id}/revoke; POST /federation/peers/{id}/rotate; POST /federation/pull |
| `FEDERATION_PEER_REVOKED` | BR-ORG-03 | Peer sudah dicabut; daftarkan ulang sebelum mengambil data. | POST /federation/pull |
| `FEDERATION_UNAUTHORIZED` | — | Peer tidak dikenal atau kuncinya tidak berlaku. | POST /public/federation/{dataset} |
| `FEDERATION_URL_INVALID` | — | Alamat instance peer harus diawali http:// atau https://. | POST /federation/peers |

### A.8 Konfigurasi UI web generik

Judul: **Federasi Lintas Instance** — layar `/federation/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `peer` | Instance peer | `fed_peers` | ya |
| `hibah` | Hibah dataset | `fed_dataset_grants` | ya |
| `log` | Log akses peer | `fed_access_log` | ya |

<!-- AUTO:END -->
