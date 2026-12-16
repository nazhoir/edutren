# WP-11.2 - Spike WASM dan Gerbang Program Pihak Ketiga (T-301, T-302)

- **Tanggal**: 2026-12-16
- **Milestone**: M11
- **Tugas**: T-301 (SEBAGIAN), T-302 (BLOCKED)
- **Keputusan terkait**: D-01, D-10, K-43, K-44

## 1. Status

- **T-301 SEBAGIAN**: laporan kelayakan selesai dan satu prototipe ekstensi
  validasi berjalan (diuji dengan Node, tanpa build). Embedding Wasmtime +
  Component Model, pengukuran fuel/epoch, dan RSS belum dijalankan karena
  menuntut build dan host Linux.
- **T-302 BLOCKED**: syarat pembukaan belum terpenuhi. T-298 (tanda tangan dan
  pencabutan) masih TODO, T-295 (driver container) BLOCKED, dan kebijakan
  lisensi, model bisnis katalog, proses tinjauan keamanan, serta stabilitas SDK
  belum ada. Daftar periksa tertulis disusun di bagian 8, tetapi persetujuan
  pemilik produk belum bisa diminta sebelum syarat teknisnya selesai.

## 2. Batas masalah

WASM di Edutren hanya untuk **logika ekstensi terbatas dan read-only**:
validator aturan (mis. batas diskon, validasi tarif), templat laporan, dan
aturan turunan yang masukannya sudah disiapkan host. WASM **bukan** pengganti
modul domain: modul yang butuh tabel, migrasi, atau transaksi tetap memakai
runner `EMBEDDED`/`PROCESS`/`CONTAINER`/`REMOTE`. Tidak ada antarmuka SQL
standar di WASI, dan itu memang batas yang diinginkan: akses data hanya lewat
impor host yang dibuat sendiri.

## 3. Evaluasi runtime

| Kriteria | Wasmtime | wasmi (interpreter) | Wasmer | Catatan |
|---|---|---|---|---|
| Component Model + WASI 0.2 | Dukung | Sebagian, perlu verifikasi versi | Sebagian | WIT memberi kontrak bertipe, bukan pointer mentah |
| Batas sumber daya | `StoreLimits`, fuel, epoch | fuel/limit interpreter | limit dasar | Fuel/epoch Wasmtime adalah alasan utama memilihnya |
| Kinerja | JIT Cranelift, cepat setelah kompilasi | Interpretasi, lebih lambat | JIT | Untuk validator kecil, selisih absolut kecil |
| Kebutuhan memori eksekusi | Lebih besar (JIT) | Kecil | Sedang | Profil lite 350 MB perlu diukur |
| Lingkungan systemd hardened | JIT butuh memori eksekusi (W^X) | Tidak butuh RWX | JIT | `MemoryDenyWriteExecute=yes` (T-296) dapat memblokir JIT |
| Kematangan ekosistem Rust | Paling matang | Matang, lebih kecil | Matang | Semua menambah dependensi besar |

**Pilihan acuan**: Wasmtime + Component Model. Untuk host yang dikeraskan
dengan `MemoryDenyWriteExecute` atau CPU tanpa dukungan JIT, sediakan fallback
interpreter (Pulley bila versi Wasmtime mendukung, atau `wasmi`). Ini keputusan
implementasi, bukan alasan menunda: spike ini belum membuktikan angka pada
Ubuntu 24.04/Debian 13.

## 4. Model kapabilitas dan keamanan

- Modul hanya boleh mengimpor antarmuka WIT yang diizinkan host untuk hook itu:
  `log`, `now`, `read-input`, `emit-output`. Tidak ada impor SQL, HTTP, berkas,
  jam dinding, atau acak kecuali hook membutuhkannya.
- Host menolak modul dengan impor di luar daftar putih (diperiksa dari
  `Module::imports`/komponen) sebelum instansiasi.
- Masukan dan keluaran berupa JSON/WIT bertipe dengan batas ukuran; host tidak
  pernah memberikan pointer ke memori host atau koneksi database.
- Setiap invokasi mencatat `extension_id`, versi, hook, hash modul, durasi,
  status, dan alasan penolakan ke `core_audit_logs`.
- Modul `.wasm` ditandatangani dan diverifikasi dengan skema yang sama seperti
  paket modul (T-298/T-125). Versi WIT dunia ekstensi dinaikkan bila kontrak
  berubah; host menolak versi yang tidak dikenal.
- Ekstensi tidak boleh menulis data; hasilnya divalidasi ulang oleh host dan
  baru dipakai sebagai keputusan (mis. diskon) oleh kode domain.

## 5. Batas sumber daya yang diusulkan

| Batas | Nilai awal | Alasan |
|---|---|---|
| Ukuran modul | 2 MiB | Validator kecil; mencegah modul raksasa |
| Memori linear | 16 MiB | Cukup untuk JSON kecil; jauh di bawah anggaran host |
| Masukan | 256 KiB | Data baris/parameter yang sudah disiapkan host |
| Keluaran | 64 KiB | Hanya keputusan/alasan, bukan salinan data |
| Fuel per invokasi | 10 juta | Batas kasar; diukur ulang dengan Wasmtime |
| Tenggat epoch | 50 ms | Mencegah loop tak berujung |
| Jumlah invokasi per permintaan | 100 | Mencegah amplifikasi |

Angka ini **belum diukur**; statusnya usulan untuk spike lanjutan. Yang sudah
diukur di prototipe hanya ukuran modul dan batas memori (bagian 6).

## 6. Prototipe

Berkas:

- `infra/wasm-spike/validate.mjs` - merakit modul WebAssembly inti secara
  byte-per-byte (tanpa toolchain), mengekspor `validate(amount, maxPercent)`
  yang mengembalikan 1 bila `amount >= 1` dan `maxPercent` di `1..=100`, serta
  `memory` dengan maksimum satu halaman 64 KiB. Modul tidak mengimpor apa pun.
- `infra/wasm-spike/validator.wit` - kontrak calon Component Model
  (`rule-input`/`rule-output`, `validate`).
- `infra/wasm-spike/README.md` - cara menjalankan dan batasnya.

Hasil uji:

```
node infra/wasm-spike/validate.mjs
{"wasm_bytes":74,"memory_bytes":65536,"imports":0,"cases":7,"status":"PASS"}
```

Yang dibuktikan: modul berjalan tanpa impor host, tujuh kasus batas lulus,
memori tidak dapat tumbuh melewati 64 KiB. Yang **tidak** dibuktikan: fuel,
epoch, RSS, cold start, dan integrasi Wasmtime/Component Model - semuanya
menunggu spike lanjutan dengan build di host Linux.

## 7. Integrasi yang diusulkan (belum dibuat)

- Modul baru `edutren-core/src/extensions` dengan `ExtensionHost` yang memuat
  modul terverifikasi dan mengeksekusi hook dari daftar putih.
- Hook awal: `invoicing.discount_validator`, `payroll.rate_validator`,
  `report.template_renderer`. Tidak ada hook yang menulis database.
- Data masukan diambil dari transaksi pemanggil dan dikirim sebagai snapshot
  read-only; hasil ekstensi dikembalikan ke pemanggil untuk divalidasi ulang.
- Tidak ada `RunnerKind::Wasm`; ini bukan runner modul, sehingga placement,
  migrasi, dan RLS tidak berubah.

## 8. Daftar periksa gerbang program pihak ketiga (T-302)

| Syarat | Status | Bukti / penghalang |
|---|---|---|
| Semua modul resmi berjalan di runner baru | SEBAGIAN | T-292 DONE, T-293/T-304 SEBAGIAN; pengelompokan otomatis dan supervisi systemd belum |
| Tingkat 2 teruji | SEBAGIAN | Aturan preflight/penempatan T-297 DONE; runtime container T-295 BLOCKED |
| Penandatanganan dan pencabutan berfungsi | SEBAGIAN | Paket `.pmod` bertanda tangan (T-125) ada; T-298 (image, rotasi, pencabutan) TODO |
| Kebijakan lisensi dan hukum | BELUM | Belum ada dokumen lisensi/distribusi pihak ketiga |
| Model bisnis katalog | BELUM | D-01 menunda program pihak ketiga; harga/pendapatan belum diputuskan |
| Proses tinjauan keamanan | BELUM | Belum ada alur audit kode, uji sandbox, dan SLA perbaikan |
| SDK/API modul stabil dan berversi | BELUM | Kontrak modul masih berubah (manifest/runtime baru distabilkan di M11) |
| Persetujuan tertulis pemilik produk | BELUM | Menunggu seluruh baris di atas |

Kesimpulan: gerbang **belum boleh dibuka**. Setelah T-295 dan T-298 selesai,
tiga syarat non-teknis (lisensi, model bisnis, tinjauan keamanan) dan stabilitas
SDK harus ditutup lebih dulu, lalu daftar periksa ini ditandatangani pemilik
produk.

## 9. Rekomendasi

1. Tunda implementasi produksi WASM sampai gerbang T-302 dibuka; jangan
   menambah dependensi `wasmtime` ke workspace sekarang.
2. Bila gerbang dibuka, mulai dengan spike 1-2 minggu: `wasmtime` + Component
   Model, WIT `validator.wit`, host import `log`/`read-input`/`emit-output`,
   `StoreLimits` + fuel/epoch, fallback interpreter untuk host hardened.
3. Ukur di Ubuntu 24.04 dan Debian 13: ukuran biner, RSS host kosong vs satu
   modul, cold start, p50/p95 invokasi, dan perilaku saat fuel/epoch habis.
4. Batasi hook pada validator/templat laporan read-only; jangan pernah memberi
   ekstensi kredensial DB atau jalur berkas host.
5. Ulangi tinjauan keamanan dengan fokus: impor tersembunyi, modul yang
   menghabiskan memori, keluaran yang mencoba melewati validasi host, dan
   rantai pasok tanda tangan.

## 10. Celah yang diterima

- Prototipe berjalan di Node (WebAssembly inti), bukan Wasmtime/Component
  Model; fuel, epoch, dan RSS belum diukur.
- Belum ada kode integrasi `ExtensionHost`; kontrak WIT baru usulan.
- T-302 tetap BLOCKED sampai prasyarat teknis dan non-teknis selesai.
