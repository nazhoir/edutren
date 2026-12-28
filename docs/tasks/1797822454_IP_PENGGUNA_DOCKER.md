# IP pengguna di jalur Docker dan batas unggahan web

## Informasi Task
- ID: 1797822454
- Tugas: permintaan pemilik (2026-12-21): "Ya, lanjutkan keduanya" (perbaikan IP pengguna di jalur Docker, temuan dari `docs/tasks/1797821135_PANDUAN_DOCKER_COMPOSE.md`)
- Status: DONE
- Dibuat: 2026-12-21T10:07:34+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `fix/docker-client-ip`)

## Deskripsi Permasalahan
- Di compose, API melihat alamat container `web` untuk semua permintaan, karena `TRUSTED_PROXIES` hanya berisi loopback dan alamat container berubah-ubah. Log audit tidak memuat IP asli, dan kunci login per IP mengunci semua pengguna sekaligus.
- Rute proxy `/api` di web memanggil `getClientAddress()`. Dengan `ADDRESS_HEADER` diisi (unit systemd jalur biner), permintaan tanpa header itu, misalnya membuka server langsung lewat IP sebelum reverse proxy dipasang, berakhir 500.
- adapter-node menolak badan permintaan di atas 512 KB (bawaan `BODY_SIZE_LIMIT`), sehingga unggahan berkas privat (maksimal 5 MB) gagal 500 lewat web di kedua jalur.

## Fitur/Target
- [x] Compose: jaringan internal rentang tetap (`EDUTREN_SUBNET`), `web` beralamat tetap (`EDUTREN_WEB_IP`), API mempercayai `X-Forwarded-For` hanya dari alamat itu
- [x] Compose: `web` membaca IP pengguna dari entri terakhir `X-Forwarded-For` (`ADDRESS_HEADER`, `XFF_DEPTH=1`); bisa dimatikan dengan `WEB_ADDRESS_HEADER=` bila tanpa reverse proxy
- [x] Rute `/api` web tidak gagal bila alamat klien tidak bisa ditentukan (`safeClientAddress`, dengan uji)
- [x] `BODY_SIZE_LIMIT=8M` di compose, `Dockerfile.web`, dan unit systemd pemasang
- [x] Panduan `docs/07-deployment/docker-compose.md` dan `infra/.env.selfhosted.example` diperbarui
- [x] Port web bawaannya hanya terbuka di `127.0.0.1` (`WEB_BIND`), agar `X-Forwarded-For` tidak bisa dipalsukan dengan menjangkau port web langsung (temuan review)
- [x] `edutren-server upgrade` menambahkan `BODY_SIZE_LIMIT=8M` ke `edutren-web.service` yang sudah terpasang (temuan review), dengan uji

## Solusi & Rencana
- Tanpa migrasi dan tanpa perubahan backend. Pembaruan dari compose lama perlu `down` lalu `up -d` sekali agar jaringan dibuat ulang (dicatat di panduan §8).

## Progress
### Sudah Dikerjakan
- Diuji dengan compose dan image uji dari kode cabang ini: `X-Forwarded-For: 203.0.113.7` tercatat sebagai IP; rantai `1.1.1.1, 203.0.113.9` tercatat `203.0.113.9` (entri dari proxy); tanpa header permintaan tetap 200; dengan `WEB_ADDRESS_HEADER=` header dari klien diabaikan; badan 1,5 MB lewat web sampai ke API.
- Sebelum perbaikan: IP tercatat `172.18.0.4` (container web), badan 1,5 MB ditolak 500, dan web dengan `ADDRESS_HEADER` tanpa header menjawab 500.
### Belum Dikerjakan
- Uji di belakang Caddy/Nginx/Cloudflare Tunnel sungguhan.

## Gate
| Perintah | Hasil |
|---|---|
| web `check-types` | 0 galat |
| web `bun test` | 193 lulus, 0 gagal |
| `biome check` berkas yang diubah | OK |
| `cargo fmt --check`, `cargo clippy -p edutren-server -D warnings` | OK |
| gate analisis | OK |
| uji compose (lihat Progress) | OK |
