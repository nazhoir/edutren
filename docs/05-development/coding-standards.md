# Standar Penulisan Kode, Modularitas, & Efisiensi (Coding Standards) - Edutren

> **Status penegakan per 2026-12-19:** aturan 2.2 (paginasi keyset, tanpa `OFFSET`) **belum dipenuhi**: 42 kemunculan `OFFSET` di crate (M-04; F4.01). Aturan 2.3 (tanpa `unwrap`/`expect` di handler dan uang tanpa `f64`) **belum dipenuhi**: perkiraan dengan grep 63 `unwrap`/`expect` dan 75 `f64` di crate modul, termasuk yang bukan uang seperti skor (M-06, M-16, L-01; F7.02, F4.07). `FlashList` tidak ada di repositori; rujukan ke sana dicabut.
>
> **Status:** dokumen konteks. Aturan yang berlaku dan diverifikasi terhadap kode ada di [`GUIDELINE.md`](../../GUIDELINE.md) dan [`docs/implementation-plan/02-ENGINEERING-STANDARDS.md`](../implementation-plan/02-ENGINEERING-STANDARDS.md); bila bertentangan, keduanya yang berlaku.

Dokumen ini menetapkan aturan penulisan kode rapi, *reusable*, hemat memori/CPU, serta terisolasi per modul untuk **Rust Cargo Workspace** dan **Monorepo SvelteKit 5 + Expo**.

---

## 1. Standar Modularitas & *Reusable Code* (Dilarang Duplikasi!)

1. **Batas Ketat Antar-Crate Modul (`backend/crates/modules/mod-*`):**
   - Crate `mod-a` **dilarang keras** mengimpor crate `mod-b` kecuali `mod-b` merupakan prasyarat wajib yang dideklarasikan di `Cargo.toml` dan `ModuleManifest`.
   - Komunikasi lintas modul opsional wajib melewati kontrak (port/event) agar setiap modul dapat dinonaktifkan tanpa memutus modul lain. **Koreksi 2026-12-09:** mekanisme trait/hook di `edutren-core` belum ada; kondisi aktual dan aturan berlaku ada di `GUIDELINE.md` §5.4 dan `docs/implementation-plan/02-ENGINEERING-STANDARDS.md`.
2. **Wajib Memakai *Shared Engines* (`crates/edutren-shared`):**
   - Dilarang menulis ulang logika penomoran dokumen, pembangkitan PDF/QR/Kartu, parser/writer streaming Excel/CSV, atau pencatat audit di dalam crate modul. Gunakan engine terpusat: `SequenceNumberEngine`, `DocumentPdfQrEngine`, `TabularStreamEngine`, `ApprovalBridge`, dan `AuditRecorder`.
3. **Wajib Memakai *Shared Frontend Packages* (`frontend/packages/*`):**
   - Tipe API dan pemanggilan HTTP wajib berasal dari `@edutren/api-client`. **Koreksi 2026-12-09:** paket ini masih ditulis tangan; pembangkitan dari OpenAPI belum dikerjakan dan belum ditugaskan. Tipe yang ditulis tangan harus diperiksa terhadap OpenAPI modul (`module_openapi_paths.json`).
   - Skema validasi form menggunakan `@edutren/schemas` (Zod v4), kamus istilah 4 rumpun menggunakan `@edutren/i18n-terms`, dan tabel/komponen standar menggunakan `@edutren/ui`.

---

## 2. Standar Efisiensi Memori, CPU, & Database di Rust (`backend/`)

1. **Hemat Alokasi Memori & CPU:**
   - Gunakan referensi (`&str`, `&[T]`), `Arc<T>` untuk konfigurasi bersama di memori, atau `Cow<'_, str>` untuk menghindari `.clone()` string/vektor yang tidak perlu di jalur panas (*hot path*).
   - Untuk ekspor laporan/Excel dan unduhan berkas besar, wajib gunakan **Streaming (`StreamBody` / `AsyncRead`)** per batch baris; dilarang mengumpulkan puluhan ribu baris ke dalam `Vec<T>` sekaligus di RAM.
   - Tugas komputasi sinkron padat CPU (seperti rendering PDF atau hashing Argon2id) wajib dijalankan di `tokio::task::spawn_blocking` agar tidak pernah memblokir *async event loop* Tokio.
2. **Disiplin Query PostgreSQL (SQLx):**
   - **Dilarang keras melakukan query SQL di dalam `for` / `while` loop (`N+1` anti-pattern).** Gunakan `UNNEST(...)` untuk *bulk insert/update* dan `JOIN` / `JSON_AGG` untuk pembacaan relasi.
   - **Dilarang memakai `OFFSET` pada paginasi tabel transaksi.** Wajib gunakan *Keyset/Cursor Pagination* berbasis `UUIDv7` (`WHERE id < $cursor ORDER BY id DESC LIMIT $n`).
   - Setiap query baru pada tabel > 10.000 baris wajib diverifikasi rencana eksekusinya dengan `EXPLAIN (ANALYZE, BUFFERS)` agar tidak memicu *Sequential Scan* penuh.
3. **Keamanan Tipe & Penanganan Galat:**
   - Nol `f32`/`f64` untuk uang (wajib `i64` / `BIGINT`).
   - Nol `.unwrap()` / `.expect()` di kode handler, service, dan repository; gunakan tipe `AppError` terpusat dan pastikan `cargo clippy --workspace --all-targets -- -D warnings` lulus bersih.

---

## 3. Standar Frontend Web (`apps/web`) & Mobile (`apps/mobile`)

1. **Lazy Loading per Modul:**
   - Route dan komponen spesifik modul wajib dimuat secara malas (*code-splitting* / `dynamic import()`) sehingga pengguna yang hanya mengaktifkan 2 modul tidak pernah membebani memori browser/HP dengan kode modul lain yang tidak aktif.
2. **Svelte 5 Runes & Virtualisasi DOM:**
   - Gunakan Svelte 5 Runes (`$state`, `$derived`, `$props`). Untuk daftar > 100 baris, wajib gunakan komponen tabel tervirtualisasi dari `@edutren/ui` agar pemakaian RAM & CPU perangkat tetap rendah.
3. **Kesiapan *Custom Branding* & Kualitas Antarmuka:**
   - Di `apps/mobile`, dilarang menanam nama aplikasi, logo, atau warna merek secara *hardcoded*; ambil selalu dari `BrandThemeContext` dan simpan token sesi di `expo-secure-store`.
   - Patuhi format **Biome** (indentasi Tab, kutip ganda), sediakan *Loading / Empty / Error state*, dukung navigasi keyboard, dan jaga kontras warna WCAG AA.
