# Blog / Berita — `blog`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `blog` |
| Nama tampil | Berita & Artikel |
| Tier / kategori | Plugin / Web & Pembelajaran |
| Prefix API | `/api/v1/blog` (publik lewat `/api/v1/public/websites/{slug}/posts`, milik `website`) |
| Crate | `mod-website` (`blog_router`) |
| Rute web | Admin `/modules/blog` (target); publik `/situs/{slug}/{post}` (Ada, lewat `website`) |
| Menu | Plugin › Web & Pembelajaran › Berita |
| Prasyarat (informasi) | `website` |
| Status implementasi | Backend: kategori, artikel (DRAFT/PUBLISHED/ARCHIVED), filter per website/status. UI admin generik tersedia (daftar, form, detail). |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menerbitkan berita, pengumuman, dan artikel pada website lembaga dengan kategori dan
status terbit.

**Termasuk.** Kategori, artikel (ringkasan, isi, gambar sampul), jadwal terbit, arsip, SEO artikel.

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Kategori | Nama + slug unik per website. | Ada | FR-WEB-02 |
| F-02 | Artikel | Judul, slug unik per website, ringkasan, isi, kategori; DRAFT/PUBLISHED/ARCHIVED. | Ada | FR-WEB-02 |
| F-03 | Daftar terfilter | Filter website dan status. | Ada | — |
| F-04 | Editor artikel | Editor teks kaya + gambar + pratinjau. | Belum | — |
| F-05 | Jadwal terbit | Terbit otomatis pada tanggal tertentu. | Belum | WP-3.5 |
| F-06 | Gambar sampul & SEO | Sampul, meta deskripsi. | Belum | — |
| F-07 | Ubah artikel/kategori | Ubah isi; arsip kategori. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Kategori | `cms_blog_categories` | unik `(website_id, slug)` | — |
| Artikel | `cms_blog_posts` | unik `(website_id, slug)` | `DRAFT`, `PUBLISHED`, `ARCHIVED` |

Relasi: kategori & artikel → `cms_websites` (lintas modul `website`); artikel → kategori (opsional).

```mermaid
erDiagram
    cms_websites ||--o{ cms_blog_categories : kategori
    cms_websites ||--o{ cms_blog_posts : artikel
    cms_blog_categories ||--o{ cms_blog_posts : kategori
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/blog` | list artikel | `ContentPublish` | Belum |
| H-02 | `/modules/blog/{id}` | form/editor artikel + pratinjau | `ContentPublish` | Belum |
| H-03 | `/modules/blog/kategori` | list + form | `ContentPublish` | Belum |

**H-01:** pilih website; filter status, kategori; cari judul; kolom Judul, Kategori, Status, Terbit; aksi
**Terbitkan**, **Arsipkan**, **Ubah**; massal: terbitkan/arsipkan terpilih.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Kategori | `POST /blog/categories` | Website (picker; ya), Nama (ya, ≤80), Slug (ya) | `WEB_NAME_INVALID`, `WEB_SLUG_INVALID`, `WEB_CATEGORY_DUPLICATE` (FR-WEB-02), `WEB_WEBSITE_NOT_FOUND` | Ada (API) |
| FM-02 Artikel | `POST /blog/posts` | Website (ya), Kategori, Judul (ya, ≤200), Slug (ya, otomatis dari judul), Ringkasan, Isi (editor; ya) | `WEB_TITLE_INVALID`, `WEB_SLUG_INVALID`, `WEB_BODY_INVALID`, `WEB_CATEGORY_NOT_FOUND`, `WEB_POST_DUPLICATE` | Ada (API) |
| FM-03 Status artikel | `POST /blog/posts/{id}/status` | Status (DRAFT/PUBLISHED/ARCHIVED) | `WEB_POST_NOT_FOUND` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Lihat/buat kategori | login / `ContentPublish` | `GET /blog/categories`, `POST /blog/categories` | Ada (API) |
| A-02 | Lihat/buat artikel | login / `ContentPublish` | `GET /blog/posts`, `POST /blog/posts` | Ada (API) |
| A-03 | Terbitkan / Draf / Arsipkan | `ContentPublish` | `POST /blog/posts/{id}/status` | Ada (API) |
| A-04 | Ubah artikel | `ContentPublish` | target `PATCH /blog/posts/{id}` | Belum |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Terbitkan/arsipkan massal | artikel terpilih | Belum |
| B-02 | Impor artikel | dari WordPress/CSV | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Kategori | Ada | Ada | — | Belum | Belum |
| Artikel | Ada | Ada (filter website/status) | publik Ada (via `website`) | status Ada; isi Belum | arsip lewat status Ada; hapus hanya DRAFT (Belum) |

## 10. Alur Status

`DRAFT → PUBLISHED` (`published_at`) `→ ARCHIVED`; `PUBLISHED → DRAFT` (tarik kembali).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Slug kategori & artikel unik per website; format slug. | `WEB_CATEGORY_DUPLICATE`, `WEB_POST_DUPLICATE`, `WEB_SLUG_INVALID` (FR-WEB-02) | Ada |
| R-02 | Judul & isi wajib. | `WEB_TITLE_INVALID`, `WEB_BODY_INVALID` | Ada |
| R-03 | Kategori harus milik ruang kerja. | `WEB_CATEGORY_NOT_FOUND` | Ada |
| R-04 | Publik hanya melihat artikel PUBLISHED. | API publik `website` | Ada |

## 12. Hak Akses

Tulis `ContentPublish` (ADMIN, HUMAS, PUBLISHER). Baca admin: login (target `ContentPublish`).

## 13. Integrasi, Audit, dan Notifikasi

`website` (render publik SSR). Audit gateway. Notifikasi (target): penyunting — artikel menunggu terbit.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI masih generik; halaman khusus di bagian 5 belum dibuat. | Pemakaian lebih banyak langkah. | P1 | T-111 |
| G-02 | Ubah artikel/kategori belum ada. | Salah ketik tidak dapat diperbaiki. | P1 | — |
| G-03 | Sampul, SEO, jadwal terbit belum ada. | — | P3 | WP-3.5 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `blog` |
| Nama manifest | Blog |
| Tier | Plugin |
| Kategori | Web & Pembelajaran (`WebAndLearning`) |
| Crate | `mod-website` |
| Prefix API | `/api/v1/blog` |
| Prasyarat (informasi, tidak ditegakkan) | `website` |
| Peran terkait | — |
| UI web generik `/modules/blog` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 5 / 2 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/blog/categories` | `list_categories` | staff | ContentPublish | BlogQuery | halaman `CategoryRow` | — | — |
| POST | `/blog/categories` | `create_category` | staff | ContentPublish | CreateCategoryRequest | `CategoryRow` | gateway | — |
| GET | `/blog/posts` | `list_posts` | staff | ContentPublish | PostQuery | halaman `PostRow` | — | — |
| POST | `/blog/posts` | `create_post` | staff | ContentPublish | CreatePostRequest | `PostRow` | gateway | — |
| POST | `/blog/posts/{id}/status` | `set_post_status` | staff | ContentPublish | StatusRequest | `PostRow` | gateway | — |

### A.3 DTO request

**`BlogQuery`** — dipakai `GET /blog/categories`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `website_id` | `Option<Uuid>` | tidak | — |

**`CreateCategoryRequest`** — dipakai `POST /blog/categories`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `website_id` | `Uuid` | ya | — |
| `name` | `String` | ya | — |
| `slug` | `String` | ya | — |

**`PostQuery`** — dipakai `GET /blog/posts`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `website_id` | `Option<Uuid>` | tidak | — |
| `status` | `Option<String>` | tidak | — |

**`CreatePostRequest`** — dipakai `POST /blog/posts`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `website_id` | `Uuid` | ya | — |
| `category_id` | `Option<Uuid>` | tidak | — |
| `title` | `String` | ya | — |
| `slug` | `String` | ya | — |
| `excerpt` | `Option<String>` | tidak | — |
| `body` | `String` | ya | — |

**`StatusRequest`** — dipakai `POST /blog/posts/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |

### A.4 DTO response

- **`CategoryRow`**: `id`, `website_id`, `name`, `slug`, `created_at`
- **`PostRow`**: `id`, `website_id`, `category_id`?, `title`, `slug`, `excerpt`?, `body`, `status`, `published_at`?, `created_at`

### A.5 Tabel dan kolom

**`cms_blog_categories`** — migrasi `20261209000120_fase5_website_blog.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `website_id` | `UUID` | ya | — | — | `cms_websites` |
| `name` | `VARCHAR(80)` | ya | — | — | — |
| `slug` | `VARCHAR(80)` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (website_id, slug)`

**`cms_blog_posts`** — migrasi `20261209000120_fase5_website_blog.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `website_id` | `UUID` | ya | — | — | `cms_websites` |
| `category_id` | `UUID` | tidak | — | — | `cms_blog_categories` |
| `title` | `VARCHAR(200)` | ya | — | — | — |
| `slug` | `VARCHAR(120)` | ya | — | — | — |
| `excerpt` | `VARCHAR(400)` | tidak | — | — | — |
| `body` | `TEXT` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `PUBLISHED`, `ARCHIVED` | — |
| `published_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (website_id, slug)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `cms_blog_categories.website_id` | `cms_websites` | `website` | ya |
| `cms_blog_posts.website_id` | `cms_websites` | `website` | ya |
| `cms_blog_posts.category_id` | `cms_blog_categories` | `blog` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `WEB_BODY_INVALID` | FR-WEB-01 | Isi artikel wajib diisi. | POST /blog/posts |
| `WEB_CATEGORY_DUPLICATE` | FR-WEB-02 | Slug kategori sudah dipakai pada website ini. | POST /blog/categories |
| `WEB_CATEGORY_NOT_FOUND` | — | Kategori tidak ditemukan pada ruang kerja ini. | POST /blog/posts |
| `WEB_NAME_INVALID` | FR-WEB-01 | Nama kategori wajib diisi, maksimal 80 karakter. | POST /blog/categories |
| `WEB_POST_DUPLICATE` | FR-WEB-02 | Slug artikel sudah dipakai pada website ini. | POST /blog/posts |
| `WEB_POST_NOT_FOUND` | — | Artikel tidak ditemukan pada ruang kerja ini. | POST /blog/posts/{id}/status |
| `WEB_SLUG_INVALID` | FR-WEB-01 | Slug hanya huruf kecil, angka, dan tanda hubung (maks 60). | POST /blog/categories; POST /blog/posts |
| `WEB_TITLE_INVALID` | FR-WEB-01 | Judul artikel wajib diisi, maksimal 200 karakter. | POST /blog/posts |
| `WEB_WEBSITE_NOT_FOUND` | — | Website tidak ditemukan pada ruang kerja ini. | POST /blog/categories; POST /blog/posts |

### A.8 Konfigurasi UI web generik

Judul: **Berita & Artikel** — layar `/blog/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `artikel` | Artikel | `cms_blog_posts` | ya |
| `kategori` | Kategori | `cms_blog_categories` | ya |

<!-- AUTO:END -->
