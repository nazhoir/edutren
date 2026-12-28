# Rilis biner dan image container di ghcr.io

## Informasi Task
- ID: 1797813707
- Tugas: permintaan pemilik (2026-12-21): "Pastikan sudah bisa di deploy dengan menggunakan binary dan docker image container. Untuk container gunakan ghcr."
- Keputusan terkait: K-67 (self-hosted), D-11 (Linux saja)
- Status: DONE
- Dibuat: 2026-12-21T07:41:47+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `feat/rilis-ghcr`)

## Deskripsi Permasalahan
Image Docker dan biner hanya bisa dibangun manual. Belum ada workflow yang mengirim image ke registry atau mengunggah paket biner, dan compose self-hosted memakai nama image lokal.

## Fitur/Target
- [x] `.github/workflows/release.yml`: image `edutren-api` dan `edutren-web` dibangun di setiap PR yang mengubah Dockerfile/perkakas rilis, dikirim ke `ghcr.io/<pemilik>/` pada merge ke `main` (tag `main`, `sha-<commit>`) dan tag `v*` (versi, `<mayor>.<minor>`, `latest`)
- [x] `tools/release/package-binaries.sh`: paket biner (inti mode sidecar, agen, alat lisensi, unit systemd), web adapter-node siap salin ke `/opt/edutren/web`, biner modul, `SHA256SUMS`; diunggah ke GitHub Release pada tag `v*` untuk x86_64 dan aarch64 (checksum per arsitektur `SHA256SUMS-<arch>`)
- [x] `infra/docker-compose.selfhosted.yml` memakai image ghcr (`EDUTREN_VERSION`, `EDUTREN_IMAGE_REGISTRY`) dan tetap bisa `--build`
- [x] Panduan deploy dan CI/CD diperbarui
- [ ] Penandatanganan image dan `index.json` tetap offline (kunci tidak boleh di CI)

## Solusi & Rencana
- Tanpa migrasi dan tanpa rahasia baru: workflow memakai `GITHUB_TOKEN` (`packages: write`).
- Paket ghcr dari repo privat ikut privat; pemasang perlu `docker login ghcr.io` atau pemilik menjadikan paketnya publik.

## Progress
### Sudah Dikerjakan
- Bagian web dari `package-binaries.sh` diuji lokal: build, pasang dependensi produksi, ekstrak ke folder baru, `node build` menjawab `/login` 200.
### Belum Dikerjakan
- Build image dan paket biner penuh baru teruji di GitHub Actions (daemon Docker tidak tersedia di sesi ini).

## Gate
| Perintah | Hasil |
|---|---|
| `bash -n tools/release/package-binaries.sh`, YAML workflow terbaca | OK |
| Uji bagian web paket biner (lokal) | `/login` 200 |
