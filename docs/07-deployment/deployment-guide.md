# Panduan Deployment & Rilis Aplikasi Mobile (Deployment Guide) - Postren

Dokumen ini menjelaskan prosedur deployment server Postren (Cloud & Self-Hosted Docker Compose), pengelolaan lisensi modul/mobile, serta prosedur rilis aplikasi **Android & iOS** (termasuk **Custom Branding Mobile App**).

---

## 1. Deployment Server Aplikasi (`infra/docker-compose.selfhosted.yml` / `docker-compose.saas.yml`)

Dua bundel tersedia: `selfhosted` (satu API, profil `lite`) dan `saas` (dua instance API di belakang load balancer, profil `scale`). Keduanya memakai `infra/Dockerfile.backend` yang sama.

### 1.1 Konfigurasi `.env` Produksi
```ini
# Wajib: compose berhenti bila kosong.
POSTGRES_PASSWORD=<password_kuat_32_karakter>
JWT_ACCESS_SECRET=<secret_64_karakter>
JWT_REFRESH_SECRET=<secret_64_karakter>

# Opsional (default di compose).
POSTGRES_USER=postren
POSTGRES_DB=postren
APP_PORT=8080
WEB_PORT=3000
POSTGRES_PORT=5432
DATABASE_MAX_CONNECTIONS=20
CORS_ALLOWED_ORIGINS=http://localhost:3000
```

Integrasi di luar bundel (Redis, MinIO/S3, push notification, lisensi Ed25519) belum disertakan di kedua compose dan ditambahkan operator bila diperlukan.

### 1.2 Menjalankan & Memperbarui Server
```bash
cd infra
docker compose -f docker-compose.selfhosted.yml --env-file .env up -d --build
# atau untuk skala SaaS:
# docker compose -f docker-compose.saas.yml --env-file .env up -d --build
```
Tiga layanan berjalan: `db` (pgvector), `api` (port `APP_PORT`), dan `web` SvelteKit (port `WEB_PORT`). Buka `http://<host>:<WEB_PORT>`, bukan port API. Web memproksikan `/api/v1/*` ke `api` sehingga browser memakai origin yang sama (tanpa CORS). Reverse proxy/TLS tidak termasuk bundel; pasang Caddy/Nginx di depannya. Bundel SaaS sengaja hanya berisi `db` + dua API; layanan web untuk SaaS dijalankan terpisah dari `infra/Dockerfile.web` dengan `PUBLIC_API_BASE_URL_INTERNAL=http://api_1:8080/api/v1`.

### 1.3 Pemasangan Tanpa Tim Teknis (Bundel Offline)
Operator non-IT memakai dua skrip:

```powershell
# Sekali di mesin build: hasilkan bundel berisi image API+web, Compose, dan pemasang.
.\infra\scripts\make-installer.ps1      # -> dist\postren-installer.zip (160,1 MB)

# Di mesin operator: ekstrak zip, klik kanan install.ps1 -> Run with PowerShell.
```
`install.ps1` memeriksa Podman, mengunduh provider Compose bila perlu, membuat `.env` berisi rahasia acak (port API 8080, web 3000, Postgres 5434), memuat image dari `postren-image.tar`, menjalankan Compose tanpa build, lalu menunggu API dan web siap. Tanpa `postren-image.tar`, skrip yang sama membangun dari sumber. Pemutakhiran = ganti tar, jalankan skrip lagi.

Verifikasi setelah pemasangan: `GET /health/ready` = 200, `/login` = 200, dan `podman compose ... ps` menunjukkan `db`, `api`, `web` sehat.

### 1.4 Akses Internal Lewat Tailscale (Tanpa Domain/TLS)
Untuk pemakaian internal (uji coba, demo ke yayasan) cukup pakai Tailscale, tanpa membuka port ke internet:

```powershell
tailscale serve --bg --http=80 <WEB_PORT>   # http://<nama-mesin>.<tailnet>.ts.net
tailscale serve --bg <WEB_PORT>            # https://<nama-mesin>.<tailnet>.ts.net
tailscale serve status

# Akses lewat IP mentah (tanpa DNS), jalankan sekali per boot:
node infra/scripts/tailnet-proxy.mjs 3000 <WEB_PORT>   # -> http://<ip-tailscale>:3000
```

Alamat final yang bisa dibuka: `https://<nama-mesin>.<tailnet>.ts.net`, `http://<nama-mesin>.<tailnet>.ts.net`, atau `http://<ip-tailscale>:3000`.

Tailscale menyediakan sertifikat TLS otomatis dan akses hanya untuk anggota tailnet. Podman di Windows mendaftarkan port hanya di `127.0.0.1`, jadi `http://<ip-tailscale>:<WEB_PORT>` tidak jalan; `tailnet-proxy.mjs` menutup celah itu karena `tailscale serve` mencocokkan hostname, bukan IP. Jika ada aturan lama yang menunjuk port lain, `tailscale serve reset` lalu pasang ulang.

Setelah Windows reboot, WSL berhenti rapi sehingga container tidak hidup sendiri walau `--restart unless-stopped`. Pasang dua entri Startup (masing-masing satu baris `wscript` tersembunyi): `infra/scripts/start-stack.ps1` untuk `podman machine start` + `podman start` ketiga container, dan `infra/scripts/tailnet-proxy.mjs` untuk proxy IP. Uji dengan `podman ps`: ketiga container harus `Up (healthy)` dan `curl http://127.0.0.1:<WEB_PORT>/login` = 200 sebelum mengakses dari perangkat lain.

### 1.5 Akun Pertama, Undangan, dan Aktivasi
Pendaftaran mandiri **tidak** disediakan. Alurnya:

1. **Penyiapan awal.** Selama instalasi belum punya admin aktif, `/login` mengalihkan ke `/setup`. Form itu memanggil `GET /api/v1/setup` (`needs_setup`) lalu `POST /api/v1/setup` untuk membuat satu akun admin global (`is_superadmin = TRUE`). Endpoint menolak permintaan kedua dengan `INSTANCE_ALREADY_SETUP`, jadi tidak ada dua admin global.
2. **Ruang kerja + token.** Admin global membuat Yayasan/Lembaga lewat `/onboarding`; ia otomatis menjadi `FOUNDATION_ADMIN`/`INSTITUTION_ADMIN` pada konteks tersebut. Form ini kini meminta token:
   - **Yayasan** wajib mengisi **token dari Postren** (disimpan di `core_foundations.postren_license_token`; verifikasi keaslian ke server Postren menyusul, saat ini hanya dicatat).
   - **Lembaga mandiri (non-yayasan)** wajib mengisi **salah satu**: token dari Postren, atau token integrasi dari Yayasan berformat `pyr_<alamat-instance-yayasan>|<rahasia>`. Token Yayasan diverifikasi online: instance lembaga memanggil `POST <alamat>/api/v1/public/foundation-integration/verify`, lalu menyimpan kode/nama/alamat Yayasan dan waktu verifikasi di `core_institutions.linked_foundation_*`. Token yang salah atau Yayasan tak terjangkau menggagalkan pembuatan lembaga (`YAYASAN_TOKEN_INVALID`/`YAYASAN_UNREACHABLE`).
   - **Lembaga di bawah konteks Yayasan aktif** tidak perlu token karena mewarisi token Yayasannya.
   - Admin Yayasan membuat atau mengganti token integrasi di `/pengguna` (`POST /api/v1/foundations/{id}/integration-token`, body `public_url` = origin instance). Hanya hash rahasianya yang disimpan, jadi mengganti token langsung membatalkan token lama.
3. **Undangan staf.** Admin membuka `/pengguna` (`POST /api/v1/auth/users`) untuk membuat akun nonaktif + token aktivasi 7 hari. Tautan `https://<host>/activate?token=...` dikirim manual (belum ada SMTP); API mengembalikan token sekali saja. Tautan lama hangus saat diterbitkan ulang (`POST /api/v1/auth/users/{id}/activation`).
4. **Aktivasi.** Pemilik akun membuka `/activate`, menetapkan kata sandi (`POST /api/v1/auth/activate`), lalu langsung masuk. Akun nonaktif tidak bisa login (`ACCOUNT_DISABLED`).
5. **PPDB/PSB.** Bila modul `students` aktif pada sebuah lembaga, `POST /api/v1/auth/ppdb-register` membuka pendaftaran mandiri untuk calon peserta didik. Akun tersebut selalu berperan `PPDB_APPLICANT`, ditolak `MODULE_ACCESS_RESTRICTED` di semua endpoint modul, dan baru memperoleh akses ERP setelah admin menaikkan perannya di `/pengguna` (`PATCH /api/v1/auth/memberships/{id}`). Tanpa modul `students`, endpoint menjawab `PPDB_NOT_OPEN`.
6. **Pemilihan modul.** Setelah ruang kerja dibuat, `/onboarding` mengalihkan ke `/apps?setup=1` sebagai langkah pemilihan modul. `GET /api/v1/apps` memfilter katalog menurut ruang kerja aktif: **Yayasan** hanya melihat modul lintas unit (modul operasional unit seperti Academic, Teaching Modules, Counseling, Student Affairs, Industry, Boarding, E-Learning, CBT, e-Perpus, dan modul perguruan tinggi disembunyikan), sedangkan **lembaga** melihat semua modul kecuali kategori `higher_education` bila rumpunnya bukan `HIGHER_ED`. Modul yang sudah terpasang selalu tampil agar tetap bisa dinonaktifkan. Modul yang prasyaratnya belum aktif tidak bisa dipasang; kartunya menampilkan "X memerlukan Y aktif lebih dahulu" sampai prasyarat itu dipasang.
7. **Domain aplikasi.** Setelah memilih modul, `/domain?setup=1` meminta alamat aplikasi (`PUT /api/v1/domains`, tersimpan di `core_domain_bindings`; `core_workspace_domains` tinggal arsip historis yang dimigrasikan `20261210000063_domain_bindings.sql`). Dua pola:
   - **Satu domain** — satu host untuk semua modul (`erp.sekolah.sch.id`): satu record DNS dan satu sertifikat TLS.
   - **Subdomain per modul** — domain dasar (`sekolah.sch.id`) plus label per modul/grup (`akademik.sekolah.sch.id`): butuh record wildcard `*.sekolah.sch.id` dan sertifikat wildcard (DNS-01) atau on-demand TLS. Modul tanpa label memakai domain dasar. Halaman `/domain` menampilkan panduan DNS/TLS untuk pola yang dipilih.
   - **Domain kustom + verifikasi DNS (T-232).** `POST /api/v1/domains/bindings` menambah hostname milik sendiri untuk satu target (`WORKSPACE`/`GROUP`/`MODULE`); binding dimulai `PENDING`. Buat record `_postren-verify.<hostname>` TXT berisi `verification_token` dari respons (atau CNAME `_postren-verify.<hostname>` → `<token>.verify.<domain>`), lalu `POST /api/v1/domains/bindings/{id}/verify`. Hanya hostname `VERIFIED` yang dilayani resolver.
   - **Sesi lintas subdomain.** Token akses/refresh disimpan sebagai cookie berdomain `.domain-dasar` (bukan lagi localStorage), sehingga satu kali login berlaku di semua subdomain ruang kerja. Halaman login memanggil `GET /api/v1/public/domain-cookie?host=...` untuk mengetahui cakupan cookie; endpoint menjawab `.domain-dasar` hanya bila ruang kerja memakai mode subdomain. Cookie memakai `SameSite=Lax`, `Secure` di HTTPS, dan token tetap dikirim sebagai Bearer (bukan cookie otomatis), jadi tidak menambah permukaan CSRF.

   Reverse proxy wajib menanyakan `GET /api/v1/internal/domain-ask?domain=<host>` sebelum menerbitkan sertifikat (Caddy `on_demand_tls.ask`); jawaban 200 hanya untuk hostname terverifikasi. Konfigurasi Caddy:

   ```caddyfile
   {
       on_demand_tls {
           ask http://127.0.0.1:3000/api/v1/internal/domain-ask
       }
   }
   https:// {
       tls { on_demand }
       reverse_proxy 127.0.0.1:3000
   }
   ```

   Verifikasi DNS memakai DNS-over-HTTPS (`POSTREN_DOH_RESOLVER`, bawaan Cloudflare) agar berjalan di belakang NAT.

   Setelah proxy menerbitkan sertifikat, laporkan statusnya agar UI tidak terus menampilkan `PENDING`:

   ```bash
   curl -fsS -X POST http://127.0.0.1:3000/api/v1/internal/domain-tls \
     -H 'content-type: application/json' \
     -H "x-postren-proxy-secret: $POSTREN_PROXY_SECRET" \
     -d '{"domain":"erp.sekolahku.com","status":"ACTIVE"}'
   ```

   Jawaban 200 hanya untuk hostname `VERIFIED`; `status` menerima `ACTIVE` atau `FAILED`. Kunci kosong mematikan callback (403), dan kunci salah ditolak 401. Panggil dari hook penerbitan sertifikat (mis. `caddy` `events`/skrip deploy) atau penyapu sertifikat.

Migrasi `20261209000210_instance_admin_and_activation.sql` menambah `core_users.is_superadmin` dan tabel `core_activation_tokens` (hanya hash token yang disimpan); `20261209000220_workspace_tokens.sql` menambah kolom token lisensi/integrasi. Instalasi yang sudah punya admin aktif tidak menampilkan `/setup`; admin global baru hanya dibuat pada instalasi yang belum punya admin.

### 1.6 Pemasangan Linux (Ubuntu/Debian) dengan systemd dan Modul Sidecar

Server produksi Linux tidak memakai Podman. Binary inti sekaligus menjadi pemasang:

```bash
# Di mesin build (Linux x86_64/aarch64):
cd backend
cargo build --release -p postren-server --no-default-features   # inti tanpa kode modul
cargo build --release -p postren-module-host --bins             # 33 binary modul

# Di server (root):
sudo ./postren-server install
```

`postren-server install` melakukan: menyalin binary ke `/usr/local/bin`, membuat pengguna sistem `postren`, memasang PostgreSQL lewat `apt-get` bila belum ada, membuat role/database `postren`, menulis `/etc/postren/postren.env` berisi rahasia acak (`0600`), memasang `postren.service` (systemd, `KillMode=control-group`), memberi izin sudo sempit untuk `systemctl restart postren` (tombol restart di panel), lalu mengaktifkan layanan. Bila `/opt/postren/web/build/index.js` sudah ada dan Node 20+ terpasang, `postren-web.service` juga dibuat dan dijalankan di `127.0.0.1:3000`; API tetap di `127.0.0.1:8080`. Langkah berikutnya: buka `/setup` untuk admin global pertama, pilih modul, atur domain, lalu pasang reverse proxy TLS (Caddy/Nginx) di depannya.

**Mode modul.** Pemasang menulis `POSTREN_MODULES` sesuai binary yang dipasang: build `--no-default-features` → `sidecar`, build bawaan → `embedded`. Mode `sidecar` menjalankan tiap modul sebagai proses terpisah di `127.0.0.1:8100-8132` (`POSTREN_MODULE_PORT_BASE`); inti hanya mem-proxy rute dan tetap menjalankan `module_guard`. Binary inti untuk mode ini dibangun dengan `--no-default-features` agar kode modul tidak ikut tertaut. `POSTREN_MODULES=embedded` (bawaan build Compose) tetap didukung untuk bundel lama. Berkas modul dibaca dari `POSTREN_MODULES_DIR` (bawaan `/var/lib/postren/modules`).

**Unduh binary modul.** Binary modul tidak dibundel ke inti. Publikasikan artefak rilis dengan nama `postren-<layanan>-<arsitektur>-linux` (mis. `postren-mod-academic-x86_64-linux`) di satu URL dasar, dengan `index.json` bertanda tangan Ed25519 (T-125: checksum tanpa tanda tangan publisher ditolak), lalu isi di env:

```bash
POSTREN_MODULE_ARTIFACT_BASE=https://artifacts.contoh.id/postren/v0.1.0
POSTREN_MODULE_ARTIFACT_PUBLIC_KEY=<hex kunci publik publisher>
```

Berkas artefak dibuat oleh `infra/scripts/build-module-artifacts.sh [versi]` (menjalankan `cargo build -p postren-module-host --bins`, menyalin ke `dist/modules/<versi>/` dengan nama `postren-mod-<layanan>-<arsitektur>-linux`).

Saat modul dipasang dari `/apps`, inti mengunduh artefak, memeriksa checksum dari `index.json` bertanda tangan, menulisnya ke `/var/lib/postren/modules`, dan menjawab `restart_required: true`. Mengganti versi modul berarti `uninstall` lalu `install` (unduhan dilewati bila berkas sudah ada). Modul baru berjalan setelah layanan di-restart:

**Migrasi modul.** Migrasi modul dibaca dari `POSTREN_MODULES_DIR/migrations/<module_id>/*.sql` saat start (mis. `/var/lib/postren/modules/migrations/academic/0001_....sql`) dan dicatat di `core_module_migrations` dengan checksum SHA-256, kunci advisory per modul, dan satu transaksi per berkas. Checksum yang berubah untuk versi yang sudah diterapkan ditolak (`MODULE_MIGRATION_CHECKSUM`): buat versi baru, jangan ubah berkas lama. Migrasi inti tetap dijalankan `postren-server` saat start dan dicatat sebagai `legacy` pada modul pemilik tabelnya.

```bash
sudo systemctl restart postren     # sidecar ikut berhenti dan dinyalakan ulang
```

Admin global juga bisa memicu restart dari banner di `/apps` (`POST /api/v1/system/restart`, hanya pada pemasangan systemd). Endpoint pendukung: `GET /api/v1/system/modules` (terpasang/berjalan/port, hanya node lokal), `POST /api/v1/system/modules/{layanan}/install`, dan `/uninstall` — semuanya hanya untuk `is_superadmin`. Sidecar hanya listen di loopback dan tetap memvalidasi JWT, tetapi guard hak akses modul dijalankan di inti; jangan mengekspos port 8100+ ke jaringan.

**Persiapan modul lintas server (bridge).** Penempatan modul sudah lewat satu titik: `ModuleTargets` (`postren-core/src/module_host.rs`). Semua rute modul — ber-guard maupun publik — memakai basis URL dari peta itu, dan binary inti tidak pernah mengasumsikan modul ada di mesinnya; inti hanya menjalankan sidecar untuk layanan yang basisnya lokal. Peta diisi dari tabel `core_module_placements` yang diubah admin global di halaman **Server** (`/server`, `GET`/`PUT /api/v1/system/placements`), dengan `POSTREN_MODULE_NODES` (`layanan=base_url`) sebagai cadangan bootstrap. Satu domain tetap hanya menunjuk hostname reverse proxy, jadi modul yang berada di server berbeda tetap bisa dilayani di bawah domain yang sama lewat proxy inti. Perubahan penempatan berlaku setelah `systemctl restart postren` (sama seperti aktivasi modul); layanan yang bukan lokal dilewati unduhan binary-nya oleh inti. Nanti modul bridge yang menyiapkan node lewat SSH key cukup mengisi tabel/peta yang sama (ditambah registry node dan unggah binary), tanpa mengubah proxy, guard, path `/api/v1/...`, atau domain per modul. Saat ini belum ada SSH key, health-check node, maupun unggah binary otomatis: node harus sudah menjalankan binary modul yang sama dan dijangkau via HTTPS.

---

## 2. Pengelolaan Domain Kustom Modul *Website*

Apabila suatu Yayasan atau unit Lembaga mengaktifkan modul `Website` dengan domain publik tersendiri (misal `www.smp-alhikmah.sch.id` sementara sistem ERP berjalan di `erp.alhikmah.or.id`):
1. Arahkan *CNAME / A Record* domain publik tersebut ke alamat server reverse proxy Caddy Postren.
2. Daftarkan domain pada menu **Website > Pengaturan Domain**.
3. Fitur *On-Demand TLS* pada Caddy memanggil endpoint internal `/api/v1/internal/verify-domain?domain=...` untuk memastikan domain terdaftar sah sebelum menerbitkan sertifikat SSL Let's Encrypt otomatis.
4. Sajikan halaman publik dari `frontend/apps/web` (SSR SvelteKit, adapter-node). Halaman `/situs/{slug}` dan `/situs/{slug}/{post}` membaca `/api/v1/public/*` dari sisi server:
```bash
cd frontend && bun install
cd apps/web && bun run build
PUBLIC_API_BASE_URL=https://erp.yayasan-contoh.or.id/api/v1 PORT=3000 node build
```
Jalankan proses ini di belakang reverse proxy yang sama; tanpa `PUBLIC_API_BASE_URL` server memakai `http://127.0.0.1:8080/api/v1`.

---

## 3. Rilis Aplikasi Mobile Resmi (*Postren Mobile* - Android & iOS)

Aplikasi resmi multi-tenant dikompilasi dari `frontend/apps/mobile` menggunakan **Expo Application Services (EAS)**:
```bash
cd frontend/apps/mobile
# Kompilasi produksi serentak untuk Google Play (.aab) & Apple App Store (.ipa)
eas build --platform all --profile production --non-interactive

# Unggah otomatis ke Google Play Console & App Store Connect
eas submit --platform all --profile production --non-interactive
```

---

## 4. Prosedur Penyediaan *Custom Branding Mobile App* (Add-on Berbayar)

Ketika sebuah Yayasan atau Lembaga memesan paket tambahan **Custom Branding Mobile App**:

1. **Pendaftaran Profil Merek:** Admin mengunggah ikon aplikasi (`1024Ã—1024` PNG tanpa transparansi), *splash screen*, warna primer merek, nama tampil aplikasi (maks 30 karakter), serta kredensial akun toko aplikasi atau surat kuasa publikasi pada tabel `core_mobile_brand_configs`.
2. **Kompilasi Otomatis Berbasis Slug Tenant:** Pipeline menjalankan build terisolasi tanpa membuat cabang kode terpisah:
   ```bash
   BRAND_TENANT_SLUG=yayasan-al-hikmah eas build --platform all --profile whitelabel --non-interactive
   ```
   Skrip `app.config.ts` otomatis menyuntikkan `android.package` (contoh: `id.postren.yayasanalhikmah.mobile`), `ios.bundleIdentifier`, nama tampilan, ikon, splash (`BRAND_SPLASH_PATH`), dan warna primer merek, serta mengunci `LOCKED_BRAND_SLUG="yayasan-al-hikmah"`.
3. **Pembaruan Ringan (*OTA Updates*):** Isi `EAS_PROJECT_ID` sebagai repository variable agar `updates.url` masuk ke build (`https://u.expo.dev/<id>`). Setiap merek memakai channel `brand-<slug>` (workflow menulisnya ke `eas.json`), sehingga perbaikan tampilan dapat didorong tanpa menunggu peninjauan ulang toko:
   ```bash
   cd frontend/apps/mobile
   eas update --channel brand-yayasan-al-hikmah --message "perbaikan tampilan"
   ```
   Kontrol rollout bertahap, rollback, penandatanganan kode, kapabilitas native,
   dan kebijakan fitur superadmin: [mobile-ota-pipeline.md](./mobile-ota-pipeline.md).

---

## 5. Pencadangan (Backup) & Pemulihan (Restore)

Prosedur lengkap (dump harian, uji pulih bulanan, ganti peran DB, rotasi
rahasia): [backup-restore-runbook.md](./backup-restore-runbook.md). Ringkas:

- **Database PostgreSQL:** Dicadangkan harian dengan `pg_dump -Fc` terenkripsi (mencakup data seluruh modul yang terpasang).
- **Bucket `postren-private`:** Wajib dicerminkan (*mirror*) ke lokasi cadangan terpisah karena memuat berkas hukum bersegel SHA-256 dari modul `Sign`, SK `Employees`, dan bukti pajak/nota `Expenses`.
