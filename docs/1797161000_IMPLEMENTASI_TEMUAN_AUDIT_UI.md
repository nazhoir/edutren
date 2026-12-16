# 1797161000 — Implementasi Temuan Audit UI (View/Form/Tombol/Input/Guard)

Status: **selesai** (gate hijau). Lanjutan langsung dari
`docs/1797160000_AUDIT_UI_FORM_TOMBOL_GUARD_MODUL.md`.

Lingkup kerja: menutup akar-akar temuan audit pada aplikasi nyata (bukan `/demo`), dari
lapisan rute backend sampai komponen input, tanpa mengubah perilaku demo.

---

## 1. Yang Dibangun

### 1.1 Jalur tulis generik (menutup 138 tombol tanpa endpoint)

`backend/crates/edutren-core/src/generic_crud.rs`, dipasang di
`/api/v1/rows/{module}/{table}`:

| Metode | Perilaku |
|---|---|
| `GET` daftar | `q` (ILIKE kolom teks skema), `sort`/`dir` (divalidasi ke `information_schema`), `limit`, `cursor`; saringan `scope_type`/`scope_id` dari token |
| `GET /{id}` | satu baris pada scope token |
| `POST` | guard `Manage`; `id`/`scope_type`/`scope_id` diisi server dari token; hanya kolom pada `writable_columns.rs`; transaksi tenant; audit `CREATED` |
| `PATCH /{id}` | hanya kolom pada `writable_columns.rs`; guard `Manage`; transaksi tenant; audit `UPDATED` |
| `DELETE /{id}` | guard `Manage`; FK 23503 → 409 `ROW_IN_USE`; audit `DELETED` |

Pemisahan penting: `UPDATABLE_TABLES` (125 pasangan modul/tabel, boleh ubah) vs
`READ_ONLY_TABLES` (44 tabel anak/transaksi — pembayaran tagihan, baris jurnal, transaksi
dompet, jawaban ujian, presensi sesi — **hanya baca**). `table_of` melayani baca dari kedua
daftar; `writable_table_of` hanya dari `UPDATABLE_TABLES`, sehingga POST/PATCH/DELETE pada
tabel transaksi ditolak `TABLE_NOT_UPDATABLE`. Menulis lewat jalur generik pada tabel
transaksi akan merusak saldo dan jejak audit, jadi ubah/hapus tetap lewat aksi modul.

### 1.2 Aksi alur kerja per baris (menutup 77 rute aksi tanpa tombol)

`frontend/apps/web/src/lib/app/actions.ts` memetakan 41 tabel ke 60+ aksi
(`decide`, `pay`, `void`, `status`, `submit`, `approve`, `publish`, `checkout`, `revoke`,
`topup`, `debit`, `adjust`, `stage`, `convert`, …). Setiap aksi:

- hanya tampil bila `routeAllows(base/{id}/{aksi}, "post")` (dibangkitkan dari rute nyata),
- hanya tampil bila status baris memenuhi `from` (mis. "Terbitkan" tak muncul pada situs `LIVE`),
- formulirnya memakai field bertipe sama dengan form tambah (`TypedInput`: pemilih entitas,
  uang, tanggal, radio keputusan, alasan),
- dikirim ke `POST {base}/{id}/{aksi}` dengan `Idempotency-Key`.

Komponen: `ActionDialog.svelte` (dipakai daftar dan detail).

### 1.3 Halaman detail & tab relasi (menutup 67 tampilan anak + rute detail yang 404)

`frontend/apps/web/src/routes/modules/[code]/[view]/[id]/+page.svelte` →
`lib/app/RecordDetail.svelte`: seluruh kolom bertipe, tab per `view.children`
(memakai rute bersarang bila ada, selain itu jalur generik + saring kunci induk), dan tombol
aksi kontekstual. Tautan baris di daftar kini menuju halaman ini (portal tetap panel di tempat).

### 1.4 Portal `/portal/*` (menutup 403 untuk siswa/wali/guru)

`backend/crates/edutren-core/src/portal_self.rs` menyatukan pola: izin `PortalSelf`, scope dari
token, identitas dari `core_users.person_id`, predikat `OWNED_STUDENT` / `OWNED_EMPLOYEE`.
Endpoint baru (semua membaca identitas dari token, bukan parameter):

| Modul | Rute portal |
|---|---|
| academic | `/schedules`, `/classes`, `/krs`, `/report-cards` (tambah ke `grades`, `semesters`) |
| boarding | `/tahfidz`, `/placements`, `/leave-permits`, `/visits` |
| attendance | `/` (presensi sendiri/anak) |
| time_off | `/requests` |
| expenses | `/` |
| appraisals | `/records` |
| letters | `/requests` |
| id_cards | `/` |
| wallet | `/` |
| elearning | `/courses` |
| industry | `/placements` |
| library | `/catalog` |
| counseling | `/requests` GET+POST (siswa mengajukan sesi BK) |

`portalRoutes.ts` dialihkan dari rute staf ke endpoint ini: 26 dari 26 endpoint portal yang
dipakai kini ada di peta rute nyata (sebelumnya 9 menu menampilkan kosong).

### 1.5 Input bertipe, relasi, dan kapabilitas

- `form.ts`: `typedField`/`formSections`/`listColumns`/`toPayload` (sudah ada) sekarang
  dipakai penuh; `AUTO_COLUMNS` menambah kolom hasil aksi agar tidak dikirim pengguna.
- `EntityPicker.svelte`: select relasi lewat API (`?q=`, label dari `/{id}`), bukan input teks.
- `tidiness`: `capabilities.ts` dibangkitkan ulang dari 334 rute (GET 223, POST 251,
  DELETE 10, PATCH 10, PUT 5) + 169 tabel generik, lalu dipecah menjadi
  `GENERIC_WRITABLE_TABLES` (125), `GENERIC_READABLE_TABLES` (169), dan
  `GENERIC_READ_ONLY_TABLES` (44).
- `routeAllows` kini mencocokkan segmen parameter di kedua sisi, sehingga jalur konkret
  (`/rows/students/mod_students/123`) cocok dengan pola (`/rows/{module}/{table}/{id}`).
- Sidebar (`liveNav.ts`) dan tombol (`DynamicModuleView`) memakai izin efektif dari
  `/auth/me` → `permissions` (baru di `MeResponse`), bukan hanya nama peran.

### 1.6 Perbaikan pemetaan endpoint (404)

`adapter.ts`: `cms_blog_posts`→`/blog/posts`, `cms_blog_categories`→`/blog/categories`,
seluruh `lppm_*`→`/lppm/*`, `cbt_exam_sessions`→`/cbt/sessions`, `core_guardianships`→
`/students/{id}/guardians`, plus 6 rute anak bersarang yang terverifikasi
(`cbt_questions`, `cms_pages`, `qa_ptk_actions`, `repo_item_files`,
`mod_employee_educations`, `mod_savings_withdrawals`). 14 usulan pemetaan yang tidak
terverifikasi dibuang.

### 1.7 Endpoint baca baru

- `GET /api/v1/cbt/sessions` (semua sesi ujian satu ruang kerja, `?exam_id=`),
- `GET /api/v1/id_cards/templates`,
- `GET/POST/DELETE /api/v1/students/{id}/guardians` (wali: relasi `core_guardianships` +
  pembuatan person lewat `edutren_ensure_person`).

Hasil ukur: **197 dari 197 tabel tampilan punya jalur baca** (sebelumnya 130).

### 1.8 Generator

`gen_ui_capabilities.py`: parser `.nest(...)` kini menangani `merge` di dalam argumen nest
(memperbaiki rute palsu `/api/v1/custom` dan rute hilang `/api/v1/roles/custom`,
`/api/v1/audit-logs`); `Router<AppState>` dengan jalur penuh (`axum::Router<AppState>`)
dikenali; keluaran menambah `GENERIC_READ_ONLY_TABLES`, dan `GENERIC_WRITABLE_TABLES` kini
hanya berisi pasangan pada `UPDATABLE_TABLES` (sebelumnya seluruh tabel, termasuk yang
hanya baca).

### 1.9 Gerbang yang tadinya diam

Dua skrip gerbang tidak memeriksa apa yang diklaimnya; keduanya diperbaiki agar kegagalan
nyata menggagalkan CI:

- `inventory.py` — `Router<AppState>` berjalur penuh tidak terpindai; deteksi `writes`
  memakai jendela 4000 karakter yang tumpah ke handler berikutnya (GET dilaporkan menulis).
  Kini memakai badan handler (`b`) saja dan pola `Router` yang sama dengan generator.
- `check_endpoint_guards.py` — jalur generik `/rows` tidak pernah masuk inventaris sehingga
  penghapusan guard/audit-nya lolos. Kini memindai badan `create_row_generic` /
  `update_row_generic` / `delete_row_generic` dan menambahkan tiga kunci tulis `/rows` ke
  baseline (198 endpoint).
- CI (`.github/workflows/ci.yml`) menjalankan kedua generator lalu `cargo fmt --all` dan
  `git diff --exit-code`, sehingga artefak hasil bangkitan tidak bisa tertinggal dari sumber.

### 1.10 Dokumen modul disinkronkan ulang

`gen_module_specs.py --check` sempat merah (97 masalah) karena 30+ rute portal baru, 53 tabel
migrasi `20261210000031`–`00045`, dan dokumen `courses` yang belum ada tidak disebut di bagian
kurasi. Setelah ditambal: **35/35 modul, 0 masalah**. Penyebab utamanya:

- `module_facts.py` mengevaluasi konfigurasi UI generik dengan `node` dari
  `routes/modules/[code]/+page.svelte`; halaman itu kini hanya memanggil `ModuleHome`, sehingga
  semua modul terbaca `web_config: null`. Diganti parser statis atas registri
  `lib/demo/modules/*.ts` (hasilnya diverifikasi identik dengan registri runtime lewat `bun`),
  jadi CI tidak lagi butuh Node untuk langkah ini.
- `gen_module_specs.py` A.8 menampilkan field/aksi dari bentuk konfigurasi lama; kini
  menampilkan daftar layar (key, tabel, label, visibilitas menu) yang benar-benar dirender
  `DynamicModuleView`.

---

## 2. Gate (dijalankan)

| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo test --workspace --exclude edutren-tenant-tests -j 2` | exit 0 (119 suite `ok`; `edutren-core` 36 lulus) |
| `cargo test --workspace` | **tidak lulus** — `edutren-tenant-tests` `PoolTimedOut`; Podman `edutren-db` tidak berjalan di mesin ini (`podman ps` gagal konek). Bukan regresi kode. |
| `python tools/analysis/inventory.py` + `check_endpoint_guards.py` | 198/198 endpoint tulis ber-guard & teraudit, OK |
| `python tools/analysis/gen_module_specs.py --check` | 35/35 modul, 0 masalah |
| `db_lint.py`, `fkscan.py`, `scope_lint.py`, `check_plan.py`, `validate_manifests.py` | exit 0 (daftar beku `db_debt.json` disegarkan: 88 FK, 34 SQL lintas modul) |
| `gen_ui_capabilities.py` + `gen_writable_columns.py` + `cargo fmt` | idempoten (md5 sama setelah dua kali jalan) |
| `bun run check-types` | 5/5, 0 error |
| `bun run build` | 2/2, exit 0 |
| Ukur konsistensi UI | 197/197 tabel tampilan punya jalur baca; 0 tombol menunjuk rute salah |

---

## 3. Sisa yang Jujur Belum Dikerjakan

Semua temuan §3 sebelumnya sudah dikerjakan pada putaran lanjutan — lihat
[`1797162000_SISA_AUDIT_UI.md`](./1797162000_SISA_AUDIT_UI.md). Ringkas:

1. **Guard baca GET modul** — selesai: **175/175 GET** ber-guard (`*Read` atau portal).
2. **`202 Accepted` / `PendingChange`** — selesai: jalur tulis generik menahan perubahan
   dan menerapkannya setelah disetujui.
3. **Impor/ekspor massal** — ekspor CSV untuk peserta didik, pegawai, tagihan, dan dompet;
   impor tetap hanya peserta didik.
4. **Optimasi** — beranda memakai satu endpoint agregasi; seed demo keluar dari bundel nyata.
5. **`/teacher/*`** — memakai endpoint modul ber-`*Read`, bukan jalur generik `Manage`.
6. **Uji DB tenant** — dijalankan dengan `edutren-db` hidup; seluruh suite lulus.

Catatan ukur (bukan cacat): dari 197 tabel tampilan, 20 punya tombol tambah tetapi tidak
punya ubah, dan 50 tidak punya tombol tulis sama sekali. Keduanya memang mesin status
(transisi lewat aksi, bukan PATCH) atau tabel anak/ledger yang hanya ditulis lewat induknya —
lihat `GENERIC_READ_ONLY_TABLES` dan `ACTIONS`. Tidak ada tombol yang menunjuk rute yang
tidak ada.
