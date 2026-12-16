# Tinjauan Keamanan & Kebijakan Toko Aplikasi Mobile (T-275, D-08)

Tanggal tinjauan: 2026-12-16. Lingkup: manifest layar server-driven, verifikasi
JWS, allowlist aksi, pencabutan fitur, cache offline, serta kebijakan App Store
dan Google Play atas konten dinamis/pembaruan kode. Status: **disetujui untuk
pengembangan**; pemilik rilis menandatangani daftar periksa operator sebelum
pengajuan ke toko.

## 1. Model keamanan

| Kontrol | Implementasi | Hasil |
|---|---|---|
| Tanda tangan manifest | JWS compact EdDSA (`POSTREN_SSO_SIGNING_KEY`), `kid` di header + JWKS `GET /api/v1/public/sso/jwks`; klien memverifikasi tanda tangan, `kid`, dan kesamaan payload JWS dengan `manifest.payload` sebelum merender. Tanda tangan salah, payload dipalsukan, kunci tak dikenal, atau manifest tanpa tanda tangan saat `kid` dikirim → `ManifestError` dan manifest ditolak. | Lulus uji unit `sdui.test.ts` (5 uji manifest) |
| Versi renderer | Klien mengirim `renderer_version=1`; server menolak versi lain (`RENDERER_UNSUPPORTED`); klien menolak manifest dengan `renderer_version` tak dikenal. | Lulus uji unit + uji DB `mobile_bootstrap` |
| Allowlist aksi | Setiap GET/mutasi dari manifest wajib cocok `METHOD /path` pada `allowlist` layar yang ditandatangani (`{id}` satu segmen, nilai di-encode); aturan tanpa allowlist ditolak saat validasi manifest. | Lulus uji unit allowlist/path + validasi manifest JSON |
| Otorisasi server | Semua request tetap membawa token sesi dan melewati guard/izin server; klien hanya menyembunyikan/menampilkan menu (D-08). Endpoint tulis inti tetap ber-guard + audit. | `check_endpoint_guards.py` 207/207 + 179/179 |
| Pencabutan fitur | Kebijakan `enabled=false`, `min_app_version`, atau penarikan baris di `core_mobile_feature_policies` menghapus layar dari manifest pada sinkron berikutnya; TTL cache 300 dtk membatasi umur manifest lama saat perangkat online. Tidak ada kode yang diunduh untuk pencabutan. | Uji DB `bootstrap_memfilter_fitur_dan_kebijakan_merek` |
| Cache offline | Amplop berversi `postren_bootstrap_v2` di SecureStore berisi bootstrap + manifest terverifikasi + ETag + waktu kedaluwarsa. Offline memakai cache terakhir; manifest tidak diverifikasi ulang dari sumber tak terpercaya. | Uji unit TTL + alur `loadBootstrap` |
| ETag/304 | Server menghitung ETag dari isi bootstrap (kecuali `server_time`), membalas `304` untuk `If-None-Match` yang cocok, dan menetapkan `Cache-Control: private, max-age=300`. | Uji DB `manifest_ditandatangani_bila_kunci_tersedia` |

## 2. Kebijakan toko (D-08)

- **App Store Review Guideline 2.5.2** (kode yang diunduh/dieksekusi): manifest
  SDUI hanya JSON deklaratif yang merangkai komponen yang sudah ada di biner
  (`list`, `detail`, `form`, `dashboard`, `approval`, `scan`); tidak ada kode
  eksekusi baru yang diunduh. Pembaruan OTA `expo-updates` dibatasi untuk
  perbaikan dalam lingkup fitur yang sudah ditinjau dan ditandatangani kode.
- **App Store 3.1.1 / Google Play Payments**: tidak ada pembelian di dalam
  aplikasi, harga, atau tautan pembelian; lisensi dijual ke lembaga di luar
  aplikasi (B2B).
- **Google Play Device and Network Abuse / Deceptive Behavior**: konten dinamis
  berasal dari server lembaga yang terautentikasi, diverifikasi tanda tangan
  Ed25519, dan setiap aksi tetap melalui otorisasi server; tidak ada pemuatan
  WebView atau skrip jarak jauh.
- **Data & privasi**: token disimpan di SecureStore; cache bootstrap tidak
  memuat token; `install_id` hanya pengenal acak untuk rollout; kapabilitas
  native dilaporkan eksplisit dan fitur yang membutuhkannya disembunyikan bila
  tidak tersedia.

## 3. Risiko tersisa & daftar periksa operator

1. Bila `POSTREN_SSO_SIGNING_KEY` tidak diatur, server mengirim manifest tanpa
   tanda tangan (mode dev). **Produksi wajib** mengatur kunci dan memverifikasi
   `GET /api/v1/public/sso/jwks` mengembalikan kunci dengan `kid` yang sama.
2. Cache offline saat ini menyimpan bootstrap + manifest (daftar layar/konfigurasi);
   data daftar/form tidak di-cache, sehingga layar tampil offline tetapi data
   baru memerlukan koneksi. Bila produk meminta data offline, tambahkan cache
   respons per layar dengan TTL dan pengosongan saat keluar (lanjutan terpisah).
3. Build EAS, sertifikat penandatanganan OTA, dan uji perangkat nyata belum
   dijalankan di lingkungan ini (tidak ada build sesuai arahan; butuh
   `EXPO_TOKEN`, `EAS_PROJECT_ID`, secret sertifikat).
4. Peninjauan hukum/operator atas teks kebijakan privasi dan klasifikasi umur
   aplikasi dilakukan sebelum pengajuan pertama ke App Store/Google Play.
