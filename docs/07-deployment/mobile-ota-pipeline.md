# Pipeline Rilis & Pembaruan Aplikasi Mobile (F5.04)

Dokumen ini melengkapi `deployment-guide.md` §4: tiga tingkat pengiriman
perubahan aplikasi mobile dan kendali superadmin atas fitur, kanal, dan rollout.

| Tingkat | Yang berubah | Jalur | Tanpa rilis toko |
|---|---|---|---|
| A. Layar server-driven | Menu/layar, fitur aktif, tema, terminologi | `GET /api/v1/mobile/bootstrap` | Ya |
| B. Pembaruan JS (OTA) | Perbaikan/ubah UI JavaScript & aset | `expo-updates` via channel EAS | Ya |
| C. Kapabilitas native | Modul native baru (mis. NFC) | Build ulang lewat pabrik white-label + rilis toko | Tidak |

## 1. Bootstrap & kebijakan fitur (F2.10, F5.04)

Aplikasi memanggil `GET /api/v1/mobile/bootstrap` dengan `app_version`,
`runtime_version`, `platform`, `channel`, `capabilities` (dipisah koma),
`install_id`, dan merek terkunci. Respons berisi fitur/layar yang berlaku,
alasan penyembunyian (`MODULE_NOT_INSTALLED`, `CAPABILITY_MISSING`,
`FEATURE_DISABLED`, `MIN_APP_VERSION`, `ROLLOUT`), tema, terminologi, manifest
layar bertanda tangan JWS EdDSA (`EDUTREN_SSO_SIGNING_KEY`), serta kebijakan
pembaruan.

Superadmin/Admin mengatur di **Admin → Aplikasi mobile** (`/mobile`) atau
langsung ke API:

- `GET/PUT /api/v1/mobile/feature-policies`, `DELETE /api/v1/mobile/feature-policies/{id}`
  — baris `core_mobile_feature_policies` per ruang kerja, opsional per merek,
  modul, peran, `min_app_version`, `rollout_percent`, dan channel. Baris paling
  spesifik menang; menghapus baris mengembalikan fitur ke bawaan modul.
- `GET/PUT /api/v1/mobile/ota-channels`, `DELETE /api/v1/mobile/ota-channels/{id}`
  — baris `core_mobile_ota_channels` per merek/platform/channel.

Perubahan berlaku pada panggilan bootstrap berikutnya (aplikasi menyimpan
salinan terakhir di SecureStore untuk kondisi offline).

**Kapabilitas native (F5.04)** ditentukan saat build lewat
`EXPO_PUBLIC_MOBILE_CAPABILITIES` (workflow: input `capabilities`, bawaan
`camera,location`). Pabrik white-label mengisi `camera,location,nfc` untuk merek
yang memasang modul NFC. Server tidak pernah mengirim fitur yang kapabilitasnya
tidak dilaporkan; aplikasi menampilkan pesan alasannya.

## 2. Layar server-driven, manifest, dan cache offline (F5.04)

- **Manifest layar**: definisi layar ada di
  `backend/crates/edutren-identity/src/mobile_manifest.json` (dikompilasi ke inti)
  dan dikirim di `manifest.payload`; `screens` pada manifest hanya memuat fitur
  yang lolos kebijakan/rollout/kapabilitas. Menambah layar baru (mis.
  `my_invoices` daftar tagihan anak) cukup menambah entri di berkas itu —
  aplikasi merender dari manifest tanpa rilis toko.
- **Siapa melihat apa**: tiap layar punya `audience` (`ALL`, `STAFF`,
  `INSTITUTION_STAFF`, `PORTAL`) dan bila perlu `needs` (izin peran). Server hanya
  mengirim layar yang cocok dengan peran dan yang modulnya aktif di ruang kerja itu
  (K-90).
- **Renderer SDUI v1**: `components/SduiScreen.tsx` di repositori privat `edutren-mobile`
  merangkai komponen tetap di biner untuk layar `list`, `detail`, `form`,
  `dashboard`, `approval`, dan `scan` native. Semua layar data memakai SDUI; `absen`
  (lokasi), `ecard` (kartu QR), dan `sign` tetap native dengan deklarasi `capabilities` di manifest. Klien mengirim
  `renderer_version=1`; server menolak versi lain (`RENDERER_UNSUPPORTED`) dan
  klien menolak manifest dengan `renderer_version` yang tidak dikenal.
- **Tanda tangan JWS**: manifest ditandatangani EdDSA dengan kunci SSO
  (`EDUTREN_SSO_SIGNING_KEY`/`EDUTREN_SSO_KEY_ID`). Klien mengambil JWKS dari
  `GET /api/v1/public/sso/jwks`, memverifikasi tanda tangan + `kid` + payload
  yang sama dengan `manifest.payload`, dan menolak manifest bertanda tangan
  salah atau tanpa tanda tangan saat `kid` ada. Tanpa kunci, manifest dev tidak
  bertanda tangan (jangan dipakai di produksi).
- **Allowlist aksi**: setiap request SDUI (muat data, submit form, aksi baris)
  wajib cocok dengan aturan `METHOD /path` (`{id}` = satu segmen) pada
  `allowlist` layar yang ditandatangani; nilai placeholder di-encode. Otorisasi
  dan audit tetap ditegakkan server. Validasi form memakai `schema` di manifest.
- **Cache berversi + ETag + TTL**: bootstrap dibalas `ETag` dan
  `Cache-Control: private, max-age=300`; klien menyimpan amplop berversi
  (`edutren_bootstrap_v2`) berisi bootstrap + manifest terverifikasi + ETag +
  kedaluwarsa, mengirim `If-None-Match` (server membalas `304` bila sama), dan
  memakai cache segar sampai TTL habis. Saat offline, bootstrap/manifest
  terakhir tetap dipakai dan layar terakhir tampil dengan penanda mode offline;
  data jaringan memerlukan koneksi. Kebijakan yang dicabut hilang pada sinkron
  berikutnya (paling lambat setelah TTL habis bila perangkat online).
- **Tinjauan keamanan & kebijakan toko**: lihat
  `docs/07-deployment/mobile-security-review.md` (D-08).

## 3. Pembaruan OTA terkontrol (F5.04)

- **Runtime version**: `app.config.ts` memakai policy `appVersion`; OTA hanya
  masuk ke build dengan versi kompatibel. Naikkan `version` di `app.json` saat
  modul native berubah agar tidak berbagi `runtimeVersion` dengan build lama.
- **Channel per merek**: workflow menulis `BRAND_UPDATE_CHANNEL` (bawaan
  `brand-<slug>`) ke `eas.json` sebelum build; `eas update` memakai channel yang
  sama. Jangan menerbitkan ke channel merek lain.
- **Rollout bertahap & rollback**: atur `rollout_percent` (mis. `10`) dan
  `is_active` pada baris `core_mobile_ota_channels` merek/platform terkait.
  Bootstrap menghitung bucket deterministik dari `install_id`; `available`
  hanya `true` bila kanal aktif dan perangkat termasuk persentase. Rollback:
  set `is_active = false` (atau `DELETE` baris) — perangkat berhenti menerima
  pembaruan tanpa menghapus riwayat audit.
- **Penandatanganan kode**: isi secret `EXPO_UPDATES_CODE_SIGNING_CERTIFICATE_BASE64`
  (PEM X.509 ter-encode base64). Workflow menulis sertifikat ke
  `assets/updates-certificate.pem`, menyetel
  `EXPO_UPDATES_CODE_SIGNING_CERTIFICATE`, dan `app.config.ts` memasang
  `updates.codeSigningCertificate` + `codeSigningMetadata` (`keyid` dari
  `EXPO_UPDATES_CODE_SIGNING_KEY_ID`, bawaan `main`). Bila terpasang, semua
  pembaruan wajib bertanda tangan; `eas update` menandatangani dengan kunci
  yang cocok.

## 4. Pemeriksaan sebelum rilis

1. `bun run check-types` di `frontend/apps/mobile` (atau `tsc --noEmit`).
2. Workflow **Whitelabel Mobile Factory**: `publish_update=false` untuk rilis
   toko, `publish_update=true` untuk OTA. Verifikasi config memastikan
   `runtimeVersion.policy = appVersion`, plugin `expo-updates`,
   `extra.mobileCapabilities`, dan sertifikat penanda tangan bila secret diisi.
3. Uji bootstrap di perangkat: fitur yang dimatikan kebijakan merek hilang pada
   sinkron berikutnya; perangkat tanpa NFC tidak melihat fitur NFC dan menerima
   pesan; versi di bawah `min_app_version` menerima `update.required = true`.

## Pemberitahuan push

Aplikasi mendaftarkan token Expo ke `POST /api/v1/notifications/push-tokens` setelah
masuk dan menghapusnya saat keluar. Server mengirim lewat outbox ke Expo Push Service
(`EDUTREN_PUSH_URL` untuk mengganti alamatnya, `EXPO_ACCESS_TOKEN` bila proyek Expo
mewajibkannya). Agar pesan sampai ke HP Android, build membutuhkan
`google-services.json` (secret `GOOGLE_SERVICES_JSON`) dan kredensial FCM V1 di EAS; iOS
membutuhkan kunci APNs di EAS.
