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

Bundel menjalankan tiga layanan:

| Layanan | Image | Fungsi | Port di host |
|---|---|---|---|
| `db` | `pgvector/pgvector:pg17` | PostgreSQL 17. Saat volume pertama kali dibuat, skrip `infra/postgres/init-rls-roles.sh` membuat peran `edutren_app` (aplikasi, tunduk RLS) dan `edutren_migrator` (pemilik skema). | `127.0.0.1:5432` |
| `api` | `ghcr.io/nazhoir/edutren-api` | Server Edutren (Rust). Menjalankan migrasi database setiap start, lalu melayani API. Semua modul berjalan di dalam proses ini (`embedded`). | `127.0.0.1:8080` |
| `web` | `ghcr.io/nazhoir/edutren-web` | Aplikasi web (SvelteKit). Meneruskan `/api/v1/*` ke `api`, jadi peramban hanya berbicara dengan satu origin. | `3000` |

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

Compose membutuhkan folder `infra` dari repositori (berkas compose dan skrip peran database). Cara paling mudah:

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

Isi ketiganya dengan origin publik yang sama, tanpa garis miring di akhir:

```dotenv
PUBLIC_APP_URL=https://erp.sekolah.sch.id
PUBLIC_ORIGIN=https://erp.sekolah.sch.id
CORS_ALLOWED_ORIGINS=https://erp.sekolah.sch.id
```

`CORS_ALLOWED_ORIGINS` tidak boleh berisi `localhost` atau `127.0.0.1`; server menolak start di mode produksi. `PUBLIC_ORIGIN` harus sama persis dengan alamat yang diketik di peramban; bila berbeda, setiap kirim formulir ditolak `403 CSRF_ORIGIN_MISMATCH`.

### 4.2 Sandi database dan rahasia aplikasi

Buat setiap nilai dengan `openssl`, satu perintah untuk satu variabel:

```bash
openssl rand -hex 24   # POSTGRES_PASSWORD, EDUTREN_APP_PASSWORD, EDUTREN_MIGRATOR_PASSWORD
openssl rand -hex 32   # JWT_ACCESS_SECRET, JWT_REFRESH_SECRET, EDUTREN_MODULE_DB_SECRET
```

Ketiga rahasia aplikasi wajib minimal 32 karakter. Jangan memakai nilai yang sama untuk dua variabel.

Sandi database hanya dipakai saat volume `postgres_data` pertama kali dibuat. Mengubahnya di `.env` setelah itu tidak mengubah sandi di database; lihat §11.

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
| `latest` | Rilis `v*` terbaru. Baru tersedia setelah rilis bertag pertama terbit. |

Untuk produksi, kunci ke versi rilis atau `sha-<commit>` agar server tidak berubah tanpa disengaja.

### 4.6 Opsional

| Variabel | Bawaan | Fungsi |
|---|---|---|
| `WEB_PORT` | `3000` | Port web di host. |
| `WEB_BIND` | `127.0.0.1` | Antarmuka tempat port web dibuka. Bawaannya hanya loopback, untuk reverse proxy di host yang sama. Lihat §6 sebelum mengisi `0.0.0.0`. |
| `APP_PORT` | `8080` | Port API di host. |
| `API_BIND` | `127.0.0.1` | Antarmuka tempat port API dibuka. Peramban tidak perlu port ini; isi `0.0.0.0` hanya bila API memang perlu dijangkau dari jaringan. |
| `POSTGRES_PORT` | `5432` | Port database di host, hanya di `127.0.0.1`. |
| `POSTGRES_USER`, `POSTGRES_DB` | `edutren` | Nama superuser dan database. |
| `DATABASE_MAX_CONNECTIONS` | `20` | Ukuran pool koneksi API. |
| `EDUTREN_IMAGE_REGISTRY` | `ghcr.io/nazhoir` | Ganti bila memakai mirror image sendiri. |
| `EDUTREN_SUBNET` | `172.30.57.0/24` | Jaringan internal compose. Ganti bersama `EDUTREN_WEB_IP` bila rentang ini sudah dipakai di host. |
| `EDUTREN_WEB_IP` | `172.30.57.10` | Alamat tetap layanan `web`. API hanya mempercayai `X-Forwarded-For` dari alamat ini. |
| `WEB_ADDRESS_HEADER` | `x-forwarded-for` | Header tempat `web` membaca IP pengguna dari reverse proxy. Kosongkan (`WEB_ADDRESS_HEADER=`) bila pengguna bisa menjangkau port web tanpa melewati proxy, agar mereka tidak bisa memalsukan IP. |
| `WEB_BODY_SIZE_LIMIT` | `8M` | Batas ukuran permintaan ke `web`. Unggahan berkas privat maksimal 5 MB. |

Periksa bahwa `.env` lengkap sebelum menjalankan. Perintah ini berhenti dan menyebut nama variabel yang masih kosong:

```bash
docker compose -f docker-compose.selfhosted.yml --env-file .env config -q && echo "konfigurasi lengkap"
```

## 5. Jalankan

```bash
docker compose -f docker-compose.selfhosted.yml --env-file .env pull
docker compose -f docker-compose.selfhosted.yml --env-file .env up -d
```

Bila `pull` ditolak karena paket di ghcr masih privat, login dulu dengan token GitHub yang punya izin `read:packages`:

```bash
echo "<token>" | docker login ghcr.io -u <username-github> --password-stdin
```

Untuk membangun image sendiri dari kode sumber (butuh waktu lama, terutama image API), ganti `pull` dan `up -d` dengan:

```bash
docker compose -f docker-compose.selfhosted.yml --env-file .env up -d --build
```

Agar perintah lebih pendek, simpan alias di shell:

```bash
alias edc='docker compose -f /opt/edutren/infra/docker-compose.selfhosted.yml --env-file /opt/edutren/infra/.env'
```

Contoh selanjutnya memakai `edc`.

### Periksa hasilnya

```bash
edc ps                                    # db dan web "healthy", api "Up"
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

**IP pengguna.** Layanan `web` mengambil IP pengguna dari entri terakhir `X-Forwarded-For`, yaitu entri yang ditambahkan reverse proxy tepat di depannya, lalu meneruskannya ke API. API hanya mempercayai header itu dari alamat tetap `web` (`EDUTREN_WEB_IP`). IP ini dipakai di log audit dan kunci login per IP. Header itu bisa dipalsukan oleh siapa pun yang menjangkau port web secara langsung, jadi port web bawaannya hanya terbuka di `127.0.0.1`.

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

Berkas compose versi sekarang menambah empat hal yang perlu langkah sekali jalan saat memperbarui dari berkas compose lama:

- variabel wajib `EDUTREN_MODULE_DB_SECRET` (§4.2);
- volume `private_files` untuk berkas privat yang diunggah;
- jaringan internal dengan rentang tetap (`EDUTREN_SUBNET`), agar API bisa mengenali layanan `web`.
- port web hanya terbuka di `127.0.0.1` (`WEB_BIND`).

Tambahkan `EDUTREN_MODULE_DB_SECRET` ke `.env`. Bila `.env` berisi `WEB_PORT=127.0.0.1:3000`, ganti menjadi `WEB_PORT=3000`; port web kini bawaannya hanya terbuka di `127.0.0.1` (§6). Lalu jalankan:

```bash
edc cp -a api:/var/lib/edutren/private ./private-lama   # gagal "no such file" berarti tidak ada berkas
edc down                                                # jaringan lama dihapus; volume data tetap
edc up -d
edc cp -a ./private-lama/. api:/var/lib/edutren/private/   # lewati bila langkah pertama gagal
```

Berkas privat yang pernah diunggah ada di dalam container `api` lama dan hilang saat container itu dihapus, jadi salin sebelum `down`. Tanpa `down`, container `api` bisa gagal menemukan `db` dan terus restart. Langkah `down` lalu `up -d` yang sama diperlukan setiap kali mengubah `EDUTREN_SUBNET` atau `EDUTREN_WEB_IP`.

## 9. Cadangan dan pemulihan

### Cadangan

```bash
mkdir -p /var/backups/edutren && cd /var/backups/edutren
# Database (format custom pg_dump)
edc exec -T db pg_dump -U edutren -d edutren -Fc > edutren-$(date +%F).dump
# Berkas privat
docker run --rm -v edutren-selfhosted_private_files:/data -v "$PWD":/backup alpine \
  tar czf /backup/private-$(date +%F).tar.gz -C /data .
```

Simpan juga salinan `infra/.env` di tempat aman yang terpisah. Tanpa rahasia di dalamnya, cadangan tidak bisa dipakai di server baru. Jadwalkan perintah di atas lewat `cron` atau timer systemd, lalu salin hasilnya ke lokasi lain. Kebijakan retensi dan uji pulih bulanan: [backup-restore-runbook.md](./backup-restore-runbook.md).

Ganti `edutren-selfhosted_` bila folder atau nama proyek compose berbeda; nama volume terlihat di `docker volume ls`.

### Pemulihan ke volume baru

```bash
edc down
docker volume rm edutren-selfhosted_postgres_data
edc up -d --wait db                   # tunggu sampai sehat; skrip peran berjalan pada volume baru
edc exec -T db pg_restore -U edutren -d edutren --exit-on-error < edutren-2026-12-21.dump
docker run --rm -v edutren-selfhosted_private_files:/data -v "$PWD":/backup alpine \
  tar xzf /backup/private-2026-12-21.tar.gz -C /data
edc up -d
```

Pakai `.env` yang sama dengan saat cadangan dibuat, terutama `EDUTREN_APP_PASSWORD` dan `EDUTREN_MIGRATOR_PASSWORD`, karena skrip peran membuat ulang peran dengan sandi dari `.env`.

## 10. Variabel tambahan

Compose hanya meneruskan variabel yang tercantum di berkasnya. Untuk variabel lain, misalnya SMTP, buat `infra/docker-compose.override.yml` (tidak ikut tertimpa saat `git pull`):

```yaml
services:
  api:
    environment:
      SMTP_HOST: ${SMTP_HOST}
      SMTP_PORT: ${SMTP_PORT:-587}
      SMTP_USERNAME: ${SMTP_USERNAME}
      SMTP_PASSWORD: ${SMTP_PASSWORD}
      SMTP_FROM: ${SMTP_FROM}
      TRUSTED_PROXIES: ${TRUSTED_PROXIES:-127.0.0.1,::1}
```

Isi nilainya di `.env`, lalu sertakan berkas override pada setiap perintah:

```bash
docker compose -f docker-compose.selfhosted.yml -f docker-compose.override.yml --env-file .env up -d
```

Daftar lengkap variabel: [deployment-guide.md §6](./deployment-guide.md#6-referensi-variabel-lingkungan).

### Berkas konfigurasi lisensi

Alamat layanan lisensi dan ID instalasi dibaca dari `/etc/edutren/edutren.toml` di dalam image API, bukan dari `.env`:

```toml
[license]
activate_url = "https://api.edutren.com/v1/licenses/activate"
dashboard_url = "https://dash.edutren.com"
verify_url = ""
installation_id = ""
```

`installation_id` kosong berarti ID instalasi dibuat sekali dan disimpan di database. Untuk memakai nilai lain, salin berkas itu ke `infra/edutren.toml`, ubah, lalu pasang lewat `docker-compose.override.yml`:

```yaml
services:
  api:
    volumes:
      - ./edutren.toml:/etc/edutren/edutren.toml:ro
```

Berkas hanya boleh berisi bagian `[license]` dengan kunci di atas; kunci lain membuat API menolak start agar salah ketik tidak terlewat. Variabel lingkungan dengan nama lama (`EDUTREN_LICENSE_ACTIVATE_URL`, `EDUTREN_LICENSE_DASHBOARD_URL`, `EDUTREN_LICENSE_VERIFY_URL`, `EDUTREN_INSTALLATION_ID`) masih diterima dan menang atas berkas, jadi server lama yang sudah mengisinya tetap jalan.

## 11. Pemecahan masalah

| Gejala | Penyebab dan cara mengatasi |
|---|---|
| `edc config` atau `up` berhenti dengan `... wajib diisi` | Variabel itu kosong di `.env`. |
| API terus restart; log berisi `Konfigurasi produksi tidak valid` | Baris di bawahnya menyebut variabel yang salah: rahasia JWT atau `EDUTREN_MODULE_DB_SECRET` kurang dari 32 karakter, kunci publik kosong, atau `CORS_ALLOWED_ORIGINS` berisi localhost. Perbaiki `.env`, lalu `edc up -d`. |
| API gagal login ke database (`password authentication failed for user "edutren_app"`) | Sandi di `.env` diubah setelah volume database dibuat. Kembalikan sandi lama, atau ubah sandi peran: `edc exec db psql -U edutren -d edutren -c "ALTER ROLE edutren_app PASSWORD '<sandi baru>'"` (sama untuk `edutren_migrator`). |
| Kirim formulir gagal `403 CSRF_ORIGIN_MISMATCH` | `PUBLIC_ORIGIN` tidak sama dengan alamat di peramban, atau reverse proxy tidak meneruskan `X-Forwarded-Proto`/`X-Forwarded-Host`. |
| `pull` gagal `denied` atau `unauthorized` | Paket ghcr masih privat; jalankan `docker login ghcr.io` (§5). |
| `pull` gagal `manifest unknown` | Tag di `EDUTREN_VERSION` belum ada, misalnya `latest` sebelum rilis bertag pertama. Pakai `main`. |
| Membuat Yayasan/Lembaga ditolak karena lisensi | Periksa token di dashboard Edutren, `EDUTREN_LICENSE_PUBLIC_KEY`, dan bahwa server bisa menjangkau `api.edutren.com`. Token yang sudah aktif di server lain ditolak. |
| Login ditolak `LOGIN_LOCKED` untuk banyak pengguna sekaligus | API tidak menerima IP asli pengguna, jadi semua percobaan login gagal dihitung ke satu IP. Pastikan reverse proxy meneruskan `X-Forwarded-For`, `WEB_ADDRESS_HEADER` tidak dikosongkan saat memakai proxy, dan `EDUTREN_WEB_IP` sama dengan alamat container `web` (`docker inspect`). Tunggu masa kunci berakhir (bawaan 15 menit). |
| API terus restart dengan `failed to lookup address information` setelah pembaruan | Jaringan compose berubah. Jalankan `edc down` lalu `edc up -d` (§8). |
| Unggah berkas gagal dengan galat server | Permintaan melewati `WEB_BODY_SIZE_LIMIT` atau batas reverse proxy (`client_max_body_size` di Nginx). Berkas privat maksimal 5 MB. |
| Halaman web memuat tetapi data tidak muncul | Lihat `edc logs web` dan `edc logs api`. Layanan `web` menjangkau API lewat `http://api:8080`, jadi kedua layanan harus berada di jaringan compose yang sama. |

## 12. Batasan jalur Docker

- Semua modul berjalan di dalam proses API (`embedded`). Memisahkan modul ke proses atau server lain hanya didukung jalur biner (F6.02).
- Tombol restart di panel admin hanya bekerja pada pemasangan systemd. Di Docker, jalankan `edc restart api`.
- Bundel tidak memuat reverse proxy, SMTP, maupun penyimpanan objek; berkas privat disimpan di volume `private_files`.
- IP pengguna hanya terbaca benar di belakang reverse proxy yang meneruskan `X-Forwarded-For` (§6). Tanpa reverse proxy (`WEB_ADDRESS_HEADER=`), API mencatat alamat gateway jaringan Docker untuk semua pengguna.
