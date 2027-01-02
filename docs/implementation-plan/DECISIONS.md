# DECISIONS — Keputusan yang Berlaku

Berkas ini hanya memuat keputusan yang **masih berlaku**. Keputusan lama yang sudah digantikan dihapus pada konsolidasi 2026-12-19 (lihat [Riwayat konsolidasi](#riwayat-konsolidasi)). Bila kode dan berkas ini berbeda, kode yang benar; perbaiki berkas ini lewat tugas yang sedang dikerjakan.

## Aturan

1. **Status**:
   - `DIPUTUSKAN`: mengikat; belum atau baru sebagian terlaksana di kode.
   - `DITERAPKAN`: mengikat dan sudah terlaksana di kode.
   - `REKOMENDASI`: asumsi kerja. Konfirmasi pemilik sebelum tugas terkait ditandai DONE.
   - `DICATAT`: fakta atau celah yang dicatat, belum menjadi keputusan.
2. **Mengubah keputusan**: tambahkan entri baru dengan nomor berikutnya (`K-68`, `K-69`, …) dan baris `Menggantikan: <ID>`. Hapus entri lama pada konsolidasi berikutnya dan catat di Riwayat konsolidasi. Nomor tidak dipakai ulang.
3. **Rujukan kode** memakai nomor ini (`K-51`, `K-53`, `K-60`, …). Nomor yang masih dirujuk kode tidak boleh dihapus tanpa memperbarui kodenya.
4. **Tautan ke tugas** memakai ID rencana `F<fase>.<nomor>` di `TASKS.md`. Celah yang diterima selalu menyebut tugas yang menutupnya.
5. Pada 2026-12-09 pemilik **mendelegasikan** keputusan teknis yang belum diputuskan ke rekomendasi terbaik dan teraman. Entri bertanda "(delegasi)" diputuskan atas dasar itu dan dapat diganti pemilik kapan pun.

Prinsip pemilihan, berurutan:
1. Keamanan dan kepatuhan hukum (UU 27/2022 PDP).
2. Paling sedikit komponen yang harus dioperasikan.
3. Dapat dibalik tanpa kehilangan data.
4. Konsisten dengan model produk K-67.

## Ringkasan

| ID | Topik | Status | Tugas terkait |
|---|---|---|---|
| **A. Model produk dan pemasangan** | | | |
| K-67 | Model produk: bebas dipakai, satu instalasi satu ruang kerja, modul gratis dan lepas-pasang, lintas server dan domain | DIPUTUSKAN (pemilik) | F2.01–F2.10, F3.07, F6.01, F6.02 |
| D-11 | Target produksi hanya Linux Ubuntu/Debian (systemd) | DIPUTUSKAN (pemilik) | F6.01 |
| D-09 | Satu database per instalasi, skema per modul, RLS per tenant | DITERAPKAN | F1.03, F1.04 |
| D-10 | Distribusi: biner/`.deb` bertanda tangan dan image Docker | DIPUTUSKAN | F6.01–F6.03 |
| K-46 | Token lisensi Ed25519 diverifikasi luring, status dicek daring | DITERAPKAN | F2.02 |
| K-47 | Satu token lisensi untuk satu IP server | DITERAPKAN | F2.02 |
| D-08 | Mobile: aplikasi resmi gratis, white-label berbayar, SDUI deklaratif | DITERAPKAN | F2.09, F2.10, F5.04 |
| K-48 | Navigasi dari manifest, URL publik Inggris, kunci lisensi wajib di produksi, pemeriksaan kesiapan | DITERAPKAN | F1.01 |
| **B. Platform modul** | | | |
| D-01 | Modul pihak ketiga ditunda; standar isolasi berlaku sejak awal | DIPUTUSKAN (pemilik) | — |
| D-02 | Runtime modul sidecar lewat abstraksi runner | DIPUTUSKAN (pemilik) | F3.05, F3.06 |
| K-45 | `EMBEDDED` bawaan satu server; sidecar per modul bila perlu isolasi | REKOMENDASI | F3.06, F6.06 |
| D-03 | Pasang biner modul: superadmin; aktifkan modul: admin ruang kerja | DITERAPKAN (delegasi) | F2.01 |
| K-06 | Satu modul Academic adaptif per rumpun lembaga | DITERAPKAN (delegasi) | F4.02 |
| K-25 | Dependensi manifest mengikuti tabel target dokumen 09 §9 | REKOMENDASI (delegasi) | F3.04 |
| K-26 | Tanda tangan paket/index modul wajib | DITERAPKAN (delegasi) | F3.08 |
| K-69 | Tanda tangan image container ditunda: deploy wajib by digest; keputusan skema sebelum F6.02/F7.03 | DITERIMA SEMENTARA (perlu keputusan pemilik) | F3.08, F6.02, F7.03 |
| K-70 | Absensi wajah: tunda; pencocokan wajah hanya di perangkat bila kelak dilanjutkan (K-68) | REKOMENDASI (perlu keputusan pemilik) | F4.15 |
| K-71 | CBT mode LAN: lanjut bertahap (paket terenkripsi, transportasi, uji) | REKOMENDASI (perlu keputusan pemilik) | F4.15 |
| K-72 | Generator AI perangkat ajar: tunda sampai penyedia dan kebijakan kirim data diputuskan | REKOMENDASI (perlu keputusan pemilik) | F4.15 |
| K-27 | Kapabilitas platform opsional; cache registri modul TTL 5 detik | DITERAPKAN (delegasi) | F1.08 |
| K-28 | Matriks kecocokan modul dan jenis lembaga | REKOMENDASI (delegasi) | F4.02 |
| K-29 | Grup modul sebagai data; setiap operasi modul dicatat | DITERAPKAN (delegasi) | — |
| K-30 | Scheduler ber-kunci DB; notifikasi lewat outbox | DITERAPKAN (delegasi) | F4.12 |
| K-31 | Driver runtime ditentukan data penempatan, bukan kode modul | DITERAPKAN (delegasi) | F3.07, F3.10 |
| K-32 | Registry migrasi modul dan pemetaan `legacy` | DITERAPKAN (delegasi) | F3.09 |
| K-33 | Format arsip modul NDJSON dan kebijakan hapus permanen | DITERAPKAN (delegasi) | F2.03, F2.04 |
| K-43 | Tingkat kepercayaan manifest ditegakkan di preflight dan runtime | DITERAPKAN | F3.05, F3.10 |
| K-49 | E-Vote modul sendiri dengan nama tabel lama | DITERAPKAN | — |
| **C. Domain, identitas, dan akses** | | | |
| K-34 | Pengikatan domain ber-target dan validasi Host | DITERAPKAN (delegasi) | F2.06 |
| K-50 | Halaman `/domain` tiga langkah | DITERAPKAN | F2.06 |
| K-35 | SSO: IdP OIDC minimal di inti dan klien IdP eksternal | DITERAPKAN (delegasi) | F1.10 |
| K-36 | Akun layanan berkunci API dan MFA TOTP | DITERAPKAN (delegasi) | F1.07 |
| K-23 | Entitas orang: person kernel, peran, tautan identitas | DITERAPKAN (delegasi) | F2.04 |
| K-24 | NIK sebagai kunci orang lintas modul | DITERAPKAN (pemilik) | F1.06 |
| K-57 | Peran kustom dapat ditugaskan; Akses fitur ditegakkan server | DITERAPKAN | F2.05 |
| K-58 | Satu pengguna memegang banyak peran pada satu ruang kerja | DITERAPKAN | F2.05 |
| K-59 | Katalog peran `/users`: hanya peran inti dan peran kustom | DITERAPKAN | F2.05, F4.06 |
| **D. Data dan privasi** | | | |
| D-07 | Retensi per kategori data dan anonimisasi | DIPUTUSKAN (delegasi) | F1.06 |
| K-68 | Sidik jari: pencocokan di perangkat, server hanya menyimpan hash ID pendaftaran; template/gambar ditolak | DITERAPKAN (delegasi) | F1.11, F4.07 |
| K-37 | Berbagi data Yayasan–lembaga: katalog manifest, kebijakan dua sisi, gateway pemilik | DITERAPKAN (delegasi) | F4.01 |
| **E. Antarmuka** | | | |
| K-40 | Token desain di `@edutren/ui`; komponen baku tetap di kit web | DITERAPKAN (delegasi) | F5.01 |
| K-52 | Aktivasi tahun ajaran/semester dan slug URL berbahasa Inggris | DITERAPKAN | F2.07 |
| K-55 | Pilihan jenis kelamin pada form dan parser CHECK bersyarat | DITERAPKAN | F4.06 |
| **F. Aturan domain bisnis** | | | |
| K-51 | Batas tugas Admin Yayasan, penomoran per jenis dokumen, tanpa kode demo | DITERAPKAN (lewat K-53) | F2.08 |
| K-53 | Penomoran satu sumber, settings berdaftar putih, skala modul Yayasan | DITERAPKAN | F4.08 |
| K-54 | Helper bersama, satu jalur tulis per tabel berinvarian, satu pintu per layar | DITERAPKAN | F3.03 |
| K-56 | Nomor statistik per jenis lembaga dan warisan modul Yayasan | DITERAPKAN | F4.02 |
| K-74 | Merek aplikasi diatur di dashboard dan diterima lewat lisensi | DISETUJUI (pemilik) | F2.09 |
| K-60 | Data dasar akademik dikelola Yayasan dan diturunkan ke lembaga | DITERAPKAN | F4.02 |
| K-61 | Lembaga di bawah Yayasan hanya membaca data dasar akademik (mapel dikecualikan, K-75) | DITERAPKAN | F4.02 |
| K-75 | Katalog mapel per kurikulum; Yayasan memilih lembaga penampil | DISETUJUI (pemilik) | F4.02 |
| K-76 | Item tagihan dengan penerima gabungan dan terbit otomatis | DISETUJUI (pemilik) | F4.08 |
| K-77 | Papan jadwal dan form dalam dialog | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F4.02 |
| K-78 | Kolom yang boleh diubah, satu catatan rombel, dan data milik sendiri di portal | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F4.02 |
| K-79 | Catatan petugas ditulis lewat endpoint modul, bukan jalur admin | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F4.02, F4.04 |
| K-80 | Toko punya satu angka stok dan jurnal sendiri; surat dan ujian dikerjakan dari portal | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F4.02, F4.04 |
| K-81 | Toko punya area sendiri; menu mengikuti pekerjaan, bukan status pegawai | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F4.02 |
| K-82 | Shift kasir ditutup dengan hitungan laci; nilai punya izin sendiri di server | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F4.02, F4.04 |
| K-83 | Penitip dibayar dari layar toko; struk kasir; pembatalan setelah tutup shift dicatat | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F4.02, F4.03 |
| K-84 | Uang diterima dan kembalian di kasir; utang titipan lama dicatat manual; logo dan tinggi kerangka seragam | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F4.02, F4.03 |
| K-85 | Kuitansi bernomor per pembayaran dengan QR verifikasi; cetak jadwal satu lembaga, per kelas, dan per guru | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F4.02, F4.07 |
| K-86 | Lupa kata sandi lewat email; admin mereset lewat link sekali pakai | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F1.07 |
| K-87 | Google Workspace per yayasan dan per lembaga | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F4.12 |
| K-88 | Daftar modul aplikasi dan situs sama, dijaga uji | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F0.10 |
| K-89 | Cadangan ruang kerja memuat semua modul, dijaga uji | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F0.10 |
| K-90 | Push ke HP lewat Expo; menu HP ditentukan server per peran | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F4.12, F5.04 |
| K-91 | Presensi mandiri pegawai wajib di sekitar lembaga | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F4.12 |
| K-92 | Modul berbayar dan aplikasi mitra dari situs ditegakkan di instalasi | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F0.10 |
| K-93 | Pendaftar daring menjadi siswa lewat satu alur; webhook benar-benar dikirim | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F4.12 |
| K-94 | Demo hanya dijanjikan bila server demo ada | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F0.10 |
| K-95 | Compose hanya meminta alamat situs | BERLAKU (permintaan pemilik; rincian dari pelaksana) | F6.02 |
| K-96 | Image API tanpa biner modul terpisah | BERLAKU (disetujui pemilik) | F6.02 |
| K-97 | Pembersihan berkas dan kode tak terpakai | BERLAKU (disetujui pemilik) | — |
| K-98 | Image, biner, dan deploy hanya saat rilis | BERLAKU (perintah pemilik) | — |
| K-42 | Nilai akhir dari kebijakan remedial; sumber CBT/LMS lewat port academic | DITERAPKAN | F4.03 |
| K-19 | Akses kasus BK | DITERAPKAN (delegasi) | F4.04 |
| K-62 | Form pegawai membedakan Guru/Tendik; detail persetujuan terbaca | DITERAPKAN | F4.06, F4.08 |
| K-64 | GTK/Siswa: detail baris, satu NIK satu orang per Yayasan, pesan SK | DITERAPKAN | F4.06 |
| K-65 | Ubah/status GTK-Siswa lewat rute modul; notifikasi approval tertahan | DITERAPKAN | F4.06 |
| K-66 | Kepegawaian: klasifikasi, registri SK, penugasan, unit kerja, portal, impor | DITERAPKAN | F4.06 |
| K-10 | Port gateway pembayaran netral penyedia | DIGANTIKAN oleh K-127 | F4.07 |
| K-20 | Denda sebagai `BIGINT *_minor` | DITERAPKAN (delegasi) | F4.07 |
| K-21 | Tarif BPJS/PPh 21 sebagai data berlaku-tanggal | DITERAPKAN (delegasi); nilai tarif belum diverifikasi | F4.06, F4.07 |
| K-41 | Keuangan: jurnal otomatis, tagihan induk, gateway sandbox, POS harga master | DITERAPKAN | F4.07 |

---

## A. Model produk dan pemasangan

### K-67 — Model produk
- **Status**: DIPUTUSKAN (pemilik, 2026-12-19).
- **Isi**:
  1. **Bebas dipakai.** Tidak ada fitur yang dikunci pembayaran kecuali aplikasi mobile bermerek sendiri (white-label).
  2. **Lisensi gratis tetap wajib.** Token `EDT1` dari `edutren-console` diminta saat membuat Yayasan atau lembaga mandiri (K-46, K-47) dan diterbitkan gratis. Klaim `limits` tidak boleh membatasi modul atau fitur.
  3. **Satu instalasi = satu ruang kerja**: satu Yayasan dengan lembaga di bawahnya tanpa batas, **atau** satu lembaga mandiri. Penguncian ada di `org/mod.rs` (`WORKSPACE_CREATION_LOCK`). Tidak ada SaaS multi-yayasan dalam satu instalasi.
  4. **Instalasi Yayasan: seluruh data terikat ke Yayasan**, termasuk data lembaga di bawahnya dan profil orang (K-64). Lembaga di instalasi Yayasan selalu `MANAGED`; lembaga di instalasi sendiri `STANDALONE`. Tidak ada status ketiga dan tidak ada alur gabung/lepas di dalam satu instalasi.
  5. **Lembaga yang keluar** dari Yayasan: Yayasan mengekspor arsip lembaga itu, lalu lembaga mengimpornya ke instalasi mandiri baru (F2.03, F2.04).
  6. **Pemasangan resmi** lewat biner (`edutren-server install`, unit systemd, kelak `.deb`) **atau** image Docker (gateway, web, node modul). Keduanya didukung setara.
  7. **Semua modul gratis.** Tidak ada kuota modul atau entitlement berbayar (tabel `core_workspace_entitlements` dihapus migrasi `20261210000093`). **Aplikasi mobile resmi gratis.** White-label (nama, logo, publikasi toko atas nama lembaga) layanan berbayar di luar aplikasi.
  8. **Lepas-pasang modul bebas selama modul belum punya data** di ruang kerja itu. Bila ada data: copot ditolak dengan pesan yang menyebut jumlah data, nonaktifkan tetap boleh (menu hilang, data tetap). Copot baru boleh setelah data diarsipkan dan dihapus (`/apps/{code}/archive` lalu `/purge`). Aturan prasyarat (`MODULE_DEPENDENT_ACTIVE`) dan skala (`MODULE_NOT_APPLICABLE`, K-53/K-60) tetap berlaku.
  9. **Satu pengguna, satu akun, banyak peran** di Yayasan, lembaga, dan portal (K-58); berpindah konteks tanpa login ulang.
  10. **Modul dapat dipisah ke server lain** lewat penempatan `REMOTE` (node modul), dipasang dengan biner atau image Docker.
  11. **Domain**: satu domain untuk semua, atau domain/subdomain per modul (mis. `cbt.domain.example`) lewat `core_domain_bindings` target `MODULE`, dengan sesi tunggal lintas subdomain.
  12. **Bahasa**: semua UI dan teks yang tampil ke pengguna berbahasa Indonesia. URL, identifier kode, dan kode galat berbahasa Inggris.
- **Sudah terlaksana**: penghapusan entitlement modul/mobile dan `subscription_tier`, modul `federation`, status `AFFILIATED`, tautan yayasan–lembaga dan token integrasi (`20261210000093_k67_cleanup.sql`); gerbang merek mobile (`BRAND_TENANT_MISMATCH`, `middleware.rs::load_brand_slug`); rute `/pegawai/*` menjadi `/employees/*`.
- **Belum terlaksana**: copot dengan pemeriksaan data (F2.01), lisensi tanpa batas modul (F2.02), ekspor/impor lembaga (F2.03, F2.04), uji satu akun banyak peran (F2.05), domain per modul ujung-ke-ujung (F2.06), gerbang bahasa (F2.07), white-label (F2.09), mobile resmi (F2.10), node modul lintas server (F3.07), pemasang biner (F6.01), image Docker lengkap (F6.02).
- **Celah yang diterima**: pembuatan ruang kerja butuh token dari console; bila `EDUTREN_LICENSE_ACTIVATE_URL` diisi, juga butuh internet saat aktivasi.
- **Tambahan 2026-12-21 (permintaan pemilik: hapus yang tidak sesuai `edutren-website`)**: harga dan layanan berbayar mengikuti `edutren-website/packages/data/pricing.json`. Self-hosted gratis selamanya; berbayar: Edutren managed (dikelola tim Edutren, per tahun untuk kuota pengguna) dan layanan tambahan aplikasi mobile (UI kustom, publikasi di akun Play Store lembaga). Butir 1 dan 7 dibaca bersama tambahan ini: tidak ada fitur aplikasi yang dikunci pembayaran. Token lisensi (butir 2) berasal dari dashboard Edutren, lihat tambahan K-46.

### D-11 — Platform target
- **Status**: DIPUTUSKAN (pemilik).
- **Isi**: produksi hanya Ubuntu LTS dan Debian stabil dengan systemd. Pengembangan boleh di sistem lain, tetapi tidak ada skrip atau dukungan produksi untuk Windows/macOS.

### D-09 — Model database
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. Satu database PostgreSQL per instalasi. Tabel modul di skema `m_<modul>`; skema `public` hanya tabel inti `core_*` dan `_sqlx_migrations`. Daftar skema: `MODULE_SCHEMAS` di `backend/crates/edutren-core/src/db.rs`.
  2. RLS per tenant: role aplikasi `edutren_app` (DML, `NOBYPASSRLS`) untuk `DATABASE_URL`, role `edutren_migrator` (pemilik skema) untuk `MIGRATION_DATABASE_URL`, `FORCE ROW LEVEL SECURITY` di semua tabel ber-RLS.
  3. Konteks tenant diisi per checkout koneksi dari klaim JWT (`tenant_scope` → `app.current_*`). Rute publik memakai `public_scope`; migrasi berjalan di scope bypass.
  4. Karena satu instalasi satu ruang kerja (K-67), RLS memisahkan lembaga di dalam satu Yayasan. Pelanggan yang butuh isolasi fisik memakai instalasi sendiri.
  5. Pengecualian transaksi sistem (`begin_system_tx`, F1.04, disetujui pemilik 2026-12-20) hanya untuk pembacaan yang memang lintas ruang kerja atau terjadi sebelum konteks diketahui: penentuan merek (`fetch_brand_slug`) dan host, status setup publik, keanggotaan milik pengguna sendiri (`fetch_user_contexts`, `mfa::required_by_policy`, dibatasi `user_id`), serta pemeriksaan keunikan lintas ruang kerja (`brand_slug`, hostname binding domain). Pembacaan data milik ruang kerja sendiri memakai konteks tenant (`begin_tenant_tx`/`scope_tx`).
  6. Migrasi modul dijalankan peran migrasi. Setelah migrasi modul diterapkan, runner memberi `edutren_app` USAGE dan DML atas skema `m_<modul>` (sama dengan skema bawaan), sehingga paket yang dipasang saat runtime tetap terbaca aplikasi (`migrate::grant_module_schema`).
- **Alasan**: satu jalur kode, satu runner migrasi, pengoperasian sederhana.
- **Celah yang diterima**: 112 pembacaan ulang tanpa predikat scope (`tools/check/scope_debt.json`, F1.03). RLS 4 tabel inti ber-scope (`core_context_memberships`, `core_mobile_brand_configs`, `core_workspace_domains`, `core_workspace_modules`) ada di migrasi `20261210000095`; diterapkan di basis data test dan `edutren_dev` (dev: otomatis oleh migrasi start gateway 2026-12-19 23:50 WIB, dikonfirmasi pemilik 2026-12-20; F1.04).

### D-10 — Distribusi
- **Status**: DIPUTUSKAN (delegasi).
- **Isi**:
  1. Biner gateway dan modul dipasang lewat `edutren-server install` (unit systemd). Paket `.deb` di repositori apt bertanda tangan (`signed-by`) menyusul (F6.03).
  2. Image Docker/OCI resmi untuk gateway, web, dan node modul setara dengan biner (K-67 butir 6). Modul tingkat kepercayaan 2 hanya sebagai image bertanda tangan dengan digest tersemat (K-43).
  3. Manifest modul otoritatif dan diverifikasi gateway sebelum aktivasi.
  4. Kunci penandatanganan disimpan luring/HSM. CI memakai subkey bermasa berlaku terbatas.

### K-46 — Token lisensi
- **Status**: DITERAPKAN (2026-12-17).
- **Isi**:
  1. **Penerbit terpisah**: token diterbitkan `edutren-console` (repo sebelah, Rust Axum + PostgreSQL + SvelteKit), bukan platform. Penerbitan otomatis dan gratis setelah akun dibuat, email diverifikasi, dan pengguna masuk.
  2. **Format** `EDT1.<payload_base64url>.<signature_base64url>`; tanda tangan Ed25519 atas `EDT1.<payload>`; klaim `v`, `iss`, `sub`, `org_name`, `org_type`, `iat`, `exp`, `limits`.
  3. **Verifikasi luring wajib**: tanda tangan, versi, penerbit, dan kedaluwarsa diperiksa hanya dengan `EDUTREN_LICENSE_PUBLIC_KEY`, tanpa jaringan.
  4. **Cek daring harian**: job `core.license_status` bertanya ke `EDUTREN_LICENSE_VERIFY_URL`. `REVOKED`/`EXPIRED` disimpan di `core_license_status`. Galat jaringan mempertahankan status terakhir dengan tenggang 30 hari (`EDUTREN_LICENSE_GRACE_DAYS`) sebelum `UNVERIFIED`.
  5. **Tanpa kunci publik**: di `APP_ENV=production` pembuatan ruang kerja ditolak `LICENSE_KEY_NOT_CONFIGURED` (K-48). Di dev/uji token hanya dicek panjangnya (≥ 8 karakter).
- **Alasan**: lisensi tetap terverifikasi saat console mati atau instalasi tanpa internet, tetapi pencabutan tetap efektif. Platform tidak dapat menerbitkan lisensinya sendiri.
- **Kontrak**: `infra/license-contract-test.sh` menguji platform terhadap console.
- **Celah yang diterima**: klaim `limits` belum dipastikan tidak membatasi modul (F2.02); penegakan `REVOKED` baru pada pembuatan ruang kerja (F2.02).
- **Tambahan 2026-12-21 (keputusan pemilik "1": empat jawaban usulan diterima)**: token dari dashboard Edutren (`api.edutren.com`, PASETO `v4.public`, kontrak `edutren-website/docs/LICENSE-API.md`) diterima di samping `EDT1` (`license_console.rs`). (1) `org_name`/`org_type` diambil dari `entity` jawaban aktivasi, bukan dari token. (2) `limits` tidak dipakai untuk token console: satu token = satu Yayasan atau lembaga (K-67). (3) Token `env: development` diterima bila console menerimanya (console membatasi ke domain lokal) dan admin melihat penanda "Mode pengembangan". (4) Protokol: aktivasi `{token, installation_id, domain, app_version, stats}`, heartbeat harian ke `/v1/licenses/heartbeat`, `new_token` disimpan, `lock_after` dicatat. Penguncian instalasi setelah `lock_after` dikerjakan terpisah.
- **Tambahan 2026-12-21 (permintaan pemilik: hapus yang tidak sesuai `edutren-website`)**: token `EDT1` dan penerbit `edutren-console` dihapus; satu-satunya penerbit adalah dashboard Edutren (`api.edutren.com`, PASETO `v4.public`). Butir 1, 2, dan 4 serta kontrak `infra/license-contract-test.sh` tidak berlaku lagi: cek status harian kini heartbeat ke layanan lisensi, `EDUTREN_LICENSE_VERIFY_URL` dan `EDUTREN_LICENSE_GRACE_DAYS` dihapus, `EDUTREN_LICENSE_ISSUER` opsional tanpa nilai bawaan. Butir 3 dan 5 tetap.

### K-47 — Satu token lisensi untuk satu IP server
- **Status**: DITERAPKAN (2026-12-17).
- **Isi**:
  1. Platform memanggil `POST /api/v1/licenses/activate` di console sebelum membuat Yayasan/lembaga. Aktivasi pertama mengisi `bound_ip`, `bound_at`, `bound_hostname`.
  2. Aktivasi atau verifikasi dari IP lain dijawab console `409 LICENSE_IP_MISMATCH`. Platform membatalkan pembuatan ruang kerja dengan `403 LICENSE_IP_MISMATCH`.
  3. IP yang dikirim: `EDUTREN_LICENSE_SERVER_IP` bila diisi, selain itu alamat antarmuka keluar. Console memercayai `x-forwarded-for` hanya dari proksi loopback.
  4. Ikatan disimpan di database console, bukan di klaim token.
  5. Pindah server tidak otomatis: cabut lisensi lama lalu terbitkan yang baru.
- **Celah yang diterima**: bila `EDUTREN_LICENSE_VERIFY_URL`/`EDUTREN_LICENSE_ACTIVATE_URL` kosong, ikatan IP tidak ditegakkan; aktivasi gagal `503 LICENSE_ACTIVATION_UNAVAILABLE` saat console tidak terjangkau; beberapa server di balik NAT yang sama berbagi satu IP.
- **Tambahan 2026-12-21 (permintaan pemilik: hapus yang tidak sesuai `edutren-website`)**: ikatan ke IP server milik token `EDT1` dihapus bersama `EDUTREN_LICENSE_SERVER_IP`. Token dari dashboard Edutren diikat ke `installation_id` oleh layanan lisensi (`LICENSE_BOUND_ELSEWHERE`), sesuai `edutren-website/docs/LICENSE-API.md`.

### D-08 — Aplikasi mobile
- **Status**: DITERAPKAN (delegasi; butir 1 diputuskan pemilik lewat K-67).
- **Isi**:
  1. **Aplikasi mobile resmi gratis** untuk semua instalasi, tanpa langganan dan tanpa gerbang fitur. Klien tanpa header merek diperlakukan sebagai aplikasi resmi.
  2. **White-label berbayar**: aplikasi bermerek lembaga mengirim `x-tenant-brand-id`/`x-brand-app-id`. Nilainya harus cocok dengan `core_mobile_brand_configs.brand_slug` ruang kerja aktif pada baris `store_app` (K-74); lembaga `MANAGED` mewarisi merek Yayasan. Ketidakcocokan dijawab `403 BRAND_TENANT_MISMATCH`. Cache merek di `AppState.brand_slugs` (TTL 60 detik).
  3. **SDUI deklaratif**: fitur tambahan dikirim sebagai JSON yang hanya merangkai komponen yang sudah ada di biner. Manifest ditandatangani JWS EdDSA, diverifikasi klien terhadap JWKS, aksi dibatasi allowlist dan tetap diotorisasi server, cache berversi + ETag + fallback luring. Aplikasi tidak mengunduh kode eksekusi.
  4. OTA `expo-updates` hanya untuk perbaikan dalam lingkup fitur yang sudah ditinjau toko.
  5. **Tidak ada pembelian di dalam aplikasi** dan tidak ada harga atau tautan pembelian. White-label dijual ke lembaga di luar aplikasi.
- **Rujukan**: `backend/crates/edutren-core/src/mobile.rs`, `middleware.rs`, `docs/07-deployment/mobile-security-review.md`.
- **Celah yang diterima**: alur white-label belum teruji ujung-ke-ujung (F2.09); aplikasi resmi belum terbit di toko (F5.04).
- **Tambahan 2026-12-21 (permintaan pemilik: hapus yang tidak sesuai `edutren-website`)**: "white-label berbayar" di sini berarti layanan tambahan aplikasi mobile di situs Edutren (UI kustom aplikasi mobile, publikasi di akun Play Store lembaga). Harga mengikuti `edutren-website/packages/data/pricing.json`.

### K-48 — Navigasi dari manifest, URL publik Inggris, kesiapan produksi
- **Status**: DITERAPKAN (pemilik, 2026-12-18).
- **Isi**:
  1. `ui.web` pada manifest modul adalah sumber menu dan halaman web; registri frontend hanya penimpa visual. Modul bawaan dan paket `.pmod` sama-sama dibaca lewat `GET /api/v1/apps/ui`.
  2. URL publik berbahasa Inggris di akar domain: `/news`, `/admission`, `/repository`, `/journals`, `/careers`. `/verify` dan `/verify/[id]` tidak diubah karena tercetak di QR dokumen.
  3. Di `APP_ENV=production` tanpa `EDUTREN_LICENSE_PUBLIC_KEY`, pembuatan ruang kerja ditolak `LICENSE_KEY_NOT_CONFIGURED`. `/workspace-options` melaporkan `license_signed` dan `license_console_url`.
  4. `GET /api/v1/system/readiness` (superadmin) mengembalikan `production`, `ready`, dan `checks[]` (`key`, `label`, `ok`, `required`, `hint`) tanpa nilai rahasia.
  5. Installer menulis `EDUTREN_LICENSE_PUBLIC_KEY`, `EDUTREN_LICENSE_VERIFY_URL`, `EDUTREN_LICENSE_ACTIVATE_URL`, `EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY`, dan `PUBLIC_APP_URL`, masing-masing dapat ditimpa flag `--license-public-key`, `--license-verify-url`, `--license-activate-url`, `--module-public-key`, `--domain`.
- **Rujukan**: `backend/crates/edutren-core/src/readiness.rs`, `backend/bins/edutren-server/src/installer.rs`, `frontend/apps/web/src/lib/app/setup.ts`.
- **Celah yang diterima**: konfigurasi produksi lain (rahasia JWT bawaan dev, CORS, cookie) belum divalidasi saat start (F1.01).
- **Tambahan 2026-12-21**: URL layanan lisensi dan ID instalasi kini di `/etc/edutren/edutren.toml` (`activate_url`, `dashboard_url`, `installation_id`); `EDUTREN_LICENSE_VERIFY_URL` dan `--license-verify-url` dihapus bersama token `EDT1`.

## B. Platform modul

### D-01 — Modul pihak ketiga
- **Status**: DIPUTUSKAN (pemilik).
- **Isi**:
  1. Modul pihak ketiga baru diterima setelah rilis 1.0 dan setelah semua syarat ini terpenuhi dan disetujui tertulis oleh pemilik:
     - runner container resmi (F3.10) dan tingkat 2 teruji;
     - tanda tangan dan pencabutan kunci (F3.08);
     - lisensi dan aspek hukum katalog;
     - tinjauan keamanan;
     - SDK/API modul berversi.
  2. Sejak awal manifest, tanda tangan, tingkat kepercayaan 0/1/2, dan isolasi berlaku untuk semua modul. Modul resmi diperlakukan seolah pihak ketiga: hanya lewat port/event, tidak menyentuh tabel modul lain.
- **Rujukan**: `docs/system-analysis/08-modular-platform-blueprint.md`, `docs/system-analysis/09-module-manifest-spec.md`.

### D-02 — Runtime modul sidecar
- **Status**: DIPUTUSKAN (pemilik).
- **Isi**: modul dapat berjalan sebagai proses terpisah lewat abstraksi runner (K-31). Produksi: unit systemd `edutren-module@<id>` untuk tingkat 0/1, container untuk tingkat 2. Bawaan instalasi satu server mengikuti K-45.
- **Rujukan**: `docs/system-analysis/11-module-runtime-analysis.md`.

### K-45 — Varian runtime bawaan
- **Status**: REKOMENDASI (hasil ukur 2026-12-16). Konfirmasi pemilik dan pengukuran ulang pada unit sistem (`system.slice`) di F6.06.
- **Isi**:
  1. Bawaan satu server: `EMBEDDED` (memori dan koneksi DB paling kecil, latensi baca terbaik, satu proses).
  2. Sidecar satu unit per modul (`PROCESS`) dipakai bila butuh isolasi kegagalan atau batas tingkat kepercayaan. Biayanya pada uji: sekitar 6× memori dan 5× koneksi DB dibanding embedded.
  3. Unit gabungan multi-modul bukan bawaan sidecar: memori turun, tetapi p95 baca melonjak karena satu pool kecil dipakai banyak modul. Bila dipakai, batasi pada modul jarang dipakai dan naikkan `DATABASE_MAX_CONNECTIONS` (F3.06).
  4. Prasyarat sidecar produksi: PostgreSQL `max_connections` minimal `4 × jumlah modul + pool gateway` (±150 untuk 36 modul). Bawaan PostgreSQL 100 tidak cukup.
- **Celah yang diterima**: pengukuran di `systemd --user` dengan database uji kecil dan beban baca publik saja (F6.06).

### D-03 — Wewenang pemasangan modul
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. **Pasang/upgrade/copot biner atau paket modul** (tingkat instalasi) hanya **superadmin**, karena menjalankan kode baru, mengubah skema, dan dapat memerlukan `edutren-agent` (root).
  2. **Aktifkan/nonaktifkan modul** yang sudah terpasang: admin Yayasan (untuk Yayasan dan lembaga di bawahnya) atau admin lembaga mandiri, dibatasi kecocokan jenis lembaga (K-28) dan skala (K-53, K-60). Lisensi tidak membatasi modul (K-67).
- **Alasan**: memisahkan "menjalankan kode baru" (risiko seluruh instalasi) dari "memakai fitur" (risiko satu ruang kerja).

### K-06 — Satu modul Academic adaptif
- **Status**: DITERAPKAN (delegasi).
- **Isi**: `academic` tetap satu modul dengan profil per rumpun (formal, pesantren/diniyah, non-formal, perguruan tinggi) yang ditentukan kategori lembaga. Fitur PT yang punya integrasi eksternal atau siklus rilis sendiri menjadi modul terpisah: `pddikti_connector`, `repository`, `journal`, `quality_assurance`, `lppm_activities`. Tidak ada `ModuleCode::HigherEd`; rute `/higher_ed` digerbang `ModuleCode::Academic`.
- **Alasan**: rombel/kelas, mata pelajaran/kuliah, dan nilai adalah konsep yang sama; memecahnya menggandakan kode dan data.

### K-25 — Dependensi manifest
- **Status**: REKOMENDASI (delegasi).
- **Isi**: `dependencies.requires/recommends` di manifest mengikuti tabel target dokumen 09 §9, bukan `ModuleCode::depends_on`. Selisih keduanya dicetak `tools/gen/gen_module_manifests.py` dan diselaraskan di F3.04.
- **Alasan**: dokumen 09 menetapkan prasyarat sebenarnya (mis. `expenses` butuh `approvals`, `time_off` cukup `employees`).

### K-26 — Tanda tangan paket dan index modul wajib
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. Paket `.pmod` dan `index.json` ditandatangani Ed25519 dan dapat diverifikasi luring oleh `edutren_pack.py`.
  2. Gateway wajib punya `EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY`. Tanpa kunci, pemasangan ditolak `409 MODULE_ARTIFACT_PUBLIC_KEY_MISSING`; tanda tangan index yang hilang atau tidak cocok ditolak `MODULE_INDEX_SIGNATURE_MISSING`/`MODULE_INDEX_SIGNATURE_INVALID`.
  3. Tidak ada jalur checksum `.sha256` dari origin yang sama. Agen menolak artefak yang tidak tercantum di katalog bertanda tangan.
- **Celah yang diterima**: rotasi dan pencabutan kunci belum ada (F3.08).

### K-69 — Tanda tangan image container ditunda
- **Status**: DITERIMA SEMENTARA (perlu keputusan pemilik sebelum F6.02 dan F7.03).
- **Isi**:
  1. Image Docker/Podman belum ditandatangani pada rilis. `tools/release/sign_image.sh` (cosign) sudah tersedia dan diuji dengan kunci sekali pakai, tetapi belum dipakai di jalur rilis.
  2. Deploy wajib memakai digest (`REPO@sha256:...`), bukan tag. Registry dibatasi aksesnya, dan image hanya di-push dari CI atau mesin rilis.
  3. Skema tanda tangan image diputuskan sebelum F6.02 dan F7.03: (a) cosign dengan kunci ECDSA P-256 terpisah (dua pasang kunci, alat standar), atau (b) Ed25519 yang sudah ada lewat `sign_release.sh` atas digest (satu kunci, skrip sendiri).
- **Alasan**: belum ada deploy produksi dari image dan belum ada remote aktif (F0.12). K-26 mewajibkan tanda tangan untuk paket dan index, bukan image.
- **Rujukan**: `tools/release/sign_image.sh`, `docs/07-deployment/kunci-penandatanganan-offline.md`, `docs/tasks/1797779806_TANDA_IMAGE_KUNCI_OFFLINE_F3_08.md`.
- **Celah yang diterima**: tanda tangan image belum diverifikasi saat deploy. Bila registry atau akun CI diretas, image berbahaya tidak dapat dibedakan dari image sah (F3.08, F6.02, F7.03).

### K-27 — Kapabilitas platform dan cache registri modul
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. Kebutuhan antar modul yang bukan dependensi kode dinyatakan sebagai kapabilitas (`provides`/`requires`) di manifest. Penyedianya modul `kind: platform` (`files`, `notifications`, `payments_gateway`, `webhooks`) tanpa rute/tabel sendiri.
  2. Kapabilitas `optional` tanpa penyedia **menyembunyikan fitur**, bukan menggagalkan pemasangan.
  3. Status modul per ruang kerja disiarkan lewat `pg_notify` dengan cache TTL 5 detik sebagai jaring bila NOTIFY terlewat.
- **Celah yang diterima**: cache merek, izin, dan modul belum diinvalidasi seketika saat konfigurasi berubah (F1.08).

### K-28 — Matriks kecocokan modul dan jenis lembaga
- **Status**: REKOMENDASI (delegasi); konfirmasi pemilik di F4.02.
- **Isi**:
  1. `applies_to` tiap modul mengikuti matriks dokumen 08 §3.3:
     - lima modul PT (`journal`, `lppm_activities`, `pddikti_connector`, `quality_assurance`, `repository`) hanya `HIGHER_ED`;
     - `teaching_modules` tidak untuk PT;
     - `student_affairs` untuk formal dan PT;
     - `boarding` menuntut kapabilitas `boarding`;
     - `industry` menuntut `vocational`.
  2. Label `fit` (`required`, `recommended`, `optional`, `hidden`) hanya mengatur urutan katalog, tidak memblokir.
  3. Matriks diubah di `tools/gen/gen_module_manifests.py` lalu manifest dibangkitkan ulang, tanpa menyentuh kode Rust.

### K-29 — Grup modul dan operasi siklus hidup
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. Komposisi grup (`core_module_groups` + anggota wajib/opsional, `kind` `BUNDLE`/`SUITE`) adalah data dan disaring mesin kecocokan (K-28) saat dipasang.
  2. Setiap perubahan status modul menulis satu baris `core_module_operations` (langkah, hasil, pelaku, galat) dan satu audit domain.
  3. Pemasangan grup all-or-nothing dalam satu transaksi. Pencopotan grup melewati anggota yang masih dibutuhkan dan melaporkannya.
  4. Operasi modul per ruang kerja diserialkan advisory lock. `/apps/bundle/install` tetap "sebisanya" karena bersifat saran.

### K-30 — Scheduler dan notifikasi
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. Job berkala di `core_scheduled_jobs`. Klaim memakai `FOR UPDATE SKIP LOCKED` dengan lease `locked_until`, sehingga beberapa proses tidak menjalankan job yang sama dan proses yang mati kehilangan kuncinya.
  2. Definisi job dari `JobRegistry`. `sync_definitions` tidak menimpa `cron`/`enabled` yang diubah operator. Cron 5 kolom dievaluasi UTC. Job menerima `now` eksplisit. Kegagalan dicatat di `core_job_runs`, diulang dengan backoff 1 menit–1 jam.
  3. Notifikasi in-app satu tabel dengan `dedupe_key` dan preferensi per pengguna per ruang kerja. Email/push lewat `core_integration_outbox` target `notifications` (retry dan dead-letter). Kanal yang belum dikonfigurasi dilewati tanpa galat.
- **Celah yang diterima**: kanal email, push, dan WhatsApp produksi belum lengkap (F4.12).

### K-31 — Driver runtime dari data penempatan
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. Setiap layanan modul punya `runner` di `core_module_placements`: `EMBEDDED` (ikut proses gateway), `PROCESS` (anak proses diawasi), `CONTAINER` (lewat `edutren-agent`), `REMOTE` (node lain lewat `base_url`).
  2. Tanpa baris: `PROCESS` di mode sidecar, `EMBEDDED` di mode embedded. `EMBEDDED` tidak dapat dipilih lewat API penempatan.
  3. `REMOTE` wajib `base_url`; runner lokal wajib tanpa `base_url` (CHECK database dan validasi API).
  4. Anak proses dihidupkan ulang dengan backoff 1–60 detik, maksimal 5 percobaan, lalu `FAILED` beserta alasannya.
- **Celah yang diterima**: driver `CONTAINER` menolak `MODULE_RUNNER_UNSUPPORTED` (F3.10); node `REMOTE` belum punya pemasang dan identitas node (F3.07).

### K-32 — Registry migrasi modul
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. Migrasi inti di `backend/migrations/`, dijalankan `sqlx::migrate!` saat start.
  2. Migrasi modul dari `<EDUTREN_MODULES_DIR>/migrations/<module_id>/NNNN_nama.sql`, satu transaksi per berkas, di bawah `pg_advisory_lock` per modul, dicatat di `core_module_migrations` (`module_id`, `version`, `name`, `checksum`, `legacy`, `applied_at`, `execution_ms`).
  3. Checksum SHA-256 berbeda untuk versi tercatat ditolak `409 MODULE_MIGRATION_CHECKSUM`: perubahan skema harus versi baru.
  4. Migrasi inti lama dicatat `legacy = TRUE` dan dipetakan ke modul pemilik tabel menurut manifest `data.tables`.
- **Rujukan**: `backend/crates/edutren-core/src/migrate/`, `tools/gen/gen_module_migration.py`.
- **Celah yang diterima**: siklus pasang–copot–upgrade belum diuji di instalasi bersih (F3.09).

### K-33 — Arsip modul dan hapus permanen
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. Arsip NDJSON berversi `edutren-archive/1`. Baris pertama manifest (`format`, `module`, `scope_type`, `scope_id`, `exported_at`, daftar `{name, rows, sha256}`); baris berikutnya `{"table", "rows"}`.
  2. Impor memverifikasi format, checksum tiap tabel, dan ruang kerja setiap baris lebih dulu, lalu menulis `ON CONFLICT DO NOTHING` (idempoten).
  3. Hapus permanen hanya setelah ada arsip modul pada ruang kerja itu, dari konteks Yayasan atau superadmin, dan hanya menyentuh tabel modul itu.
  4. Isi arsip disimpan di `core_tenant_archives` (RLS + FORCE).
- **Rujukan**: `backend/crates/edutren-core/src/archive.rs`.
- **Celah yang diterima**: arsip per lembaga lintas semua modul untuk pindah instalasi belum ada (F2.03, F2.04).

### K-43 — Tingkat kepercayaan manifest
- **Status**: DITERAPKAN (2026-12-16).
- **Isi**:
  1. `trust_tier` (0/1/2) wajib di manifest.
     - Tingkat 0 boleh `embedded` hanya dengan `isolation: none`.
     - Tingkat 1 sidecar wajib `isolation`, `data_access`, dan `resources`.
     - Tingkat 2 wajib `isolation: container`, `data_access: api_only`, `image.reference` dengan `@sha256:<64 hex>`, dan `network.egress_mode` `none`/`allowlist`, tanpa `sharing`.
  2. Penegakan:
     - pemasangan paket menolak manifest yang melanggar (`module_trust::validate`);
     - `PUT /system/placements` menolak runner yang tidak cocok (`MODULE_TRUST_TIER_RUNNER`);
     - layanan `isolation: container` tidak pernah dijalankan `ProcessRunner`;
     - `sidecar_env` tidak menyuntikkan `DATABASE_URL` untuk tingkat 2 atau `api_only`.
- **Celah yang diterima**: tingkat 1 masih memakai kredensial DB gateway dan env belum dibersihkan (F3.05); verifikasi image bertanda tangan menunggu driver container (F3.10).

### K-49 — E-Vote sebagai modul sendiri
- **Status**: DITERAPKAN (2026-12-18).
- **Isi**:
  1. Kode `evote`, crate `mod-evote`, prefix `/api/v1/evote` dan portal `/api/v1/portal/evote`, skema `m_evote`.
  2. Nama tabel `saf_evote_*` dipertahankan; pemilik ditentukan peta prefiks `saf_evote_` → `evote` di `fkscan`/`module_facts`.
  3. Izin `evote.read`, `evote.write`, `evote.self_service`, `evote.portal` dari permission kasar yang ada. Dependensi `evote → students`. Kode galat berprefiks `EVT_*`.
- **Celah yang diterima**: bilik suara siswa di web, kandidat terstruktur, dan DPT massal belum ada (F4.04).

## C. Domain, identitas, dan akses

### K-34 — Pengikatan domain dan validasi Host
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. `core_domain_bindings` adalah sumber perutean berbasis Host: target `WORKSPACE`/`GROUP`/`MODULE`, `hostname` + `path_prefix` unik, satu `is_primary` per target. `core_workspace_domains` hanya arsip historis.
  2. Resolusi: `path_prefix` terpanjang, lalu MODULE > GROUP > WORKSPACE. Hanya binding `VERIFIED` yang dilayani. Cache resolver TTL 5 detik.
  3. Token hanya sah di Host milik ruang kerjanya (`403 HOST_CONTEXT_MISMATCH`). Konteks Yayasan boleh membuka domain lembaganya; superadmin dikecualikan; Host tak dikenal tidak mengikat.
  4. Domain kustom diverifikasi lewat TXT `_edutren-verify.<host>` atau CNAME `<token>.<tujuan>` via DNS-over-HTTPS. Reverse proxy wajib memanggil `/api/v1/internal/domain-ask` sebelum menerbitkan sertifikat (on-demand TLS).
- **Rujukan**: `backend/crates/edutren-core/src/domains.rs`, `binding.rs`.
- **Celah yang diterima**: domain per modul dengan sesi tunggal belum diuji ujung-ke-ujung (F2.06).

### K-50 — Halaman `/domain` tiga langkah
- **Status**: DITERAPKAN (2026-12-18).
- **Isi**:
  1. Langkah: (1) pola alamat `SINGLE`/`SUBDOMAIN` + domain dasar, (2) label per modul/grup + rekaman DNS, (3) alamat tambahan opsional (domain kustom) dengan status verifikasi/TLS.
  2. Mundur lewat indikator; maju selalu melewati validasi. Langkah 3 baru tercapai setelah pola tersimpan (`PUT /api/v1/domains`).
  3. **Pola alamat** (`kind = 'PLATFORM_SUBDOMAIN'`) berbeda dari **alamat tambahan** (`kind = 'CUSTOM'`, wajib verifikasi DNS, tidak terhapus saat pola diubah).
- **Rujukan**: `frontend/apps/web/src/routes/domain/+page.svelte`, `frontend/apps/web/src/lib/app/domainFlow.ts`.
- **Celah yang diterima**: `path_prefix` dan `is_primary` belum diekspos di UI (F2.06).

### K-35 — SSO
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. Penyedia OIDC hidup di inti (`backend/crates/edutren-core/src/sso.rs`), bukan modul yang dapat dicopot.
  2. Cakupan sempit: Authorization Code + PKCE, discovery, JWKS EdDSA dengan `kid`, token, userinfo, logout. Tanpa implicit grant, password grant, atau registrasi klien dinamis. `redirect_uri` dicocokkan persis.
  3. Klien hasil daftar otomatis domain tidak punya secret, sehingga dianggap publik dan wajib PKCE S256. `plain` hanya untuk klien rahasia. Redirect native `edutren://` / `edutren-<slug>://`.
  4. IdP eksternal (Google, Microsoft) dengan kebijakan per ruang kerja di DB. Rahasia provider hanya di env `EDUTREN_SSO_*`. State HS256 10 menit. Tiket login sekali pakai 120 detik di `core_sso_login_tickets`. `EDUTREN_SSO_UPSTREAM_BASE_URL` mengarahkan endpoint ke IdP uji untuk CI luring.
  5. Sebelum rilis 1.0 penyedia harus lulus OpenID Connect Conformance Suite profil Basic OP. Bila biayanya tidak sepadan, alternatifnya IdP sumber terbuka matang (Keycloak/Authentik) sebagai komponen opsional, dicatat sebagai entri baru.
- **Alasan**: satu domain atau banyak subdomain butuh SSO tanpa server Java berat di instalasi kecil.
- **Celah yang diterima**: uji konformitas belum dijalankan (F1.10).

### K-36 — Akun layanan dan MFA
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. Akun layanan terikat satu ruang kerja. Kunci `pk_<24 byte heksadesimal>` disimpan hanya sebagai hash SHA-256; nilai mentah tampil sekali saat dibuat/dirotasi. Rotasi mencabut kunci lama dalam transaksi yang sama. Peran ber-izin manage ditolak, sehingga integrasi tidak pernah mendapat hak admin.
  2. MFA TOTP RFC 6238 (6 digit, 30 detik, toleransi ±1 langkah) + 8 kode pemulihan sekali pakai yang di-hash. Kebijakan wajib per peran di `core_mfa_role_policies` (RLS).
  3. Login yang butuh MFA mengembalikan `mfa_challenge` (JWT 5 menit, `purpose=mfa`), yang juga menjadi bukti pendaftaran pertama.
- **Celah yang diterima**: kebijakan MFA hanya diperiksa saat login; MFA wajib untuk admin dan layar MFA mobile belum ada (F1.07, F5.04).

### K-23 — Entitas orang
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. `core_persons` di inti; peran orang (siswa, pegawai, wali, alumni) dicatat modul pemiliknya.
  2. Di dalam satu instalasi Yayasan, NIK yang sama adalah satu orang dan digabung otomatis (K-64).
  3. `core_person_links` menautkan identitas yang sama antara data impor dan data lokal (pencocokan NIK + konfirmasi manual), dipakai saat impor arsip lembaga dari instalasi lain (F2.04).

### K-24 — NIK sebagai kunci orang
- **Status**: DITERAPKAN (pemilik, 2026-12-11).
- **Isi**:
  1. Setiap akun (`core_users.nik`, unik, 16 digit) ber-NIK sejak setup, undangan, dan pendaftaran PPDB. NIK menautkan akun ke `core_persons`.
  2. Modul boleh mengirim `full_name` kosong; nama diisi dari akun pemilik NIK (`edutren_person_name`). Bila keduanya kosong, ditolak `NAME_REQUIRED`.
  3. NIK tidak dapat diubah dari UI. Akun lama tanpa NIK tidak diblokir login.
- **Celah yang diterima**: masking NIK dan pembatasan akses data pribadi belum seragam di semua modul (F1.06).

### K-57 — Peran kustom dan Akses fitur
- **Status**: DITERAPKAN (2026-12-18).
- **Isi**:
  1. Peran kustom aktif (`core_custom_roles`) dapat ditugaskan lewat undangan dan ubah peran (`ensure_role_available`, galat `ROLE_UNAVAILABLE`).
  2. Izin efektif ditanam di klaim `permissions` token: dari `core_custom_role_permissions` untuk peran kustom, selain itu dari katalog statis `ROLE_GRANTS`. `require_permission`, `require_read_permission`, dan `require_any_permission` memakai klaim ini; token tanpa klaim jatuh ke katalog statis.
  3. `require_roles` menilai peran kustom dari izinnya: `ADMIN_ROLES` → `MANAGE`, `FINANCE_ROLES` → `FINANCE_*`, `HR_ROLES` → `HR_*`, `ACADEMIC_ROLES` → `ACADEMIC_*`. Nama kode kustom tidak memberi hak.
  4. Kunci fitur kanonik `modul/tabel`, sama dengan `generic_crud::feature_key`.
  5. Override Akses fitur (`core_role_feature_grants`) ditegakkan server pada `list`, `get`, `create`, `update`, `delete` jalur `/api/v1/rows/{module}/{table}`; aksi `false` ditolak `403 FEATURE_FORBIDDEN`. Superadmin dikecualikan.
  6. UI memakai aturan yang sama dari `/auth/me` (`permissions`, `feature_grants`).
  7. `POST /roles` menolak izin tak dikenal (`INVALID_PERMISSION`). Menghapus peran kustom ikut menghapus override-nya.
- **Celah yang diterima**: perubahan izin baru berlaku pada login/refresh berikutnya; override belum berlaku pada endpoint khusus modul; akun layanan memakai izin statis (F1.08, F2.05).

### K-58 — Satu pengguna banyak peran
- **Status**: DITERAPKAN (2026-12-19).
- **Isi**:
  1. Peran adalah penugasan: `core_context_memberships` satu baris per penugasan; peran ganda = beberapa baris aktif pada pengguna dan ruang kerja yang sama.
  2. Operasi: `POST /auth/users/{user_id}/memberships` (tambah), `PATCH /auth/memberships/{id}` (ganti peran satu penugasan), `DELETE /auth/memberships/{id}` (akhiri: `is_active = FALSE`, `ends_on` diisi; riwayat tetap).
  3. Peran yang sudah aktif ditolak `409 ROLE_ALREADY_ASSIGNED`. Tambah peran hanya untuk pengguna yang sudah bertugas di ruang kerja itu (`404 USER_NOT_IN_WORKSPACE`). Penugasan yang diakhiri diaktifkan kembali, bukan digandakan.
  4. Audit `MEMBERSHIP_CREATED`, `MEMBERSHIP_ROLE_CHANGED`, `MEMBERSHIP_ENDED` dalam transaksi yang sama.
  5. Pengguna tidak dapat melepas perannya sendiri (`400 CANNOT_REMOVE_SELF`).
- **Celah yang diterima**: belum ada keunikan `(user_id, scope, role_code) WHERE is_active` di DB; pemindahan penugasan antar lembaga belum ada; alur lintas konteks belum diuji ujung-ke-ujung (F2.05).

### K-59 — Katalog peran `/users`
- **Status**: DITERAPKAN (2026-12-19).
- **Isi**:
  1. `GET /api/v1/roles` mengembalikan peran inti sesuai jenis ruang kerja (Yayasan → `FOUNDATION_ADMIN`, lembaga → `INSTITUTION_ADMIN`) ditambah peran kustom (`GET /roles/custom`). Aturan di `edutren_shared::roles::core_roles_for_scope`.
  2. Peran milik modul (Guru, Tata Usaha, Keuangan, Bendahara, Operator, …) ditugaskan dari layar modul pemiliknya, tidak dari `/users`. Penugasan modul yang sudah ada tampil terkunci dengan nama modulnya.
  3. Daftar `/users` satu baris per orang; semua peran tampil sebagai label.
  4. Body galat non-JSON (mis. `422` Axum) ditampilkan sebagai "Data yang dikirim tidak sesuai format server; periksa kembali isian formulir."
- **Celah yang diterima**: layar penugasan peran di modul masing-masing belum ada; sementara itu peran modul hanya lewat API (F4.06, F2.05).

## D. Data dan privasi

### D-07 — Retensi dan hak penghapusan data
- **Status**: DIPUTUSKAN (delegasi). Angka retensi dapat diubah per instalasi lewat konfigurasi, bukan kode.
- **Dasar hukum**: UU 27/2022 (PDP), UU 8/1997 (Dokumen Perusahaan), UU KUP (pembukuan 10 tahun), aturan kearsipan pendidikan (buku induk, ijazah).
- **Isi**:
  1. Kebijakan retensi per kategori data, default:

     | Kategori | Default | Akhir masa |
     |---|---|---|
     | Buku induk, nilai/rapor, ijazah, kelulusan | permanen | tidak dihapus; akses dibatasi setelah lulus |
     | Keuangan, payroll, pajak, jurnal | 10 tahun | anonimisasi identitas, angka tetap |
     | Log audit | 10 tahun (audit keuangan), 5 tahun (lainnya) | hapus |
     | Kasus BK, kesehatan, disabilitas | 5 tahun setelah siswa keluar | hapus |
     | Biometrik (sidik jari, wajah) | selama aktif + 30 hari | hapus template |
     | Pelamar/pendaftar tidak diterima | 1 tahun | hapus |
     | Log aplikasi/akses teknis | 90 hari | hapus |
  2. Permintaan penghapusan subjek data dicatat, diverifikasi, lalu dieksekusi sebagai anonimisasi bila ada kewajiban simpan hukum atau hapus fisik bila tidak. Status dan alasan dilaporkan ke peminta.
  3. Data spesifik (biometrik, kesehatan, BK, anak) memerlukan persetujuan eksplisit yang dicatat, dan dienkripsi di tingkat kolom atau disimpan terpisah.
  4. Penghapusan dijalankan scheduler (K-30) dengan jejak audit. Backup mengikuti masa paling lama 35 hari agar penghapusan efektif.
- **Celah yang diterima**: tabel kebijakan, job retensi, alur permintaan subjek data, dan enkripsi kolom belum dibangun (F1.06).

### K-68 — Sidik jari: hash ID pendaftaran saja
- **Status**: DITERAPKAN (delegasi pemilik "setuju semua selama itu saran dari kamu", 2026-12-20).
- **Isi**:
  1. Pencocokan sidik jari dilakukan **di perangkat** pembaca/POS (match-on-device). Server tidak pernah menerima, menyimpan, atau mendekripsi template minutiae (ISO 19794-2 / ANSI 378) maupun gambar sidik jari.
  2. Perangkat mengirim **ID pendaftaran stabil** dari pembaca (field `fingerprint_id`; nama lama `fingerprint_template` tetap diterima sebagai alias). Server menyimpan SHA-256-nya di `fingerprint_hash` dan mencocokkan hash itu saat transaksi.
  3. `HardwareBridge::validate_fingerprint_reference` menolak masukan yang tampak sebagai template atau gambar (awalan `FMR\0`, base64 `Rk1SA`, PNG/JPEG/BMP/TIFF, data URL), berisi karakter di luar `[A-Za-z0-9-_:.]`, atau lebih dari 128 byte, dengan `400 FINGERPRINT_TEMPLATE_NOT_ACCEPTED`.
  4. Tidak ada kolom template terenkripsi, kunci AES, atau tabel biometrik. Retensi D-07 untuk biometrik berlaku pada `fingerprint_hash` (dihapus bersama dompet).
- **Alasan**: template berubah tiap pemindaian sehingga hash template tidak dapat dicocokkan; menyimpan template terenkripsi menambah data pribadi spesifik (UU 27/2022) dan kunci yang harus dikelola tanpa memberi manfaat, karena pembaca USB umum sudah mencocokkan di perangkat.
- **Rujukan**: `backend/services/pos-hardware-bridge/src/lib.rs`, `mod-wallet` (`CreateRequest`, `DebitRequest`), `mod-pos` (`SaleRequest`).
- **Celah yang diterima**: integrasi perangkat nyata dan alur kartu hilang ujung-ke-ujung di F4.07.

### K-37 — Berbagi data Yayasan–lembaga
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. Dataset dideklarasikan di `sharing.datasets` manifest (dibangkitkan `tools/gen/gen_module_manifests.py`) dan dibaca `module_catalog::sharing_datasets()`.
  2. Kebijakan `core_sharing_policies` ber-RLS + FORCE, berlaku setelah **kedua sisi** menyetujui, dapat dicabut sepihak seketika. Pasangan kebijakan hanya antara Yayasan dan lembaga `MANAGED` miliknya (`core_institutions`), tidak dari body.
  3. `GET /api/v1/shared/{dataset}` membaca baris pemilik dalam satu transaksi sistem dengan predikat scope eksplisit, menerapkan masker/agregasi, dan menulis `core_sharing_access_log` append-only. Tanpa kebijakan aktif dijawab `404 SHARING_POLICY_NOT_FOUND` tanpa menyebut pemilik.
  4. Akses antar-lembaga hanya lewat Yayasan (pemilik → Yayasan → penerima) dengan mode tersempit dan masker gabungan.
- **Catatan K-67**: karena seluruh data instalasi Yayasan terikat ke Yayasan, kebijakan berbagi mengatur **visibilitas antar ruang kerja di dalam satu instalasi**, bukan kepemilikan.
- **Rujukan**: `backend/crates/edutren-core/src/sharing.rs`.
- **Celah yang diterima**: gateway tanpa paginasi (`LIMIT 500`, F4.01); filter baris hanya di mode READ; log akses belum punya retensi (F1.06).

## E. Antarmuka

### K-40 — Token desain dan komponen baku
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. `frontend/packages/ui` menyimpan token desain (`src/tokens.css`, diekspor `@edutren/ui/tokens.css`), tiga state (`EmptyState`, `LoadingState`, `ErrorState`), dan `ContextSwitcher`.
  2. Komponen baku lain tetap di berkas kanoniknya di `frontend/apps/web/src/lib`. Peta satu nama satu berkas ada di `lib/app/ui-conformance.test.ts` (`KIT`):
     - `FilterBar` → `lib/app/DynamicModuleView.svelte`;
     - `EntityPicker` → `lib/app/EntityPicker.svelte`;
     - `FormField` → `lib/app/TypedInput.svelte`;
     - `StatusBadge` → `lib/shared/ui/StatusBadge.svelte`;
     - `FileUploader` → `lib/shared/ui/form/FileInput.svelte`;
     - `ConfirmDialog` → `lib/shared/ui/Dialog.svelte`.
  3. Uji konformansi UI memakai `bun test` statis (tanpa DOM).
- **Alasan**: memindahkan kit ke paket hanya mengubah impor tanpa perilaku baru; yang dijaga adalah satu sumber token, kontrak komponen, dan gerbang CI.
- **Celah yang diterima**: uji aksesibilitas masih statis, belum axe-core/DOM (F5.01).

### K-52 — Tahun ajaran, semester, dan slug URL Inggris
- **Status**: DITERAPKAN (2026-12-18).
- **Isi**:
  1. Mengaktifkan tahun ajaran mengarsipkan tahun `ACTIVE` lain pada skala yang sama dan menonaktifkan semester aktif milik tahun lain. Hanya satu tahun `ACTIVE` per lembaga (indeks unik).
  2. Semester milik satu tahun ajaran, bernomor GANJIL/GENAP, nama otomatis "<tahun> <semester>" bila kosong, rentang di dalam tahun ajaran. Mengaktifkan semester mengaktifkan tahunnya.
  3. URL aplikasi berbahasa Inggris: `/modules/<modul>/<slug>` dan `/teacher|student|guardian/<segmen>`. Slug berasal dari `frontend/apps/web/src/lib/app/viewSlugs.ts` dan dipakai generator manifest untuk `ui.web`. `ViewConfig.key` tetap pengenal internal; alamat lama (key Indonesia) diterima dan dialihkan.
- **Celah yang diterima**: belum ada gerbang otomatis yang menolak URL/kode galat berbahasa Indonesia dan teks UI berbahasa Inggris (F2.07).

### K-55 — Pilihan jenis kelamin dan parser CHECK bersyarat
- **Status**: DITERAPKAN (2026-12-18).
- **Isi**:
  1. `fields.gender` di `lib/shared/modules/hr.ts` dan `education.ts` memakai opsi eksplisit `GENDER` (`L` Laki-laki, `P` Perempuan).
  2. `lib/app/form.ts` `enumOptions()` memberi opsi `L`/`P` untuk kolom `gender` bertipe teks.
  3. `tools/analysis/module_facts.py` membaca CHECK bersyarat `CHECK (col IS NULL OR col IN (...))`.
  4. Uji `ui-conformance.test.ts`: semua field radio/select wajib beropsi.
- **Celah yang diterima**: `mod_employees.gender`, `mod_applicants.gender`, `mod_students.gender` belum punya CHECK di DB; PATCH generik menerima teks bebas (F4.06).

## F. Aturan domain bisnis

### K-51 — Batas tugas Admin Yayasan, penomoran per jenis, tanpa kode demo
- **Status**: DITERAPKAN lewat K-53 (2026-12-18). Butir 1 untuk `academic` direvisi K-60.
- **Isi**:
  1. Skala Yayasan memuat modul data dasar dan data pengguna: lembaga/unit, orang, pengguna dan penugasan, peran, domain, berbagi data, katalog modul, audit, persetujuan, keuangan ringkas tagihan induk, dan data dasar akademik (K-60). Modul operasional lembaga tidak tampil di sidebar Yayasan.
  2. Admin Yayasan mengoperasikan modul lembaga hanya lewat "Kelola lembaga" (masuk ke konteks lembaga).
  3. Penomoran: satu sumber `core_number_formats`, format dapat berbeda per jenis dokumen.
  4. Tidak ada kode demo dan seed fiksi di build produksi.
  5. Setelan ruang kerja hanya kunci yang punya pembaca nyata (rincian K-53 butir 2).
- **Celah yang diterima**: sisa data contoh dan placeholder demo di web (F2.08).

### K-53 — Penomoran, settings, dan skala modul Yayasan
- **Status**: DITERAPKAN (2026-12-18).
- **Isi**:
  1. **Penomoran**:
     - `core_number_formats` berkunci `(scope_id, subject, kind)`; `kind` kosong = bawaan subjek.
     - Satu urutan `core_sequences` per subjek.
     - `SequenceNumberEngine::next_formatted` jatuh ke `{prefix}/{YYYY}/{MM}/{seq:05}`; pola wajib memuat `{SEQ}`/`{SEQ:n}`/`{SEQn}`.
     - Pratinjau dan penerbitan memakai renderer yang sama. Pengelolaan di `/numbering`.
  2. **Settings**:
     - Daftar putih: `notification_digest` (bool), `session_timeout_minutes` (int 5–480), `maintenance_banner` (teks ≤ 500).
     - Kunci lain ditolak `SETTING_KEY_NOT_ALLOWED`; nilai salah ditolak `SETTING_INVALID_VALUE`.
     - `GET /system/status` publik hanya mengembalikan spanduk.
  3. **Skala modul**: 15 modul operasional lembaga hanya `institution` di `applies_to.scopes`: `attendance`, `boarding`, `cbt`, `counseling`, `courses`, `elearning`, `evote`, `student_affairs`, `teaching_modules`, `library`, `pos`, `inventory`, `assets`, `industry`, `id_cards`. Aktivasi di Yayasan ditolak `MODULE_NOT_APPLICABLE`. Sidebar Yayasan memakai `moduleAllowedForScope`.
  4. **Tabel berinvarian** (uang/status/nomor yang ditulis handler modul) ada di `READ_ONLY_TABLES` jalur generik. `gen_writable_columns.py` menolak kolom uang/kuota/saldo tanpa akhiran `_minor`. Kolom yang dikecualikan disebut satu per satu (K-78).
- **Celah yang diterima**: pemisahan token `FOUNDATION_ADMIN` tidak wajib.

### K-54 — Satu sumber perilaku
- **Status**: DITERAPKAN (2026-12-18).
- **Isi**:
  1. Helper bersama backend `edutren_shared::http_helpers` (`invalid`, `clean_text`, `allowed`, `parse_date`, `in_scope`). Modul menyuplai kode galat dan rujukan `FR-*` sendiri.
  2. Tabel berinvarian hanya punya satu jalur tulis, yaitu handler modul (K-53 butir 4).
  3. Satu pintu per layar:
     - `/reports` untuk periode rapor;
     - `/operations` dialihkan 307 ke modul operasional aktif;
     - wizard ruang kerja di `/setup/workspace`, profil dan unit di `/onboarding`.
  4. `canManageWorkspace()` dan `rolesLabel()` satu sumber untuk sidebar dan `/roles`. `portalHref()` di `portalRoutes.ts` satu sumber path portal.
  5. Istilah jurnal akademik "Publikasi Ilmiah", terpisah dari jurnal akuntansi.
- **Celah yang diterima**: 26 tabel data dasar yang juga di-UPDATE handler modul tetap di `UPDATABLE_TABLES` karena kolom status/uangnya sudah ditolak allowlist; 15 crate modul masih mengimpor crate modul lain (F3.03).

### K-56 — Nomor statistik lembaga dan warisan modul Yayasan
- **Status**: DITERAPKAN (2026-12-18).
- **Isi**:
  1. Form tambah lembaga hanya menampilkan nomor statistik yang relevan:
     - sekolah formal: NPSN, ditambah NSM untuk madrasah (MI/MTs/MA);
     - pondok pesantren: NSPP;
     - pendidikan diniyah: NSM (PDF/SPM) atau NSMD (MDT);
     - kursus/non-formal dan perguruan tinggi: NPSN.
     
     Aturan murni ada di `lib/app/institutionIdentity.ts`; field tersembunyi tidak dikirim.
  2. "Bentuk lembaga (opsional)" hanya muncul bila kategori punya bentuk terdaftar (`GET /api/v1/institution-types`).
  3. `POST /api/v1/institutions` di bawah Yayasan mewarisi modul Yayasan yang aktif dalam transaksi yang sama (`ModuleRegistry::inherit_from_foundation`), disaring kecocokan kategori, bentuk, dan kapabilitas lembaga.
- **Celah yang diterima**: modul yang dipasang di Yayasan setelah lembaga dibuat tidak menyebar otomatis; server belum memvalidasi silang nomor statistik dengan jenis lembaga (F4.02).

### K-60 — Data dasar akademik dikelola Yayasan
- **Status**: DITERAPKAN (2026-12-19).
- **Isi**:
  1. Modul `academic` berlaku di dua skala (`applies_to.scopes = ["foundation", "institution"]`).
  2. Yayasan hanya melihat layar data dasar: tahun ajaran, semester, mapel, tingkat, peminatan, kurikulum, kalender, pengaturan akademik, kebijakan penilaian. Layar operasional (penugasan guru, jam, ruang, rombel, jadwal, penilaian, nilai, rapor, kenaikan, kitab, fakultas/prodi, KRS/KHS, KKN/MBKM, wisuda) khusus lembaga lewat `ViewConfig.scopes = ["INSTITUTION"]`.
  3. Lembaga membaca baris Yayasannya dan barisnya sendiri; Yayasan hanya barisnya. Baris daftar mengembalikan `scope_type` agar UI menandai "Yayasan".
  4. Baris warisan hanya baca di lembaga. `PATCH`/`DELETE` baris Yayasan dari konteks lembaga dijawab `404`.
  5. Penulisan dari lembaga selalu ber-scope lembaga. Aktivasi tahun ajaran hanya memengaruhi baris pada skala yang sama.
- **Celah yang diterima**: warisan satu tingkat; data dasar khusus satu lembaga hanya lewat lembaga mandiri (F4.02).

### K-61 — Lembaga di bawah Yayasan hanya membaca data dasar akademik
- **Status**: DITERAPKAN (2026-12-19).
- **Isi**:
  1. Penulisan data dasar akademik dari konteks lembaga ber-induk Yayasan ditolak `403 ACADEMIC_BASIC_DATA_MANAGED_BY_FOUNDATION`. Lembaga mandiri dan Yayasan menulis penuh.
  2. Deteksi tanpa query: `AuthContext::is_foundation_managed_institution()` = `institution_id` dan `foundation_id` terisi.
  3. Tabel yang dijaga (`foundation_basic::FOUNDATION_BASIC_TABLES`): `edu_academic_years`, `edu_academic_periods`, `edu_subjects`, `edu_grade_levels`, `edu_specializations`, `edu_calendar_events`, `cur_curricula`.
  4. Dua jalur tulis dijaga: endpoint `mod-academic` (`ensure_foundation_basic_writable` setelah `require_permission`) dan jalur generik `/api/v1/rows/...` sebelum `stage_change`.
  5. UI: `ViewConfig.foundationManaged` + `foundationManagedInContext()` menyembunyikan aksi tulis dan menampilkan banner "Data dasar akademik ini dikelola Yayasan…".
  6. Mata pelajaran dikecualikan sejak K-75: lembaga boleh menambah mapelnya sendiri, tetapi mapel Yayasan tetap hanya baca.
- **Celah yang diterima**: akun layanan (`foundation_id = None`) tidak terkena aturan berbasis token ini (F1.02).

### K-42 — Remedial akademik dan sinkron nilai CBT/LMS
- **Status**: DITERAPKAN (2026-12-16).
- **Isi**:
  1. Kebijakan remedial di `grd_components.remedial_policy`:
     - `HIGHEST`: nilai tertinggi;
     - `CAPPED_KKM`: bila nilai asli pertama ≥ KKTP, ambil tertinggi; selain itu `min(tertinggi, KKTP)`;
     - `AVERAGE`: rata-rata dibulatkan 2 desimal.
     
     Alias `HIGHEST_SCORE`/`CAPPED_AT_KKM` dinormalkan. Nilai akhir di `grd_scores.score`; nilai asli tiap percobaan di `grd_remedial_logs.raw_score`.
  2. Setiap percobaan dicatat dengan `source_type` (`MANUAL`/`CBT`/`LMS`) dan `source_id`. Indeks unik parsial `(score_id, source_type, source_id)` membuat penilaian ulang sumber yang sama memperbarui, bukan menggandakan.
  3. `mod-cbt::submit_attempt` dan `mod-elearning::grade_submission` (nilai `score/max_score*100`) memanggil port `mod_academic::sync_external_score_tx` dalam transaksi pemanggil. Komponen dicocokkan scope + `study_group_id` + `subject`; bila tidak ada, sinkron dilewati.
- **Celah yang diterima**: kuis LMS belum punya soal/pengerjaan; penugasan remedial otomatis belum ada; skor akademik masih `f64` di API (F4.03).

### K-19 — Akses kasus BK
- **Status**: DITERAPKAN (delegasi).
- **Isi**:
  1. Detail kasus hanya dibaca konselor penanggung jawab (`counselor_user_id`) dan koordinator BK.
  2. Wali kelas (rombel `PRIMARY_HOMEROOM`, dibaca lewat port `mod_academic::homeroom_student_ids`) hanya melihat status rujukan dan ringkasan tindak lanjut, kecuali diberi akses per kasus (`bk_case_access`).
  3. Kepala sekolah/Yayasan hanya statistik agregat tanpa identitas.
  4. Wali/orang tua sesuai `share_with_guardian`.
  5. Setiap baca detail dicatat audit.
- **Asumsi**: "koordinator BK" = admin lembaga (izin `Manage`) atau peran ber-izin `CounselingRead` yang kodenya memuat `KOORDINATOR`/`COORDINATOR`, sampai ada peran granular (F4.04).

### K-62 — Guru/Tendik dan detail persetujuan
- **Status**: DITERAPKAN (2026-12-19).
- **Isi**:
  1. `mod_employees.gtk_type` (`GURU`/`TENDIK`, migrasi `20261210000088`) opsional di DB, wajib di formulir. `position` tetap teks jabatan.
  2. `GET /api/v1/approvals/{id}` (izin `SELF_SERVICE`, filter scope, `404 APPROVAL_NOT_FOUND`) mengembalikan detail lengkap termasuk `approver_role` yang dihitung dari langkah aktif.
  3. Balasan `202` menyebut tujuan: "Diajukan untuk persetujuan kepada <label peran>."
  4. Tautan notifikasi: pembuatan → `/modules/approvals/inbox/{id}`; keputusan → `/modules/approvals/requests/{id}`.
- **Celah yang diterima**: `requester_id` di daftar masih UUID pendek; `approver_role` mengikuti langkah aktif saat dibaca (F4.08).

### K-64 — GTK/Siswa: detail, identitas, pesan SK
- **Status**: DITERAPKAN (2026-12-19).
- **Isi**:
  1. `GET /api/v1/employees/{id}` dan `GET /api/v1/students/{id}` dengan filter ruang kerja.
  2. **Satu NIK satu orang per Yayasan**: `edutren_ensure_person` me-resolve Yayasan induk dari `core_institutions` dan mencari profil lintas lembaga dalam Yayasan yang sama. Migrasi `20261210000090` menggabungkan duplikat lama. Lembaga mandiri memakai kepemilikan lembaga.
  3. Data GTK/Siswa per ruang kerja (Yayasan atau lembaga), tanpa warisan Yayasan → lembaga. Menambah orang yang sama di lembaga lain membuat baris baru dengan `core_persons` yang sama.
  4. Pegawai baru di lembaga `MANAGED` berstatus `PENDING_SK`. Terbitkan SK menjawab `202` dengan peran penyetuju. Pemohon tidak boleh memutuskan pengajuannya sendiri.
  5. Label approval berbahasa Indonesia (`stage_label`, `module_label`, `status_label`).
  6. Validasi riwayat pendidikan per kolom (`educations[i].year_out`), bukan `422` body.
- **Celah yang diterima**: 284 baris `core_persons` lama tanpa pemilik (sisa dev) tidak di-backfill; dibersihkan bersama data contoh (F2.08).

### K-65 — Ubah dan status GTK/Siswa lewat rute modul
- **Status**: DITERAPKAN (2026-12-19).
- **Isi**:
  1. `PATCH /api/v1/employees/{id}` dan `PATCH /api/v1/students/{id}`. NIK tidak dapat diubah. Kolom nullable memakai `Option<Option<T>>`. `mod_employees`/`mod_students` di `READ_ONLY_TABLES`, sehingga `PATCH`/`DELETE /rows/...` ditolak `404 TABLE_NOT_UPDATABLE`.
  2. Aksi status:
     - `POST /api/v1/employees/{id}/status`: `ACTIVE↔INACTIVE`, `ACTIVE/INACTIVE→RETIRED/TERMINATED`;
     - `POST /api/v1/students/{id}/status`: `ACTIVE↔ON_LEAVE`, `ACTIVE→TRANSFERRED_OUT/GRADUATED/DROPPED_OUT`, alasan wajib untuk keluar/mutasi.
     
     Audit `STATUS_CHANGED`.
  3. `generic_crud::stage_change` mengirim notifikasi `approval.request.created` ke peran penyetuju langkah pertama (dedupe `approval-created:{request_id}`).
- **Celah yang diterima**: `status` pegawai/siswa belum memakai CHECK di DB (F4.06).

### K-66 — Kepegawaian
- **Status**: DITERAPKAN (2026-12-19).
- **Isi**:
  1. **Lima atribut terpisah**:
     - `employee_class`: Yayasan / satuan pendidikan / PT;
     - `workforce_category`: pendidik / tenaga kependidikan;
     - `functional_role`: guru, dosen, ustadz, …;
     - `employment_status`: GTY, PTY, GTT, PTT, DPK, …;
     - `lifecycle_status`: status hidup/administratif.
     
     `gtk_type` dan `employment_type` tetap sebagai kolom lama.
  2. **Satu registri SK** `hr_sk_documents`:
     - `purpose`, `decree_kind`, penerbit (`issuer_type`/`issuer_id`/`issuer_name`);
     - jalur terbit sistem (`letter_id`/`sign_document_id`) atau unggah berkas;
     - status `DRAFT…REVOKED/SUPERSEDED` dan `supersedes_id`.
     
     SK terbit tidak diubah; koreksi = SK baru + pencabutan/penggantian. Persetujuan hanya untuk `APPOINTMENT`/`TERMINATION`/`PROMOTION` (`SK_REVIEW`).
  3. **Penugasan** memperluas `hr_position_assignments` (unit, `assignment_kind`, snapshot status, `sk_id`, TMT). `hr_transfers` tetap untuk mutasi.
  4. **Unit kerja/Satminkal** di `core_org_units` (migrasi `20261210000092`), dikelola `GET/POST/PATCH /api/v1/org-units` dengan izin `Manage` atau `HrWrite`.
  5. **Portal pegawai**: `GET/PATCH /portal/employees/me` (profil, penugasan aktif, SK terbit sendiri; ubah telepon/email dengan audit `EMPLOYEE_SELF_UPDATED`).
  6. **Laporan dan impor**:
     - `GET /employees/summary`, `/employees/reports/expiring-sk`, `/employees/reports/unverified`;
     - `GET /employees/export` (NIK termasker);
     - `POST /employees/import?dry_run=`: CSV RFC 4180, kolom wajib `nik,full_name,birth_date,gender`, atomik, duplikat NIK dilewati, baris baru `NEEDS_REVIEW`.
  7. UI: tambah bertahap `/employees/new`, detail bertab `/employees/{id}`, impor `/modules/employees/employees/import`.
  8. Migrasi aditif: kolom baru nullable, CHECK pada kolom lama `NOT VALID`, data lama `UNVERIFIED`, tabel baru `ENABLE` + `FORCE` RLS.
- **Rujukan**: `backend/crates/modules/mod-employees/src/`, migrasi `20261210000091`, `20261210000092`.
- **Celah yang diterima**:
  - portal pegawai belum punya halaman web staf;
  - laporan belum dipecah per unit;
  - unit kerja satu tingkat;
  - SK terbitan sistem belum membuat/menandatangani surat sungguhan;
  - impor belum memperbarui baris lama;
  - data dev belum mewakili produksi.
  
  Semuanya ditutup F4.06 dan F4.11.

### K-10 — Gateway pembayaran
- **Status**: DIGANTIKAN oleh K-127. Adapter sandbox HMAC, kedua env-nya, dan webhook `/public/payments/webhook` sudah dihapus.

### K-20 — Representasi denda
- **Status**: DITERAPKAN (delegasi).
- **Isi**: denda `BIGINT fine_amount_minor`, sama dengan seluruh nilai uang di sistem. DTO memakai `i64`, bukan `f64`.

### K-21 — Tarif BPJS dan PPh 21
- **Status**: DITERAPKAN (delegasi). Nilai tarif resmi belum diverifikasi ke sumber primer.
- **Isi**:
  1. Tarif disimpan sebagai data berlaku-tanggal (`effective_from`, `effective_to`, `source`) yang diisi admin per ruang kerja: PPh 21 skema TER (PP 58/2023, PMK 168/2023), BPJS Kesehatan dan Ketenagakerjaan (JHT, JP, JKK per kelas risiko, JKM), batas atas upah.
  2. Setiap slip menyimpan salinan tarif di `mod_payslips.rate_snapshot` agar histori tidak berubah.
  3. Tidak ada konstanta tarif di kode. Uji memakai contoh perhitungan resmi DJP/BPJS.
- **Celah yang diterima**: verifikasi nilai tarif dan contoh resmi (F4.06, F4.07).

### K-41 — Keuangan
- **Status**: DITERAPKAN (2026-12-16).
- **Isi**:
  1. **Jurnal otomatis**:
     - Engine `edutren-shared/src/journal.rs` (`post_journal_in_tx`, `reverse_source_journal_in_tx`), idempoten per `(scope_type, scope_id, source_type, source_id)` lewat `mod_journal_sources` + advisory lock.
     - Pemetaan akun `CASH`, `WALLET_LIABILITY`, `REVENUE`, `EXPENSE`, `SALARY_EXPENSE`, `SALARY_PAYABLE`, `TAX_PAYABLE`, serta `INVENTORY`, `ACCOUNTS_PAYABLE`, `COGS` (K-80) di `mod_journal_account_mappings`. Pemetaan belum lengkap menghasilkan `Ok(None)` tanpa menggagalkan transaksi sumber.
     - Hook: `invoice_payment`, `invoice_credit_note`, `wallet_topup`, `pos_sale` (dibalik saat void), `expense_claim`, `payroll_run`.
  2. **Tagihan induk (Single Invoice)**:
     - Tagihan `FOUNDATION` + anak `INSTITUTION` + `mod_invoice_allocations`; total wajib sama.
     - Pembayaran induk dipecah ke anak (kunci `SPLIT:{payment_id}:{child_id}`) dan dijurnal per unit.
     - Siswa divalidasi lewat port `people::student_person_in_foundation`.
  3. **Gateway**: K-10.
  4. **POS dan inventory**:
     - `mod_inventory_items.price_minor`. Saat `inventory` aktif, POS wajib `item_id` dan memakai harga master; override hanya `StoreManage`.
     - Void lewat approval `pos/POS_VOID`; handler outbox mengembalikan stok, me-refund dompet, dan membalik jurnal dalam satu transaksi.
- **Celah yang diterima**:
  - piutang tagihan terbit, debit dompet, persediaan, dan penyusutan belum dijurnal;
  - laporan konsolidasi Yayasan belum ada;
  - SQL lintas modul `invoicing` → `wallet` masih ada (F3.02).
  
  Lainnya ditutup F4.07 dan F4.10.

---

## G. Kajian fitur lanjutan (F4.15)

### K-70 — Absensi wajah: tunda
- **Status**: REKOMENDASI (perlu keputusan pemilik).
- **Isi**:
  1. Jangan lanjut dalam bentuk sekarang. Sidecar `services/face-recognition` menyimpan embedding wajah di server (kolom BYTEA, `encode_embedding`). Itu bertentangan dengan K-68 (server tidak menyimpan template biometrik) dan D-07 (retensi biometrik).
  2. Inferensi ONNX tidak ada di repo. Model dan lisensinya belum dipilih, dan belum ada DPIA untuk data biometrik.
  3. Bila kelak dilanjutkan, pencocokan wajah harus di perangkat seperti K-68. Server hanya menyimpan hasil kehadiran dan hash ID, bukan embedding.
- **Alasan**: data wajah adalah data pribadi spesifik (UU 27/2022). Manfaatnya (absensi kelompok) bisa dicapai tanpa biometrik di server.
- **Rujukan**: `docs/modules/attendance.md` F-10 (Belum).
- **Catatan**: kerangka `services/face-recognition` sudah dihapus (K-97).

### K-71 — CBT mode LAN: lanjut bertahap
- **Status**: REKOMENDASI (perlu keputusan pemilik).
- **Isi**:
  1. Lanjutkan. Logika server (verifikasi token node, toleransi jam, penggabungan hasil) sudah ada di `services/cbt-lan-node` (3 uji). `mod-cbt` sudah menerima mode `LAN_SYNC`.
  2. Belum ada: paket soal terenkripsi (F-12, Belum), transport HTTP/WebSocket ke node, dan kode sisi node.
  3. Syarat: tugas baru untuk F-12 dan transport, uji sinkronisasi dengan node tiruan, dan kebijakan kecurangan saat luring (jam node, sesi, dan batas waktu).
- **Alasan**: sekolah dengan jaringan terbatas membutuhkan ujian luring. Biaya menengah, risikonya terbatas pada keamanan paket dan jam.
- **Rujukan**: `backend/services/cbt-lan-node/src/lib.rs`, `backend/crates/modules/mod-cbt/src/lib.rs` (`LAN_SYNC`), `docs/modules/cbt.md` F-12.
- **Celah yang diterima**: kecurangan luring belum bisa dicegah sepenuhnya; mitigasinya harus dirancang di tugas lanjutan.

### K-72 — Generator AI perangkat ajar: tunda
- **Status**: REKOMENDASI (perlu keputusan pemilik).
- **Isi**:
  1. Tunda. `mod-teaching-modules` belum memiliki kode generator (F-07 Belum), dan belum ada penyedia AI yang dipilih.
  2. Sebelum lanjut: pilih penyedia dan model, tetapkan kebijakan data yang dikirim (hanya tujuan pembelajaran dan kurikulum, tanpa data pribadi siswa atau guru), tetapkan biaya per pemakaian, dan pastikan guru menyetujui setiap draf.
- **Alasan**: fitur ini menambah ketergantungan pada penyedia pihak ketiga dan biaya berulang. Nilainya tidak mendesak dibanding F4.x yang masih terbuka.
- **Rujukan**: `docs/modules/teaching_modules.md` F-07 dan manifest "AI Generator".
- **Celah yang diterima**: belum ada kebijakan pemrosesan oleh penyedia AI.

---

## H. Peran yayasan dan pendaftaran lembaga

### K-73 — Admin Yayasan mengawasi, petugas lembaga mengisi
- **Status**: DISETUJUI pemilik (2026-12-22).
- **Isi**:
  1. Modul lembaga (siswa, akademik, keuangan harian, LPPM, mutu, dan modul lain tanpa baris khusus): lihat saja, ditambah keputusan atas yang diajukan (`DECISIONS` di `foundation_policy.rs`).
     Pengecualian (keputusan pemilik 2026-12-23): di ruang kerja yayasan, Admin Yayasan mengisi data dasar akademik K-60, yaitu tahun ajaran, periode, mata pelajaran, tingkat, peminatan, kurikulum, dan kalender (`FOUNDATION_DATA`). Di dalam lembaga tetap lihat saja.
  2. Milik yayasan (pegawai, akuntansi, surat, tanda tangan, persetujuan, ZISWAF, situs, blog, kartu identitas, koperasi, WhatsApp, AI, open API): penuh di ruang kerja yayasan, lihat saja di dalam lembaga.
  3. Konseling dan kesehatan: tertutup.
  4. Yayasan yang mengurus keuangan atau SDM secara terpusat memberi peran tambahan Bendahara atau SDM.
  5. Aturan berlaku juga untuk pemilik instans selama peran aktifnya Admin Yayasan.
  6. Di bawah Yayasan berlisensi, lembaga dibuat dengan kode unik dari dashboard Edutren. Nama resmi, jenis, dan nomor induk diambil dari sana. Hanya Admin Yayasan di ruang kerja yayasan yang boleh membuatnya.
- **Alasan**: data harian punya satu penanggung jawab, dan catatan rahasia siswa tidak terbuka untuk pengurus yayasan.
- **Rujukan**: `backend/crates/edutren-core/src/foundation_policy.rs`, `backend/crates/edutren-core/src/org/mod.rs` (`registered_institution`), [1797952076](../tasks/1797952076_KODE_UNIK_ADMIN_YAYASAN_MEREK.md).
- **Celah yang diterima**: pembuat lembaga tetap mendapat peran Admin Lembaga di lembaga itu, supaya lembaga baru bisa disiapkan. Peran itu bisa dicabut setelah admin lembaga ditunjuk.

### K-74 — Merek aplikasi diatur di dashboard dan diterima lewat lisensi
- **Status**: DISETUJUI pemilik (2026-12-23).
- **Isi**:
  1. Nama aplikasi, warna, logo, ikon, pemesanan, pembayaran, dan status pembuatan aplikasi ada di dashboard Edutren (menu **Merek aplikasi**). Instalasi hanya membaca hasilnya dari `entity.brand` di jawaban lisensi. `PUT /settings/mobile-branding` dihapus.
  2. **Merek di aplikasi resmi**: sudah termasuk di semua paket. Setelah masuk, aplikasi mobile menampilkan nama, logo, dan warna lembaga; halaman masuk web juga. Tanpa build terpisah.
  3. **PWA bermerek** (`pwa`): layanan tambahan. Aplikasi web dipasang dengan nama dan ikon lembaga. Harga belum ditetapkan; selama 0, dashboard tidak menjualnya.
  4. **Aplikasi sendiri di Play Store** (`store_app`): layanan tambahan seperti sebelumnya. Hanya merek dengan `store_app` yang mengunci aplikasi ke ruang kerja (BR-MOD-05).
  5. Lembaga `MANAGED` tanpa merek memakai merek Yayasan. Pesanan PWA dan aplikasi Play Store milik Yayasan berlaku untuk lembaga di bawahnya. Lembaga dengan merek sendiri tetap bisa dibuka aplikasi Yayasan.
  6. Gambar diunduh dari dashboard, dicocokkan dengan SHA-256, lalu disimpan di database instalasi (`core_brand_assets`).
- **Alasan**: fitur berbayar tidak bisa dinyalakan sendiri dari server pelanggan, dan lembaga mendapat tampilan sendiri tanpa biaya build.
- **Rujukan**: `backend/crates/edutren-core/src/branding.rs`, `edutren-website/docs/LICENSE-API.md` (Merek aplikasi), [1797959438](../tasks/1797959438_MEREK_APLIKASI.md).
- **Celah yang diterima**: pemilik server yang mengubah kode atau databasenya sendiri tetap bisa memalsukan merek; jawaban lisensi tidak ditandatangani per merek. Lisensi pengembangan tidak membawa merek. Lembaga di server terpisah tidak mewarisi merek Yayasan.

### K-75 — Katalog mapel per kurikulum
- **Status**: DISETUJUI pemilik (2026-12-23).
- **Isi**:
  1. Katalog bawaan memuat mapel Kurikulum Merdeka dan K13 untuk SD, SMP, SMA, dan SMK: rumpun, kelompok, fase, jam per kelas, dan sumber peraturannya (`mod-academic/catalog/subjects.json`).
  2. Yayasan memilih mapel dan lembaga yang menampilkannya: semua lembaga (termasuk yang dibuat nanti) atau lembaga tertentu. Lembaga mandiri memilih untuk dirinya sendiri.
  3. Yayasan dan lembaga dapat menambah mapel manual. Lembaga di bawah Yayasan juga boleh, sebagai pengecualian K-61; kodenya tidak boleh sama dengan mapel yang sudah terlihat.
  4. Lembaga yang sudah memakai mapel di penugasan atau jadwal tidak dapat dilepas dari mapel itu (`SUBJECT_IN_USE`).
  5. Mapel Yayasan yang dibuat sebelum keputusan ini tetap tampil di semua lembaga.
- **Alasan**: daftar mapel resmi tidak perlu diketik ulang, dan tiap lembaga hanya melihat mapel jenjangnya.
- **Rujukan**: `mod-academic/src/subject_catalog.rs`, `edutren-core/src/foundation_basic.rs`, [1797982728](../tasks/1797982728_KATALOG_MAPEL_DAN_ITEM_TAGIHAN.md).
- **Celah yang diterima**: rumpun adalah pengelompokan Edutren, bukan istilah peraturan. PAUD, pendidikan khusus, dan K13 SMK kelompok C (kejuruan) belum ada di katalog; tambahkan manual.

### K-76 — Item tagihan
- **Status**: DISETUJUI pemilik (2026-12-23).
- **Isi**:
  1. Bendahara membuat item (nama, nominal, jatuh tempo) dan memilih penerima menurut lembaga, tingkat, kelas, tahun masuk, jenis kelamin, nama, atau gabungannya. Hanya siswa aktif yang ditagih.
  2. Kriteria yang berbeda digabung dengan DAN; pilihan di dalam satu kriteria dengan ATAU. Siswa dapat ditambah atau dikecualikan satu per satu.
  3. Terbit sendiri, atau otomatis: harian, mingguan, bulanan, per 6 bulan, tahunan, atau tanggal tertentu. Job `invoicing.billing_items` berjalan tiap jam dan memakai tanggal WIB.
  4. Satu tagihan per siswa per periode, dijaga indeks unik database. Penerima dihitung ulang tiap terbit, jadi siswa baru yang cocok ikut ditagih.
  5. Mengubah atau mengakhiri item tidak mengubah tagihan yang sudah terbit; koreksinya tetap lewat void atau credit note.
- **Alasan**: tagihan rutin tidak perlu dibuat per siswa, dan penerbitan ganda tidak mungkin terjadi walau tombol ditekan dua kali.
- **Rujukan**: `edutren-core/src/billing.rs`, `mod-invoicing/src/billing.rs`, [1797982728](../tasks/1797982728_KATALOG_MAPEL_DAN_ITEM_TAGIHAN.md).
- **Celah yang diterima**: izinnya `FINANCE_WRITE`, jadi Admin Lembaga juga dapat membuat item. "Per semester" berarti tiap 6 bulan sejak tanggal pertama, bukan mengikuti semester akademik. Lembaga tanpa modul Tagihan aktif dilewati dan disebutkan.

### K-77 — Papan jadwal dan form dalam dialog
- **Status**: BERLAKU (2026-12-23). Pemilik meminta jam mengajar dan penjadwalan dibuat mudah dan form panjang tidak lagi muncul di halaman; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. Penyusunan jadwal memakai satu papan dengan tiga tab: jadwal, guru dan jam mengajar, jam pelajaran. Satu JP disimpan sebagai satu baris `edu_schedules`.
  2. Isi otomatis hanya mengisi jam kosong dan dapat dibatalkan; jadwal yang sudah ada tidak digeser.
  3. Papan, Daftar jadwal, dan guru pengganti hanya dapat diubah peran penyusun jadwal (penutupan Daftar jadwal dan guru pengganti disetujui pemilik). Peran bawaan guru, musyrif, pustakawan, dan petugas UKS hanya melihat walau memegang `ACADEMIC_WRITE`; guru yang bertugas menyusun jadwal memakai peran kustom.
  4. Form tambah, ubah, dan detail dibuka sebagai dialog. Menutup form yang sudah diisi meminta konfirmasi. Konfirmasi memakai `confirmDialog`, bukan `confirm()` peramban.
  5. Satu ruang hanya untuk satu kelas pada jam, pekan, dan semester yang sama, dijaga trigger database. Berbagi ruang harus disetujui penyusun dan tercatat di `room_shared`. Ruang bernama lapangan atau masjid tidak diperiksa.
  6. Form tidak menampilkan JSON. Isi berstruktur memakai isian `parts`, `pairs`, atau `answers`; kolom teknis disembunyikan.
  7. Form hanya mengirim kolom yang diterima server. Pada jalur generik, kolom yang ditolak disembunyikan saat menambah dan hanya baca saat mengubah.
- **Alasan**: satu klik pada papan dapat mengosongkan jadwal satu sekolah, sedangkan `ACADEMIC_WRITE` diberikan ke guru untuk nilai dan presensi.
- **Rujukan**: `mod-academic/src/timetable.rs`, `timetable_solver.rs`, `lib/app/screens/timetable/`, [1797991909](../tasks/1797991909_UI_UX_DAN_PAPAN_JADWAL.md).
- **Celah yang diterima**: ruang masih diketik, jadi "Lab 1" dan "Laboratorium 1" dianggap berbeda. Kolom yang masih terkunci setelah dibuat tercatat di K-78.

### K-78 — Kolom yang boleh diubah, satu catatan rombel, dan data milik sendiri
- **Status**: BERLAKU (2026-12-23). Pemilik meminta tiga hal yang terkunci setelah dibuat (harga dan kuota, modul ajar dan soal, siswa kelompok) dapat dikerjakan dari layar; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Harga, kuota, dan waktu di jalur generik.** `TYPED_VALUES` di `gen_writable_columns.py` menyebut satu per satu kolom yang diketik orang dan tidak menjadi dasar saldo. Ini mengubah K-53 butir 4 untuk kolom itu saja; `deny()` tidak dilonggarkan. `EDITABLE_WHILE` di `generic_crud.rs` menutup kolom yang sudah final (409 `COLUMN_FINAL`), misalnya anggaran yang sudah disetujui. `NOT_CREATABLE` menolak baris yang harus lahir dari proses lain.
  2. **Isian yang diterima server dibaca dari kode.** `BODY_FIELDS`, `BODY_REQUIRED`, dan `ACTION_BODY` di `capabilities.ts` dibangkitkan dari struct Rust. Form hanya menampilkan isian yang diterima dan menandai yang wajib.
  3. **Keanggotaan rombel hanya dicatat di `edu_study_group_memberships`.** Semua penulisan lewat `edutren_core::classes`: kuota, satu rombel induk per semester, dan perpindahan. `mod_students.study_group_id` dan `grade` mengikuti lewat trigger; keduanya, juga kolom `student_id` dan `study_group_id` pada keanggotaan, tidak dapat ditulis jalur generik.
  4. **`mod_attendance.person_id` berisi id siswa atau id pegawai**, sesuai `person_type`. Cuti dan penggajian memakai id pegawai yang sama. Dompet tetap memakai `core_persons.id`.
  5. **Portal membaca data milik akun sendiri.** Pegawai memakai `SelfService`, siswa dan wali `PortalSelf`. Nama rujukan dikirim di samping id. Hash PIN dan sidik jari dompet tidak dikirim. Slip gaji tampil setelah periodenya diposting.
  6. **Cuti dan klaim diajukan atas nama akun sendiri** bila `employee_id` tidak dikirim.
  7. **Soal CBT** dapat diubah atau dihapus sampai ada jawaban; **modul ajar** dapat diubah selama DRAFT, setelah itu lewat revisi.
  8. **SKPI** dibaca dari data akademik saat ini dan tidak menyimpan salinan; nama rombel unik per lembaga, bukan se-instalasi.
- **Sengaja tetap terkunci**: nominal klaim, total SKS KRS, hitungan sif kasir, skor asesmen kursus, SKS BKD, waktu kirim, pengaju, `source_ref`, dan token bridge. Nilainya hasil hitungan, bukti, atau rahasia.
- **Alasan**: dua catatan rombel yang tidak pernah disamakan membuat siswa yang diisi rombelnya di formulir tidak muncul di jadwal, nilai, dan tagihan. Presensi yang dicatat dari layar tidak ikut dihitung pada slip gaji.
- **Rujukan**: `edutren-core/src/classes.rs`, `edutren-core/src/portal_self.rs`, `mod-academic/src/class_members.rs`, `mod-academic/src/group_roster.rs`, migrasi `…133` sampai `…138`, [1798022314](../tasks/1798022314_ISIAN_TERKUNCI_DAN_UJI_KLIK.md).
- **Celah yang diterima**: 15 tabel belum punya jalur tulis. Ditutup K-79.

### K-79 — Catatan petugas ditulis lewat endpoint modul
- **Status**: BERLAKU (2026-12-23). Pemilik meminta 14 jenis data yang hanya dapat dibaca punya proses tambah, lihat, ubah, dan hapus; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Petugas menulis catatannya sendiri.** Guru, dosen, pengasuh, konselor, instruktur, dan petugas toko memakai endpoint modul dengan izin modul itu. Jalur generik tetap untuk admin (`Manage`), dan tabel-tabel ini ada di `READ_ONLY_TABLES`.
  2. **Satu kerangka.** `edutren_core::records` menegakkan ruang kerja dari token, Akses fitur, kunci baris, pesan galat DB, dan audit. Modul hanya menulis aturannya sendiri.
  3. **Isi sekelas.** Kokurikuler, nilai ekskul, dan presensi kursus diisi dalam satu lembar. Klien mengirim baris yang berubah saja; baris tanpa nilai menghapus catatan. Satu lembar satu transaksi.
  4. **Catatan anekdotal dapat diubah dan dihapus** konselor. Sebelumnya dirancang hanya bertambah. Setiap perubahan tetap tercatat di audit tanpa isinya (K-19).
  5. **Keputusan cuti akademik** milik pemegang `Approve`. Setelah diputuskan, cuti tidak dapat diubah atau dihapus sampai pimpinan membatalkan keputusannya. Status semester mahasiswa mengikuti keputusan.
  6. **Pembelian yang sudah diterima bersifat final** karena stok sudah bertambah. Koreksi stok lewat penyesuaian, bukan dengan mengubah pembelian.
  7. **Pemasok dan sesi kursus ikut dibuka**, karena tanpa keduanya petugas toko dan instruktur masih bergantung pada admin.
  8. **Satu baris untuk satu kejadian.** Indeks unik untuk nilai ekskul, kokurikuler, nomor syahadah, dan nomor pembelian. Bila data lama berisi nilai ganda, yang terbaru dipertahankan; nomor ganda diberi akhiran.
- **Alasan**: data ini diisi harian oleh petugas, bukan admin. Memberi `Manage` kepada petugas membuka semua tabel lain.
- **Rujukan**: `edutren-core/src/records.rs`, `frontend/apps/web/src/lib/app/writeAccess.ts`, migrasi `…139_staff_records_once`, [1798028509](../tasks/1798028509_CRUD_14_CATATAN_PETUGAS.md).
- **Celah yang diterima**: jurnal pembelian dan dua angka stok toko. Ditutup K-80.

### K-80 — Stok dan jurnal toko, ajuan surat, dan ujian dari portal
- **Status**: BERLAKU (2026-12-23). Pemilik meminta sisa pekerjaan K-78 dan K-79 diselesaikan; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Toko menjual produk toko.** Kasir memakai `pos_products`; penjualan, pembatalan, penerimaan, dan koreksi mengubah satu angka dan meninggalkan mutasi. `inventory` adalah barang gudang. Kasir memakainya hanya bila toko belum punya produk.
  2. **Stok boleh tidak dihitung.** Produk tanpa hitungan, misalnya makanan siap saji, dijual tanpa batas. Hitungan mulai berlaku setelah stok awal diisi, barang diterima, atau stok dihitung.
  3. **Jurnal toko.** Penerimaan: persediaan pada utang. Pelunasan: utang pada kas. Penjualan: pendapatan, lalu harga pokok pada persediaan di jurnal terpisah. Barang titipan baru menjadi utang saat terjual, jadi pelunasan pembelian tidak menghitungnya; pembayaran ke penitip dijurnal utang pada kas (sejak K-83 dari layar Utang titipan). Jenis titipan tidak dapat diubah setelah barangnya dipesan. Barang rusak atau kurang menjadi beban operasional.
  4. **Akun kosong tidak menahan transaksi.** Transaksinya tersimpan tanpa jurnal dan tidak disusulkan. Layar Akun jurnal otomatis menyebut akun yang kosong dan dapat mengisinya dengan akun standar.
  5. **Ajuan surat dari portal.** Pemohon diambil dari token; wali hanya untuk anaknya; hanya templat aktif yang ditandai dapat diajukan. Petugas menjawab dengan status dan pesan; penolakan wajib beralasan; pemohon diberi notifikasi.
  6. **Ujian di web.** Token wajib dan acak. Tenggat dihitung server; jawaban disimpan berkala dan diantrekan di peramban saat koneksi putus. Percobaan yang lewat tenggat dikumpulkan server saat dibaca atau saat sesi ditutup.
  7. **Nilai ujian.** Tiap soal 0–100 dan nilai akhir rata-ratanya. Poin guru mengalahkan penilaian otomatis. Lembar jawaban memuat kunci, jadi butuh `AcademicWrite`.
- **Alasan**: kasir dan bagian pembelian memegang barang yang sama. Dua angka stok membuat keduanya salah.
- **Rujukan**: `mod-pos/src/stock.rs`, `mod-letters/src/requests.rs`, `mod-cbt/src/{exam_room,grading}.rs`, migrasi `…140` sampai `…142`, [1798036168](../tasks/1798036168_STOK_JURNAL_SURAT_UJIAN.md).
- **Celah yang diterima**: shift kasir belum ditautkan ke penjualan. Pelunasan ke penitip ditutup K-83. Mode LAN ujian tetap mengikuti K-71. `access_role` templat surat belum ditegakkan.

### K-81 — Area toko sendiri dan menu menurut pekerjaan
- **Status**: BERLAKU (2026-12-23). Pemilik meminta tampilan toko dipisah dan menu guru tidak tampil bagi yang bukan guru; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Area toko.** Kasir, pengelola toko, dan peran kustom yang izinnya hanya `STORE_*` masuk ke `/store`. Yang terbuka hanya modul `pos`, `parent_shop`, layanan kepegawaian, dan akun.
  2. **Ruang pengajar hanya untuk pengajar.** `/teacher` terbuka bagi peran guru dan peran kustom dengan izin kerja guru.
  3. **Kepegawaian di `/staff`.** Presensi, cuti, klaim, slip gaji, penilaian kinerja, surat, dan kartu milik sendiri. Tautan lama `/teacher/...` dialihkan.
  4. **Layar mengajar disembunyikan** dari peran kantor. Admin tetap melihat semuanya. Sejak K-82 dasarnya izin `TEACHING_READ`.
  5. **Katalog toko lewat endpoint modul.** Outlet, kategori, dan produk butuh `StoreManage`; shift butuh `StoreSell`.
- **Alasan**: pekerja toko sering bukan guru. Menu yang tidak dapat dipakai membuat orang ragu mana yang tugasnya.
- **Rujukan**: `lib/app/routes.ts`, `lib/app/liveNav.ts`, `mod-pos/src/store.rs`, [1798040150](../tasks/1798040150_AREA_TOKO_DAN_MENU_PERAN.md).
- **Celah yang diterima**: tidak ada. Izin server untuk nilai ditutup K-82.

### K-82 — Shift kasir dan izin nilai di server
- **Status**: BERLAKU (2026-12-23). Pemilik meminta sisa pekerjaan K-81 diselesaikan; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Satu kasir, satu shift terbuka.** Barang outlet hanya dijual di dalam shift outlet itu. Barang Inventaris tidak punya outlet, jadi tidak wajib shift.
  2. **Tutup shift = hitung laci.** Seharusnya = kas awal + penjualan tunai. Selisih wajib diberi sebab. Setoran boleh dicatat saat itu atau nanti.
  3. **Yang memeriksa bukan kasirnya.** Pengelola toko atau bendahara memverifikasi. Selisih baru dijurnal setelah itu: kurang ke beban, lebih ke pendapatan.
  4. **Izin `TEACHING_READ` dan `TEACHING_WRITE`** untuk komponen dan nilai, kokurikuler, nilai ekskul, progres kitab, nilai dan BAP kampus, pengumpulan tugas, soal, serta percobaan ujian. Dimiliki admin lembaga, kepala, dan guru.
  5. **Peran kustom tidak kehilangan akses.** Migrasi memberi izin baru kepada peran kustom yang sudah punya `ACADEMIC_READ`/`ACADEMIC_WRITE`.
  6. **Layar yang izinnya tidak dipegang menolak dengan jelas**, juga bila alamatnya diketik. Daftar yang hanya dilayani jalur umum `/rows` disembunyikan dari peran tanpa `MANAGE`, karena server pasti menolaknya (bagian ini diganti K-121 butir 6).
- **Alasan**: uang di laci perlu dapat dicocokkan, dan orang yang memegang uang tidak memeriksa dirinya sendiri. Nilai siswa adalah pekerjaan guru, bukan semua pemegang izin akademik.
- **Rujukan**: `mod-pos/src/shifts.rs`, `edutren-core/src/permissions.rs`, migrasi `20261223000143` dan `20261223000144`, `lib/app/ViewGate.svelte`, [1798042479](../tasks/1798042479_SHIFT_KASIR_DAN_IZIN_NILAI.md).
- **Celah yang diterima**: rapor cetak tetap `ACADEMIC_READ` karena tata usaha mencetaknya. Pembatalan penjualan setelah shift ditutup dicatat terpisah sejak K-83.

### K-83 — Pembayaran titipan, struk, dan pembatalan setelah tutup shift
- **Status**: BERLAKU (2026-12-24). Pemilik meminta sisa pekerjaan K-80 dan K-82 ditambahkan; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Satu barang titipan, satu penitip.** Penitip disimpan di produk. Setiap penjualan menyimpan penitipnya sendiri, jadi mengganti penitip hanya berlaku ke depan.
  2. **Bayar sekaligus lunas.** Pembayaran mengambil semua barang yang belum dibayar. Bila ada penjualan baru setelah layar dibuka, server menolak dan jumlahnya dimuat ulang.
  3. **Pembatalan mengurangi utang.** Bila penitip sudah dibayar, kelebihannya dipotong dari pembayaran berikutnya.
  4. **Pengelola toko yang mencatat, bendahara yang membaca.** Uangnya di luar laci kasir dan dijurnal utang pada kas.
  5. **Struk lewat dialog cetak peramban**, kertas 58 atau 80 mm. Tidak perlu driver atau layanan tambahan.
  6. **Hitungan laci tidak berubah setelah ditutup.** Pembatalan sesudahnya dicatat di kolom sendiri dan menurunkan batas setoran.
  7. **Kasir dan pengelola toko boleh mengajukan pembatalan.** Yang menyetujui tetap admin lembaga.
  8. **Log remedial memakai `TEACHING_READ`** dan tidak memuat nilai pertama.
- **Alasan**: penitip menanyakan rincian barangnya, dan kasir yang salah memasukkan barang perlu dapat memintanya dibatalkan.
- **Rujukan**: `mod-pos/src/{consignment,shifts}.rs`, `mod-academic/src/lib.rs`, migrasi `20261223000145`, [1798054515](../tasks/1798054515_TITIPAN_STRUK_DAN_LOG_REMEDIAL.md).
- **Celah yang diterima**: utang titipan lama serta uang diterima dan kembalian. Ditutup K-84.

### K-84 — Uang diterima, utang titipan lama, dan kerangka halaman
- **Status**: BERLAKU (2026-12-24). Pemilik meminta sisa K-83 dikerjakan serta logo, tinggi header, dan footer dirapikan; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Uang diterima boleh dikosongkan** dan berarti uangnya pas, supaya antrean tidak melambat. Bila diisi, server menolak jumlah yang kurang (`POS_CASH_SHORT`). QRIS dan kartu tidak menyimpannya.
  2. **Kembalian tidak disimpan.** Nilainya selalu uang diterima dikurangi total. Hitungan laci tetap memakai total penjualan.
  3. **Utang lama dicatat pengelola toko.** Penjualan lama tidak menyimpan barang mana yang terjual, jadi sistem tidak menebaknya. Catatan masuk jurnal harga pokok pada utang dan dibayar bersama utang lain.
  4. **Catatan manual dapat dihapus selama belum dibayar**, dan jurnalnya dibalik. Utang dari penjualan hanya berkurang lewat pembatalan penjualan.
  5. **Mencoba lagi tidak mencatat dua kali.** Catatan utang lama memakai kunci permintaan yang sama selama isiannya sama. Satu keranjang memakai satu `client_nonce`, jadi percobaan ulang ditolak `DUPLICATE_SALE` bila penjualannya sudah masuk.
  6. **Header dan bilah bawah setinggi 64px** di sidebar dan di halaman. Footer memuat nama ruang kerja dan logo Edutren.
  7. **Halaman publik lembaga memakai logo lembaga.** Bila belum diunggah, dipakai simbol Edutren. Domain utama memakai logo Edutren.
- **Alasan**: kembalian yang dihitung sendiri mudah keliru, dan penitip lama tetap perlu dibayar dari layar yang sama.
- **Rujukan**: `mod-pos/src/{lib,consignment}.rs`, `AppFooter.svelte`, `PublicShell.svelte`, migrasi `20261224000146`, [1798056008](../tasks/1798056008_UANG_DITERIMA_UTANG_LAMA_DAN_KERANGKA.md).
- **Celah yang diterima**: kasir belum memindai barcode.

### K-85 — Kuitansi pembayaran dan cetak jadwal
- **Status**: BERLAKU (2026-12-24). Pemilik menetapkan isi dan ukuran cetaknya; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Setiap pembayaran punya nomor kuitansi**, termasuk cicilan dan pembayaran lama yang diberi nomor oleh migrasi. Nomor yang pernah dipakai tidak dipakai ulang; penomoran melewatinya.
  2. **Kuitansi tagihan anak mencantumkan "Bagian dari"** tagihan induknya, supaya jumlah yang dibayar per unit tetap terbaca.
  3. **QR membuka halaman verifikasi tanpa masuk.** Nama pada halaman itu disamarkan; nomor, tanggal, dan jumlah tampil penuh.
  4. **Bendahara mencetak, wali mengunduh** dari portal untuk anaknya sendiri. Ukuran A4 dan A5 berkop, serta struk 58 dan 80 mm.
  5. **Kode guru dibuat dari nama** dan unik per lembaga. Admin dapat mengubahnya; kode yang sudah diubah tidak ditimpa.
  6. **Jadwal satu lembaga** punya dua bentuk: nama mapel dan guru, atau kode dengan tabel daftar kode.
- **Rujukan**: `mod-invoicing/src/receipts.rs`, `mod-academic/src/timetable.rs`, migrasi `20261224000147` dan `20261224000148`, [1798062513](../tasks/1798062513_KUITANSI_JADWAL_SANDI_GOOGLE_WORKSPACE.md).

### K-86 — Lupa kata sandi
- **Status**: BERLAKU (2026-12-24). Pemilik menetapkan masa berlaku, batas permintaan, dan rutenya; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Link berlaku 2 jam dan sekali pakai.** Batasnya 3 kali per 15 menit per akun dan 5 kali per jaringan. Hanya hash token yang disimpan.
  2. **Pesan selalu sama**, baik akunnya ada, tidak ada, tanpa email, maupun kena batas.
  3. **Kata sandi baru mengeluarkan semua sesi** akun itu.
  4. **Akun yang dibuat lewat SSO** dikirimi alamat halaman kata sandi penyedia SSO-nya, bukan link reset.
  5. **Email memakai kuota lembaga** lewat Layanan Email. Bila kuotanya habis atau pengiriman gagal, admin lembaga menerima notifikasi.
  6. **Admin mereset lewat link sekali pakai** yang berlaku 24 jam di halaman pengguna, sehingga admin tidak mengetahui kata sandinya. Admin lembaga tidak dapat mereset akun yang juga admin di luar ruang kerjanya.
- **Rujukan**: `edutren-core/src/auth/password_reset.rs`, `edutren-core/src/mailer.rs`, migrasi `20261224000149`, [1798062513](../tasks/1798062513_KUITANSI_JADWAL_SANDI_GOOGLE_WORKSPACE.md).

### K-87 — Google Workspace
- **Status**: BERLAKU (2026-12-24). Pemilik menetapkan kepemilikan, klaim, dan reset; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Koneksi milik sendiri selalu didahulukan.** Lembaga tanpa koneksi memakai milik yayasan bila diizinkan, dibatasi satu domain dan satu unit organisasi yang tidak bertumpuk dengan lembaga lain.
  2. **Satu domain hanya punya satu pemilik.** Yayasan melihat ringkasan; daftar akun baru terbuka bila lembaga memberi izin.
  3. **Kunci akun layanan terenkripsi AES-256-GCM** dengan kunci turunan per modul dan per pemilik. Tidak ada endpoint yang mengembalikannya, tidak ikut cadangan ke edutren-website, dan alamat layanan Google tetap (isian `token_uri` di berkas kunci diabaikan).
  4. **Klaim email disetujui admin.** Kata sandi pertama diambil sendiri oleh pemilik akun.
  5. **Reset oleh pemilik langsung berlaku** setelah memasukkan kata sandi Edutren. Bila "perlu persetujuan admin" dinyalakan, persetujuannya berlaku 24 jam untuk satu kali reset.
  6. **Akun admin Google tidak tersentuh** dari Edutren.
  7. **Akun orang yang keluar ditangguhkan otomatis** setelah 7 hari. Bawaannya menyala, dapat dimatikan, dan ada pengecualian per akun.
  8. **Memutus koneksi menghapus kunci dan tautan**; akun di Google tidak berubah.
  9. **Datanya ikut cadangan otomatis** ruang kerja, kecuali kunci akun layanan. Setelah pemulihan, kunci diunggah ulang.
- **Celah yang diterima**: baru diuji dengan tiruan layanan Google, belum dengan Workspace sungguhan. Mengganti `JWT_ACCESS_SECRET` membuat kunci akun layanan harus diunggah ulang.
- **Rujukan**: `mod-google-workspace`, `edutren-core/src/secret_box.rs`, migrasi `20261224000150`, [google_workspace.md](../modules/google_workspace.md), [1798062513](../tasks/1798062513_KUITANSI_JADWAL_SANDI_GOOGLE_WORKSPACE.md).

### K-88 — Daftar modul aplikasi dan situs
- **Status**: BERLAKU (2026-12-24). Pemilik meminta daftar dan kode disamakan serta dijaga uji; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Aplikasi menjadi sumber.** Kunci modul di situs sama dengan kode aplikasi dengan `-` sebagai ganti `_`; nama dan bidangnya juga sama.
  2. **`docs/modules/catalog.json` dibangkitkan dari manifes** dan disalin ke edutren-website. Uji di situs membandingkan salinan itu dengan cabang `main` repo ini, lalu membandingkan daftar, nama, bidang, dan ikon situs dengan salinannya.
  3. **Kode lama tetap dibaca** (`e-vote`, `research`, `qa`, `pddikti`) karena lisensi yang sudah terbit memuatnya.
  4. **Tanda "segera hadir" diatur di situs**, tidak ikut katalog.
- **Rujukan**: `tools/gen/gen_module_catalog.py`, `edutren-shared/src/modules.rs`, [1798062513](../tasks/1798062513_KUITANSI_JADWAL_SANDI_GOOGLE_WORKSPACE.md).

### K-89 — Isi cadangan ruang kerja
- **Status**: BERLAKU (2026-12-24). Pemilik meminta isinya dilengkapi; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Semua modul ikut tanpa didaftarkan.** Modul yang belum punya kelompok masuk "Persuratan, TTE & modul lain". Tabel rincian ikut lewat rujukan wajib ke tabel modul yang memiliki `scope_type` dan `scope_id`.
  2. **Tabel inti didaftarkan** di `CORE_TABLES`. Uji `every_table_is_backed_up_or_left_out_on_purpose` gagal bila ada tabel baru yang tidak ikut dan tidak dikecualikan.
  3. **Yang sengaja tidak ikut**: sandi, token, sesi, kunci, antrean, notifikasi, dan data milik server. Kolom yang dibuang dicatat di `redacted_columns` pada `manifest.json`.
  4. **Cadangan yayasan tidak memuat data lembaganya**; tiap lembaga punya cadangan sendiri.
  5. **Batas 250 MB dihitung dari ukuran ZIP**, bukan data mentah.
- **Celah yang diterima**: belum ada pemulihan dari ZIP ini lewat aplikasi. Pemulihan penuh server memakai `pg_dump` sesuai [runbook](../07-deployment/backup-restore-runbook.md).
- **Rujukan**: `edutren-core/src/backups.rs`, `tests/tenant/tests/backups.rs`, [1798062513](../tasks/1798062513_KUITANSI_JADWAL_SANDI_GOOGLE_WORKSPACE.md).

### K-90 — Push dan menu aplikasi HP
- **Status**: BERLAKU (2026-12-24). Pemilik meminta aplikasi HP benar-benar tersambung; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Push lewat Expo Push Service**, karena aplikasi HP mendaftarkan token Expo. `FCM_SERVER_KEY` dihapus. Instalasi tidak butuh kunci; `EXPO_ACCESS_TOKEN` hanya bila proyek Expo mewajibkannya.
  2. **Pemberitahuan untuk satu peran** sampai ke HP semua pemegang peran itu di ruang kerja tersebut, kecuali yang mematikan push.
  3. **Satu HP satu pemilik.** Token berpindah ke akun yang masuk terakhir, dihapus saat keluar, dan dihapus bila Expo menjawab `DeviceNotRegistered`.
  4. **Server memilih layar** menurut peran dan modul yang aktif (`audience` dan `needs` di `mobile_manifest.json`). Aplikasi tidak menebak dari nama peran.
  5. **Kunci manifes dibuat otomatis** oleh pemasang (`EDUTREN_SSO_SIGNING_KEY`). Kunci yang salah format menghentikan start, bukan diam-diam mematikan tanda tangan.
- **Celah yang diterima**: push ke HP asli butuh `google-services.json` dan kredensial push di EAS milik pemilik. Baru diuji dengan penerima tiruan.
- **Rujukan**: `bins/edutren-server/src/notifications.rs`, `edutren-core/src/{notifications,mobile}.rs`, [mobile-ota-pipeline.md](../07-deployment/mobile-ota-pipeline.md), [1798084800](../tasks/1798084800_KETERHUBUNGAN_TIGA_APLIKASI.md).

### K-91 — Presensi mandiri
- **Status**: BERLAKU (2026-12-24). Pemilik menyetujui pemeriksaan jarak dari lokasi lembaga; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Hanya pegawai** yang mencatat presensinya sendiri dari HP. Siswa tetap dicatat guru atau perangkat.
  2. **Lokasi lembaga wajib diatur** admin lebih dulu di Pengaturan. Di luar radius ditolak dengan menyebut jaraknya.
  3. **Lokasi tiruan ditolak** bila sistem HP melaporkannya.
- **Celah yang diterima**: HP yang sudah dimodifikasi tetap bisa menyembunyikan lokasi tiruan.
- **Rujukan**: `mod-attendance/src/self_service.rs`, [1798084800](../tasks/1798084800_KETERHUBUNGAN_TIGA_APLIKASI.md).

### K-92 — Modul berbayar dan aplikasi mitra
- **Status**: BERLAKU (2026-12-24). Pemilik meminta penjualan di situs berpengaruh di aplikasi; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Situs mengirim `paid_modules`**, yaitu modul yang sedang dijual terpisah. Modul di luar daftar itu tetap gratis (K-67).
  2. **Yang ditolak hanya pemasangan baru.** Modul yang sudah terpasang tidak pernah dimatikan karena tagihan. Bila izinnya belum ada, instalasi bertanya sekali lagi ke situs sebelum menolak, sehingga modul yang baru dibayar langsung bisa dipasang.
  3. **Aplikasi mitra hanya membaca** lewat `/api/v1/partner/*`, sebatas lembaga dan jenis data yang diizinkan pemilik di situs. NIK tidak ikut.
  4. **Token yayasan membawa izin mitra lembaganya** (`institution_code`), karena lembaga di bawah yayasan tidak punya token sendiri.
- **Rujukan**: `edutren-core/src/{license,partner_api}.rs`, `docs/LICENSE-API.md` di edutren-website, [1798084800](../tasks/1798084800_KETERHUBUNGAN_TIGA_APLIKASI.md).

### K-93 — Pendaftar daring dan webhook
- **Status**: BERLAKU (2026-12-24). Pemilik meminta alurnya tersambung; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Pendaftar yang diterima dijadikan siswa dengan satu tombol**, memakai data formulirnya. Pendaftar menerima kabar tiap perubahan status dan dapat membukanya di halaman publik.
  2. **Gelombang dibuka dan ditutup** lewat tombol status; hanya gelombang terbuka yang tampil ke publik.
  3. **Webhook dipicu di basis data** (siswa, tagihan, presensi, izin), sehingga semua jalur perubahan ikut. Kiriman ditandatangani HMAC, hanya ke HTTPS publik, dan diulang bila gagal.
  4. **Webhook lama harus dibuatkan rahasia baru**, karena dulu hanya hash-nya yang disimpan.
- **Rujukan**: `mod-students/src/{admission,ppdb}.rs`, `mod-services/src/open_api.rs`, migrasi `20261224000152` dan `20261224000153`, [1798084800](../tasks/1798084800_KETERHUBUNGAN_TIGA_APLIKASI.md).

### K-94 — Demo dari situs
- **Status**: BERLAKU (2026-12-24). Pemilik meminta demo benar-benar berfungsi; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Tanpa server demo, permintaan hanya dicatat** dan admin diberi tahu. Situs tidak lagi mengirim alamat atau kata sandi rekaan.
  2. **Dengan server demo, ruang kerja diisi data contoh** sesuai jenis lembaga dan terhapus sendiri saat masanya habis.
- **Celah yang diterima**: server demo, DNS, dan `DEMO_SANDBOX_*` harus disiapkan pemilik.
- **Rujukan**: `edutren-core/src/{email_bridge,dev_seed}.rs`, `apps/api/src/routes/info.rs` di edutren-website, [1798084800](../tasks/1798084800_KETERHUBUNGAN_TIGA_APLIKASI.md).

### K-95 — Isian compose
- **Status**: BERLAKU (2026-12-25). Pemilik meminta compose hanya berisi yang benar-benar dibutuhkan, selebihnya ikut sendiri seperti pemasangan biner; rincian di bawah dipilih pelaksana.
- **Isi**:
  1. **Satu isian wajib**: `PUBLIC_APP_URL`. Di Coolify nilainya mengikuti domain. `EDUTREN_VERSION` satu-satunya isian opsional yang disebut di compose.
  2. **Rahasia dibuat `db-init`** dan disimpan di volume `app_config`. Environment menang atas simpanan, sehingga pemasangan lama tidak berubah.
  3. **Variabel baru harus punya bawaan di server** atau dibuat `db-init`; jangan menambah `${NAMA}` di compose. Penjaganya `tools/gen/gen_coolify_compose.py --check`.
- **Celah yang diterima**: rahasia tidak terlihat di layar panel; salinannya diambil dari `/app/.env` di container `api`.
- **Rujukan**: `infra/compose/docker-compose.selfhosted.yml`, `infra/compose/docker-compose.coolify.yml`, [1798101499](../tasks/1798101499_PANDUAN_DOKPLOY_COOLIFY.md).

### K-96 — Isi image API
- **Status**: BERLAKU (2026-12-25). Usulan pelaksana, disetujui pemilik.
- **Isi**: image `edutren-api` hanya memuat `edutren-server` dengan semua modul di dalamnya. Biner `edutren-mod-*` dan `edutren-module-unit` (4,7 GB dari 5,3 GB) tidak disertakan karena mode bawaan tidak memakainya.
- **Celah yang diterima**: `EDUTREN_MODULES=sidecar` tidak didukung di container. Modul di server lain memakai paket biner sampai image node modul ada.
- **Rujukan**: `infra/docker/Dockerfile.backend`, [1798101499](../tasks/1798101499_PANDUAN_DOKPLOY_COOLIFY.md).

### K-97 — Pembersihan berkas dan kode tak terpakai
- **Status**: BERLAKU (2026-12-25). Usulan pelaksana, disetujui pemilik.
- **Isi**:
  1. Kerangka `services/face-recognition` dihapus karena menyimpan data wajah di server, bertentangan dengan K-68. `cbt-lan-node` dan `neofeeder-bridge` tetap disimpan.
  2. Rincian mesin dev pemilik dicatat di `AGENTS.local.md`, yang tidak masuk Git. Repo ini publik.
  3. Laporan mentah pemindaian keamanan tidak disimpan di repo; cukup ringkasannya di task file.
  4. Generator potongan migrasi hanya satu: `tools/gen/gen_module_migration.py`.
- **Celah yang diterima**: berkas yang dihapus masih terbaca di riwayat Git.
- **Rujukan**: [1798203345](../tasks/1798203345_PEMBERSIHAN_REPO.md).

### K-98 — Image, biner, dan deploy hanya saat rilis
- **Status**: BERLAKU (2026-12-25). Perintah pemilik.
- **Isi**:
  1. Image container dan paket biner `edutren` hanya dibangun dan diterbitkan untuk tag `v*`. Run manual hanya bangun percobaan dan tidak menerbitkan apa pun.
  2. `edutren-website` di-deploy ke produksi hanya untuk tag `v*` atau run manual. Merge ke `main` tidak men-deploy.
- **Celah yang diterima**: kesalahan Dockerfile baru terlihat saat run manual atau rilis. Tag image `main` di ghcr.io tidak diperbarui lagi; server yang memakainya harus pindah ke `latest` atau versi tertentu.
- **Rujukan**: [1798206000](../tasks/1798206000_INSTALLER_DAN_RILIS.md).

### K-99 — Rapor terbit per kelas dan kabar untuk wali
- **Status**: BERLAKU (2026-12-26). Permintaan pemilik.
- **Isi**:
  1. Rapor terbit lewat layar Rapor, satu kelas sekaligus atau satu per satu, dengan izin `AcademicWrite`. Rapor yang ditarik kembali menjadi draf dan hilang dari portal.
  2. Modul tidak mengirim notifikasi wali sendiri. Modul menaruh `GuardianNotice` di outbox (target `guardian_notices`); worker gateway mencari wali yang punya akun dan peran `GUARDIAN` aktif di lembaga itu.
  3. Notifikasi memuat nama siswa, kategori, poin, dan tanggal. Uraian catatan hanya ada di portal.
- **Celah yang diterima**: nilai rapor dihitung saat dibuka, belum dibekukan saat terbit.
- **Rujukan**: [1798299576](../tasks/1798299576_CETAK_RAPOR_PORTAL_DAN_KABAR_WALI.md).

### K-100 — Struktur repo: satu server bermodul, dirapikan dari dalam
- **Status**: BERLAKU (2026-12-27). Permintaan pemilik.
- **Isi**:
  1. Edutren tetap satu server yang dibagi per modul (crate `mod-*`, skema `m_<modul>`), bukan service terpisah. Service sendiri hanya untuk perangkat dan jembatan (`backend/services/`) serta penempatan modul K-31.
  2. Tiga repo tetap terpisah: `edutren` publik, `edutren-website` dan `edutren-mobile` privat.
  3. Skrip dan berkas khusus pengembangan ada di `infra/dev/`, Dockerfile di `infra/docker/`, skrip peran DB modul di `infra/postgres/`, dan berkas compose (`docker-compose.selfhosted.yml`, `.host-ports.yml`, `.build.yml`, `.coolify.yml`, `.env.selfhosted.example`) di `infra/compose/` (keputusan pemilik). Nama proyek compose dipatok `name: infra` supaya volume server lama (`infra_postgres_data`, ...) tetap dipakai; server yang menjalankan dari klon git memindah `infra/.env` ke `infra/compose/.env` sekali, dan panel Dokploy bersumber Git mengganti Compose Path (`docker-compose.md` §8, `dokploy-coolify.md`).
  9. Alat analisis dibagi tiga: `tools/analysis/` memegang fakta kode bersama (`module_facts.py`, `inventory.py`, `fkscan.py`, `gen_inventory_md.py`) dan keluaran `out/`; `tools/gen/` memegang generator `gen_*.py`; `tools/check/` memegang gerbang (`check_*.py`, `db_lint.py`, `scope_lint.py`, `pii_log_lint.py`, `lang_gate.py`) beserta daftar bekunya. Skrip saling mengimpor lewat `sys.path` yang memuat ketiga folder. Catatan di `docs/modules/catalog.json` tetap menyebut path lama karena salinan di `edutren-website` dibandingkan byte demi byte dengan `main`.
  4. Task file ada di `docs/tasks/`. `Makefile` di akar repo menjadi satu-satunya daftar gerbang; CI memanggil target yang sama.
  5. Kode web satu modul dikelompokkan di `frontend/apps/web/src/lib/modules/<kelompok>/`: konfigurasi layar `<kode>.ts`, aksi tabel `actions.ts`, layar dan panel khusus di `screens/` dan `panels/`. `lib/app` hanya memegang kerangka (`shell/`), layar dan input generik (`data/`), pengaturan (`settings/`), portal (`portal/`), dan gabungan registri (`ACTIONS`, `customScreens.ts`, `panelSpecs.ts`).
  6. Berkas Rust di atas ±3.000 baris dipecah per fitur menjadi submodul di crate yang sama, dengan `pub use <sub>::*` di induk sehingga path publik tidak berubah (`edutren-core/src/sso/`, `mod-academic/src/{periods,structure,schedules,assessment,...}.rs`). Alat analisis membaca fungsi `pub(super)`/`pub(crate)`.
  7. `edutren-core` dipecah berlapis. Di bawah inti (tanpa basis data atau HTTP): `edutren-auth` (Argon2id, TOTP, kunci tanda tangan OIDC), `edutren-licensing` (PASETO v4, klaim dan jawaban konsol lisensi), `edutren-modhost` (katalog manifest, aturan kepercayaan modul, tanda tangan artefak, peran DB modul, runner sidecar); inti mengekspor ulang di path lama. Di atas inti: `edutren-identity` (`auth`, `sso`, `mfa`, `mobile`), `edutren-module-gateway` (`module_host`, `module_artifacts`, `module_placement`, `apps`), dan `edutren-api` (router `/api/v1`, `CoreApiDoc`, `module_openapi`). Supaya itu mungkin, empat sisi melingkar diputus: `parse_signing_key` pindah ke `edutren-auth`, `email_bridge` memakai `edutren-auth`, tabel runtime modul dan penempatan pindah ke `edutren-core/src/module_runtime.rs`, klien OIDC per domain ke `edutren-core/src/oidc_clients.rs`. Seluruh lisensi pindah ke `edutren-licensing`: aturan murni (`policy`), kode basis data dan alur console (`store`, `console_store`), dan kunci tulis (`lock`). Ia tidak mengenal `AppState`: yang dibutuhkannya dari aplikasi ditulis sebagai trait `LicenseConfig` dan `LicenseHost` (pool, konfigurasi, sinkron merek setelah laporan, nama modul), yang diimplementasikan inti di `license.rs`. Modul `license`, `license_lock`, `license_console` di inti tinggal pengekspor ulang plus dua penghubung: `lock_guard` (middleware axum atas `AppState`) dan `ensure_purchased` (menghitung modul yang bertambah dari rencana pemasangan, lalu memanggil `ensure_modules_purchased`).
  8. Tipe kabel API (bentuk permintaan dan jawaban, tanpa kode runtime) ada di `frontend/packages/api-client/src/types.ts`. `edutren-mobile` menyalinnya apa adanya ke `lib/edutren-api.generated.ts` lewat `scripts/sync-api-types.mjs`, dan CI mobile memeriksa salinannya sama dengan `main`. Berkas ini tidak boleh mengimpor apa pun.
- **Rujukan**: [1798388006](../tasks/1798388006_PERAPIAN_STRUKTUR_REPO.md).

### K-101 — Admin Yayasan membaca data orang di lembaganya
- **Status**: BERLAKU (2026-12-30). Permintaan pemilik.
- **Isi**: daftar dan rincian pegawai, siswa, wali, dan mutasi di ruang Yayasan memuat data semua lembaga di bawahnya, dengan kolom dan saringan Lembaga, hanya baca, NIK disamarkan. Perubahan tetap dilakukan di ruang kerja lembaga. Jalur bersama: `edutren-core/src/oversight.rs`.
- **Rujukan**: [1798638800](../tasks/1798638800_PERBAIKAN_DATA_SEKOLAH.md).

### K-102 — Klasifikasi pegawai dan satminkal diturunkan
- **Status**: BERLAKU (2026-12-30). Permintaan pemilik.
- **Isi**:
  1. Jenis GTK satu-satunya isian; kategori tenaga kerja dihitung server darinya, dan pilihan peran fungsional mengikuti kategori itu.
  2. Pendidikan terakhir diambil dari jenjang tertinggi di riwayat pendidikan. Nama sekolah wajib untuk riwayat baru.
  3. Satminkal terisi dari lembaga aktif; hanya satminkal eksternal yang diketik. Yayasan bukan pilihan satminkal.
- **Rujukan**: [1798638800](../tasks/1798638800_PERBAIKAN_DATA_SEKOLAH.md).

### K-103 — Data orang tua dan wali dikelola di modul siswa
- **Status**: BERLAKU (2026-12-30). Permintaan pemilik.
- **Isi**: `core_guardianships` menyimpan hubungan (Ayah/Ibu/Wali) dan kontak utama. NIK yang sudah terdaftar memakai data orang yang ada. Menghapus hanya melepas hubungan, bukan data orangnya.
- **Rujukan**: [1798638800](../tasks/1798638800_PERBAIKAN_DATA_SEKOLAH.md).

### K-104 — Mutasi siswa
- **Status**: BERLAKU (2026-12-30). Permintaan pemilik.
- **Isi**: lembaga asal selalu ruang kerja aktif. Tujuan hanya lembaga lain seyayasan yang sejenjang; lembaga tanpa jenjang (mis. pesantren) tidak ditawarkan. Nomor dan surat pindah dibuat sistem; unggah surat hanya untuk mutasi masuk.
- **Rujukan**: [1798638800](../tasks/1798638800_PERBAIKAN_DATA_SEKOLAH.md).

### K-105 — Penilaian milik guru pengampu; aturan dan semester otomatis
- **Status**: BERLAKU (2026-12-30). Permintaan pemilik.
- **Isi**:
  1. Penilaian, nilai, dan TP ditulis guru yang ditugaskan mengajar mapel dan kelasnya; admin hanya melihat. Kelas dengan jam pelajaran berjalan terpilih otomatis.
  2. TP dipakai bersama guru semapel di tingkat yang sama dan berlaku lintas tahun, jadi tidak terikat semester.
  3. Bobot, KKTP, dan kebijakan remedial per jenis penilaian diisi admin sekali di `grd_assessment_rules`. Perubahan berlaku untuk penilaian yang dibuat sesudahnya.
  4. Catatan per semester menyimpan `period_id` yang diisi basis data. Catatan milik rombel mengikuti semester rombelnya; hari libur di antara dua semester masuk semester sebelumnya. Daftar dibuka pada semester aktif.
- **Rujukan**: [1798638800](../tasks/1798638800_PERBAIKAN_DATA_SEKOLAH.md).

### K-106 — Jalur `/rows` memeriksa rujukan
- **Status**: BERLAKU (2026-12-31). Permintaan pemilik.
- **Isi**: menambah dan mengubah baris lewat `/rows` menolak rujukan ke data di luar ruang kerja (`REFERENCE_NOT_FOUND`), termasuk perubahan yang menunggu persetujuan. Hanya kolom yang nilainya berubah yang diperiksa, sehingga data lama tetap bisa disunting. Kode: `edutren-core/src/row_references.rs`.
- **Rujukan**: [1798675200](../tasks/1798675200_ALUR_PENILAIAN_SPMB_DAN_DOMPET.md).

### K-107 — Kokurikuler oleh koordinator, ekstrakurikuler oleh pembina
- **Status**: BERLAKU (2026-12-31). Permintaan pemilik.
- **Isi**:
  1. Setiap rombel menunjuk satu koordinator kokurikuler. Hanya dia yang mengisi; admin melihat. Rombel tanpa koordinator belum bisa diisi.
  2. Alur ekskul: data ekskul, pembina, peserta per semester (`saf_extracurricular_members`), lalu nilai. Peserta dan nilai hanya ditulis pembinanya, dan hanya peserta yang bisa dinilai. Peserta boleh dari rombel mana pun.
- **Rujukan**: [1798675200](../tasks/1798675200_ALUR_PENILAIAN_SPMB_DAN_DOMPET.md).

### K-108 — Dompet milik Yayasan
- **Status**: BERLAKU (2026-12-31). Permintaan pemilik.
- **Isi**:
  1. Satu orang satu dompet per jenis untuk seluruh Yayasan, dipakai di lembaga mana pun di bawahnya. Lembaga mandiri tetap punya dompet sendiri. Dompet ganda dari masa sebelumnya digabung migrasi 161.
  2. Jurnal ditulis di buku lembaga tempat uangnya bergerak. Selisih antarlembaga ditampilkan di rekap bulanan, dan penyelesaiannya dilakukan di luar sistem.
  3. Mandat hanya dari wali siswa pemilik dompet, atau pemiliknya sendiri bila pegawai atau sudah dewasa.
  4. Tagihan dibayar dari dompet hanya lewat auto-debit, dan hanya tagihan pemilik dompet. Loket tagihan menolak kanal dompet karena saldonya tidak ikut terpotong.
- **Rujukan**: [1798675200](../tasks/1798675200_ALUR_PENILAIAN_SPMB_DAN_DOMPET.md).

### K-109 — SPMB: tahun ajaran dan alamat pendaftaran
- **Status**: BERLAKU (2026-12-31). Permintaan pemilik.
- **Isi**: gelombang menyimpan tahun ajaran masuk, terisi otomatis dari tahun pertama yang mulai setelah gelombang dibuka, dan wajib ada sebelum dibuka untuk umum. Formulir publik ada di `/admission`: alamat lembaga langsung ke formulirnya, alamat Yayasan menampilkan pilihan lembaga. Alamat itu ditampilkan di layar Gelombang SPMB.
- **Rujukan**: [1798675200](../tasks/1798675200_ALUR_PENILAIAN_SPMB_DAN_DOMPET.md).

### K-110 — Akun tertaut ke data orang lewat NIK
- **Status**: BERLAKU (2026-12-31). Permintaan pemilik.
- **Isi**: basis data menautkan akun ke data orang dengan NIK yang sama di ruang kerja yang sama, saat akun atau datanya dibuat dan untuk data lama. Akun pendaftar tidak ditautkan karena NIK-nya belum diperiksa. Bila NIK berbeda, admin menautkannya di halaman pengguna; akun yang tertaut di lembaga lain tidak bisa diambil alih.
- **Rujukan**: [1798675200](../tasks/1798675200_ALUR_PENILAIAN_SPMB_DAN_DOMPET.md).

### K-111 — Rujukan dan pilihan yang saling terkait diperiksa di server
- **Status**: BERLAKU (2026-12-31). Permintaan pemilik.
- **Isi**: setiap id yang dikirim formulir harus menunjuk ke data ruang kerja sendiri (`refs::ensure_reference`), karena kunci asing mengabaikan RLS. Dua pilihan dalam satu data yang harus sejalan diperiksa dengan `refs::ensure_matches`; jalur `/rows` memakai daftar `AGREEMENTS` dan `SPANS` di `row_references.rs`. Di web, batas dan petunjuk isian ditulis sekali di `app/data/fieldGuides.ts` dan diperiksa sebelum dikirim.
- **Rujukan**: [1798691187](../tasks/1798691187_ISIAN_JELAS_DAN_RELASI.md).

### K-112 — KRS dan nilai mata kuliah
- **Status**: BERLAKU (2026-12-31). Permintaan pemilik.
- **Isi**:
  1. KRS berisi kelas kuliah yang dipilih; total SKS dihitung dari kelasnya, tidak diketik. Batas 24 SKS, atau 21 bila IPS semester terakhir di bawah 3,00. Satu mata kuliah hanya dari satu kelas, dan kelas penuh ditolak.
  2. Urutan status: draf atau ditolak, diajukan, lalu disetujui atau ditolak. KRS yang disetujui bisa dibuka lagi hanya selama belum ada nilai.
  3. Prasyarat yang belum lulus ditolak (dikoreksi K-113; semula hanya diperingatkan).
  4. Nilai hanya diisi dosen pengampu, per kelas, untuk mahasiswa yang KRS-nya disetujui. Huruf mengikuti angka: A mulai 85, B 75, C 65, D 50, selain itu E.
  5. Nilai dikunci sekaligus satu kelas setelah lengkap, lalu IPS dan IPK dihitung. Mata kuliah yang diulang dihitung sekali dengan nilai terbaik. Nilai terkunci hanya berubah lewat revisi dengan alasan.
- **Rujukan**: [1798694400](../tasks/1798694400_PILIH_KELAS_KRS.md).

### K-113 — Dosen PA, jadwal kelas kuliah, dan prasyarat
- **Status**: BERLAKU (2026-12-31). Permintaan pemilik. Mengoreksi K-112 butir 3.
- **Isi**:
  1. KRS hanya disetujui, ditolak, atau dibuka lagi setelah disetujui oleh dosen PA mahasiswa atau ketua program studinya. Tidak ada pengecualian untuk admin. KRS yang belum diputuskan boleh ditarik ke draf oleh pemegang izin akademik. Tanpa dosen PA dan ketua program studi, KRS tidak bisa diajukan.
  2. Dosen PA, program studi, kelas kuliah, dan mata kuliah yang sudah lulus hanya diatur bagian akademik; peran pengajar, pustakawan, dan petugas kesehatan ditolak walau punya izin tulis akademik.
  3. Jadwal kelas kuliah berisi hari, jam mulai, dan jam selesai; satu kelas satu pertemuan pekanan (dikoreksi K-117: boleh lebih dari satu). Dosen, ruang, mahasiswa peserta, dan jadwal rombel tidak boleh bentrok, dan basis data yang menolaknya. Ruang boleh ditandai dipakai bersama. Teks lama yang tidak terbaca sebagai hari dan jam tetap disimpan sebagai catatan.
  4. Kelas yang jamnya bentrok atau prasyaratnya belum lulus tidak bisa dipilih di KRS.
  5. Mata kuliah yang lulus sebelum memakai Edutren, pindahan, atau RPL dicatat dengan nilai A sampai D. Catatan itu memenuhi prasyarat dan masuk IPK serta total SKS, tidak masuk IPS.
- **Rujukan**: [1798697100](../tasks/1798697100_DOSEN_PA_JADWAL_BENTROK_DAN_PRASYARAT.md).

### K-114 — Data contoh per jenis lembaga dan foto profil
- **Status**: BERLAKU (2026-12-31). Permintaan pemilik.
- **Isi**:
  1. "Isi data contoh" mengikuti jenis lembaga: jenjang, kelas, mata pelajaran, program studi, asrama, atau program kursus, lengkap dengan orang tua, jadwal, presensi, nilai, dan tagihan. Semua orang dan nomor karangan; hanya nama buku dan pengarangnya yang nyata.
  2. Data contoh boleh dijalankan ulang dan tidak mengubah data yang sudah ada. Bagian yang berbenturan dengan data pengguna dilewati seluruhnya dan disebut di layar. Tagihan contoh hanya untuk siswa contoh.
  3. Foto profil diganti di avatar orangnya. Setiap orang boleh mengganti fotonya sendiri; foto orang lain hanya oleh pemegang izin `MANAGE`, `HR_WRITE`, atau `ACADEMIC_WRITE` untuk orang yang tercatat di ruang kerja itu.
  4. Foto disimpan sebagai berkas privat per ruang kerja dan dibuka lewat tautan paling lama 10 menit. Foto yang ditolak pemeriksa tidak ditampilkan.
  5. Foto atau dokumen identitas yang diganti, dihapus, atau milik orang yang datanya dianonimkan ikut dihapus berkasnya.
- **Rujukan**: [1798716000](../tasks/1798716000_DATA_CONTOH_DAN_FOTO_PROFIL.md).

### K-115 — Dompet di loket tagihan dan satu editor per berkas
- **Status**: BERLAKU (2026-12-31). Permintaan pemilik.
- **Isi**:
  1. "Catat pembayaran" menerima dompet siswa, sendiri atau digabung dengan satu cara bayar lain (tunai, transfer, VA, QRIS). Saldo selalu terlihat, dan nominal di atas saldo ditolak di layar dan di server.
  2. Bagian dompet dan bagian lain dicatat dalam satu transaksi sebagai dua kuitansi; bila salah satu gagal, keduanya batal.
  3. Dompet di loket hanya terbuka dengan PIN pemiliknya atau mandat wali yang masih cukup. Semua pembayaran bermandat pada bulan berjalan ikut menghabiskan batas mandat.
  4. Tagihan induk Yayasan tetap tidak dibayar dari dompet siswa.
  5. Formulir yang nominalnya punya batas (saldo, sisa angsuran, sisa pinjaman, dana program) menampilkan batas itu dan menolak nominal di atasnya sebelum dikirim.
  6. Isi sebuah templat hanya punya satu editor: kartu identitas di Desainer kartu, surat di Studio Surat. Ukuran kertas kartu dipilih di layar cetaknya. Daftar templat surat hanya mengatur nama, kategori, izin pengajuan, dan status.
  7. PIN dompet yang salah dibalas 403, bukan 401. Aplikasi menanggapi 401 dengan memperbarui sesi lalu mengirim ulang.
- **Rujukan**: [1798732800](../tasks/1798732800_BAYAR_DARI_DOMPET_DAN_SATU_EDITOR.md).

### K-116 — KRS dan pembayaran dari dompet di portal
- **Status**: BERLAKU (2026-12-31). Permintaan pemilik.
- **Isi**:
  1. Mahasiswa membuat KRS sendiri di portal untuk semester yang belum berakhir, sudah punya kelas untuk program studinya, dan belum ada KRS-nya. Program studi dan nomor semester diisi dari data mahasiswa, bukan dikirim dari layar.
  2. Aturan kelas sama dengan bagian akademik (K-112, K-113): batas SKS, kuota, jadwal bentrok, dan prasyarat diperiksa oleh kode yang sama.
  3. Mahasiswa hanya mengisi, mengajukan, dan menarik kembali sebelum diputuskan. Keputusan tetap di dosen PA atau ketua program studi, juga bila mahasiswanya sekaligus dosen. Setelah semester berakhir KRS terkunci di portal.
  4. Wali membayar tagihan anaknya dari dompet anak itu, penuh atau sebagian. Akun wali menjadi persetujuannya: tanpa PIN, tanpa mandat, dan tidak menghabiskan batas mandat. Transaksinya ditandai `GUARDIAN` agar terbedakan dari pembayaran di loket.
  5. Akun peserta didik tidak bisa membayar tagihan dari portal.
  6. Satu kode pilihan boleh dibaca berbeda per kolom (`COLUMN_VALUE_LABELS`): `TRANSFER` berarti "Transfer" pada pembayaran dan "Mutasi" pada SK. Kata umum dipakai bila kolomnya tidak disebut.
- **Rujukan**: [1798736400](../tasks/1798736400_KRS_PORTAL_DAN_BAYAR_WALI.md).

### K-117 — Kelas kuliah dengan beberapa pertemuan sepekan
- **Status**: BERLAKU (2026-12-31). Permintaan pemilik. Mengoreksi K-113 butir 3.
- **Isi**:
  1. Satu kelas kuliah punya satu sampai tujuh pertemuan sepekan. Pertemuan pertama tetap di kolom hari dan jam; sisanya di `pt_class_offerings.more_meetings`. Ruang yang dikosongkan berarti ruang kelas itu.
  2. Pemeriksaan bentrok dosen, ruang, peserta, dan rombel membaca semua pertemuan lewat satu fungsi basis data (`m_academic.pt_meetings`). Pertemuan sekelas juga tidak boleh saling tumpang tindih.
  3. Jadwal kuliah di portal mahasiswa, wali, dan dosen diambil dari kelas kuliahnya, bukan dari jadwal pelajaran rombel. Mahasiswa hanya melihat kelas dari KRS yang sudah disetujui.
- **Rujukan**: [1798740000](../tasks/1798740000_BEBERAPA_PERTEMUAN_DAN_ISIAN_LAYAR.md).

### K-118 — Isian di editor surat, desainer kartu, dan papan jadwal
- **Status**: BERLAKU (2026-12-31). Permintaan pemilik.
- **Isi**:
  1. Isian yang tidak dipakai oleh kode mana pun dihapus dari layar: "Akses peran" di surat dan kartu, deskripsi desain kartu, serta ukuran kustom dan PDF server di cetak massal kartu.
  2. Perubahan yang belum tersimpan tidak hilang diam-diam: pengguna ditanya sebelum pindah, dan setiap isian ikut "Urungkan". Isian surat yang dikosongkan benar-benar dikosongkan di data.
  3. Desain kartu mengikuti ukuran dan arah kartunya. Elemen yang melewati tepi diberi tahu dan bisa dimuatkan ke ukuran kartu. Printer kartu mencetak satu kartu penuh tanpa margin; arah dan margin hanya diatur untuk kertas biasa.
  4. Setiap kartu dicetak dengan desain saat ia diterbitkan, kecuali pengguna memilih desain lain.
  5. Penerbitan massal mencakup semua anggota yang dipilih atau batal seluruhnya; masa berlaku tidak boleh lampau. UID ganda saat impor chip hanya menggagalkan barisnya sendiri.
  6. Guru pengganti hanya untuk tanggal pelajaran itu benar-benar berlangsung, bukan guru yang sama, dan bukan guru yang sedang mengajar.
  7. Templat surat wajib punya nama dan isi, dan pembuatannya tercatat di audit.
- **Rujukan**: [1798740000](../tasks/1798740000_BEBERAPA_PERTEMUAN_DAN_ISIAN_LAYAR.md).

### K-119 — Yang tampil di layar sama dengan yang tercetak

- **Tanggal**: 2027-01-01 · **Status**: Diterima
- **Konteks**: Kartu yang dicetak tidak sama dengan di desainer: letak teks bergeser, kartu selain ukuran ATM terpotong, dan endpoint PDF di server menggambar desainnya sendiri. Sebagian rujukan juga menunjuk data tanpa diperiksa.
- **Keputusan**:
  1. Desainer, pratinjau, dan cetakan kartu memakai satu gambar yang sama (`CardFace`). Desainer hanya menaruh tombol transparan di atasnya.
  2. "Printer kartu" berarti kertas seukuran desain kartu, apa pun ukurannya. Kartu berukuran campur tidak bisa dicetak sekaligus di mode ini.
  3. Sisi belakang dicerminkan dari letak kartunya sendiri, sehingga tepat di balik sisi depan juga di lembar berisi beberapa ukuran.
  4. Penanda kosong (logo, tanda tangan, stempel, gambar, barcode) tidak dicetak; layar menyebut bagian yang kosong. Tempat foto tetap dicetak supaya foto bisa ditempel.
  5. `POST /id_cards/sheet-pdf` dihapus karena mengabaikan desain. PDF dibuat dari jendela cetak.
  6. Desain yang dipakai kartu terbit tidak bisa dihapus.
  7. Semua lembar cetak (`PrintSheet`) tidak mewarisi gaya teks dari layar, mencetak warna latar, dan tingginya satu halaman penuh, sehingga kaki halaman berada di bawah.
  8. Rujukan tanpa kunci asing diperiksa server: data yang diajukan lewat `POST /approvals` dan tagihan pada rencana cicilan harus ada di ruang kerja yang sama.
- **Rujukan**: [1798743600](../tasks/1798743600_CETAK_KARTU_SAMA_DENGAN_DESAINER.md).

### K-120 — Cicilan mengikuti tagihannya, dan halaman cetak dibagi oleh aplikasi

- **Tanggal**: 2027-01-01 · **Status**: Diterima
- **Konteks**: Membayar angsuran tidak mengurangi tagihan yang dicicil, sehingga satu uang harus dicatat dua kali. Nomor halaman surat hanya tercetak di akhir surat.
- **Keputusan**:
  1. Membayar angsuran sebuah tagihan mencatat pembayaran tagihannya dalam transaksi yang sama (kuitansi dan jurnal), lewat `BillPort`. Dompet hanya dari halaman tagihan.
  2. Perubahan pada tagihan (pembayaran lain, koreksi, pembatalan) diteruskan ke jadwal oleh trigger di skema cicilan, sehingga berlaku untuk semua jalur pembayaran.
  3. Satu tagihan hanya punya satu rencana aktif. Rencananya dibuat dari halaman tagihan.
  4. Angsuran selalu rupiah bulat; sisa pembagian masuk angsuran terakhir.
  5. Surat dan rapor dibagi per halaman oleh `PrintSheet` (`paged`), bukan oleh peramban. Setiap lembar dicetak sebagai satu kertas penuh termasuk margin, sehingga pemenggalan di pratinjau sama dengan di kertas. Judul tabel tidak diulang di halaman berikutnya.
  6. Pratinjau dibandingkan dengan PDF-nya, bukan dengan salinan cetak di halaman web: penyusutan oleh peramban hanya terlihat di PDF.
- **Rujukan**: [1798747200](../tasks/1798747200_CICILAN_TAGIHAN_DAN_HALAMAN_SURAT.md).

### K-121 — Yang tampil harus berfungsi

- **Tanggal**: 2027-01-01 · **Status**: Diterima
- **Konteks**: Beberapa layar, tombol, dan pengaturan ada tetapi tidak melakukan apa yang dikatakannya: kuis tanpa soal, pemilihan tanpa calon, anjungan tanpa layar, setelan yang tidak dibaca, dan ruang guru yang hanya bisa dilihat.
- **Keputusan**:
  1. Pengaturan, tombol, atau modul yang belum berfungsi tidak boleh bisa dipakai. Modul yang layanan luarnya belum tersambung (WhatsApp, Asisten AI, Dapodik dan EMIS) tetap terlihat di Katalog Modul dengan tulisan "Belum tersedia" dan ditolak server saat dipasang (`ModuleCode::not_ready`).
  2. Ruang Pengajar membuka layar modul yang sama dengan yang dipakai kantor, sesuai izin guru. Tidak ada lagi salinan khusus baca.
  3. Kuis kelas daring memakai bank soal dan ruang ujian CBT, tanpa token. Jadwal kuis diubah dengan membuat ulang kuisnya.
  4. Pemilihan punya daftar calon. Suara menyebut calon terdaftar, dan calon tidak berubah setelah pemilihan dibuka.
  5. Anjungan dihubungkan dengan kode perangkat, bukan akun. Layarnya hanya menampilkan yang dicentang pada perangkat itu.
  6. Jalur umum `/rows` memakai izin per tabel (`row_grants.rs`), sama dengan izin yang menambah datanya. Ini menggantikan bagian akhir K-82 butir 6 yang menyembunyikan daftar itu dari peran tanpa `MANAGE`. Data yang sudah final tetap ditolak, dan data induk akademik hanya untuk kantor.
  7. Status catatan biasa berpindah lewat satu daftar langkah (`status_steps.rs`). Status yang menggerakkan uang, stok, atau catatan lain tetap di handler modulnya.
  8. Permintaan yang ditarik atau dikembalikan ikut mengubah catatan asalnya. Tombol setuju di surat memutus permintaan yang sama dengan Kotak masuk.
  9. "Hari ini" adalah hari di Indonesia (WIB): sesi database memakai `Asia/Jakarta`, kode memakai `input::today()`, dan nomor dokumen memakai `numbering::indonesian_now()`. Partisi audit tetap dipotong tengah malam UTC.
- **Rujukan**: [1798750800](../tasks/1798750800_YANG_TAMPIL_HARUS_BERFUNGSI.md), migrasi `20261231000168`.

### K-122 — Admin dapat masuk sebagai pengguna lain

- **Tanggal**: 2027-01-01 · **Status**: Diterima (permintaan pemilik; batasannya dipilih pelaksana)
- **Konteks**: Admin perlu melihat persis apa yang dilihat pegawai, siswa, atau wali saat membantu, tanpa meminta kata sandi mereka.
- **Keputusan**:
  1. Hanya admin ruang kerja yang aktif, hanya ke akun yang punya peran di ruang kerja itu. Tidak bisa ke diri sendiri, admin lain, superadmin, atau akun yang belum diaktifkan. Alasan wajib diisi.
  2. Satu kunjungan per admin, paling lama 60 menit, tanpa token penyegar. Kunjungan berakhir bila ditutup, habis waktunya, atau admin keluar dari semua perangkat.
  3. Setiap perubahan dan baris audit membawa dua nama: pemilik akun dan adminnya (`core_audit_logs.impersonator_user_id`, diisi basis data dari `app.impersonator_id`).
  4. Pemilik akun menerima pemberitahuan berisi nama admin dan alasannya.
  5. Yang hanya boleh dilakukan pemiliknya ditolak dengan `OWNER_ONLY`: kata sandi, perangkat, SSO, MFA, tanda tangan, persetujuan, presensi sendiri, ujian, pengumpulan tugas, pemungutan suara, dompet, pembayaran, dan pesanan toko. Konseling tertutup seluruhnya, juga untuk dibaca.
- **Alasan**: Admin sudah dapat mengelola data ini lewat layarnya sendiri. Yang tidak boleh dipalsukan adalah keputusan dan pengakuan seseorang.
- **Rujukan**: `edutren-core/src/impersonation.rs`, `edutren-identity/src/auth/impersonate.rs`, migrasi `20270101000169`, [1798754400](../tasks/1798754400_PERIKSA_LAYAR_DAN_MASUK_SEBAGAI.md).

### K-123 — Kode terbit sendiri bila dikosongkan, dan isian yang jelas jawabannya terisi

- **Tanggal**: 2027-01-01 · **Status**: Diterima (melanjutkan pilihan pemilik "otomatis bila kosong")
- **Keputusan**:
  1. Kode aset, nomor anggota koperasi, barcode eksemplar, SKU barang dan produk, nomor sertifikat kursus, dan nomor agenda surat masuk boleh dikosongkan. Server memberi nomor berikutnya di ruang kerja itu (`numbering::next_code`, `next_number`). Nomor yang diketik tidak pernah diganti.
  2. Layar mengisi sendiri yang jawabannya sudah pasti: semester berjalan, satu-satunya pilihan yang ada, kode dan alamat halaman dari nama, tanggal lahir dan jenis kelamin dari NIK, serta tanggal hari ini. Semuanya bisa diganti, dan berhenti mengikuti setelah diubah pengguna.
  3. Setiap tindakan punya penjelasan satu atau dua kalimat di dialognya (`actionGuides.ts`); uji menolak tindakan tanpa penjelasan.
  4. Di layar sempit, tabel tampil sebagai kartu (`stackTable`). Tombol yang belum bisa dipakai menyebut alasannya, juga saat diketuk.
- **Rujukan**: `edutren-shared/src/numbering.rs`, `lib/app/data/{derive,fieldGuides,columnHints}.ts`, [1798754400](../tasks/1798754400_PERIKSA_LAYAR_DAN_MASUK_SEBAGAI.md).

### K-124 — Pembaruan versi dapat dijalankan dari web

- **Tanggal**: 2027-01-01 · **Status**: Diterima (permintaan pemilik)
- **Keputusan**:
  1. Superadmin memasang rilis terbaru dari **Server → Versi & pembaruan**. Hanya versi yang tampil di layar yang dapat dipasang, hanya satu pembaruan berjalan pada satu waktu, dan permintaannya masuk log audit.
  2. Proses web tidak mendapat hak root. Di systemd, API menaruh berkas permintaan berisi nomor versi; `edutren-update.service` memeriksanya lagi, menolak versi yang tidak lebih baru, lalu menjalankan `update.sh` milik root. Hasilnya ditulis ke folder yang tidak dapat diubah API.
  3. Di Dokploy dan Coolify, API memanggil alamat deploy yang diisi pengelola server di env. Alamat dan token tidak dapat diubah atau dilihat dari web.
  4. Docker Compose tanpa panel hanya mendapat perintah siap salin. Memberi container akses ke soket Docker setara dengan hak root atas server, jadi tidak dilakukan tanpa keputusan pemilik.
- **Rujukan**: `edutren-core/src/system_update.rs`, `bins/edutren-server/src/updater.rs`, `infra/install/update.sh`, [1798778400](../tasks/1798778400_PEMBARUAN_DARI_WEB.md).

### K-125 — Mulai ulang layanan dari web tanpa hak root

- **Tanggal**: 2027-01-01 · **Status**: Diterima (permintaan pemilik)
- **Keputusan**:
  1. API memulai ulang dirinya dengan berhenti memakai kode keluar 75; systemd menyalakannya lagi (`Restart=on-failure`). Izin sudo `/etc/sudoers.d/edutren-restart` dihapus karena tidak pernah bisa dipakai: unitnya memakai `NoNewPrivileges=yes`.
  2. Tombolnya ada tetap di **Server → Kesiapan**, hanya untuk superadmin dan hanya bila API dijalankan systemd. Di Docker, mulai ulang dilakukan dari panel atau terminal.
  3. Pada mode sidecar, gateway memeriksa token pengguna dengan `JWT_ACCESS_SECRET` miliknya sendiri. Kunci publik identitas modul hanya dipakai proses modul.
- **Rujukan**: `edutren-core/src/readiness.rs`, `edutren-core/src/middleware.rs`, `infra/install/test-web-restart.sh`, [1798803600](../tasks/1798803600_MULAI_ULANG_LAYANAN_DAN_RILIS_017.md).

### K-126 — Transfer ke rekening sekolah dengan bukti, selama payment gateway belum ada

- **Tanggal**: 2027-01-02 · **Status**: Diterima (permintaan pemilik)
- **Keputusan**:
  1. Modul **Pembayaran Online** bekerja tanpa payment gateway. Sekolah menambahkan rekening bank atau nomor e-wallet; lembaga yang belum punya memakai rekening Yayasannya.
  2. Setiap pembayaran `TRANSFER` wajib disertai bukti, baik dari portal, di loket, maupun cicilan. Bukti dari portal baru menjadi pembayaran setelah bagian keuangan menerimanya.
  3. VA dan QRIS tidak ditawarkan dan ditolak server selama penyedia belum terhubung. Penyedianya tetap keputusan pemilik (K-10).
  4. Biaya formulir SPMB dibayar dengan cara yang sama dari halaman status pendaftar, dan panitia yang memeriksanya. Biaya program kursus menjadi tagihan saat peserta didaftarkan.
  5. Jurnal PKL divalidasi pembimbing sekolah dengan satu tombol. Sebelumnya server meminta token yang tidak pernah dikirim ke siapa pun. Kolom tokennya tetap ada untuk tautan publik pembimbing industri, yang belum dibuat.
- **Rujukan**: `mod-invoicing/src/{accounts,transfers}.rs`, `mod-students/src/form_fee.rs`, [1798891200](../tasks/1798891200_TRANSFER_DENGAN_BUKTI.md).

### K-127 — Payment gateway milik sekolah: Midtrans, Xendit, dan DOKU, dengan kanal yang dipilih sendiri

- **Tanggal**: 2027-01-02 · **Status**: Diterima (permintaan pemilik); menggantikan K-10 dan K-126 butir 3
- **Keputusan**:
  1. Sekolah menghubungkan akun merchant miliknya sendiri. Midtrans, Xendit, dan DOKU didukung dan boleh dipakai bersamaan. Uang masuk ke rekening sekolah di penyedia; Edutren tidak pernah memegangnya.
  2. Sekolah menyalakan kanal satu per satu (QRIS, virtual account per bank, e-wallet, minimarket, kartu) dan memilih penyedia untuk setiap kanal. Kanal yang tidak dinyalakan tidak tampil dan ditolak server.
  3. Lembaga tanpa penyedia sendiri memakai milik Yayasannya. Begitu lembaga menghubungkan satu penyedia, hanya kanal miliknya yang berlaku.
  4. Kunci dicoba ke penyedia sebelum disimpan, disegel (`secret_box`), tidak pernah ditampilkan lagi, dan tidak ikut arsip modul.
  5. Kunci uji coba tidak ditawarkan ke wali. Hanya petugas yang dapat membuat tautan uji, karena pembayarannya tetap tercatat.
  6. Notifikasi saja tidak melunasi tagihan: tanda tangannya diperiksa, lalu statusnya ditanyakan ulang ke penyedia (Midtrans, Xendit) atau dibaca dari isi yang ditandatangani (DOKU). Bila notifikasi tidak sampai, job `invoicing.online_payments` memeriksa setiap 10 menit.
  7. Uang yang masuk tetapi tidak cocok (nominal berbeda, tagihan sudah lunas) berstatus `UNAPPLIED` dan bendahara dikabari. Pengembalian uang dilakukan di dashboard penyedia.
  8. VA, QRIS, dan kanal online lain tidak dapat dicatat manual di loket atau cicilan, supaya tidak tercatat dua kali.
- **Celah yang diterima**: belum dicoba dengan akun penyedia asli, hanya dengan server tiruan; biaya penyedia tidak dijurnal; Xendit memakai Invoice API yang oleh Xendit disebut versi lama; tagihan induk Yayasan, biaya formulir SPMB, dan isi saldo dompet belum bisa dibayar online.
- **Rujukan**: `mod-invoicing/src/gateway/`, `modules/finance/screens/online/`, [1798901082](../tasks/1798901082_PAYMENT_GATEWAY.md).

## Riwayat konsolidasi

### 2026-12-19 — F0.03

Konsolidasi ini menyusul K-67 dan penghapusan kode lama di F0.01.

**Entri dihapus karena digantikan atau sudah tidak relevan**:
- D-06: lembaga bebas terhubung/lepas Yayasan; digantikan K-67 butir 3–5.
- D-12: penghapusan `frontend/edutren/`; sudah selesai.
- K-01: rotasi rahasia dev; sudah selesai. Prosedur rotasi ada di `docs/07-deployment/backup-restore-runbook.md`.
- K-22: profil orang dimiliki lembaga; digantikan K-67 butir 4 dan K-64.
- K-38: preflight gabung/lepas Yayasan; kodenya dihapus.
- K-39: federasi lintas instalasi; modul `federation` dihapus.
- K-44: spike WASM; prototipenya dihapus dan syarat modul pihak ketiga dipindah ke D-01.
- K-63: catatan uji GTK/Siswa; ditutup K-64/K-65.

**Entri digabung**:
- D-04 ke K-28.
- D-05 ke K-35.

**Isi yang digantikan, dihapus dari entri yang tetap**:
- D-03 butir 3 (SaaS).
- D-08 butir 1 (lisensi mobile per fitur).
- D-08 butir 2, bagian pengisian merek dari instalasi: digantikan K-74.
- Federasi di D-09 dan K-23.
- Tautan yayasan–lembaga di K-37.
- `/demo` di K-48.
- `org/reconcile.rs` di K-54.

Teks lengkap sebelum konsolidasi ada di arsip luar repo `/mnt/backup/project/01/edutren/_arsip/edutren-platform-pra-pembersihan-20261219.tar.zst`. Arsip itu memuat `backend/.env` dev, jadi jangan dibagikan.
