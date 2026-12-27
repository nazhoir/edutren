# Panduan deploy Docker Compose

## Informasi Task
- ID: 1797821135
- Tugas: permintaan pemilik (2026-12-21): "sebelum mengerjakan sisa gap yang belum dikerjakan buatkan dokumentasi untuk deploy menggunakan docker compose"
- Status: DONE
- Dibuat: 2026-12-21T09:52:15+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `docs/docker-compose-deploy`)

## Deskripsi Permasalahan
Jalur Docker hanya dijelaskan singkat di `deployment-guide.md §1.3`. Saat diuji dari awal, compose tidak bisa berjalan di produksi: server menolak start karena `EDUTREN_MODULE_DB_SECRET` tidak diteruskan, dan berkas privat yang diunggah hilang setiap container dibuat ulang karena tidak ada volume.

## Fitur/Target
- [x] `docs/07-deployment/docker-compose.md`: prasyarat, isi `.env`, menjalankan, HTTPS (Caddy, Nginx, Cloudflare Tunnel), penyiapan pertama, pembaruan, cadangan dan pemulihan, variabel tambahan lewat override, pemecahan masalah, batasan
- [x] `infra/.env.selfhosted.example`: contoh `.env` lengkap
- [x] Compose meneruskan `EDUTREN_MODULE_DB_SECRET` (wajib)
- [x] Volume `private_files` untuk `/var/lib/edutren/private`; `Dockerfile.backend` membuat folder itu milik pengguna `edutren`
- [x] Port API hanya dibuka di `127.0.0.1` secara bawaan (`API_BIND`)
- [x] `deployment-guide.md §1.3` menautkan panduan baru dan mencantumkan `EDUTREN_MODULE_DB_SECRET`

## Solusi & Rencana
- Tanpa migrasi. Contoh `.env` memakai `EDUTREN_VERSION=main` karena tag `latest` baru ada setelah rilis `v*` pertama.
- Celah yang dicatat, belum diperbaiki: API melihat IP container `web` untuk semua pengguna di jalur Docker, sehingga log audit tidak memuat IP asli dan kunci login per IP berlaku untuk semua pengguna sekaligus.

## Progress
### Sudah Dikerjakan
- Diuji di sesi ini dengan Docker Engine 29 dan Compose v5, memakai image uji yang dibangun dari kode cabang ini (image ghcr tidak bisa diunduh dari sesi ini): `config -q`, `up -d`, db/web sehat, migrasi berjalan, `/health/ready` siap, `GET /api/v1/setup` lewat web, penyiapan admin pertama (201), data dan berkas privat tetap ada setelah `down`/`up`, cadangan `pg_dump` dan `tar` volume, pemulihan ke volume database baru.
- Tanpa `EDUTREN_MODULE_DB_SECRET`, API menolak start dengan "Konfigurasi produksi tidak valid".
### Belum Dikerjakan
- Pull image dari ghcr.io dan reverse proxy TLS nyata belum diuji di sesi ini.
- Perbaikan IP pengguna di jalur Docker.

## Gate
| Perintah | Hasil |
|---|---|
| `docker compose ... config -q` | OK |
| Uji compose ujung ke ujung (lihat Progress) | OK |
| `python3 tools/analysis/check_plan.py` | OK |
