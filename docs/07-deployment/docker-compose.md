# Deploy Edutren dengan Docker Compose

Panduan ini memasang Edutren di satu server Linux memakai image dari GitHub Container Registry (ghcr.io) dan berkas `infra/compose/docker-compose.selfhosted.yml`. Hasil akhirnya: Edutren bisa dibuka di `https://<domain-anda>`, data tersimpan di volume Docker, dan pembaruan cukup dengan satu perintah.

> Memakai **Dokploy atau Coolify**? Ikuti [dokploy-coolify.md](./dokploy-coolify.md): langkahnya lebih pendek dan memuat cara mencari penyebab galat deploy.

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
10. [Berkas konfigurasi lisensi](#10-berkas-konfigurasi-lisensi)
11. [Pemecahan masalah](#11-pemecahan-masalah)
12. [Batasan jalur Docker](#12-batasan-jalur-docker)

---

## 1. Gambaran

Bundel menjalankan empat layanan (termasuk satu job inisialisasi):

| Layanan | Image | Fungsi | Port internal (`expose`) |
|---|---|---|---|
| `db` | `pgvector/pgvector:pg17` | PostgreSQL 17. Healthcheck memakai TCP `127.0.0.1:5432` agar tidak dianggap sehat saat initdb sementara. | `5432` |
| `db-init` | `pgvector/pgvector:pg17` | Berjalan sekali setiap deploy, lalu berhenti: membuat rahasia yang belum ada, menyelaraskan peran `edutren_app` (DML, tunduk RLS) dan `edutren_migrator` (pemilik skema), serta memasang ekstensi `pgcrypto`, `citext`, `btree_gist`. Terhubung lewat soket, jadi tidak memerlukan sandi superuser. | — |
| `api` | `ghcr.io/nazhoir/edutren-api` | Server Edutren (Rust). Menunggu `db-init` selesai, menjalankan migrasi database setiap start, lalu melayani API (`healthcheck` `/health/ready`). Semua modul berjalan di dalam proses ini (`embedded`). | `8080` |
| `web` | `ghcr.io/nazhoir/edutren-web` | Aplikasi web (SvelteKit). Menunggu `api` sehat, lalu meneruskan `/api/v1/*` ke `api`, sehingga peramban hanya berbicara dengan satu origin. | `3000` |

> [!TIP]
> Memakai Coolify, Dokploy, atau Portainer? Langkahnya di [dokploy-coolify.md](./dokploy-coolify.md).

Untuk VPS mandiri dengan reverse proxy di host (Caddy/Nginx/Cloudflare Tunnel), tambahkan berkas override `-f docker-compose.host-ports.yml` agar port dibuka di `127.0.0.1`. Untuk membangun dari kode sumber, tambahkan `-f docker-compose.build.yml`.

Tiga volume menyimpan data:

| Volume | Isi |
|---|---|
| `postgres_data` | Seluruh database. |
| `private_files` | Berkas privat yang diunggah pengguna (dokumen orang, dokumen pegawai, bukti pengeluaran, lampiran pendaftar). |
| `app_config` | Rahasia yang dibuat otomatis (`/app/.env` di container `api`). |

Volume keempat, `db_socket`, hanya jalur koneksi `db-init` ke database dan tidak perlu dicadangkan.

```
peramban ──HTTPS──▶ reverse proxy (Caddy/Nginx/Cloudflare Tunnel)
                          │
                          ▼
                    web :3000 ──/api/v1──▶ api :8080 ──▶ db :5432
```

## 2. Prasyarat

- Server Linux **x86_64** dengan Docker Engine dan Docker Compose **2.24 atau lebih baru** (periksa dengan `docker compose version`). Podman dengan `podman compose` juga bisa dipakai. Image di ghcr.io belum tersedia untuk ARM (aarch64); di server ARM pakai jalur biner atau bangun image sendiri (§5).
- Ruang disk kosong minimal 5 GB. Semua image memakan sekitar 1,5 GB, dan saat pembaruan versi lama dan baru tersimpan bersamaan. Rilis sampai `0.1.3` jauh lebih besar (sekitar 6 GB), jadi sediakan 15 GB.
- Domain atau subdomain yang record DNS-nya mengarah ke server, misalnya `erp.sekolah.sch.id`. Untuk uji coba internal tanpa domain, lihat [§1.4 deployment-guide](./deployment-guide.md) (Tailscale).
- Port 80 dan 443 terbuka bila memakai Caddy/Nginx di server yang sama.
- Token lisensi gratis dari dashboard Edutren (`dash.edutren.com`). Token dimasukkan nanti saat membuat Yayasan/Lembaga (§7), bukan di `.env`.

## 3. Ambil berkas

```bash
git clone https://github.com/nazhoir/edutren.git /opt/edutren
cd /opt/edutren/infra/compose
```

Semua perintah berikutnya dijalankan dari folder `infra/compose`.

## 4. Isi `.env`

Untuk pemasangan baru, hanya alamat situs yang perlu diisi (pada pemasangan lama, `.env` jangan ditimpa; lihat §8):

```bash
echo 'PUBLIC_APP_URL=https://erp.sekolah.sch.id' > .env
```

Tulis persis seperti di peramban: dengan `https://`, tanpa garis miring di akhir. Bila berbeda, setiap kirim formulir ditolak `403 CSRF_ORIGIN_MISMATCH`. Alamat `localhost` atau `127.0.0.1` ditolak server.

Sisanya sudah beres sendiri, sama seperti pemasangan biner:

| Hal | Dari mana |
|---|---|
| Sandi database, rahasia sesi, kunci aplikasi HP dan SSO | Dibuat acak oleh `db-init` saat pertama menyala, lalu disimpan di volume `app_config` |
| Alamat dashboard dan layanan lisensi Edutren | Bawaan image (`/etc/edutren/edutren.toml`) |
| Kunci publik lisensi resmi | Bawaan berkas compose |
| Versi | Rilis terbaru |

### Opsional

Tambahkan ke `.env` hanya bila diperlukan. Contoh lengkapnya ada di `.env.selfhosted.example`.

| Variabel | Bawaan | Fungsi |
|---|---|---|
| `EDUTREN_VERSION` | `latest` | Mengunci versi, misalnya `0.1.3`, agar server tidak berubah tanpa disengaja. Daftar versinya ada di halaman rilis GitHub. Jangan pakai `main`: image itu tidak diperbarui lagi (K-98). |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_USERNAME`, `SMTP_PASSWORD`, `SMTP_FROM` | kosong / `587` | Mengirim email lewat server SMTP sendiri. |
| `WEB_PORT`, `WEB_BIND` | `3000`, `127.0.0.1` | Port web di server ini. Lihat §6 sebelum mengisi `WEB_BIND=0.0.0.0`. |
| `WEB_ADDRESS_HEADER`, `WEB_XFF_DEPTH` | `x-forwarded-for`, `1` | Header dan jumlah lapis reverse proxy untuk membaca IP pengguna. Lihat §6. |
| `APP_PORT`, `API_BIND`, `POSTGRES_PORT` | `8080`, `127.0.0.1`, `5432` | Port API dan database di server ini. Peramban tidak memerlukannya. |

Variabel `WEB_*`, `APP_PORT`, `API_BIND`, dan `POSTGRES_PORT` hanya berlaku bersama `docker-compose.host-ports.yml`. Variabel server lain ([deployment-guide.md §6](./deployment-guide.md#6-referensi-variabel-lingkungan)) langsung terbaca bila ditulis di `.env`, tanpa mengubah berkas compose.

## 5. Jalankan

```bash
docker compose -f docker-compose.selfhosted.yml -f docker-compose.host-ports.yml pull
docker compose -f docker-compose.selfhosted.yml -f docker-compose.host-ports.yml up -d
```

Bila `pull` ditolak karena paket di ghcr masih privat, login dulu dengan token GitHub yang punya izin `read:packages`:

```bash
echo "<token>" | docker login ghcr.io -u <username-github> --password-stdin
```

Untuk membangun image sendiri dari kode sumber (butuh waktu lama, terutama image API), tambahkan `-f docker-compose.build.yml` dan `--build`:

```bash
docker compose -f docker-compose.selfhosted.yml -f docker-compose.host-ports.yml -f docker-compose.build.yml up -d --build
```

Agar perintah lebih pendek, simpan alias di shell:

```bash
alias edc='docker compose -f /opt/edutren/infra/compose/docker-compose.selfhosted.yml -f /opt/edutren/infra/compose/docker-compose.host-ports.yml'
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

**IP pengguna.** Layanan `web` mengambil IP pengguna dari `X-Forwarded-For` (sesuai `WEB_XFF_DEPTH`), lalu meneruskannya ke API. API mempercayainya karena datang dari jaringan Docker. IP ini dipakai di log audit dan kunci login, jadi pastikan `web` tetap di belakang reverse proxy.

> [!NOTE]
> Rilis sampai `0.1.3` belum mengenali rentang jaringan Docker, sehingga semua pengguna tercatat dengan satu IP dan banyak salah sandi bisa mengunci semua orang selama 15 menit. Rilis sesudahnya sudah benar tanpa pengaturan tambahan.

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
5. Undang staf dari halaman pengguna. Tautan aktivasi dikirim manual bila email belum diatur (§4).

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

Halaman **Server → Versi & pembaruan** memberi tahu bila ada versi baru dan menampilkan perintahnya. Tombol pembaruan langsung dari halaman itu hanya tersedia bila server dikelola panel ([dokploy-coolify.md §8](./dokploy-coolify.md#8-memperbarui-versi)). Pada Docker Compose biasa, tombol itu akan membutuhkan akses ke soket Docker, yang setara dengan hak root atas seluruh server, sehingga tidak disediakan.

Migrasi hanya menambah perubahan dan dijalankan oleh peran `edutren_migrator`. Bila API gagal start setelah pembaruan, kembalikan `EDUTREN_VERSION` ke versi sebelumnya dan pulihkan cadangan bila migrasi baru sudah berjalan.

### Dari folder `infra` (sebelum Desember 2026)

Berkas compose pindah dari `infra/` ke `infra/compose/`. Nama proyek tetap `infra` (baris `name:` di berkas compose), jadi volume lama (`infra_postgres_data`, `infra_app_config`, ...) tetap dipakai. Yang perlu dipindah hanya `.env`, sekali, sebelum perintah berikutnya:

```bash
cd /opt/edutren && git pull
mv infra/.env infra/compose/.env       # juga stack.env atau docker-compose.override.yml bila ada
alias edc='docker compose -f /opt/edutren/infra/compose/docker-compose.selfhosted.yml -f /opt/edutren/infra/compose/docker-compose.host-ports.yml'
edc config --volumes                   # nama volume harus sama dengan `docker volume ls`
edc up -d
```

Perbarui alias `edc` di `~/.bashrc`. Stack yang dulu berjalan dengan nama proyek lain (misalnya `edutren-selfhosted`) mengisi `COMPOSE_PROJECT_NAME=edutren-selfhosted` di `.env` agar tidak berpindah ke volume `infra_` yang kosong.

### Dari berkas compose lama

Berkas compose sekarang membuat rahasianya sendiri. Pemasangan lama cukup menjalankan `git pull` dan `edc up -d` dengan `.env` yang sama: rahasia lama disalin ke volume `app_config` dan tetap dipakai. Setelah berhasil, baris sandi dan kunci di `.env` boleh dihapus.

Yang berubah dari berkas lama:

- `EDUTREN_VERSION` bawaannya `latest`, sebelumnya `main`. Bila selama ini tidak diisi dan image `main` Anda lebih baru daripada rilis terakhir, isi `EDUTREN_VERSION=main` dulu agar database tidak lebih baru daripada server.
- `PUBLIC_ORIGIN`, `CORS_ALLOWED_ORIGINS`, `TRUSTED_PROXIES`, `EDUTREN_LICENSE_PUBLIC_KEY`, `EDUTREN_IMAGE_REGISTRY`, dan `WEB_BODY_SIZE_LIMIT` di `.env` tidak dibaca lagi. Bila memang memakai nilai lain, tulis di `docker-compose.override.yml`, lalu sertakan dengan `-f` pada setiap perintah.
- Dari berkas sebelum 21 Desember 2026: berkas privat masih berada di dalam container `api`, dan nama proyek compose berbeda. Salin berkasnya sebelum container dihapus, lalu periksa nama volume lama dengan `docker volume ls` agar tidak tertukar dengan volume kosong baru:

```bash
edc cp -a api:/var/lib/edutren/private ./private-lama   # gagal "no such file" berarti tidak ada berkas
edc down                                                # volume data tetap
edc up -d
edc cp -a ./private-lama/. api:/var/lib/edutren/private/   # lewati bila langkah pertama gagal
```

## 9. Cadangan dan pemulihan

### Cadangan

```bash
mkdir -p /var/backups/edutren && cd /var/backups/edutren
# Database (format custom pg_dump)
edc exec -T db pg_dump -U edutren -d edutren -Fc > edutren-$(date +%F).dump
# Berkas privat (ganti prefix `infra_` sesuai hasil `docker volume ls`)
docker run --rm -v infra_private_files:/data -v "$PWD":/backup alpine \
  tar czf /backup/private-$(date +%F).tar.gz -C /data .
# Rahasia: cukup sekali, simpan terpisah dari cadangan data
(umask 077 && edc exec -T api cat /app/.env > rahasia-edutren.env)
```

Pindahkan `rahasia-edutren.env` ke tempat aman yang terpisah, misalnya pengelola kata sandi. Tanpa berkas itu, kredensial yang tersimpan di aplikasi (misalnya kunci Google Workspace) tidak terbaca di server baru. Jadwalkan perintah di atas lewat `cron` atau timer systemd, lalu salin hasilnya ke lokasi lain. Kebijakan retensi dan uji pulih bulanan: [backup-restore-runbook.md](./backup-restore-runbook.md).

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

Di server yang sama, rahasianya masih ada di volume `app_config`. Di server baru, tambahkan isi `rahasia-edutren.env` ke `.env` sebelum `edc up` yang pertama.

## 10. Berkas konfigurasi lisensi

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
| `up` berhenti dengan `required variable PUBLIC_APP_URL is missing a value` | `.env` belum berisi alamat situs (§4), atau perintah dijalankan dari folder lain tanpa alias `edc` (§5). |
| Galat yang menyebut `env_file` | Docker Compose lebih lama dari 2.24 (§2). |
| API terus restart; log berisi `Konfigurasi produksi tidak valid` | Baris di bawahnya menyebut variabel yang salah, biasanya `PUBLIC_APP_URL` tanpa `https://` atau berisi localhost. Perbaiki `.env`, lalu `edc up -d`. |
| `db-init` gagal dengan `database sudah berisi data, tetapi rahasianya tidak ditemukan` | Volume `app_config` hilang, atau `.env` lama tidak ikut terbaca. Isi lagi ketiga rahasia yang disebut di log (dari `rahasia-edutren.env`, §9), lalu `edc up -d`. Bila salinannya tidak ada, isi dengan nilai acak baru dari `openssl rand -hex 32`; pengguna perlu masuk kembali dan kredensial layanan luar diisi ulang. |
| API gagal login ke database (`password authentication failed for user "edutren_app"`) | Jalankan `edc up -d --force-recreate db-init api` agar sandi kedua peran diselaraskan lagi. |
| Kirim formulir gagal `403 CSRF_ORIGIN_MISMATCH` | `PUBLIC_APP_URL` tidak sama persis dengan alamat di peramban, misalnya beda `www`, masih `http://`, atau berakhiran garis miring. |
| `pull` gagal `denied` atau `unauthorized` | Paket ghcr masih privat; jalankan `docker login ghcr.io` (§5). |
| `pull` gagal `manifest unknown` | Versi di `EDUTREN_VERSION` tidak ada. Hapus baris itu atau isi versi dari halaman rilis GitHub tanpa huruf `v`. |
| Membuat Yayasan/Lembaga ditolak karena lisensi | Periksa token di dashboard Edutren, dan pastikan server bisa menjangkau `api.edutren.com`. Token yang sudah aktif di server lain ditolak. |
| Login ditolak `LOGIN_LOCKED` untuk banyak pengguna sekaligus | Semua pengguna tercatat dengan satu IP: rilis `0.1.3` atau lebih lama, atau reverse proxy tidak meneruskan `X-Forwarded-For` (§6). Perbarui versi, dan tunggu masa kunci berakhir (bawaan 15 menit). |
| Deploy di Coolify/Dokploy gagal, atau hasilnya 502/404 | Lihat [dokploy-coolify.md §5](./dokploy-coolify.md#5-mencari-penyebab-galat). |
| `pull` gagal `no matching manifest for linux/arm64` | Image belum tersedia untuk ARM (§2). |
| `pull` gagal `no space left on device` | Disk penuh. Hapus image lama dengan `docker image prune -a` (§2). |
| API terus restart dengan `failed to lookup address information` setelah pembaruan | Jaringan compose berubah. Jalankan `edc down` lalu `edc up -d` (§8). |
| Unggah berkas gagal dengan galat server | Berkas terlalu besar, atau melewati batas reverse proxy (`client_max_body_size` di Nginx). Berkas privat maksimal 5 MB. |
| Halaman web memuat tetapi data tidak muncul | Lihat `edc logs web` dan `edc logs api`. Layanan `web` menjangkau API lewat `http://api:8080`, jadi kedua layanan harus berada di jaringan compose yang sama. |

## 12. Batasan jalur Docker

- Semua modul berjalan di dalam proses API (`embedded`). Memisahkan modul ke proses atau server lain hanya didukung jalur biner (F6.02).
- Tombol restart di panel admin hanya bekerja pada pemasangan systemd. Di Docker, jalankan `edc restart api`.
- Bundel tidak memuat reverse proxy, SMTP, maupun penyimpanan objek; berkas privat disimpan di volume `private_files`.
- Tanpa reverse proxy (`WEB_ADDRESS_HEADER=`), API mencatat alamat gateway jaringan Docker untuk semua pengguna.
