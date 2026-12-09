# DECISIONS — Catatan Keputusan Arsitektur (ADR ringkas)

Status: `DIPUTUSKAN` (mengikat) · `REKOMENDASI` (asumsi kerja; konfirmasi sebelum WP terkait ditutup) · `TERBUKA` (WP terkait `BLOCKED`) · `DIGANTIKAN`.

Aturan: keputusan tidak dihapus; bila berubah, tambahkan entri baru dengan `Menggantikan: <ID>` dan tandai entri lama `DIGANTIKAN`. Pada 2026-12-09 pemilik **mendelegasikan** semua keputusan yang tersisa ke rekomendasi terbaik dan teraman; entri bertanda "(delegasi)" diputuskan atas dasar itu dan dapat diganti pemilik kapan pun lewat entri baru.

Prinsip pemilihan: (1) keamanan dan kepatuhan hukum lebih dulu, (2) paling sedikit komponen yang harus dioperasikan, (3) dapat dibalik tanpa kehilangan data, (4) konsisten dengan keputusan sebelumnya (D-06 lembaga bebas bergabung/keluar yayasan; D-11 Linux saja).

## Ringkasan

| ID | Topik | Status | Memengaruhi |
|---|---|---|---|
| D-01 | Modul pihak ketiga nanti; standar sejak awal | DIPUTUSKAN | WP-3.1, WP-11.2 |
| D-02 | Runtime modul sidecar | DIPUTUSKAN | WP-4.2 |
| D-03 | Pemasangan modul hanya superadmin; aktivasi oleh admin yayasan/lembaga | DIPUTUSKAN (delegasi) | WP-3.4, WP-4.4 |
| D-04 | Matriks jenis lembaga | DIPUTUSKAN | WP-3.3 |
| D-05 | SSO: IdP OIDC minimal bawaan, wajib lulus uji konformitas; plus klien IdP eksternal | DIPUTUSKAN (delegasi, bersyarat spike) | WP-6.2 |
| D-06 | Lembaga mandiri, bebas terhubung ke yayasan | DIPUTUSKAN | WP-7.2, WP-7.3 |
| D-07 | Kebijakan retensi per kategori + anonimisasi | DIPUTUSKAN (delegasi) | WP-5.4 |
| D-08 | Lisensi mobile per fitur, SDUI deklaratif, tanpa pembelian di aplikasi | DIPUTUSKAN (delegasi) | WP-9.1, WP-9.2 |
| D-09 | Satu database per instance; isolasi kuat = instance terpisah | DIPUTUSKAN (delegasi) | WP-5.3 |
| D-10 | Distribusi `.deb` bertanda tangan + repo apt; OCI untuk tingkat 2 | DIPUTUSKAN (delegasi) | WP-4.3 |
| D-11 | Target produksi Linux Ubuntu/Debian | DIPUTUSKAN | WP-4.x |
| D-12 | Hapus `frontend/postren/` (setelah arsip) | DIPUTUSKAN (delegasi) | WP-0.1 |
| K-01 | Rahasia dianggap bocor → rotasi | DIPUTUSKAN (delegasi) | WP-0.1 |
| K-06 | Satu modul Academic adaptif per rumpun | DIPUTUSKAN (delegasi) | WP-3.2 |
| K-10 | Adaptor gateway pembayaran netral penyedia | DIPUTUSKAN (delegasi); penyedia pertama dipilih di WP-10.2 | WP-10.2 |
| K-19 | Akses kasus BK: konselor penanggung jawab + koordinator BK | DIPUTUSKAN (delegasi) | WP-2.3 |
| K-20 | Denda sebagai `BIGINT *_minor` | DIPUTUSKAN (delegasi) | WP-2.4 |
| K-21 | Tarif BPJS/PPh21 sebagai data berlaku-tanggal, bukan konstanta | DIPUTUSKAN (delegasi); nilai diverifikasi saat WP-10.1 | WP-10.1 |
| K-22 | Profil orang dimiliki lembaga; yayasan lewat tautan | DIPUTUSKAN (delegasi) | WP-5.1 |
| K-23 | Opsi B: person kernel + peran + tautan identitas | DIPUTUSKAN (delegasi) | WP-5.1, WP-5.3 |

---

## D-01 — Modul pihak ketiga
- **Status**: DIPUTUSKAN (pemilik)
- **Isi**: diizinkan setelah seluruh modul resmi berjalan. Manifest, tanda tangan, tingkat kepercayaan 0/1/2, dan isolasi berlaku sejak awal; modul resmi diperlakukan seolah pihak ketiga (hanya port/event, tidak menyentuh tabel modul lain).
- **Rujukan**: 08-modular-platform-blueprint, 09-module-manifest-spec.

## D-02 — Runtime modul sidecar
- **Status**: DIPUTUSKAN (pemilik)
- **Isi**: modul sebagai proses terpisah lewat abstraksi `Runner`. Produksi: unit systemd `postren-module@<id>` untuk tingkat 0/1, container untuk tingkat 2.
- **Rujukan**: 11-module-runtime-analysis.

## D-03 — Wewenang pemasangan modul
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**:
  1. **Pasang/upgrade/copot biner modul** (tingkat instance) hanya **superadmin instance**, karena operasi ini menjalankan kode baru di server, mengubah skema database, dan memerlukan `postren-agent` (root).
  2. **Aktivasi/nonaktivasi modul** yang sudah terpasang dilakukan **admin yayasan** (untuk lembaga di bawahnya) atau **admin lembaga** (lembaga mandiri), dibatasi matriks jenis lembaga (D-04) dan lisensi.
  3. Pada SaaS, admin yayasan dapat **meminta** pemasangan dari katalog resmi; permintaan dieksekusi operator platform (superadmin), bukan langsung.
- **Alasan**: memisahkan "menjalankan kode baru" (risiko seluruh instance) dari "memakai fitur" (risiko satu tenant). Satu tenant tidak boleh memengaruhi tenant lain.

## D-04 — Matriks jenis lembaga
- **Status**: DIPUTUSKAN (pemilik). **Rujukan**: 08 §3.3.

## D-05 — SSO
- **Status**: DIPUTUSKAN (delegasi), bersyarat hasil spike T-247
- **Isi**: modul `mod-sso` = IdP OpenID Connect **minimal**: hanya *authorization code + PKCE*, tanpa *implicit*/*password grant*, tanpa registrasi klien dinamis; klien hanya didaftarkan admin; token ID ditandatangani kunci asimetris (EdDSA/ES256) dengan rotasi dan endpoint JWKS; `redirect_uri` dicocokkan persis; sesi IdP di cookie `HttpOnly; Secure; SameSite=Lax`. Ditambah klien OIDC ke IdP eksternal (Google Workspace, Microsoft Entra, Keycloak) untuk lembaga yang sudah punya.
- **Syarat keamanan**: implementasi memakai pustaka OIDC/JOSE yang teruji (bukan kriptografi buatan sendiri) dan **lulus OpenID Connect Conformance Suite** (profil Basic OP) sebelum rilis. Bila spike menunjukkan biaya konformitas tidak sepadan, alternatif yang disetujui: menyertakan IdP sumber terbuka matang (mis. Keycloak/Authentik) sebagai komponen opsional — catat sebagai entri baru.
- **Alasan**: satu domain/subdomain bersama butuh SSO tanpa menambah server Java berat di instalasi kecil; risiko IdP buatan sendiri dikendalikan dengan cakupan sempit + uji konformitas.

## D-06 — Lembaga dan yayasan
- **Status**: DIPUTUSKAN (pemilik)
- **Isi**: lembaga dapat berdiri sendiri; terhubung/lepas dari yayasan kapan pun tanpa kehilangan histori; yayasan dapat di instance lain (federasi dirancang sejak awal, dibangun di WP-7.3).

## D-07 — Retensi dan hak penghapusan data
- **Status**: DIPUTUSKAN (delegasi); angka retensi dapat diubah per instance lewat konfigurasi, bukan kode.
- **Dasar hukum yang diacu**: UU 27/2022 (Pelindungan Data Pribadi), UU 8/1997 (Dokumen Perusahaan: dokumen keuangan 10 tahun), UU KUP (pembukuan pajak 10 tahun), aturan kearsipan pendidikan untuk buku induk/ijazah.
- **Isi**:
  1. Tabel kebijakan retensi per **kategori data** (bukan per tabel), default:

     | Kategori | Default | Akhir masa |
     |---|---|---|
     | Buku induk, nilai/rapor, ijazah, kelulusan | permanen (arsip) | tidak dihapus; akses dibatasi setelah lulus |
     | Keuangan, payroll, pajak, jurnal | 10 tahun | anonimisasi identitas, angka tetap |
     | Log audit | 10 tahun untuk audit keuangan; 5 tahun lainnya | hapus |
     | Kasus BK, kesehatan, disabilitas (data spesifik) | 5 tahun setelah siswa keluar | hapus |
     | Biometrik (sidik jari, wajah) | selama aktif + 30 hari | hapus template |
     | Pelamar tidak diterima, pendaftar PPDB tidak diterima | 1 tahun | hapus |
     | Log aplikasi/akses teknis | 90 hari | hapus |
  2. **Permintaan penghapusan** subjek data: dicatat, diverifikasi, dieksekusi sebagai **anonimisasi** bila ada kewajiban simpan hukum, **hapus fisik** bila tidak. Status dan alasan dilaporkan ke peminta.
  3. Data spesifik (biometrik, kesehatan, BK, anak) memerlukan **persetujuan eksplisit** yang dicatat, dan dienkripsi di tingkat kolom atau disimpan terpisah.
  4. Penghapusan dijalankan scheduler (WP-3.5) dengan jejak audit; cadangan (backup) mengikuti masa paling lama 35 hari agar penghapusan efektif.

## D-08 — Lisensi dan fitur mobile
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**:
  1. Lisensi **per fitur** (entitlement), diperiksa **di server** pada setiap request; klien hanya menyembunyikan menu.
  2. Fitur tambahan dikirim sebagai **SDUI deklaratif**: JSON yang hanya merangkai komponen yang sudah ada di biner (daftar, form, detail, persetujuan, grafik). **Tidak mengunduh kode eksekusi** baru.
  3. OTA `expo-updates` hanya untuk perbaikan dalam lingkup fitur yang sudah ditinjau toko; perubahan fungsi besar lewat rilis toko.
  4. **Tidak ada pembelian di dalam aplikasi**; lisensi dijual ke lembaga di luar aplikasi (kontrak/web), sesuai pengecualian layanan untuk organisasi pada kebijakan App Store dan aturan Google Play untuk aplikasi B2B. Aplikasi tidak menampilkan harga atau tautan pembelian.
- **Alasan**: memenuhi permintaan "superadmin mengatur fitur tambahan" tanpa melanggar larangan mengunduh kode yang mengubah fungsi aplikasi.

## D-09 — Model database tenant
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: satu database PostgreSQL per instance; skema per modul (`m_<modul>`), RLS per tenant dengan role non-owner dan `FORCE`. Pelanggan yang butuh isolasi fisik (yayasan besar, persyaratan regulasi) diberi **instance sendiri** (self-host atau instance khusus di SaaS), bukan banyak database dalam satu instance. Federasi (D-06) menghubungkan instance.
- **Alasan**: satu jalur kode, satu runner migrasi, pengoperasian sederhana; isolasi fisik tetap tersedia tanpa kompleksitas routing multi-database.
- **Terlaksana (WP-1.5)**: role `postren_app` (DML, `NOBYPASSRLS`) untuk `DATABASE_URL`; `postren_migrator` (pemilik skema) untuk `MIGRATION_DATABASE_URL`; `FORCE ROW LEVEL SECURITY` pada semua tabel ber-RLS. Konteks tenant diisi per checkout koneksi dari klaim JWT (`tenant_scope` → `app.current_*`), rute publik memakai `public_scope` (baca lintas tenant yang disengaja), dan migrasi berjalan di scope bypass karena migrator tetap tunduk `FORCE`.

## D-10 — Distribusi modul
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: tingkat 0/1 sebagai paket `.deb` di repositori apt Postren yang ditandatangani (kunci dipasang via `signed-by`); tingkat 2 sebagai image OCI bertanda tangan. Manifest modul tetap otoritatif dan diverifikasi gateway sebelum aktivasi. Kunci penandatanganan disimpan offline/HSM; kunci subkey untuk CI dengan masa berlaku terbatas.
- **Rujukan**: 11 §6.4.

## D-11 — Platform target
- **Status**: DIPUTUSKAN (pemilik). Produksi hanya Ubuntu LTS dan Debian stabil (systemd). Windows hanya pengembangan/demo.

## D-12 — `frontend/postren/`
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: dihapus di WP-0.1 setelah diarsipkan (`.tar.zst` di luar repo). Terverifikasi 2026-12-09: bukan anggota workspace (`frontend/package.json` hanya `apps/web`, `apps/fumadocs`, `packages/*`) dan tidak dirujuk berkas apa pun di `apps/`/`packages/`.

## K-01 — Rahasia `.env`
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: karena tidak dapat dipastikan tidak pernah dibagikan, **anggap bocor**: rotasi `JWT_ACCESS_SECRET`, `JWT_REFRESH_SECRET`, dan kata sandi DB di WP-0.1. Dampak: semua pengguna login ulang di lingkungan dev — dapat diterima.

## K-06 — Cakupan `ModuleCode::Academic`
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: tetap **satu modul** `academic` dengan **profil per rumpun** (formal, pesantren/diniyah, non-formal, PT) yang ditentukan jenis lembaga. Fitur khusus PT yang punya integrasi eksternal atau siklus rilis sendiri tetap modul terpisah (sudah: `pddikti_connector`, `repository`, `journal`, `quality_assurance`, `lppm`).
- **Alasan**: konsep inti (rombel/kelas, mata pelajaran/kuliah, nilai) sama; memecah menjadi dua modul menggandakan kode dan data.

## K-10 — Gateway pembayaran VA/QRIS
- **Status**: DIPUTUSKAN (delegasi) untuk arsitektur; penyedia pertama dipilih saat WP-10.2 berdasarkan kontrak bisnis.
- **Isi**: port `PaymentGateway` netral penyedia di modul `invoicing` (buat tagihan VA/QRIS, verifikasi callback bertanda tangan, rekonsiliasi). Callback idempoten berdasarkan ID transaksi penyedia, diverifikasi tanda tangan/IP, dicatat ke outbox. Penyedia yang memenuhi syarat: berizin Bank Indonesia sebagai PJP dan mendukung VA + QRIS (mis. Midtrans, Xendit, DOKU). Kredensial per yayasan/lembaga disimpan terenkripsi.

## K-19 — Akses kasus BK
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**:
  1. Detail kasus hanya dapat dibaca **konselor penanggung jawab** dan **koordinator BK** lembaga.
  2. **Wali kelas** (relasi aktual: `homeroom_employee_id` di rombel `PRIMARY_HOMEROOM`, dibaca lewat port modul academic) hanya melihat **status rujukan dan ringkasan tindak lanjut**, kecuali konselor memberi akses per kasus.
  3. Kepala sekolah/yayasan hanya **statistik agregat** tanpa identitas.
  4. Wali/orang tua sesuai `share_with_guardian` (sudah ada).
  5. Tambahan skema (migrasi baru): `counselor_user_id` pada `bk_cases` dan tabel `bk_case_access (case_id, user_id, granted_by, granted_at, expires_at)`. Setiap baca detail dicatat audit.

## K-20 — Representasi denda
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: `BIGINT fine_amount_minor` (konsisten dengan seluruh uang di sistem). Expand–migrate–contract: tambah kolom baru, isi dari `NUMERIC(12,2)` × 100, alihkan kode, hapus kolom lama di tugas CONTRACT. DTO `f64` diganti `i64`.

## K-21 — Tarif BPJS dan PPh 21
- **Status**: DIPUTUSKAN (delegasi) untuk desain; nilai diverifikasi ke sumber resmi saat WP-10.1.
- **Isi**: tarif disimpan sebagai **data berlaku-tanggal** (`effective_from`, `effective_to`, sumber regulasi) yang dapat diperbarui admin tanpa rilis kode: PPh 21 skema TER (PP 58/2023, PMK 168/2023) dan BPJS Kesehatan/Ketenagakerjaan (JHT, JP, JKK per kelas risiko, JKM) beserta batas atas upah yang berubah berkala. Perhitungan menyimpan **salinan tarif yang dipakai** di setiap slip agar histori tidak berubah. Test memakai contoh perhitungan resmi DJP/BPJS.

## K-22 — Pemilik profil orang pada lembaga `MANAGED`
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: profil `core_persons` **dimiliki lembaga** tempat orang itu terdaftar (pengendali data). Yayasan mendapat akses lewat `core_person_links` dan Sharing Gateway sesuai perjanjian berbagi data. Bila lembaga keluar dari yayasan, tautan dicabut dan data tetap utuh di lembaga.
- **Alasan**: konsisten dengan D-06 (keluar tanpa kehilangan data) dan prinsip minimisasi UU PDP; tidak perlu memindah kepemilikan saat bergabung/keluar.

## K-23 — Entitas orang
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: Opsi B — `core_persons` di inti + `person_roles` (siswa, pegawai, wali, alumni) + `core_person_links` untuk menautkan identitas yang sama antarlembaga saat bergabung yayasan (pencocokan NIK + konfirmasi manual, tanpa penggabungan otomatis).
- **Rujukan**: 10-database-modularity-plan §4.
