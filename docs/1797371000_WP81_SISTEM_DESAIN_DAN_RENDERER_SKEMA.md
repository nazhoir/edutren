# WP-8.1 — Sistem desain v1 dan renderer berbasis skema (T-260, T-261, T-110, T-264)

## 1. Lingkup dan temuan awal

Empat tugas M8, satu sesi. Sebelum menulis kode, isi repositori diperiksa lebih dulu:

| Tugas | Kondisi sebelum sesi | Yang dikerjakan |
|---|---|---|
| T-261 renderer berbasis skema | Sudah ada: `lib/app/DynamicModuleView.svelte` (daftar + form bertipe + aksi) menyajikan `ViewConfig`/`Schema` dari `lib/demo/modules/*` dan `lib/demo/data/schema.generated.ts`; halaman `custom`/`home` jadi jalan keluar untuk layar khusus | Memastikan dan mengunci dengan uji (bagian 5) |
| T-110 picker relasi + halaman detail | Sudah ada: `EntityPicker` dipakai `TypedInput` untuk kolom relasi; `RecordDetail` di `/modules/[code]/[view]/[id]`; aksi destruktif lewat `ActionDialog` | Menambah **tab riwayat audit** (bagian 4) |
| T-260 sistem desain | `@postren/ui` hanya punya 3 state + `ContextSwitcher`; tidak ada token; komponen baku tersebar di `lib/demo/ui` | Token desain baru + dokumentasi + peta komponen kanonik (bagian 2–3) |
| T-264 uji konformansi UI | Belum ada uji UI maupun runner uji di frontend | `ui-conformance.test.ts` + langkah CI (bagian 5) |

Kesimpulan yang menentukan bentuk pekerjaan: **tidak membuat ulang komponen**. Semua tampilan
nyata (rute `src/routes/**`) sudah memakai kit `lib/demo/ui/*` — `Button`, `Dialog`,
`StatusBadge`, `DataTable`, `Timeline`, `PageHeader`, `Tabs`, `FieldInput`, `FileInput`,
`EntityPicker`. Menyalin kit itu ke `frontend/packages/ui` berarti menggandakan ~30 komponen
dan mengubah ratusan baris impor tanpa satu pun perilaku baru. Keputusan dicatat sebagai K-40.

## 2. Token desain (T-260)

`frontend/packages/ui/src/tokens.css` — sumber tunggal warna, tipografi, radius, fokus, dan
target sentuh. Diekspor paket sebagai `@postren/ui/tokens.css` dan diimpor sekali di
`apps/web/src/app.css`:

```css
@import "tailwindcss";
@import "@postren/ui/tokens.css";
```

Cincin fokus `app.css` kini memakai token (`outline: var(--focus-ring-width) solid var(--color-accent)`),
bukan warna literal — uji gagal bila ada yang menulis ulang warna fokus.

Nilai mengikuti `DESIGN.md`: netral slate, aksen tunggal teal, status disertai teks. Kontras
setiap pasangan teks/latar diperiksa otomatis (WCAG AA 4,5:1). Pasangan terketat adalah
`--color-accent` di `--color-accent-soft` (5,25:1); muted di latar 7,24:1, teks utama 17,1:1.

## 3. Komponen baku: satu nama, satu berkas

Kit yang dipakai layar nyata, beserta berkas kanoniknya (dijaga uji inventory):

| Nama di T-260 | Berkas kanonik |
|---|---|
| DataTable | `lib/demo/ui/DataTable.svelte` |
| FilterBar | `lib/app/DynamicModuleView.svelte` (pencarian + saringan di dalam renderer daftar) |
| EntityPicker | `lib/app/EntityPicker.svelte` |
| FormField | `lib/demo/ui/form/FieldInput.svelte` |
| StatusBadge | `lib/demo/ui/StatusBadge.svelte` |
| ApprovalPanel | `lib/demo/views/panels/ApprovalSteps.svelte` |
| Timeline | `lib/demo/ui/Timeline.svelte` |
| FileUploader | `lib/demo/ui/form/FileInput.svelte` |
| ConfirmDialog | `lib/demo/ui/Dialog.svelte` (dipakai `ActionDialog` untuk aksi destruktif) |
| Empty/Loading/ErrorState | `frontend/packages/ui/src/*.svelte` |

Dokumentasi pemakaian: `frontend/packages/ui/README.md` (tabel token + kontrak tiap komponen +
aturan komponen baru) dan bagian "Sistem Desain v1" di `DESIGN.md`.

## 4. Riwayat audit di halaman detail (T-110)

`RecordDetail.svelte` mendapat tab **Riwayat** yang membaca
`GET /api/v1/audit-logs?entity_table=api:<modul>&entity_id=<id>&limit=50`.

- Tab hanya tampil bila endpoint audit tersedia pada server (`routeAllows`), sehingga
  pemasangan tanpa rute audit tidak menampilkan tab kosong.
- Gateway mencatat setiap tulis modul sebagai `entity_table = api:<modul>` dengan `entity_id`
  dari UUID pada jalur permintaan; karena itu riwayat dicari per baris.
- Endpoint audit hanya untuk peran `Manage`. Balasan 403 ditampilkan sebagai state kosong
  beralasan ("Riwayat hanya dapat dilihat ADMIN ruang kerja"), bukan galat merah.
- Memuat → `LoadingState`; kosong → `EmptyState`; galat → `EmptyState` dengan pesan server.
- Tab direset saat `id`/`viewKey` berubah agar tidak menampilkan riwayat baris sebelumnya.

## 5. Uji konformansi UI (T-264)

`frontend/apps/web/src/lib/app/ui-conformance.test.ts` (47 uji, `bun test`). Pemeriksaan
bersifat **statis** terhadap sumber dan konfigurasi — tanpa DOM, tanpa dependensi uji baru:

1. **Token** — himpunan token wajib ada; kontras WCAG AA teks/latar; kontras non-teks untuk
   fokus; `--size-touch-target ≥ 44px`; `app.css` benar-benar mengimpor token dan tidak
   menulis ulang warna fokus.
2. **Kelengkapan modul** — setiap modul punya kode, label, ikon, deskripsi, minimal satu
   tampilan; kunci tampilan unik; setiap tabel tampilan ada di skema; label + singular ada.
3. **Kepatuhan izin** — setiap tampilan menyatakan izin baca; setiap izin yang disebut harus
   ada pada union `Permission`.
4. **T-110** — halaman detail menyediakan tab riwayat audit; setiap kolom UUID pada form
   (kecuali kolom otomatis) tidak boleh jatuh ke input teks (artinya memakai `EntityPicker`).
5. **State data** — `DynamicModuleView` memakai `EmptyState`, `LoadingState`, `ErrorState`,
   dan state galat menawarkan `onRetry`.
6. **Aksesibilitas komponen baku** — pada seluruh berkas kanonik (bagian 3) ditambah
   `ActionDialog`, `RecordDetail`, `TypedInput`, `ContextSwitcher`: tombol tanpa teks wajib
   punya `aria-label`/`aria-labelledby`; tidak boleh ada `div` dengan `onclick`.
7. **Inventory komponen** — setiap nama baku di tabel bagian 3 ada pada berkas kanoniknya.

Cara menjalankan dan gerbang CI:

```bash
# dari frontend/
bun run test            # turbo run test -> bun test (apps/web)
bun run check-types     # svelte-check, tetap 0 galat
```

`frontend/package.json` + `turbo.json` mendapat tugas `test`; `apps/web/package.json` mendapat
skrip `test`; `.github/workflows/ci.yml` (job `frontend`) menjalankan **UI conformance (T-264)**
tepat setelah type check. Modul yang tidak lulus konformansi menggagalkan job itu, sejalan
dengan gerbang penerbitan `check_module_conformance.py`.

Batas yang diterima: uji ini tidak merender komponen, jadi tidak menjalankan axe-core maupun
uji keyboard nyata. Pemeriksaan keyboard didekati lewat aturan "kontrol interaktif memakai
elemen semantik" (elemen asli sudah membawa perilaku papan tunas). Menambah `axe-core` +
`@testing-library/svelte` + `jsdom` berarti tiga dependensi baru; belum diambil pada WP ini.

## 6. Gerbang yang dijalankan

| Perintah | Hasil |
|---|---|
| `bun test src/lib/app/ui-conformance.test.ts` (apps/web) | 47 lulus, 0 gagal, 55 `expect()` |
| `bun run test` (frontend, turbo) | 1 tugas, 47 lulus, 0 gagal |
| `bun run check-types` (frontend, turbo) | 5 tugas sukses; `svelte-check` 0 galat 0 peringatan (web + ui) |
| `python tools/analysis/check_module_conformance.py` | modul 36; lulus 36; gagal 0 |
| `python tools/analysis/check_plan.py` | 129 tugas terjadwal/129, 46 WP — OK |
| `python tools/analysis/gen_module_specs.py --check` | 36/36 modul, 0 masalah — OK (lihat catatan 7.2) |
| `python docs/system-analysis/specs/validate_manifests.py` | 36 manifest OK (peringatan `pddikti_connector` sha256 placeholder sudah lama) |
| `python tools/analysis/db_lint.py` | OK, tanpa pelanggaran baru |
| `python tools/analysis/scope_lint.py` | 121 temuan < baseline 122 — OK |
| `python tools/analysis/check_endpoint_guards.py` | tulis 207/207 ber-guard 206, baca 179/179 — OK |
| `yaml.safe_load('.github/workflows/ci.yml')` | terurai; job `frontend` berisi langkah "UI conformance (T-264)" → `bun run test` |

Tidak ada perubahan Rust, jadi `cargo fmt`/`clippy`/`cargo test` tidak dijalankan ulang; tidak
ada build (`bun run build`, image) sesuai arahan pengguna.

## 7. Temuan di luar lingkup (dicatat, tidak diperbaiki)

1. `apps/web/src/routes/audit/+page.svelte` membaca `module_code`/`entity`/`detail`, sedangkan
   `postren-core` menyerialkan `entity_table`/`entity_id`/`action`. Kolom Modul karena itu
   selalu tampil "Inti" dan kolom Entitas "-". Perbaikan UI log audit perlu WP sendiri; tab
   riwayat pada WP ini memakai nama kolom yang benar.
2. `tools/analysis/module_facts.py` menulis daftar galat validasi dalam urutan tidak tetap,
   sehingga `gen_module_specs.py --check` bisa gagal acak (teramati 2 kali `academic: Lampiran A
   tertinggal`, lalu OK tanpa perubahan berkas). Gerbang ini flaky di CI; urutkan sumbernya
   (`sorted`) pada WP alat analisis.
3. `apps/web/tsconfig.json` mengecualikan `src/**/*.test.ts` dari `svelte-check` karena
   `bun:test`/`import.meta.dir` menuntut `bun-types` yang belum terpasang (ditandai `shortcut:`).
4. Uji aksesibilitas belum memakai axe-core/DOM (bagian 5).

## 8. Sisa WP-8.1 dan langkah berikutnya

Tidak ada sisa wajib: keempat tugas tertutup pada tingkat penerimaan masing-masing. Peningkatan
yang sengaja ditunda: uji render berbasis DOM (axe), pemindahan kit `lib/demo/ui` ke
`@postren/ui` (K-40), dan pembahasan ulang tata letak halaman log audit (temuan 7.1).

Milestone M8 berlanjut ke **WP-8.2** (T-262 slot ekstensi lintas modul, T-263 terminologi/i18n
per jenis lembaga, T-233, T-234).
