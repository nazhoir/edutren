# Deploy Edutren dengan Docker Compose

Panduan ini memasang Edutren di satu server Linux memakai image dari GitHub Container Registry (ghcr.io) dan berkas `infra/docker-compose.selfhosted.yml`. Hasil akhirnya: Edutren bisa dibuka di `https://<domain-anda>`, data tersimpan di volume Docker, dan pembaruan cukup dengan satu perintah.

Jalur lain (biner + systemd) ada di [deployment-guide.md §1.2](./deployment-guide.md). Model pemakaian mengikuti K-67: semua modul gratis, satu instalasi untuk satu Yayasan atau satu lembaga mandiri.

## Daftar isi

1. [Gambaran](#1-gambaran)
2. [Prasyarat](#2-prasyarat)
3. [Ambil berkas](#3-ambil-berkas)
4. [Isi `.env`](#4-isi-env)
5. [Jalankan](#5-jalankan)
6. [Pasang HTTPS di depan Edutren](#6-pasang-https-di-depan-edutren)
7. [Penyiapan pertama di peramban](#7-penyiapan-pertama-di-peramban)
8. [Pembaruan versi](#8-pembaruan-versi)
9. [Cadangan dan pemulihan](#9-cadangan-dan-pemulihan)
10. [Variabel tambahan](#10-variabel-tambahan)
11. [Pemecahan masalah](#11-pemecahan-masalah)
12. [Batasan jalur Docker](#12-batasan-jalur-docker)

---

## 1. Gambaran

Bundel menjalankan empat layanan (termasuk satu job inisialisasi):

| Layanan | Image | Fungsi | Port internal (`expose`) |
|---|---|---|---|
| `db` | `pgvector/pgvector:pg17` | PostgreSQL 17. Healthcheck memakai TCP `127.0.0.1:5432` agar tidak dianggap sehat saat initdb sementara. | `5432` |
| `db-init` | `pgvector/pgvector:pg17` | Job sekali jalan (`restart: "no"`): membuat/menyelaraskan peran `edutren_app` (DML, tunduk RLS) dan `edutren_migrator` (pemilik skema), mengatur pemilik DB/skema, dan memasang ekstensi `pgcrypto`, `citext`, `btree_gist`. Tidak memerlukan bind mount berkas host sehingga aman ditempel langsung ke Coolify/Dokploy. | — |
| `api` | `ghcr.io/nazhoir/edutren-api` | Server Edutren (Rust). Menunggu `db-init` selesai, menjalankan migrasi database setiap start, lalu melayani API (`healthcheck` `/health/ready`). Semua modul berjalan di dalam proses ini (`embedded`). | `8080` |
| `web` | `ghcr.io/nazhoir/edutren-web` | Aplikasi web (SvelteKit). Menunggu `api` sehat, lalu meneruskan `/api/v1/*` ke `api`, sehingga peramban hanya berbicara dengan satu origin. | `3000` |

> [!TIP]
> **Coolify, Dokploy, atau Portainer**: berkas `infra/docker-compose.selfhosted.yml` tidak lagi memakai `name:` tetap, bind mount `./postgres/init-rls-roles.sh`, subnet/IP statis, `build: context: ..`, maupun mapping port host (`ports:`). Anda bisa langsung menempel isinya di editor Docker Compose platform, mengisi environment variable wajib (minimal `PUBLIC_APP_URL`, tiga sandi DB hex, tiga rahasia >= 32 karakter, dan dua kunci publik), lalu mengarahkan domain HTTPS **hanya** ke layanan `web` port `3000` (bukan `api`).

Untuk VPS mandiri dengan reverse proxy di host (Caddy/Nginx/Cloudflare Tunnel), tambahkan berkas override `-f docker-compose.host-ports.yml` agar port dibuka di `127.0.0.1`. Untuk membangun dari kode sumber, tambahkan `-f docker-compose.build.yml`.

Dua volume menyimpan data:

| Volume | Isi |
|---|---|
| `postgres_data` | Seluruh database. |
| `private_files` | Berkas privat yang diunggah pengguna (dokumen orang, dokumen pegawai, bukti pengeluaran, lampiran pendaftar). |

```
peramban ──HTTPS──▶ reverse proxy (Caddy/Nginx/Cloudflare Tunnel)
                          │
                          ▼
                    web :3000 ──/api/v1──▶ api :8080 ──▶ db :5432
```

## 2. Prasyarat

- Server Linux 64-bit (x86_64 atau aarch64) dengan Docker Engine dan plugin Docker Compose v2 (`docker compose version` harus berjalan). Podman dengan `podman compose` juga bisa dipakai.
- Domain atau subdomain yang record DNS-nya mengarah ke server, misalnya `erp.sekolah.sch.id`. Untuk uji coba internal tanpa domain, lihat [§1.4 deployment-guide](./deployment-guide.md) (Tailscale).
- Port 80 dan 443 terbuka bila memakai Caddy/Nginx di server yang sama.
- `openssl` untuk membuat rahasia acak.
- Token lisensi gratis dari dashboard Edutren (`dash.edutren.com`). Token dimasukkan nanti saat membuat Yayasan/Lembaga (§7), bukan di `.env`.

## 3. Ambil berkas

Untuk **Coolify, Dokploy, atau Portainer**, cukup salin isi `infra/docker-compose.selfhosted.yml` (tidak membutuhkan berkas lain dari repositori). Untuk VPS mandiri dengan Docker Compose CLI:

```bash
git clone https://github.com/nazhoir/edutren.git /opt/edutren
cd /opt/edutren/infra
```

Semua perintah berikutnya dijalankan dari folder `infra`.

## 4. Isi `.env`

Salin contoh lalu kunci izinnya, karena berkas ini memuat sandi dan rahasia:

```bash
cp .env.selfhosted.example .env
chmod 600 .env
```

Isi setiap nilai yang masih kosong.

### 4.1 Alamat publik

Isi `PUBLIC_APP_URL` dengan origin publik tanpa garis miring di akhir. `PUBLIC_ORIGIN` dan `CORS_ALLOWED_ORIGINS` bersifat opsional dan otomatis mengikuti `PUBLIC_APP_URL` bila dikosongkan:

```dotenv
PUBLIC_APP_URL=https://erp.sekolah.sch.id
# Opsional bila berbeda:
# PUBLIC_ORIGIN=https://erp.sekolah.sch.id
# CORS_ALLOWED_ORIGINS=https://erp.sekolah.sch.id
```

`CORS_ALLOWED_ORIGINS` tidak boleh berisi `localhost` atau `127.0.0.1`; server menolak start di mode produksi. `PUBLIC_ORIGIN` (atau `PUBLIC_APP_URL`) harus sama persis dengan alamat yang diketik di peramban; bila berbeda, setiap kirim formulir ditolak `403 CSRF_ORIGIN_MISMATCH`.

### 4.2 Sandi database dan rahasia aplikasi

Buat setiap nilai dengan `openssl`, satu perintah untuk satu variabel:

```bash
openssl rand -hex 24   # POSTGRES_PASSWORD, EDUTREN_APP_PASSWORD, EDUTREN_MIGRATOR_PASSWORD
openssl rand -hex 32   # JWT_ACCESS_SECRET, JWT_REFRESH_SECRET, EDUTREN_MODULE_DB_SECRET
```

Setelah semua nilai wajib terisi, buat juga kunci penanda tangan untuk aplikasi HP dan SSO, lalu salin barisnya ke `.env`:

```bash
docker compose run --rm --no-deps api sso-key   # EDUTREN_SSO_SIGNING_KEY
```

Ketiga rahasia aplikasi wajib minimal 32 karakter. Jangan memakai nilai yang sama untuk dua variabel.

Gunakan karakter heksadesimal/alfanumerik saja untuk sandi database (hindari `@`, `/`, `:`, `#`, `%`, `?`) karena nilainya disisipkan langsung ke `DATABASE_URL` dan `MIGRATION_DATABASE_URL`. Layanan `db-init` menyelaraskan sandi peran `edutren_app` dan `edutren_migrator` dari env setiap kali dijalankan; untuk `POSTGRES_PASSWORD` (superuser), nilainya hanya dipakai saat volume `postgres_data` pertama kali dibuat.

### 4.3 Kunci publik lisensi

```dotenv
EDUTREN_LICENSE_PUBLIC_KEY=<kunci publik>
```

Alamat layanan lisensi (`activate_url`, `dashboard_url`) tidak perlu diisi di `.env`: nilainya sudah ada di berkas konfigurasi `/etc/edutren/edutren.toml` di dalam image API. Untuk mengubahnya, lihat §10.

Ambil kunci publik dari `https://api.edutren.com/v1/licenses/public-key` (buka di peramban atau `curl`). Formatnya boleh PASERK `k4.public.…`, base64url, atau hex 32 byte. Rincian lisensi ada di [deployment-guide.md §1.2](./deployment-guide.md#token-dari-dashboard-edutren-apiedutrencom).

### 4.4 Kunci publik penerbit paket modul

Server produksi menolak start bila `EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY` kosong. Di jalur Docker semua modul sudah ada di dalam image, jadi kunci ini hanya dipakai bila kelak memasang paket modul dari luar. Pakai kunci publik penerbit resmi bila sudah diterbitkan bersama rilis, atau buat pasangan kunci sendiri:

```bash
# Simpan kunci privat di luar server dan jangan dibagikan.
openssl genpkey -algorithm ed25519 -out publisher-key.pem
chmod 600 publisher-key.pem
# Hasilnya 64 karakter hex untuk EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY:
openssl pkey -in publisher-key.pem -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n'; echo
```

### 4.5 Versi image

```dotenv
EDUTREN_VERSION=main
```

| Nilai | Artinya |
|---|---|
| `main` | Mengikuti cabang `main`; image baru terbit setiap ada merge. |
| `sha-<commit>` | Satu commit tertentu dari `main`. |
| `0.2.0`, `0.2` | Versi rilis (tag `v*`). |
| `latest` | Rilis non-prerelease `v*` terbaru (gunakan versi bertag yang sudah terbit, misalnya `0.1.1`). |

Untuk produksi, kunci ke versi rilis atau `sha-<commit>` agar server tidak berubah tanpa disengaja.

### 4.6 Opsional

| Variabel | Bawaan | Fungsi |
|---|---|---|
| `WEB_PORT` | `3000` | Port web di host. Hanya berlaku bila memakai `-f docker-compose.host-ports.yml`. |
| `WEB_BIND` | `127.0.0.1` | Antarmuka tempat port web dibuka (override `host-ports`). Bawaannya hanya loopback, untuk reverse proxy di host yang sama. Lihat §6 sebelum mengisi `0.0.0.0`. |
| `APP_PORT` | `8080` | Port API di host (override `host-ports`). |
| `API_BIND` | `127.0.0.1` | Antarmuka tempat port API dibuka (override `host-ports`). Peramban tidak perlu port ini; isi `0.0.0.0` hanya bila API memang perlu dijangkau dari jaringan. |
| `POSTGRES_PORT` | `5432` | Port database di host, hanya di `127.0.0.1` (override `host-ports`). |
| `POSTGRES_USER`, `POSTGRES_DB` | `edutren` | Nama superuser dan database. |
| `DATABASE_MAX_CONNECTIONS` | `20` | Ukuran pool koneksi API. |
| `EDUTREN_IMAGE_REGISTRY` | `ghcr.io/nazhoir` | Ganti bila memakai mirror image sendiri. |
| `WEB_ADDRESS_HEADER` | `x-forwarded-for` | Header tempat `web` membaca IP pengguna dari reverse proxy. Kosongkan (`WEB_ADDRESS_HEADER=`) bila pengguna bisa menjangkau port web tanpa melewati proxy, agar mereka tidak bisa memalsukan IP. |
| `WEB_XFF_DEPTH` | `1` | Jumlah hop reverse proxy di depan `web` untuk pembacaan `X-Forwarded-For`. |
| `WEB_BODY_SIZE_LIMIT` | `8M` | Batas ukuran permintaan ke `web`. Unggahan berkas privat maksimal 5 MB. |
| `TRUSTED_PROXIES` | `127.0.0.1,::1` | Daftar IP persis (dipisah koma) yang boleh mengirim `X-Forwarded-For` ke `api`. |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_USERNAME`, `SMTP_PASSWORD`, `SMTP_FROM` | kosong / `587` | Pengaturan SMTP opsional. Nilai kosong diabaikan server. |
| `EDUTREN_LICENSE_ACTIVATE_URL`, `EDUTREN_LICENSE_DASHBOARD_URL`, `EDUTREN_INSTALLATION_ID` | dari `edutren.toml` | Override opsional layanan lisensi dan ID instalasi. |
| `EDUTREN_DEMO_SANDBOX_SECRET` | kosong | Rahasia opsional untuk mode server sandbox demo (minimal 16 karakter). |

> [!NOTE]
> `EDUTREN_SUBNET` dan `EDUTREN_WEB_IP` telah dihapus dari `docker-compose.selfhosted.yml` agar tidak bentrok dengan jaringan internal Coolify/Dokploy. Lihat catatan `TRUSTED_PROXIES` pada §6 dan §12.

Periksa bahwa `.env` lengkap sebelum menjalankan. Perintah ini berhenti dan menyebut nama variabel yang masih kosong:

```bash
docker compose -f docker-compose.selfhosted.yml --env-file .env config -q && echo "konfigurasi lengkap"
```

## 5. Jalankan

```bash
docker compose -f docker-compose.selfhosted.yml -f docker-compose.host-ports.yml --env-file .env pull
docker compose -f docker-compose.selfhosted.yml -f docker-compose.host-ports.yml --env-file .env up -d
```

Bila `pull` ditolak karena paket di ghcr masih privat, login dulu dengan token GitHub yang punya izin `read:packages`:

```bash
echo "<token>" | docker login ghcr.io -u <username-github> --password-stdin
```

Untuk membangun image sendiri dari kode sumber (butuh waktu lama, terutama image API), tambahkan `-f docker-compose.build.yml` dan `--build`:

```bash
docker compose -f docker-compose.selfhosted.yml -f docker-compose.host-ports.yml -f docker-compose.build.yml --env-file .env up -d --build
```

Agar perintah lebih pendek, simpan alias di shell:

```bash
alias edc='docker compose -f /opt/edutren/infra/docker-compose.selfhosted.yml -f /opt/edutren/infra/docker-compose.host-ports.yml --env-file /opt/edutren/infra/.env'
```

Contoh selanjutnya memakai `edc`.

### Periksa hasilnya

```bash
edc ps -a                                 # db, api, dan web "healthy"; db-init "Exited (0)"
edc logs api --tail 20                    # harus ada "Edutren HTTP server listening"
curl -fsS http://127.0.0.1:8080/health/ready     # {"database":"ok","status":"ready"}
curl -fsS -H "Host: erp.sekolah.sch.id" http://127.0.0.1:3000/api/v1/setup
# {"data":{"needs_setup":true}} pada instalasi baru
```

Start pertama sedikit lebih lama karena API menjalankan seluruh migrasi database.

## 6. Pasang HTTPS di depan Edutren

Bundel tidak memuat reverse proxy. Arahkan proxy ke **web** (`127.0.0.1:3000`), bukan ke API.

**Caddy di host** (sertifikat Let's Encrypt otomatis). Isi `/etc/caddy/Caddyfile`:

```caddyfile
erp.sekolah.sch.id {
    reverse_proxy 127.0.0.1:3000
}
```

Lalu `sudo systemctl reload caddy`. Caddy meneruskan `X-Forwarded-Proto`, `X-Forwarded-Host`, dan `X-Forwarded-For`, yang dibaca layanan `web`.

**IP pengguna.** Layanan `web` mengambil IP pengguna dari entri `X-Forwarded-For` (sesuai `WEB_XFF_DEPTH`, bawaan `1`), lalu meneruskannya ke API. Di image backend saat ini, `TRUSTED_PROXIES` hanya menerima alamat IP persis (belum mendukung CIDR), sehingga tanpa IP statis pada jaringan Docker dinamis (seperti Coolify/Dokploy), API mencatat IP container `web` alih-alih IP asli pengguna kecuali `TRUSTED_PROXIES` diisi IP container `web` saat itu. Di Coolify/Dokploy dan VPS dengan `host-ports`, pastikan `web` tetap di belakang reverse proxy dan tidak dibuka langsung ke publik tanpa proxy.

| Cara akses | Isi `.env` |
|---|---|
| Reverse proxy atau Cloudflare Tunnel di host yang sama (disarankan) | biarkan bawaan |
| Reverse proxy di mesin lain | `WEB_BIND=0.0.0.0`, dan pastikan hanya mesin proxy yang bisa menjangkau port web (misalnya lewat jaringan privat). Bila tidak bisa dipastikan, isi juga `WEB_ADDRESS_HEADER=`. |
| Tanpa reverse proxy, langsung lewat IP server | `WEB_BIND=0.0.0.0` dan `WEB_ADDRESS_HEADER=`. API lalu mencatat alamat gateway jaringan Docker untuk semua pengguna. |

**Nginx di host.** Pastikan header berikut diteruskan:

```nginx
location / {
    proxy_pass http://127.0.0.1:3000;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-Host $host;
    proxy_set_header X-Forwarded-Proto $scheme;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    client_max_body_size 10m;   # unggahan berkas privat maksimal 5 MB
}
```

**Cloudflare Tunnel.** Arahkan hostname publik ke `http://localhost:3000`. Port 80/443 tidak perlu dibuka.

Domain kustom per modul dan on-demand TLS dijelaskan di [deployment-guide.md §1.5 langkah 7](./deployment-guide.md#15-akun-pertama-undangan-dan-aktivasi).

**Firewall.** Docker membuka port yang dipublikasikan langsung lewat iptables, sehingga aturan `ufw` biasa tidak berlaku untuk port itu. Karena itu port web dan API bawaannya hanya terbuka di `127.0.0.1`.

## 7. Penyiapan pertama di peramban

1. Buka `https://erp.sekolah.sch.id`. Instalasi baru langsung dialihkan ke halaman penyiapan untuk membuat **admin global** pertama (nama, NIK 16 digit, email, kata sandi). Halaman ini hanya muncul sekali.
2. Buat **Yayasan** atau **lembaga mandiri** di halaman onboarding dan masukkan token lisensi dari dashboard Edutren. Satu token hanya bisa aktif di satu server.
3. Pilih modul yang dipakai.
4. Atur alamat aplikasi (satu domain, atau subdomain per modul).
5. Undang staf dari halaman pengguna. Tautan aktivasi dikirim manual bila SMTP belum diatur (§10).

Rincian setiap langkah ada di [deployment-guide.md §1.5](./deployment-guide.md#15-akun-pertama-undangan-dan-aktivasi).

## 8. Pembaruan versi

1. Buat cadangan database (§9).
2. Ganti `EDUTREN_VERSION` di `.env` bila memakai versi yang dikunci.
3. Tarik image baru dan jalankan ulang:

```bash
cd /opt/edutren && git pull          # perbarui berkas compose dan contoh .env
edc pull
edc up -d
edc logs api --tail 20               # migrasi berjalan otomatis saat start
```

Migrasi hanya menambah perubahan dan dijalankan oleh peran `edutren_migrator`. Bila API gagal start setelah pembaruan, kembalikan `EDUTREN_VERSION` ke versi sebelumnya dan pulihkan cadangan bila migrasi baru sudah berjalan.

Bandingkan juga `.env` dengan `.env.selfhosted.example` setelah `git pull`; versi baru bisa menambah variabel wajib.

### Pembaruan pertama dari berkas compose lama

Berkas `infra/docker-compose.selfhosted.yml` versi sekarang dirancang kompatibel dengan Coolify/Dokploy dan membawa perubahan berikut:

- `name: edutren-selfhosted`, subnet/IP statis (`EDUTREN_SUBNET`/`EDUTREN_WEB_IP`), mapping `ports:` host, dan blok `build:` dilepas dari berkas utama;
- mapping port host dipindah ke `infra/docker-compose.host-ports.yml` dan build dari sumber ke `infra/docker-compose.build.yml`;
- bind mount `./postgres/init-rls-roles.sh` diganti layanan sekali jalan `db-init`;
- `EDUTREN_VERSION` bawaan kini `main` dan `PUBLIC_API_BASE_URL` menjadi `/api/v1`;
- variabel wajib `EDUTREN_MODULE_DB_SECRET` (§4.2) dan volume `private_files` untuk berkas privat.

Tambahkan `EDUTREN_MODULE_DB_SECRET` ke `.env`. Bila `.env` berisi `WEB_PORT=127.0.0.1:3000`, ganti menjadi `WEB_PORT=3000`; port web kini bawaannya hanya terbuka di `127.0.0.1` (§6). Lalu jalankan:

```bash
edc cp -a api:/var/lib/edutren/private ./private-lama   # gagal "no such file" berarti tidak ada berkas
edc down                                                # jaringan lama dihapus; volume data tetap
edc up -d
edc cp -a ./private-lama/. api:/var/lib/edutren/private/   # lewati bila langkah pertama gagal
```

Berkas privat yang pernah diunggah ada di dalam container `api` lama dan hilang saat container itu dihapus, jadi salin sebelum `down`. Karena `name: edutren-selfhosted` sudah dihapus, periksa nama volume lama dengan `docker volume ls` bila beralih proyek agar data lama tidak tertukar dengan volume kosong baru.

## 9. Cadangan dan pemulihan

### Cadangan

```bash
mkdir -p /var/backups/edutren && cd /var/backups/edutren
# Database (format custom pg_dump)
edc exec -T db pg_dump -U edutren -d edutren -Fc > edutren-$(date +%F).dump
# Berkas privat (ganti prefix `infra_` sesuai hasil `docker volume ls`)
docker run --rm -v infra_private_files:/data -v "$PWD":/backup alpine \
  tar czf /backup/private-$(date +%F).tar.gz -C /data .
```

Simpan juga salinan `infra/.env` di tempat aman yang terpisah. Tanpa rahasia di dalamnya, cadangan tidak bisa dipakai di server baru. Jadwalkan perintah di atas lewat `cron` atau timer systemd, lalu salin hasilnya ke lokasi lain. Kebijakan retensi dan uji pulih bulanan: [backup-restore-runbook.md](./backup-restore-runbook.md).

Ganti `infra_` bila folder atau nama proyek compose berbeda (misalnya stack lama `edutren-selfhosted_` atau nama proyek Coolify/Dokploy); nama volume terlihat di `docker volume ls`.

### Pemulihan ke volume baru

```bash
edc down
docker volume rm infra_postgres_data
edc up -d --wait db                   # tunggu sampai Postgres sehat (TCP)
edc up db-init                        # buat peran edutren_app/edutren_migrator dan ekstensi
edc exec -T db pg_restore -U edutren -d edutren --exit-on-error < edutren-2026-12-21.dump
docker run --rm -v infra_private_files:/data -v "$PWD":/backup alpine \
  tar xzf /backup/private-2026-12-21.tar.gz -C /data
edc up -d
```

Pakai `.env` yang sama dengan saat cadangan dibuat, terutama `EDUTREN_APP_PASSWORD` dan `EDUTREN_MIGRATOR_PASSWORD`, karena `db-init` membuat ulang peran dan menyelaraskan sandi dari `.env`.

## 10. Variabel tambahan

Variabel SMTP (`SMTP_HOST`, `SMTP_PORT`, `SMTP_USERNAME`, `SMTP_PASSWORD`, `SMTP_FROM`), `TRUSTED_PROXIES`, override lisensi (`EDUTREN_LICENSE_ACTIVATE_URL`, `EDUTREN_LICENSE_DASHBOARD_URL`, `EDUTREN_INSTALLATION_ID`), dan `EDUTREN_DEMO_SANDBOX_SECRET` sudah diteruskan langsung oleh `docker-compose.selfhosted.yml`.

Untuk variabel lain di luar daftar tersebut, buat `infra/docker-compose.override.yml` (tidak ikut tertimpa saat `git pull`):

```yaml
services:
  api:
    environment:
      EXPO_ACCESS_TOKEN: ${EXPO_ACCESS_TOKEN:-}
```

Isi nilainya di `.env`, lalu sertakan berkas override pada setiap perintah:

```bash
docker compose -f docker-compose.selfhosted.yml -f docker-compose.host-ports.yml -f docker-compose.override.yml --env-file .env up -d
```

Daftar lengkap variabel: [deployment-guide.md §6](./deployment-guide.md#6-referensi-variabel-lingkungan).

### Berkas konfigurasi lisensi

Alamat layanan lisensi dan ID instalasi dibaca dari `/etc/edutren/edutren.toml` di dalam image API, bukan dari `.env`:

```toml
[license]
activate_url = "https://api.edutren.com/v1/licenses/activate"
dashboard_url = "https://dash.edutren.com"
installation_id = ""
```

`installation_id` kosong berarti ID instalasi dibuat sekali dan disimpan di database. Untuk memakai nilai lain, salin berkas itu ke `infra/edutren.toml`, ubah, lalu pasang lewat `docker-compose.override.yml`:

```yaml
services:
  api:
    volumes:
      - ./edutren.toml:/etc/edutren/edutren.toml:ro
```

Berkas hanya boleh berisi bagian `[license]` dengan kunci di atas; kunci lain membuat API menolak start agar salah ketik tidak terlewat. Variabel lingkungan dengan nama lama (`EDUTREN_LICENSE_ACTIVATE_URL`, `EDUTREN_LICENSE_DASHBOARD_URL`, `EDUTREN_INSTALLATION_ID`) masih diterima dan menang atas berkas, jadi server lama yang sudah mengisinya tetap jalan.

## 11. Pemecahan masalah

| Gejala | Penyebab dan cara mengatasi |
|---|---|
| `edc config` atau `up` berhenti dengan `... wajib diisi` | Variabel itu kosong di `.env`. |
| API terus restart; log berisi `Konfigurasi produksi tidak valid` | Baris di bawahnya menyebut variabel yang salah: rahasia JWT atau `EDUTREN_MODULE_DB_SECRET` kurang dari 32 karakter, kunci publik kosong, atau `CORS_ALLOWED_ORIGINS` berisi localhost. Perbaiki `.env`, lalu `edc up -d`. |
| API gagal login ke database (`password authentication failed for user "edutren_app"`) | Jalankan `edc up db-init` agar sandi peran `edutren_app`/`edutren_migrator` diselaraskan dari `.env`, lalu `edc restart api`. Pastikan sandi hanya berisi karakter hex/alfanumerik (bukan `@`, `/`, `:`, `#`, `%`, `?`). |
| `db-init` berhenti dengan status selain 0 | Periksa `edc logs db-init`. Umumnya `POSTGRES_USER`/`POSTGRES_PASSWORD` berbeda dari saat volume `postgres_data` pertama kali dibuat, atau `db` belum siap menerima koneksi TCP. |
| Kirim formulir gagal `403 CSRF_ORIGIN_MISMATCH` | `PUBLIC_ORIGIN` (atau `PUBLIC_APP_URL`) tidak sama persis dengan alamat di peramban (termasuk garis miring di akhir), atau reverse proxy tidak meneruskan `X-Forwarded-Proto`/`X-Forwarded-Host`. |
| `pull` gagal `denied` atau `unauthorized` | Paket ghcr masih privat; jalankan `docker login ghcr.io` (§5). |
| `pull` gagal `manifest unknown` | Tag di `EDUTREN_VERSION` belum ada, misalnya `latest` sebelum rilis bertag pertama. Pakai `main`. |
| Membuat Yayasan/Lembaga ditolak karena lisensi | Periksa token di dashboard Edutren, `EDUTREN_LICENSE_PUBLIC_KEY`, dan bahwa server bisa menjangkau `api.edutren.com`. Token yang sudah aktif di server lain ditolak. |
| Login ditolak `LOGIN_LOCKED` untuk banyak pengguna sekaligus | API mencatat satu IP untuk banyak pengguna (umumnya karena `TRUSTED_PROXIES` di image backend saat ini hanya menerima IP persis, bukan CIDR, sehingga pada jaringan Docker dinamis IP container `web` tidak cocok). Set `TRUSTED_PROXIES` ke IP container `web` (`docker inspect`), pastikan proxy meneruskan `X-Forwarded-For`, dan tunggu masa kunci berakhir (bawaan 15 menit). |
| Deploy di Coolify/Dokploy mengembalikan 502/404 | Pastikan domain HTTPS diarahkan **hanya** ke layanan `web` port `3000` (bukan `api`), jangan sertakan `docker-compose.host-ports.yml`, dan pastikan `api` berstatus `healthy` (`edc logs api`) sebelum `web` melayani trafik. |
| API terus restart dengan `failed to lookup address information` setelah pembaruan | Jaringan compose berubah. Jalankan `edc down` lalu `edc up -d` (§8). |
| Unggah berkas gagal dengan galat server | Permintaan melewati `WEB_BODY_SIZE_LIMIT` atau batas reverse proxy (`client_max_body_size` di Nginx). Berkas privat maksimal 5 MB. |
| Halaman web memuat tetapi data tidak muncul | Lihat `edc logs web` dan `edc logs api`. Layanan `web` menjangkau API lewat `http://api:8080`, jadi kedua layanan harus berada di jaringan compose yang sama. |

## 12. Batasan jalur Docker

- Semua modul berjalan di dalam proses API (`embedded`). Memisahkan modul ke proses atau server lain hanya didukung jalur biner (F6.02).
- Tombol restart di panel admin hanya bekerja pada pemasangan systemd. Di Docker, jalankan `edc restart api`.
- Bundel tidak memuat reverse proxy, SMTP, maupun penyimpanan objek; berkas privat disimpan di volume `private_files`.
- IP pengguna di `api` bergantung pada `X-Forwarded-For` dari `web` dan `TRUSTED_PROXIES`. Di image backend saat ini, `TRUSTED_PROXIES` hanya menerima IP persis (belum CIDR), sehingga di jaringan Docker dinamis (Coolify/Dokploy) API mencatat IP container `web` kecuali IP tersebut dimasukkan ke `TRUSTED_PROXIES`. Tanpa reverse proxy (`WEB_ADDRESS_HEADER=`), API mencatat alamat gateway jaringan Docker untuk semua pengguna.
