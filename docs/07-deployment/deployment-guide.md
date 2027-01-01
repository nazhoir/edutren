# Panduan Deployment & Rilis Aplikasi Mobile (Deployment Guide) - Edutren

Dokumen ini menjelaskan pemasangan server Edutren lewat **biner** (systemd) atau **image Docker**, penyiapan ruang kerja pertama, domain, serta rilis aplikasi **Android & iOS** (termasuk **Custom Branding Mobile App**). Model pemakaian mengikuti keputusan **K-67**: semua modul gratis, satu instalasi melayani satu Yayasan atau satu lembaga mandiri.

---

## 1. Pemasangan Server

### 1.1 Memilih Jalur

| | Biner (systemd) | Image Docker |
|---|---|---|
| Sistem | Ubuntu 24.04/26.04 LTS, Debian 13 (D-11) | Linux dengan Docker Engine atau Podman |
| PostgreSQL | dipasang dari apt oleh pemasang | container `db` |
| Modul terpisah proses/server | ya (mode `sidecar`, penempatan `REMOTE`) | belum (modul `embedded`; F6.02) |
| Status | resmi; kelak dibungkus `.deb` (F6.03) | resmi (K-67); kelengkapan image di F6.02 |

Windows (`infra/install.ps1`, bundel zip, skrip PowerShell) **bukan** jalur yang didukung (D-11).

### 1.2 Jalur Biner (Ubuntu/Debian, systemd)

Binary inti sekaligus menjadi pemasang:

**Paket rilis.** Setiap tag `v*` menjalankan `.github/workflows/release.yml`, yang membangun paket lewat `tools/release/package-binaries.sh` dan mengunggahnya ke GitHub Release: `edutren-<versi>-<arsitektur>-linux.tar.gz` (inti dengan semua modul di dalamnya, inti mode sidecar di folder `sidecar/`, `edutren-agent`, `edutren-license`, unit systemd, `install.sh`, `update.sh`), `edutren-web-<versi>.tar.gz` (isi folder `/opt/edutren/web`), biner modul `modules/edutren-mod-*`, `install.sh`, `update.sh`, dan `SHA256SUMS-<arsitektur>`. Setiap merge ke `main` juga membangun paket yang sama dengan versi `main-<commit>` dan menyimpannya sebagai artifact workflow selama 14 hari (tidak masuk GitHub Release). Paket dibangun untuk x86_64 dan aarch64 (runner `ubuntu-24.04-arm`); paket web tidak bergantung arsitektur dan checksum-nya ada di `SHA256SUMS-x86_64`. Paket yang sama bisa dibangun sendiri dengan `tools/release/package-binaries.sh <versi>` (butuh Rust stabil dan Bun).

**Cara termudah: `install.sh` dan `update.sh`.**

```bash
# Server baru (root). Mengunduh rilis terbaru, memeriksa checksum, lalu memasang.
curl -fsSL https://github.com/nazhoir/edutren/releases/latest/download/install.sh -o install.sh
sudo bash install.sh --install-node
# Hanya memeriksa kesiapan server, tanpa memasang apa pun:
sudo bash install.sh --check-only
# Dari paket yang sudah diunduh (mis. artifact workflow main-<commit>):
sudo bash install.sh --package-dir ./paket

# Server yang sudah terpasang: cadangkan database, unduh versi baru, lalu jalankan upgrade.
sudo bash /opt/edutren/releases/<versi>/update.sh
sudo bash update.sh --version v0.3.0 --check-only
```

`install.sh` lebih dulu memeriksa kesiapan server: dijalankan sebagai root, Linux dengan systemd, Ubuntu 24.04/26.04 atau Debian 13 (OS lain butuh `--force`), arsitektur x86_64/aarch64, memori dan ruang disk, perintah yang dibutuhkan, port 8080 dan 3000 masih kosong, Node.js 20+ (`--install-node` memasangnya; di Ubuntu 24.04 versi distribusi terlalu lama sehingga diambil dari repositori NodeSource), dan jaringan ke GitHub serta layanan lisensi. Bila semua lolos, ia mengunduh paket, mencocokkan `SHA256SUMS`, mengekstrak inti ke `/opt/edutren/releases/<versi>` dan web ke `/opt/edutren/web`, mengambil kunci publik lisensi dari layanan lisensi, membuat pasangan kunci penerbit modul di `/etc/edutren/module-publisher.pem` (bisa diganti `--license-public-key` dan `--module-public-key`), lalu menjalankan `edutren-server install` di bawah.

Dijalankan dari terminal, `install.sh` bertanya tindakan bila Edutren sudah terpasang, pemasangan Node.js bila belum ada, dan alamat publik (isian bawaan: IP publik server). Bila kunci publik lisensi gagal diambil otomatis, skrip memintanya dan tidak melanjutkan tanpa kunci yang sah, karena API menolak berjalan tanpa kunci itu pada `APP_ENV=production`. Token lisensi diisi di `/setup`. Dengan `-y` tidak ada pertanyaan. Pemasangan ulang boleh dilakukan saat layanan sedang berjalan: biner baru disalin dulu, baru menggantikan yang lama.

`update.sh` memeriksa server, membandingkan versi terpasang (`/opt/edutren/VERSION`) dengan versi tujuan, mencadangkan database dengan `pg_dump` dan folder web ke `/var/backups/edutren` (lewati dengan `--skip-backup`), mengunduh dan mencocokkan paket, lalu menjalankan `edutren-server upgrade`. Bila upgrade gagal, folder web lama dipulihkan dan skrip keluar dengan galat.

**Memperbarui dari web (K-124).** Superadmin membuka **Server → Versi & pembaruan** lalu menekan **Perbarui ke x.y.z**. Server menjalankan `update.sh` yang sama seperti di atas dan halaman menampilkan kemajuannya; riwayat dan sebab kegagalan ikut tampil. Edutren tidak bisa dibuka sebentar saat layanan dimulai ulang.

- Tombol aktif setelah server sekali dipasang atau diperbarui dengan rilis yang sudah memuat fitur ini. Server dengan rilis yang lebih lama perlu satu kali `update.sh` lewat terminal.
- Proses web tidak pernah mendapat hak root. API hanya menaruh nomor versi di `/var/lib/edutren/update-request.json`; `edutren-update.path` menjalankan `edutren-update.service` sebagai root, yang menolak versi yang tidak lebih baru dan hanya mengunduh dari repositori rilis di server. Hasil dan log ada di `/var/lib/edutren-update/`, yang hanya dapat ditulis root.
- `EDUTREN_REPO`, `EDUTREN_BACKUP_DIR`, dan `EDUTREN_RELEASE_PUBKEY` untuk pembaruan dari web diisi di `/etc/edutren/update.env` (opsional, milik root).
- Bila tombol tidak muncul: `sudo edutren-server enable-web-update`. Bila layanan tidak menanggapi: `sudo systemctl restart edutren-update.path`, lalu `journalctl -u edutren-update.service`.
- Untuk mematikan fitur ini: `sudo systemctl disable --now edutren-update.path` dan `sudo rm /var/lib/edutren-update/ready`. Pembaruan berikutnya lewat `update.sh` mengaktifkannya lagi.

**Berkas konfigurasi.** Alamat layanan lisensi dan ID instalasi ada di `/etc/edutren/edutren.toml`, bukan di `/etc/edutren/edutren.env`:

```toml
[license]
activate_url = "https://api.edutren.com/v1/licenses/activate"
dashboard_url = "https://dash.edutren.com"
installation_id = ""
```

Berkas dibuat pemasang bila belum ada (`0640`, `root:edutren`) dan tidak ditimpa saat pemasangan ulang, kecuali `--license-activate-url` disebut. Lokasi lain bisa dipakai lewat `EDUTREN_CONFIG_FILE`. Berkas hanya boleh berisi bagian `[license]` dengan kunci di atas; kunci atau bagian lain membuat server menolak start. Kunci `verify_url` dari rilis sebelumnya masih dibaca tetapi diabaikan. Variabel lingkungan bernama sama (`EDUTREN_LICENSE_ACTIVATE_URL`, `EDUTREN_LICENSE_DASHBOARD_URL`, `EDUTREN_INSTALLATION_ID`) tetap diterima dan menang atas berkas.

**Cara manual.**

```bash
# Dari paket rilis (di server, root):
sha256sum -c SHA256SUMS-x86_64 --ignore-missing   # aarch64: SHA256SUMS-aarch64
tar -xzf edutren-<versi>-x86_64-linux.tar.gz
mkdir -p /opt/edutren/web && tar -xzf edutren-web-<versi>.tar.gz -C /opt/edutren/web --strip-components=1
cd edutren-<versi> && sudo ./edutren-server install
```

Atau bangun sendiri:

```bash
# Di mesin build (Linux x86_64/aarch64):
cd backend
cargo build --release -p edutren-server --no-default-features   # inti tanpa kode modul
cargo build --release -p edutren-module-host --bins             # 34 binary modul

# Di server (root). Tanpa --domain, origin memakai IP server yang terdeteksi:
#   http://192.0.2.10:3000
sudo ./edutren-server install
# Bila IP-nya banyak (publik + LAN + jembatan container), sebut eksplisit:
sudo ./edutren-server install --domain http://192.0.2.10:3000
```

`edutren-server install` melakukan: menyalin binary ke `/usr/local/bin`, membuat pengguna sistem `edutren`, memasang PostgreSQL lewat `apt-get` bila belum ada, membuat role/database `edutren`, menulis `/etc/edutren/edutren.env` berisi rahasia acak (`0640`), memasang `edutren.service` (systemd, `KillMode=control-group`), lalu mengaktifkan layanan. Bila `/opt/edutren/web/build/index.js` sudah ada dan Node 20+ terpasang, `edutren-web.service` juga dibuat dan dijalankan di `0.0.0.0:3000`; API tetap di `127.0.0.1:8080` (diprokisikan web lewat rute `/api`). Langkah berikutnya: buka `http://<IP-server>:3000/setup` dari peramban untuk membuat admin global pertama, pilih modul, lalu arahkan domain dan pasang reverse proxy TLS (Caddy/Nginx) di depannya.

**Domain setelah penyiapan.** `--domain` mengisi `ORIGIN` unit web dan `CORS_ALLOWED_ORIGINS` API. Domain/subdomain biasanya baru diarahkan setelah admin pertama dibuat, jadi pemasangan pertama memakai IP server; setelah DNS dan TLS siap, jalankan ulang dengan domain final lalu restart:

```bash
sudo ./edutren-server install --domain https://erp.yayasan-contoh.or.id
```

Perintah itu mempertahankan kredensial di `/etc/edutren/edutren.env` (hanya baris `CORS_ALLOWED_ORIGINS` yang diperbarui) dan memulihkan role/basis data bila terhapus. `ORIGIN` yang tidak cocok dengan origin peramban membuat `POST` ditolak `403 CSRF_ORIGIN_MISMATCH`.

**Mode modul.** Pemasang menulis `EDUTREN_MODULES` sesuai binary yang dipasang: build `--no-default-features` → `sidecar`, build bawaan → `embedded`. Mode `sidecar` menjalankan tiap modul sebagai proses terpisah di `127.0.0.1:8100-8132` (`EDUTREN_MODULE_PORT_BASE`); inti hanya mem-proxy rute dan tetap menjalankan `module_guard`. Binary inti untuk mode ini dibangun dengan `--no-default-features` agar kode modul tidak ikut tertaut. `EDUTREN_MODULES=embedded` (bawaan build image Docker) menjalankan semua modul di dalam proses inti. Berkas modul dibaca dari `EDUTREN_MODULES_DIR` (bawaan `/var/lib/edutren/modules`).

**Unduh binary modul.** Binary modul tidak dibundel ke inti. Publikasikan artefak rilis dengan nama `edutren-<layanan>-<arsitektur>-linux` (mis. `edutren-mod-academic-x86_64-linux`) di satu URL dasar, dengan `index.json` bertanda tangan Ed25519 (F3.08; checksum tanpa tanda tangan publisher ditolak), lalu isi di env:

```bash
EDUTREN_MODULE_ARTIFACT_BASE=https://artifacts.contoh.id/edutren/v0.1.0
EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY=<hex kunci publik publisher>
```

Berkas artefak dibuat oleh `infra/scripts/build-module-artifacts.sh [versi]` (menjalankan `cargo build -p edutren-module-host --bins`, menyalin ke `dist/modules/<versi>/` dengan nama `edutren-mod-<layanan>-<arsitektur>-linux`).

Saat modul dipasang dari `/apps`, inti mengunduh artefak, memeriksa checksum dari `index.json` bertanda tangan, menulisnya ke `/var/lib/edutren/modules`, dan menjawab `restart_required: true`. Mengganti versi modul berarti `uninstall` lalu `install` (unduhan dilewati bila berkas sudah ada). Modul baru berjalan setelah layanan di-restart:

**Lisensi Edutren.** Token lisensi dibuat pendaftar di dashboard Edutren (`dash.edutren.com`, repo `edutren-website`) dan berbentuk PASETO `v4.public.…` (kontrak: `edutren-website/docs/LICENSE-API.md`). Platform memverifikasinya luring dengan kunci publik Ed25519, lalu mengaktifkannya ke layanan lisensi. Konfigurasi:

```dotenv
# /etc/edutren/edutren.env
EDUTREN_LICENSE_PUBLIC_KEY=k4.public.<kunci dari GET https://api.edutren.com/v1/licenses/public-key>
PUBLIC_APP_URL=https://sis.sekolah.sch.id
```

```toml
# /etc/edutren/edutren.toml (bawaan sudah berisi nilai ini)
[license]
activate_url = "https://api.edutren.com/v1/licenses/activate"
dashboard_url = "https://dash.edutren.com"
# opsional; bila kosong platform membuat ID instalasi sekali dan menyimpannya
installation_id = ""
```

Token lisensi **gratis** (K-67) dan wajib saat membuat Yayasan/Lembaga. Dengan `APP_ENV=production`, instalasi tanpa `EDUTREN_LICENSE_PUBLIC_KEY` menolak pembuatan ruang kerja (`LICENSE_KEY_NOT_CONFIGURED`, K-48); di dev/uji, tanpa kunci, token apa pun sepanjang ≥ 8 karakter diterima.

- Kunci publik boleh PASERK `k4.public.…`, base64url, atau hex 32 byte. `EDUTREN_LICENSE_ISSUER` opsional: bila diisi (mis. `https://api.edutren.com`), nilainya dibandingkan dengan `iss` token.
- Saat membuat Yayasan atau lembaga mandiri, platform memanggil aktivasi dengan `token`, `installation_id`, `domain` (host `PUBLIC_APP_URL`), dan `app_version`. Nama dan jenis organisasi diambil dari `entity` jawaban aktivasi; token lembaga ditolak saat membuat Yayasan dan sebaliknya (`LICENSE_ORG_TYPE_MISMATCH`). Tanpa `activate_url`, aktivasi dan laporan harian dilewati.
- `installation_id`: `installation_id` di berkas konfigurasi (atau `EDUTREN_INSTALLATION_ID`) bila diisi, selain itu `inst-<16 hex>` acak yang dibuat sekali di tabel `core_license_installation`.
- Job harian `core.license_status` mengirim heartbeat ke `…/v1/licenses/heartbeat` (diturunkan dari URL aktivasi) beserta statistik pengguna. Jawaban disimpan di `core_license_status` (status, `lock_after`, mode pengembangan, hak paket, pemberitahuan pembaruan); `new_token` yang lolos verifikasi menggantikan token lama.
- Admin melihat status di kerangka staf: lisensi dicabut/kedaluwarsa, laporan tertunda, mode pengembangan, pembaruan, dan kuota (`GET /api/v1/license-status`).
- Lisensi pengembangan punya dua tempat uji. Lisensi uji lokal hanya diterima layanan lisensi bila `PUBLIC_APP_URL` menunjuk localhost atau jaringan lokal. Lisensi server uji juga menerima domain atau IP publik yang didaftarkan admin Edutren (paling lama 30 hari, bawaan 100 pengguna); bila admin juga membatasi IP, server harus memakai salah satu IP itu.
  - Domain tidak terdaftar ditolak dengan `LICENSE_DEVELOPMENT_DOMAIN_NOT_ALLOWED`, IP di luar daftar dengan `LICENSE_DEVELOPMENT_IP_NOT_ALLOWED`, dan aktivasi dengan pengguna di atas batas dengan `LICENSE_DEVELOPMENT_USER_LIMIT`.
  - Bila pengguna melewati batas setelah aktif, heartbeat menjawab `user_limit_exceeded`: aplikasi terkunci dan admin melihat pemberitahuan batas pengguna lisensi uji.

Periksa token sebelum pemasangan tanpa basis data/jaringan:

```bash
edutren-license verify - < /path/ke/token.txt   # kode keluar 0 sah, 1 ditolak
```

Alur aktivasi dan heartbeat diuji `backend/tests/tenant/tests/license_console_flow.rs` dengan server tiruan.

**Migrasi modul.** Migrasi modul dibaca dari `EDUTREN_MODULES_DIR/migrations/<module_id>/*.sql` saat start (mis. `/var/lib/edutren/modules/migrations/academic/0001_....sql`) dan dicatat di `core_module_migrations` dengan checksum SHA-256, kunci advisory per modul, dan satu transaksi per berkas. Checksum yang berubah untuk versi yang sudah diterapkan ditolak (`MODULE_MIGRATION_CHECKSUM`): buat versi baru, jangan ubah berkas lama. Migrasi inti tetap dijalankan `edutren-server` saat start dan dicatat sebagai `legacy` pada modul pemilik tabelnya.

```bash
sudo systemctl restart edutren     # sidecar ikut berhenti dan dinyalakan ulang
```

Admin global juga bisa memulai ulang layanan dari web, lewat **Server → Kesiapan → Mulai ulang layanan** atau banner di `/apps` pada mode sidecar (`POST /api/v1/system/restart`, K-125). API berhenti dengan kode keluar 75 dan systemd menyalakannya lagi sesuai `Restart=on-failure`, jadi tidak ada izin sudo yang dibutuhkan; berkas lama `/etc/sudoers.d/edutren-restart` dihapus saat upgrade. Tombol hanya tampil bila API dijalankan systemd. Endpoint pendukung: `GET /api/v1/system/modules` (terpasang/berjalan/port, hanya node lokal), `POST /api/v1/system/modules/{layanan}/install`, dan `/uninstall` — semuanya hanya untuk `is_superadmin`. Sidecar hanya listen di loopback dan tetap memvalidasi JWT, tetapi guard hak akses modul dijalankan di inti; jangan mengekspos port 8100+ ke jaringan.

**Persiapan modul lintas server (bridge).** Penempatan modul sudah lewat satu titik: `ModuleTargets` (`edutren-module-gateway/src/module_host.rs`). Semua rute modul — ber-guard maupun publik — memakai basis URL dari peta itu, dan binary inti tidak pernah mengasumsikan modul ada di mesinnya; inti hanya menjalankan sidecar untuk layanan yang basisnya lokal. Peta diisi dari tabel `core_module_placements` yang diubah admin global di halaman **Server** (`/server`, `GET`/`PUT /api/v1/system/placements`), dengan `EDUTREN_MODULE_NODES` (`layanan=base_url`) sebagai cadangan bootstrap. Satu domain tetap hanya menunjuk hostname reverse proxy, jadi modul yang berada di server berbeda tetap bisa dilayani di bawah domain yang sama lewat proxy inti. Perubahan penempatan berlaku setelah `systemctl restart edutren` (sama seperti aktivasi modul); layanan yang bukan lokal dilewati unduhan binary-nya oleh inti. Nanti modul bridge yang menyiapkan node lewat SSH key cukup mengisi tabel/peta yang sama (ditambah registry node dan unggah binary), tanpa mengubah proxy, guard, path `/api/v1/...`, atau domain per modul. Saat ini belum ada pemasang node, health-check node, maupun unggah binary otomatis: node harus sudah menjalankan binary modul yang sama dan dijangkau via HTTPS. Pemasang node modul (biner dan image Docker) dikerjakan di F3.07.

### 1.3 Jalur Image Docker (`infra/compose/docker-compose.selfhosted.yml`)

Panduan langkah demi langkah (isi `.env`, HTTPS, penyiapan pertama, pembaruan, cadangan, pemecahan masalah): [docker-compose.md](./docker-compose.md). Untuk **Dokploy atau Coolify**, ikuti [dokploy-coolify.md](./dokploy-coolify.md). Contoh `.env`: `infra/compose/.env.selfhosted.example`.

Image hanya tersedia untuk x86_64. Bundel berisi tiga layanan dan satu job penyiapan database (`db-init`): `db` (PostgreSQL 17 + pgvector), `api` (`infra/docker/Dockerfile.backend`, modul `embedded`), dan `web` (`infra/docker/Dockerfile.web`). Jalankan di Linux dengan Docker Engine atau Podman.

Satu-satunya variabel wajib di `infra/compose/.env` adalah `PUBLIC_APP_URL=https://<domain publik>`. Sandi database, rahasia JWT, `EDUTREN_MODULE_DB_SECRET`, kunci SSO, dan kunci paket modul dibuat `db-init` saat pertama menyala dan disimpan di volume `app_config` (`/app/.env` di container `api`), setara `/etc/edutren/edutren.env` di jalur biner. Nilai yang diisi di `.env` menang atas nilai yang dibuat otomatis.

Alamat layanan lisensi ada di `/etc/edutren/edutren.toml` di dalam image API (lihat §1.2 dan [docker-compose.md §10](./docker-compose.md#10-berkas-konfigurasi-lisensi)).

Sejak F1.01, layanan `api` (`APP_ENV=production`) juga menolak start bila `DATABASE_URL` memakai peran superuser atau
ber-`BYPASSRLS`, origin CORS berupa localhost, `PUBLIC_APP_URL` tanpa `https://`/`http://`, rahasia JWT < 32 byte, atau nilai yang masih berisi
teks petunjuk `wajib diisi` dari berkas compose lama.

Variabel opsional: [docker-compose.md §4](./docker-compose.md#opsional).

Image rilis dibangun `.github/workflows/release.yml` dan dikirim ke GitHub Container Registry: `ghcr.io/nazhoir/edutren-api` dan `ghcr.io/nazhoir/edutren-web`, hanya saat rilis (tag `v*`), dengan tag `<versi>`, `<mayor>.<minor>`, `sha-<commit>`, dan `latest` untuk versi non-prarilis. Pilih versi lewat `EDUTREN_VERSION` di `infra/compose/.env` (bawaan `latest`). Selama paket di ghcr masih privat, jalankan `docker login ghcr.io` dengan token GitHub ber-izin `read:packages` sebelum `pull`.

```bash
cd infra/compose
# Pakai image rilis dari ghcr.io (VPS mandiri dengan reverse proxy di host):
docker compose -f docker-compose.selfhosted.yml -f docker-compose.host-ports.yml pull
docker compose -f docker-compose.selfhosted.yml -f docker-compose.host-ports.yml up -d
# Atau bangun image dari kode sumber:
docker compose -f docker-compose.selfhosted.yml -f docker-compose.host-ports.yml -f docker-compose.build.yml up -d --build
```

Untuk **Coolify** pakai `infra/compose/docker-compose.coolify.yml`, yang mengambil alamat situs dari domain. Berkas itu dibangkitkan dari `infra/compose/docker-compose.selfhosted.yml` lewat `tools/gen/gen_coolify_compose.py`. Untuk **Dokploy** dan **Portainer** pakai `infra/compose/docker-compose.selfhosted.yml` langsung. Langkah dan tabel galatnya ada di [dokploy-coolify.md](./dokploy-coolify.md).

Image dirujuk lewat digest saat ditandatangani (`tools/release/sign_image.sh`); digest setiap image tercatat di ringkasan job `images`.

Buka Edutren lewat reverse proxy yang diarahkan ke `127.0.0.1:<WEB_PORT>` (bukan port API); web memproksikan `/api/v1/*` ke `api`, jadi browser memakai origin yang sama. Port web dan API bawaannya hanya terbuka di `127.0.0.1`; untuk membuka port web di jaringan tanpa proxy, isi `WEB_BIND=0.0.0.0` bersama `WEB_ADDRESS_HEADER=` (lihat [docker-compose.md §6](./docker-compose.md#6-pasang-https-di-depan-edutren)). Reverse proxy/TLS tidak termasuk bundel; pasang Caddy/Nginx di depannya (lihat konfigurasi Caddy di §1.5).

**Catatan jalur Docker:**
- Semua modul berjalan di dalam server (`embedded`). Image API tidak memuat biner modul terpisah (K-96), jadi `EDUTREN_MODULES=sidecar` tidak didukung di container. Untuk menjalankan modul di server lain, pakai paket biner di server itu (§1.2).

### 1.4 Akses Internal Lewat Tailscale (Tanpa Domain/TLS)

Untuk uji coba internal tanpa membuka port ke internet:

```bash
tailscale serve --bg <WEB_PORT>     # https://<nama-mesin>.<tailnet>.ts.net
tailscale serve status
```

Tailscale menyediakan sertifikat TLS otomatis dan akses hanya untuk anggota tailnet. Setel `ORIGIN` (biner) atau `PUBLIC_APP_URL` (Docker) ke alamat itu agar `POST` tidak ditolak `403 CSRF_ORIGIN_MISMATCH`.

### 1.5 Akun Pertama, Undangan, dan Aktivasi
Pendaftaran mandiri **tidak** disediakan. Alurnya:

1. **Penyiapan awal.** Selama instalasi belum punya admin aktif, `/login` mengalihkan ke `/setup`. Form itu memanggil `GET /api/v1/setup` (`needs_setup`) lalu `POST /api/v1/setup` untuk membuat satu akun admin global (`is_superadmin = TRUE`). Endpoint menolak permintaan kedua dengan `INSTANCE_ALREADY_SETUP`, jadi tidak ada dua admin global.
2. **Ruang kerja + token.** Admin global membuat Yayasan/Lembaga lewat `/onboarding`; ia otomatis menjadi `FOUNDATION_ADMIN`/`INSTITUTION_ADMIN` pada konteks tersebut. Form ini kini meminta token:
   - **Yayasan** wajib mengisi **token lisensi gratis dari dashboard Edutren** (`v4.public.…`), diverifikasi luring dan diaktifkan seperti dijelaskan di §1.2 (Lisensi Edutren).
   - Satu instalasi hanya boleh berisi satu Yayasan **atau** satu lembaga mandiri (K-67); membuat yang kedua ditolak (`FOUNDATION_ALREADY_EXISTS`, `STANDALONE_NOT_ALLOWED`, `STANDALONE_INSTITUTION_EXISTS`).
   - **Lembaga mandiri (non-yayasan)** wajib mengisi **salah satu**: token lisensi dari dashboard Edutren, atau token integrasi dari Yayasan berformat `pyr_<alamat-instance-yayasan>|<rahasia>`. Token Yayasan diverifikasi online: instance lembaga memanggil `POST <alamat>/api/v1/public/foundation-integration/verify`, lalu menyimpan kode/nama/alamat Yayasan dan waktu verifikasi di `core_institutions.linked_foundation_*`. Token yang salah atau Yayasan tak terjangkau menggagalkan pembuatan lembaga (`YAYASAN_TOKEN_INVALID`/`YAYASAN_UNREACHABLE`).
   - **Lembaga di bawah konteks Yayasan aktif** tidak perlu token karena mewarisi token Yayasannya.
   - Admin Yayasan membuat atau mengganti token integrasi di `/users` (`POST /api/v1/foundations/{id}/integration-token`, body `public_url` = origin instance). Hanya hash rahasianya yang disimpan, jadi mengganti token langsung membatalkan token lama.
3. **Undangan staf.** Admin membuka `/users` (`POST /api/v1/auth/users`) untuk membuat akun nonaktif + token aktivasi 7 hari. Tautan `https://<host>/activate?token=...` dikirim manual (belum ada SMTP); API mengembalikan token sekali saja. Tautan lama hangus saat diterbitkan ulang (`POST /api/v1/auth/users/{id}/activation`).
4. **Aktivasi.** Pemilik akun membuka `/activate`, menetapkan kata sandi (`POST /api/v1/auth/activate`), lalu langsung masuk. Akun nonaktif tidak bisa login (`ACCOUNT_DISABLED`).
5. **PPDB/PSB.** Bila modul `students` aktif pada sebuah lembaga, `POST /api/v1/auth/ppdb-register` membuka pendaftaran mandiri untuk calon peserta didik. Akun tersebut selalu berperan `PPDB_APPLICANT`, ditolak `MODULE_ACCESS_RESTRICTED` di semua endpoint modul, dan baru memperoleh akses ERP setelah admin menaikkan perannya di `/users` (`PATCH /api/v1/auth/memberships/{id}`). Tanpa modul `students`, endpoint menjawab `PPDB_NOT_OPEN`.
6. **Pemilihan modul.** Setelah ruang kerja dibuat, `/onboarding` mengalihkan ke `/apps?setup=1` sebagai langkah pemilihan modul. `GET /api/v1/apps` memfilter katalog menurut ruang kerja aktif: **Yayasan** hanya melihat modul lintas unit (modul operasional unit seperti Academic, Teaching Modules, Counseling, Student Affairs, Industry, Boarding, E-Learning, CBT, e-Perpus, dan modul perguruan tinggi disembunyikan), sedangkan **lembaga** melihat semua modul kecuali kategori `higher_education` bila rumpunnya bukan `HIGHER_ED`. Modul yang sudah terpasang selalu tampil agar tetap bisa dinonaktifkan. Modul yang prasyaratnya belum aktif tidak bisa dipasang; kartunya menampilkan "X memerlukan Y aktif lebih dahulu" sampai prasyarat itu dipasang.
7. **Domain aplikasi.** Setelah memilih modul, `/domain?setup=1` meminta alamat aplikasi (`PUT /api/v1/domains`, tersimpan di `core_domain_bindings`; `core_workspace_domains` tinggal arsip historis yang dimigrasikan `20261210000063_domain_bindings.sql`). Dua pola:
   - **Satu domain** — satu host untuk semua modul (`erp.sekolah.sch.id`): satu record DNS dan satu sertifikat TLS.
   - **Subdomain per modul** — domain dasar (`sekolah.sch.id`) plus label per modul/grup (`akademik.sekolah.sch.id`): butuh record wildcard `*.sekolah.sch.id` dan sertifikat wildcard (DNS-01) atau on-demand TLS. Modul tanpa label memakai domain dasar. Halaman `/domain` menampilkan panduan DNS/TLS untuk pola yang dipilih.
   - **Domain kustom + verifikasi DNS (F2.06).** `POST /api/v1/domains/bindings` menambah hostname milik sendiri untuk satu target (`WORKSPACE`/`GROUP`/`MODULE`); binding dimulai `PENDING`. Buat record `_edutren-verify.<hostname>` TXT berisi `verification_token` dari respons (atau CNAME `_edutren-verify.<hostname>` → `<token>.verify.<domain>`), lalu `POST /api/v1/domains/bindings/{id}/verify`. Hanya hostname `VERIFIED` yang dilayani resolver.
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

   Verifikasi DNS memakai DNS-over-HTTPS (`EDUTREN_DOH_RESOLVER`, bawaan Cloudflare) agar berjalan di belakang NAT.

   Setelah proxy menerbitkan sertifikat, laporkan statusnya agar UI tidak terus menampilkan `PENDING`:

   ```bash
   curl -fsS -X POST http://127.0.0.1:3000/api/v1/internal/domain-tls \
     -H 'content-type: application/json' \
     -H "x-edutren-proxy-secret: $EDUTREN_PROXY_SECRET" \
     -d '{"domain":"erp.sekolahku.com","status":"ACTIVE"}'
   ```

   Jawaban 200 hanya untuk hostname `VERIFIED`; `status` menerima `ACTIVE` atau `FAILED`. Kunci kosong mematikan callback (403), dan kunci salah ditolak 401. Panggil dari hook penerbitan sertifikat (mis. `caddy` `events`/skrip deploy) atau penyapu sertifikat.

Migrasi `20261209000210_instance_admin_and_activation.sql` menambah `core_users.is_superadmin` dan tabel `core_activation_tokens` (hanya hash token yang disimpan); `20261209000220_workspace_tokens.sql` menambah kolom token lisensi/integrasi. Instalasi yang sudah punya admin aktif tidak menampilkan `/setup`; admin global baru hanya dibuat pada instalasi yang belum punya admin.


---

## 2. Pengelolaan Domain Kustom Modul *Website*

Apabila suatu Yayasan atau unit Lembaga mengaktifkan modul `Website` dengan domain publik tersendiri (misal `www.smp-alhikmah.sch.id` sementara sistem ERP berjalan di `erp.alhikmah.or.id`):
1. Arahkan *CNAME / A Record* domain publik tersebut ke alamat server reverse proxy Caddy Edutren.
2. Daftarkan domain pada menu **Website > Pengaturan Domain**.
3. Fitur *On-Demand TLS* pada Caddy memanggil `GET /api/v1/internal/domain-ask?domain=...` (§1.5) untuk memastikan domain terdaftar dan terverifikasi sebelum menerbitkan sertifikat Let's Encrypt.
4. Sajikan halaman publik dari `frontend/apps/web` (SSR SvelteKit, adapter-node). Halaman `/sites/{slug}` membaca `/api/v1/public/*` dari sisi server:
```bash
cd frontend && bun install
cd apps/web && bun run build
PUBLIC_API_BASE_URL=https://erp.yayasan-contoh.or.id/api/v1 PORT=3000 node build
```
Jalankan proses ini di belakang reverse proxy yang sama; tanpa `PUBLIC_API_BASE_URL` server memakai `http://127.0.0.1:8080/api/v1`.

---

## 3. Rilis Aplikasi Mobile Resmi (*Edutren Mobile* - Android & iOS)

Aplikasi resmi (gratis untuk semua ruang kerja, K-67; pengguna memilih alamat instalasinya) dikompilasi dari `frontend/apps/mobile` menggunakan **Expo Application Services (EAS)**:
```bash
cd frontend/apps/mobile
# Kompilasi produksi serentak untuk Google Play (.aab) & Apple App Store (.ipa)
eas build --platform all --profile production --non-interactive

# Unggah otomatis ke Google Play Console & App Store Connect
eas submit --platform all --profile production --non-interactive
```

---

## 4. Prosedur Penyediaan *Custom Branding Mobile App* (Layanan Berbayar)

Ketika sebuah Yayasan atau Lembaga memesan paket tambahan **Custom Branding Mobile App**:

1. **Merek:** lembaga mengisi nama aplikasi (maks 30 karakter), warna, logo, ikon, dan gambar pembuka (PNG `1024×1024`) di dashboard Edutren, menu **Merek aplikasi**, lalu memesan layanannya. Admin Edutren membuka halaman **Layanan** untuk mengambil slug dan tautan gambar sebagai masukan workflow, lalu mencatat nama paket, versi, dan tautan Play Store setelah terbit. Instalasi menerima semuanya lewat lisensi (K-74).
2. **Kompilasi Otomatis Berbasis Slug Tenant:** Pipeline menjalankan build terisolasi tanpa membuat cabang kode terpisah:
   ```bash
   BRAND_TENANT_SLUG=yayasan-al-hikmah eas build --platform all --profile whitelabel --non-interactive
   ```
   Skrip `app.config.ts` otomatis menyuntikkan `android.package` (contoh: `id.edutren.yayasanalhikmah.mobile`), `ios.bundleIdentifier`, nama tampilan, ikon, splash (`BRAND_SPLASH_PATH`), dan warna primer merek, serta mengunci `LOCKED_BRAND_SLUG="yayasan-al-hikmah"`.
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
- **Bucket `edutren-private`:** Wajib dicerminkan (*mirror*) ke lokasi cadangan terpisah karena memuat berkas hukum bersegel SHA-256 dari modul `Sign`, SK `Employees`, dan bukti pajak/nota `Expenses`.

## 6. Referensi Variabel Lingkungan

Daftar ini berisi **nama** variabel yang dibaca `backend/crates/edutren-core/src/config.rs` (50 nama, diperiksa 2026-12-19). Nilai rahasia tidak ditulis di sini. Kolom *Default* hanya tercatat bila kode menetapkannya; "kosong" berarti tidak ada nilai bawaan. Variabel bertanda "rahasia" tidak boleh masuk ke repositori atau log.

| Variabel | Fungsi | Default |
|---|---|---|
| `APP_ENV` | Mode lingkungan; `production` mengaktifkan pemeriksaan lisensi dan menonaktifkan Swagger UI | development |
| `APP_HOST` | Alamat bind gateway | 0.0.0.0 |
| `APP_MODE` | Peran proses: `api`, `worker`, `migrate`, `seed`; kosong berarti semua | semua |
| `APP_PORT` | Port gateway | 8080 |
| `CORS_ALLOWED_ORIGINS` | Daftar asal CORS, dipisah koma | `http://localhost:5173,http://127.0.0.1:5173` |
| `DATABASE_URL` | URL basis data aplikasi (peran `edutren_app`); memuat sandi | wajib |
| `DATABASE_MAX_CONNECTIONS` | Ukuran pool koneksi | 10 |
| `MIGRATION_DATABASE_URL` | URL basis data untuk migrasi (peran pemilik); memuat sandi | opsional |
| `EDUTREN_NO_DOTENV` | Bila ada, berkas `.env` tidak dibaca | tidak ada |
| `PUBLIC_APP_URL` | Origin publik aplikasi web (dipakai SSO dan tautan) | http://localhost:5173 |
| `TRUSTED_PROXIES` | Alamat atau rentang CIDR proksi tepercaya untuk membaca `X-Forwarded-For`, dipisah koma | 127.0.0.1,::1 |
| `EDUTREN_PROXY_SECRET` | Rahasia untuk callback TLS proksi (on-demand TLS); kosong berarti callback ditolak 403 | — |
| `JWT_ACCESS_SECRET` | Kunci penanda access token; rahasia | — |
| `JWT_REFRESH_SECRET` | Kunci penanda refresh token; rahasia | — |
| `JWT_ACCESS_TTL_SECS` | Masa berlaku access token (detik) | 900 |
| `JWT_REFRESH_TTL_DAYS` | Masa berlaku refresh token (hari) | 30 |
| `SCHEDULER_INTERVAL_SECS` | Jeda pemindaian penjadwal (detik) | 30 |
| `SCHEDULER_LEASE_SECS` | Masa sewa job agar tidak dijalankan ganda (detik) | 300 |
| `SMTP_HOST` | Server SMTP untuk email (`readiness` menandai belum siap bila kosong) | — |
| `SMTP_PORT` | Port SMTP | 587 |
| `SMTP_USERNAME` | Pengguna SMTP; rahasia bila diisi | — |
| `SMTP_PASSWORD` | Sandi SMTP; rahasia | — |
| `SMTP_FROM` | Alamat pengirim email | Edutren <no-reply@edutren.local> |
| `EXPO_ACCESS_TOKEN` | Opsional; hanya bila proyek Expo mewajibkan token untuk mengirim push; rahasia | — |
| `EDUTREN_AGENT_SOCKET` | Soket Unix `edutren-agent`; bila diisi, operasi sidecar lewat agen | — |
| `EDUTREN_UPDATE_WEBHOOK_URL` | Alamat deploy panel (Dokploy/Coolify) yang dipanggil tombol pembaruan di web; rahasia bila memuat token | — |
| `EDUTREN_UPDATE_WEBHOOK_TOKEN` | Token API panel, dikirim sebagai `Authorization: Bearer` dan `x-api-key`; rahasia | — |
| `EDUTREN_UPDATE_WEBHOOK_BODY` | Isi JSON permintaan deploy, mis. `{"composeId":"..."}` untuk Dokploy | — |
| `EDUTREN_PULL_POLICY` | Hanya compose: `always` agar setiap deploy menarik image terbaru | missing |
| `EDUTREN_MODULES` | Mode modul pada instalasi (ditulis installer; biner dengan modul embedded tidak dipakai untuk sidecar) | — |
| `EDUTREN_MODULES_DIR` | Direktori paket modul yang dipasang | /var/lib/edutren/modules |
| `EDUTREN_MODULE_SOCKET_DIR` | Direktori soket Unix modul sidecar | — |
| `EDUTREN_MODULE_PORT_BASE` | Port awal untuk modul sidecar | 8100 |
| `EDUTREN_MODULE_NODES` | Daftar node modul `REMOTE` (F3.07) | — |
| `EDUTREN_MODULE_PACKAGE_VERSION` | Versi paket modul yang diminta | — |
| `EDUTREN_MODULE_ARTIFACT_BASE` | Basis URL unduhan paket `.pmod` | — |
| `EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY` | Kunci publik Ed25519 untuk verifikasi paket `.pmod`; wajib (publik) | — |
| `EDUTREN_MODULE_ARTIFACT_KEYS` | Daftar kunci publik tepercaya `key_id:hex` dipisah koma (F3.08); mengutamakan kunci tunggal di atas. Rotasi: tambahkan kunci baru di sini, tandatangani dengan kunci baru, lalu cabut yang lama | — |
| `EDUTREN_MODULE_ARTIFACT_REVOKED_KEYS` | `key_id` yang dicabut, dipisah koma; paket dan index yang ditandatangani kunci ini ditolak (`MODULE_SIGNING_KEY_REVOKED`) | — |
| `EDUTREN_MODULE_DB_SECRET` | Rahasia induk kredensial DB per modul (F3.05), minimal 32 karakter. Setiap proses modul memakai peran `edutren_mod_<modul>` dengan password HMAC-SHA256(rahasia, modul). Wajib di produksi. Peran dibuat dengan `infra/postgres/module-db-roles.sh --db <basis data>` (membutuhkan rahasia yang sama) | — |
| `MODULE_IDENTITY_PRIVATE_KEY` | Kunci privat identitas modul; rahasia | — |
| `MODULE_IDENTITY_PUBLIC_KEY` | Kunci publik identitas modul (publik) | — |
| `EDUTREN_ARCHIVE_SIGNING_KEY` | Kunci privat PKCS#8 Ed25519 (hex) untuk menandatangani arsip lembaga (F2.03); rahasia | — |
| `EDUTREN_ARCHIVE_PUBLIC_KEY` | Kunci publik Ed25519 (hex) untuk memverifikasi arsip lembaga (publik) | — |
| `EDUTREN_OUTBOUND_ALLOW_HOSTS` | Host internal (dipisah koma, cocok persis) yang boleh dihubungi URL isian admin lembaga, mis. Neo Feeder di LAN kampus. Tanpa ini URL isian tenant hanya boleh HTTPS ke alamat publik (F1.10, `edutren-core/src/outbound.rs`) | kosong |
| `EDUTREN_LICENSE_PUBLIC_KEY` | Kunci publik Ed25519 untuk token lisensi dari dashboard Edutren; wajib di `APP_ENV=production` (publik) | — |
| `EDUTREN_LICENSE_ISSUER` | `iss` token yang diharapkan; kosong = tidak dibandingkan | — |
| `EDUTREN_CONFIG_FILE` | Lokasi berkas konfigurasi TOML (§1.2) | /etc/edutren/edutren.toml |
| `EDUTREN_LICENSE_ACTIVATE_URL` | URL aktivasi lisensi ke satu IP; sebaiknya lewat `activate_url` di berkas konfigurasi | berkas konfigurasi |
| `EDUTREN_LICENSE_DASHBOARD_URL` | Dashboard Edutren untuk tautan "Dapatkan token"; sebaiknya lewat `dashboard_url` di berkas konfigurasi | berkas konfigurasi |
| `EDUTREN_INSTALLATION_ID` | ID instalasi untuk aktivasi lisensi console (8–128 karakter); sebaiknya lewat `installation_id` di berkas konfigurasi | dibuat sekali, disimpan di basis data |
| `EDUTREN_SSO_ISSUER` | Penerbit OIDC instalasi; bila kosong memakai `PUBLIC_APP_URL` | PUBLIC_APP_URL |
| `EDUTREN_SSO_SIGNING_KEY` | Kunci penanda tangan token OIDC dan layar aplikasi HP (Ed25519 PKCS#8, hex); rahasia. Buat dengan `edutren-server sso-key`, atau `openssl genpkey -algorithm ed25519 -outform DER \| xxd -p -c 256`. Pemasang mengisinya sendiri. Kosong = layar HP dikirim tanpa tanda tangan dan instalasi ini tidak dapat menjadi penyedia SSO; nilai salah = server menolak start | — |
| `EDUTREN_SSO_KEY_ID` | Penanda kunci (`kid`) untuk JWKS | — |
| `EDUTREN_SSO_UPSTREAM_BASE_URL` | Hanya untuk pengujian: mengganti alamat semua penyedia (Edutren, Google, Microsoft) dengan satu server uji | — |
| `EDUTREN_SSO_GOOGLE_CLIENT_ID` | ID klien Google (konfigurasi provider, bukan rahasia) | — |
| `EDUTREN_SSO_GOOGLE_CLIENT_SECRET` | Rahasia klien Google; rahasia | — |
| `EDUTREN_SSO_MICROSOFT_CLIENT_ID` | ID klien Microsoft | — |
| `EDUTREN_SSO_MICROSOFT_CLIENT_SECRET` | Rahasia klien Microsoft; rahasia | — |
| `EDUTREN_SSO_MICROSOFT_TENANT` | Penyewa Microsoft (`common` bila kosong) | common |

Nilai sandi basis data pada mesin dev hanya ada di `~/.config/edutren/db.env`; `infra/dev/bootstrap-linux.sh` menulis `backend/.env` dengan sandi acak.
