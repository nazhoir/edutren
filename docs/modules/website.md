# Website — `website`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `website` |
| Nama tampil | Website |
| Tier / kategori | Plugin / Web & Pembelajaran |
| Prefix API | `/api/v1/website` (staf), `/api/v1/public/websites` (publik tanpa token) |
| Crate | `mod-website` (juga melayani `blog`) |
| Rute web | Admin `/modules/website` (target); publik SSR menurut Host: `/` dan `/news/{slug}` (Ada) |
| Menu | Plugin › Web & Pembelajaran › Website |
| Dipakai oleh | `blog` (`cms_blog_categories.website_id`, `cms_blog_posts.website_id`) |
| Peran terkait | `HUMAS` (humas/penerbit konten) |
| Status implementasi | Backend: website (slug unik, tema, domain kustom + status SSL), halaman + SEO, blok halaman, status LIVE/DRAFT, API publik. UI admin generik tersedia (daftar, form, detail). UI publik: SSR menurut Host (`/`, `/news/*`)`. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Situs resmi lembaga/yayasan yang dikelola dari Edutren (halaman profil, PPDB,
berita), dirender SSR untuk SEO dan dapat memakai domain sendiri.

**Termasuk.** Website, halaman, blok konten (hero, teks, galeri, kontak, PPDB), SEO, tema, domain
kustom, status terbit, menu navigasi situs, media.

**Tidak termasuk.** Artikel/berita (`blog`), domain aplikasi ERP (inti `/domain`).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Website | Nama, slug unik global, tema (JSON), domain kustom opsional. | Ada | FR-WEB-01 |
| F-02 | Halaman | Slug unik per website, judul, SEO (JSON), DRAFT/PUBLISHED. | Ada | FR-WEB-01 |
| F-03 | Blok halaman | Tipe blok + konten JSON + urutan. | Sebagian (buat; ubah/urut/hapus Belum) | — |
| F-04 | Status LIVE | Website LIVE hanya bila ada ≥ 1 halaman PUBLISHED. | Ada | FR-WEB-01 |
| F-05 | Domain kustom | Domain unik + status SSL (PENDING/ACTIVE/FAILED). | Sebagian (dicatat; verifikasi DNS/TLS Belum) | T-232 |
| F-06 | Render publik SSR | `GET /public/websites/{slug}` + artikel, halaman publik menurut Host (`/`, `/news/*`). | Ada | NFR SSR SEO |
| F-07 | Editor halaman | Editor blok visual (tambah, susun ulang, ubah, hapus) + pratinjau. | Belum | — |
| F-08 | Menu situs & media | Navigasi situs, pustaka gambar. | Belum | — |
| F-09 | Formulir PPDB/kontak | Blok formulir yang mengirim ke `students` (PPDB) atau kotak masuk. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Website | `cms_websites` | unik `slug` (global) | `status` `DRAFT`/`LIVE`; `ssl_status` `PENDING`/`ACTIVE`/`FAILED` |
| Halaman | `cms_pages` | unik `(website_id, slug)` | `DRAFT`/`PUBLISHED` |
| Blok | `cms_page_blocks` | urut `position` | — |

Relasi: halaman → website; blok → halaman; masuk dari `blog` (kategori & artikel → website).

```mermaid
erDiagram
    cms_websites ||--o{ cms_pages : halaman
    cms_pages ||--o{ cms_page_blocks : blok
    cms_websites ||--o{ cms_blog_posts : artikel
    cms_websites ||--o{ cms_blog_categories : kategori
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/website` | list website + status | `ContentPublish` | Belum |
| H-02 | `/modules/website/{id}` | detail (halaman, domain, tema, status) | `ContentPublish` | Belum |
| H-03 | `/modules/website/pages/{id}` | custom (editor blok + pratinjau + SEO) | `ContentPublish` | Belum |
| H-04 | `/` (halaman publik menurut Host; API `GET /api/v1/public/websites/{slug}`) | publik SSR | publik | Ada |
| H-05 | `/news/{slug}` (berita menurut Host; API `GET /api/v1/public/websites/{slug}/posts/{post_slug}`) | publik SSR (artikel) | publik | Ada |

**H-02:** tab **Halaman** (judul, slug, status, terbit; aksi Terbitkan/Draf, Ubah), **Domain** (domain,
status SSL, panduan DNS), **Tema**, **Status situs** (tombol Tayangkan/Turunkan). **H-03:** panel blok
kiri (jenis blok), kanvas tengah, properti kanan, tab SEO (judul meta, deskripsi, gambar OG).

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Website | `POST /website/websites` | Nama (ya, ≤120), Slug (ya, huruf kecil/angka/-, ≤60), Tema (editor), Domain kustom | `WEB_NAME_INVALID`, `WEB_SLUG_INVALID`, `WEB_SLUG_DUPLICATE` (FR-WEB-01) | Ada (API) |
| FM-02 Status website | `POST /website/websites/{id}/status` | Status (DRAFT/LIVE) | `WEB_NO_PUBLISHED_PAGE`, `WEB_WEBSITE_NOT_FOUND` | Ada (API) |
| FM-03 Domain | `POST /website/websites/{id}/domain` | Domain (ya, ≤160), Status SSL | `WEB_DOMAIN_INVALID`, `WEB_DOMAIN_DUPLICATE` | Ada (API) |
| FM-04 Halaman | `POST /website/websites/{id}/pages` | Slug (ya), Judul (ya, ≤200), SEO (editor) | `WEB_SLUG_INVALID`, `WEB_TITLE_INVALID`, `WEB_PAGE_DUPLICATE` | Ada (API) |
| FM-05 Status halaman | `POST /website/pages/{id}/status` | Status (DRAFT/PUBLISHED) | `WEB_PAGE_NOT_FOUND` | Ada (API) |
| FM-06 Blok | `POST /website/pages/{id}/blocks` | Tipe blok (ya, ≤40), Konten (editor sesuai tipe), Posisi | `WEB_BLOCK_INVALID`, `WEB_PAGE_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Lihat/buat website | `ContentPublish` (lihat: login) | `GET /website/websites`, `POST /website/websites` | Ada (API) |
| A-02 | Tayangkan/turunkan website | `ContentPublish` | `POST /website/websites/{id}/status` | Ada (API) |
| A-03 | Atur, cek DNS, verifikasi, dan hapus domain | `ContentPublish` | `POST /website/websites/{id}/domain`, `GET /website/websites/{id}/dns`, `POST /website/websites/{id}/domain/verify`, `DELETE /website/websites/{id}/domain` | Ada (API) |
| A-04 | Lihat/buat halaman | `ContentPublish` | `GET /website/websites/{id}/pages`, `POST /website/websites/{id}/pages` | Ada (API) |
| A-05 | Terbitkan/draf halaman | `ContentPublish` | `POST /website/pages/{id}/status` | Ada (API) |
| A-06 | Lihat/tambah blok | `ContentPublish` | `GET /website/pages/{id}/blocks`, `POST /website/pages/{id}/blocks` | Ada (API) |
| A-07 | Ubah/urutkan/hapus blok | `ContentPublish` | `PATCH /website/pages/{id}/blocks/{block_id}`, `DELETE /website/pages/{id}/blocks/{block_id}`, `POST /website/pages/{id}/blocks/reorder` | Ada |
| A-08 | Ubah halaman/website | `ContentPublish` | target `PATCH /website/pages/{id}`, `PATCH /website/websites/{id}` | Belum |
| A-09 | Halaman publik website | publik | `GET /public/websites/{slug}` | Ada |
| A-10 | Daftar artikel publik | publik | `GET /public/websites/{slug}/posts` | Ada |
| A-11 | Artikel publik | publik | `GET /public/websites/{slug}/posts/{post_slug}` | Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Templat situs | Buat website lengkap dari templat (Beranda, Profil, PPDB, Kontak). | Belum |
| B-02 | Terbitkan halaman massal | Halaman terpilih → PUBLISHED. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Website | Ada | Ada | publik Ada; admin Belum | status & domain Ada; lain Belum | Belum (turunkan = DRAFT) |
| Halaman | Ada | Ada | Belum | status Ada; isi Belum | Belum (hanya DRAFT) |
| Blok | Ada | Ada | — | Ada | Ada |

## 10. Alur Status

Website `DRAFT ↔ LIVE` (LIVE butuh halaman terbit). Halaman `DRAFT ↔ PUBLISHED` (`published_at`).
SSL `PENDING → ACTIVE | FAILED` (diisi manual; verifikasi otomatis Belum).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Slug website unik global; slug halaman unik per website; format slug. | `WEB_SLUG_DUPLICATE`, `WEB_PAGE_DUPLICATE`, `WEB_SLUG_INVALID` | Ada |
| R-02 | Website LIVE wajib ≥ 1 halaman terbit. | `WEB_NO_PUBLISHED_PAGE` (FR-WEB-01) | Ada |
| R-03 | Domain kustom unik. | `WEB_DOMAIN_DUPLICATE` | Ada |
| R-04 | API publik hanya menampilkan konten terbit. | `WEB_POST_NOT_FOUND` untuk draf | Ada |

## 12. Hak Akses

Tulis: `ContentPublish` (ADMIN, HUMAS, PUBLISHER). Baca admin: login (target `ContentPublish`). Publik:
tanpa token, dengan bypass RLS yang disengaja (`public_scope`).

## 13. Integrasi, Audit, dan Notifikasi

`blog` (artikel), inti `/domain` (pola domain + panduan Cloudflare), `students` (formulir PPDB, target).
Audit gateway. Notifikasi (target): humas — SSL gagal.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI masih generik; halaman khusus di bagian 5 belum dibuat. | Pemakaian lebih banyak langkah. | P1 | T-111 |
| G-02 | Ubah/urut/hapus blok dan halaman belum ada. | Konten tidak dapat diperbaiki. | P1 | — |
| G-03 | Verifikasi DNS/TLS domain kustom belum ada. | Status SSL diisi manual. | P2 | T-232 |
| G-04 | Media, menu situs, formulir belum ada. | Situs minim. | P2 | — |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `website` |
| Nama manifest | Website |
| Tier | Plugin |
| Kategori | Web & Pembelajaran (`WebAndLearning`) |
| Crate | `mod-website` |
| Prefix API | `/api/v1/public`, `/api/v1/website` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | `HUMAS` (Humas) |
| UI web generik `/modules/website` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/web/website/PageBuilderPanel.svelte`, `frontend/apps/web/src/lib/modules/web/website/WebsiteCmsPanel.svelte` |
| Jumlah endpoint / tabel | 19 / 3 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/website/websites` | `list_websites` | staff | ContentPublish | KeysetQuery | halaman `WebsiteRow` | — | — |
| POST | `/website/websites` | `create_website` | staff | ContentPublish | CreateWebsiteRequest | `WebsiteRow` | gateway | — |
| POST | `/website/websites/{id}/status` | `set_website_status` | staff | ContentPublish | StatusRequest | `WebsiteRow` | gateway | — |
| POST | `/website/websites/{id}/domain` | `set_domain` | staff | ContentPublish | DomainRequest | `WebsiteRow` | gateway | — |
| DELETE | `/website/websites/{id}/domain` | `clear_domain` | staff | ContentPublish | path:Uuid | `WebsiteRow` | gateway | — |
| POST | `/website/websites/{id}/domain/verify` | `verify_domain` | staff | ContentPublish | path:Uuid | `VerifyDomainResponse` | gateway | — |
| GET | `/website/websites/{id}/dns` | `get_website_dns` | staff | ContentPublish | path:Uuid | `WebsiteDnsDto` | — | — |
| GET | `/website/websites/{id}/pages` | `list_pages` | staff | ContentPublish | KeysetQuery | halaman `PageRow` | — | — |
| POST | `/website/websites/{id}/pages` | `create_page` | staff | ContentPublish | CreatePageRequest | `PageRow` | gateway | — |
| POST | `/website/pages/{id}/status` | `set_page_status` | staff | ContentPublish | StatusRequest | `PageRow` | gateway | — |
| GET | `/website/pages/{id}/blocks` | `list_blocks` | staff | ContentPublish | KeysetQuery | halaman `BlockRow` | — | — |
| POST | `/website/pages/{id}/blocks` | `create_block` | staff | ContentPublish | CreateBlockRequest | `BlockRow` | gateway | — |
| PATCH | `/website/pages/{id}/blocks/{block_id}` | `update_block` | staff | ContentPublish | UpdateBlockRequest | `BlockRow` | gateway | — |
| DELETE | `/website/pages/{id}/blocks/{block_id}` | `delete_block` | staff | ContentPublish | — | `Value` | gateway | — |
| POST | `/website/pages/{id}/blocks/reorder` | `reorder_blocks` | staff | ContentPublish | ReorderBlocksRequest | daftar `BlockRow` | gateway | — |
| GET | `/public/websites` | `public_website_for_host` | public | publik (tanpa token) | HostQuery | `Value` | — | — |
| GET | `/public/websites/{slug}` | `public_website` | public | publik (tanpa token) | path:String | `Value` | — | — |
| GET | `/public/websites/{slug}/posts` | `public_posts` | public | publik (tanpa token) | path:String | daftar `PublicPost` | — | — |
| GET | `/public/websites/{slug}/posts/{post_slug}` | `public_post` | public | publik (tanpa token) | — | `PublicPostDetail` | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /website/websites`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateWebsiteRequest`** — dipakai `POST /website/websites`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `slug` | `String` | ya | — |
| `theme` | `Option<Value>` | tidak | — |
| `custom_domain` | `Option<String>` | tidak | — |

**`StatusRequest`** — dipakai `POST /website/websites/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

**`DomainRequest`** — dipakai `POST /website/websites/{id}/domain`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `custom_domain` | `String` | ya | — |
| `ssl_status` | `Option<String>` | tidak | — |

**`CreatePageRequest`** — dipakai `POST /website/websites/{id}/pages`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `slug` | `String` | ya | — |
| `title` | `String` | ya | — |
| `seo` | `Option<Value>` | tidak | — |

**`CreateBlockRequest`** — dipakai `POST /website/pages/{id}/blocks`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `block_type` | `String` | ya | — |
| `content` | `Option<Value>` | tidak | — |
| `position` | `Option<i16>` | tidak | — |

**`UpdateBlockRequest`** — dipakai `PATCH /website/pages/{id}/blocks/{block_id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `block_type` | `Option<String>` | tidak | — |
| `content` | `Option<Value>` | tidak | — |
| `position` | `Option<i16>` | tidak | — |

**`ReorderBlocksRequest`** — dipakai `POST /website/pages/{id}/blocks/reorder`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `block_ids` | `Vec<Uuid>` | ya | — |

**`HostQuery`** — dipakai `GET /public/websites`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `host` | `String` | ya | — |

### A.4 DTO response

- **`WebsiteRow`**: `id`, `name`, `slug`, `custom_domain`?, `theme`, `ssl_status`, `status`, `created_at`
- **`VerifyDomainResponse`**: `verified`, `ssl_status`, `message`, `dns`
- **`WebsiteDnsDto`**: `website_id`, `slug`, `custom_domain`?, `ssl_status`, `verify_token`, `target_host`, `preview_path`, `records`
- **`PageRow`**: `id`, `website_id`, `slug`, `title`, `seo`, `status`, `published_at`?, `created_at`
- **`BlockRow`**: `id`, `page_id`, `block_type`, `content`, `position`, `created_at`
- **`PublicPost`**: `slug`, `title`, `excerpt`?, `published_at`?
- **`PublicPostDetail`**: `slug`, `title`, `excerpt`?, `body`, `published_at`?

### A.5 Tabel dan kolom

**`cms_page_blocks`** — migrasi `20261209000120_fase5_website_blog.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `page_id` | `UUID` | ya | — | — | `cms_pages` |
| `block_type` | `VARCHAR(40)` | ya | — | — | — |
| `content` | `JSONB` | ya | '{}' | — | — |
| `position` | `SMALLINT` | ya | 0 | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`cms_pages`** — migrasi `20261209000120_fase5_website_blog.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `website_id` | `UUID` | ya | — | — | `cms_websites` |
| `slug` | `VARCHAR(80)` | ya | — | — | — |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `seo` | `JSONB` | ya | '{}' | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `PUBLISHED` | — |
| `published_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (website_id, slug)`

**`cms_websites`** — migrasi `20261209000120_fase5_website_blog.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `slug` | `VARCHAR(60)` | ya | — | — | — |
| `custom_domain` | `VARCHAR(160)` | tidak | — | — | — |
| `theme` | `JSONB` | ya | '{}' | — | — |
| `ssl_status` | `VARCHAR(20)` | ya | 'PENDING' | `PENDING`, `ACTIVE`, `FAILED` | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `LIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (slug)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `cms_page_blocks.page_id` | `cms_pages` | `website` | tidak |
| `cms_pages.website_id` | `cms_websites` | `website` | tidak |
| `cms_blog_categories.website_id` (modul `blog`) | `cms_websites` | `website` | masuk |
| `cms_blog_posts.website_id` (modul `blog`) | `cms_websites` | `website` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `WEB_BLOCK_INVALID` | FR-WEB-01 | Tipe blok wajib diisi, maksimal 40 karakter. | PATCH /website/pages/{id}/blocks/{block_id}; POST /website/pages/{id}/blocks |
| `WEB_BLOCK_NOT_FOUND` | — | Blok halaman tidak ditemukan pada ruang kerja ini. | DELETE /website/pages/{id}/blocks/{block_id}; PATCH /website/pages/{id}/blocks/{block_id} |
| `WEB_BLOCK_REORDER_INVALID` | — | Daftar urutan blok harus berisi 1 sampai 200 ID blok. | POST /website/pages/{id}/blocks/reorder |
| `WEB_DOMAIN_DUPLICATE` | FR-WEB-01 | Domain sudah dipakai website lain. | POST /website/websites/{id}/domain |
| `WEB_DOMAIN_INVALID` | FR-WEB-01 | Domain tidak valid. Masukkan nama host seperti sekolah.sch.id atau www.sekolah.sch.id. | POST /website/websites/{id}/domain |
| `WEB_DOMAIN_MISSING` | — | Tambahkan domain kustom terlebih dahulu sebelum verifikasi DNS. | POST /website/websites/{id}/domain/verify |
| `WEB_NAME_INVALID` | FR-WEB-01 | Nama website wajib diisi, maksimal 120 karakter. | POST /website/websites |
| `WEB_NO_PUBLISHED_PAGE` | FR-WEB-01 | Terbitkan minimal satu halaman sebelum website LIVE. | POST /website/websites/{id}/status |
| `WEB_PAGE_DUPLICATE` | FR-WEB-01 | Slug halaman sudah dipakai pada website ini. | POST /website/websites/{id}/pages |
| `WEB_PAGE_NOT_FOUND` | — | Halaman tidak ditemukan pada ruang kerja ini. | POST /website/pages/{id}/blocks; POST /website/pages/{id}/blocks/reorder; POST /website/pages/{id}/status |
| `WEB_POST_NOT_FOUND` | — | Artikel tidak ditemukan atau belum terbit. | GET /public/websites/{slug}/posts/{post_slug} |
| `WEB_SLUG_DUPLICATE` | FR-WEB-01 | Slug website sudah dipakai lembaga lain. | POST /website/websites |
| `WEB_SLUG_INVALID` | FR-WEB-01 | Slug hanya huruf kecil, angka, dan tanda hubung (maks 60). | POST /website/websites; POST /website/websites/{id}/pages |
| `WEB_TITLE_INVALID` | FR-WEB-01 | Judul halaman wajib diisi, maksimal 200 karakter. | POST /website/websites/{id}/pages |
| `WEB_WEBSITE_NOT_FOUND` | — | Website tidak ditemukan pada ruang kerja ini. | DELETE /website/websites/{id}/domain; POST /website/websites/{id}/domain; POST /website/websites/{id}/pages; POST /website/websites/{id}/status |

### A.8 Konfigurasi UI web generik

Judul: **Website** — layar `/website/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `situs` | Situs & Domain | `cms_websites` | ya |
| `halaman` | Halaman | `cms_pages` | ya |
| `blok` | Blok | `cms_page_blocks` | tidak (tab anak/tautan) |

<!-- AUTO:END -->
