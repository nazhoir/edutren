# Rencana Pengujian (Test Plan) - Postren

Dokumen ini menetapkan strategi, tingkatan, dan perkakas pengujian untuk memverifikasi keandalan sistem **Modular ERP + Pendidikan (34 Kode Modul ala Odoo)**, isolasi multi-tenant Yayasan/Lembaga, serta perilaku lisensi antarmuka **Desktop Web Browser (Gratis)** dan **Mobile Android/iOS (Berbayar & Custom Branding)**.

---

## 1. Fokus Risiko & Sasaran Pengujian

1. **Kombinasi Pasang-Lepas Modul (*Module Matrix Safety*):** Memastikan sistem tidak pernah mengalami galat ketika suatu organisasi hanya mengaktifkan sebagian modul (contoh: memakai `POS` tanpa `Inventory`, atau `Employees` tanpa `Payroll`), sekaligus memastikan jembatan otomatis aktif presisi saat kedua modul dipasang bersamaan.
2. **Penegakan Lisensi UI Web vs Mobile & *White-Label Lock*:** Memastikan akses `Desktop Web Browser` berjalan gratis sesuai skema *One-App-Free*, akses aplikasi native Android/iOS diblokir rapi apabila ruang kerja belum berlangganan Mobile, dan aplikasi *Custom Branding* mustahil dipakai masuk ke tenant institusi lain.
3. **Integritas Keuangan, Persediaan, & Tanda Tangan Digital:** Nol selisih Rupiah pada `Accounting` (ISAK 35), `Invoicing` (*Split Ledger*), `Payroll`, dan `Expenses`; nol stok/saldo minus saat transaksi serentak di `POS` & `Inventory`; serta keutuhan segel SHA-256 pada dokumen `Sign`.
4. **Isolasi Multi-Tenant Yayasan & Lembaga:** Memastikan batasan mode `STANDALONE`, `MANAGED`, dan `AFFILIATED` ditegakkan hingga tingkat *Row-Level Security* (RLS) PostgreSQL.

---

## 2. Piramida & Perkakas Pengujian

```mermaid
flowchart TB
    E2E["4. End-to-End Web & Mobile UI\n(Playwright untuk SvelteKit Web & Maestro untuk Expo Android/iOS)"]
    Int["3. API, Module Hooks, Concurrency, & RLS Tests\n(Rust #[sqlx::test] + Axum TestClient: Kombinasi Modul & Race Condition)"]
    Unit["2. Domain Unit Tests\n(Rust cargo test & Bun test: Dependensi Modul, Payroll, SKS, Pajak/Diskon, Hash Sign)"]
    Static["1. Pemeriksaan Statis & Kontrak OpenAPI\n(rustc, SQLx Check, Clippy, Biome, svelte-check, tsc Mobile)"]

    Static --> Unit --> Int --> E2E
```

### Rincian Lapisan Uji:
- **Unit Testing (`cargo test` & `bun test`):** Menguji resolver graf dependensi modul (`BR-MOD-01/02`), kalkulator slip gaji & *employer costs*, aturan pendidikan GTK, kuota cuti `Time Off`, serta skema tema `BrandThemeContext` di Expo.
- **Integration & Concurrency Testing (`#[sqlx::test]`):** Menguji transaksi lintas modul (`POS` -> `Inventory` -> `Accounting`), penguncian baris `SELECT ... FOR UPDATE` pada dompet santri dan stok gudang, serta penolakan endpoint modul nonaktif (`403 MODULE_NOT_ENABLED`).
- **E2E Web (Playwright) & E2E Mobile (Maestro):**
  - **Playwright:** Menguji alur Desktop Web Browser mulai dari pemasangan modul di menu **Apps**, builder `Website`/`Blog`, `E-Learning`, hingga `Accounting`.
  - **Maestro:** Menguji alur aplikasi React Native / Expo pada simulator Android & iOS (login terproteksi langganan mobile, presensi kamera GPS, unggah struk `Expenses`, ketuk `Approvals`, goresan tanda tangan `Sign`, dan tampilan *Custom Branding*).

---

## 3. Profil Lingkungan Uji (*Seed Fixtures*)

1. **Yayasan Terpadu Penuh (34 Kode Modul + Custom Branding Mobile):** Menaungi Pondok, MTs, MA, dan Ma'had Aly (`MANAGED`), seluruh modul ERP & Pendidikan aktif, serta *Custom Branding Mobile App* aktif.
2. **LKP Kursus Ringkas (Skema *One-App-Free* / Freemium Web):** Lembaga `STANDALONE` yang hanya memasang `Website`, `E-Learning`, dan `Invoicing`, tanpa langganan Mobile App (menguji akses Web Gratis & penolakan login Mobile).
3. **Jaringan Yayasan Mode Afiliasi (`AFFILIATED`):** Menguji isolasi kas `Accounting`, stok `Inventory`, dan SK `Employees` antar-unit otonom.

---

## 4. Kriteria Kelulusan Rilis (*Quality Gate*)

1. 100% pemeriksaan statis di `backend/`, `apps/web`, `apps/mobile`, dan `packages/*` lulus bersih.
2. Seluruh skenario uji matriks modul, isolasi RLS, konkurensi kasir/gudang, dan validasi lisensi Mobile/White-Label berstatus **PASS**.
3. Build uji profil *Custom Branding* pada Expo (`npx expo config --type public` & pratinjau bundle) berhasil tanpa aset atau warna merek yang bocor ke default.
4. **Gerbang Performa, Memori, & Database (*Performance Gate*):**
   - Uji pasang/matikan ke-30 modul satu per satu membuktikan modul berstatus `OFF` tidak menjalankan cron/query latar belakang dan tidak ikut dimuat pada bundle JS awal.
   - Pemeriksaan log SQL pada seluruh integration test menjamin **0 query `N+1`** dan tidak ada *Sequential Scan* pada tabel terpartisi bervolume uji > 100.000 baris (`EXPLAIN (ANALYZE, BUFFERS)`).
   - Uji beban (*load test* menggunakan `k6`) pada profil `lite` memverifikasi RSS memori `postren-server` tetap stabil di bawah anggaran **350 MB RAM** saat mengekspor 10.000 baris Excel secara *streaming*.
