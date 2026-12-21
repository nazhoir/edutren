# Susulan pemasang interaktif: kunci lisensi wajib dan pemasangan ulang yang rapi

## Informasi Task
- ID: 1797848222
- Tugas: permintaan pemilik (2026-12-21): "install.sh belum interaktif seharusnya ketika jalankan bash install.sh langsung meminta key dan lain-lain tanpa perlu isi manual", ditambah log pemasangan di server AWS (Debian 13). Pemasang interaktif, deteksi IP publik, dan pelengkapan env sudah masuk ke `main` lewat commit pemilik `be7d796` dan `ee55d7a`; task ini membawa perbaikan yang tersisa dari PR #20 di atasnya.
- Status: DONE
- Dibuat: 2026-12-21T17:22:34+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `feat/interactive-installer`)

## Deskripsi Permasalahan
- Bila kunci publik lisensi gagal diambil, prompt interaktif membolehkan kosong; API lalu gagal start berulang ("EDUTREN_LICENSE_PUBLIC_KEY wajib diisi pada APP_ENV=production").
- Pemasangan ulang saat layanan berjalan gagal dengan "Text file busy" karena biner ditimpa di tempat.
- Pemasangan ulang mencetak `useradd: user 'edutren' already exists`, peringatan modul embedded/sidecar yang tidak relevan, dan `Failed to reset failed state` pada pemasangan baru.

## Fitur/Target
- [x] `install.sh`: kunci publik lisensi wajib dan divalidasi (`k4.public.…`, base64url, atau hex 32 byte) saat diminta di terminal
- [x] `edutren-server install`: biner dipasang lewat salin ke `.new` lalu rename
- [x] `edutren-server install`: `useradd` dilewati bila pengguna `edutren` ada; peringatan sidecar hanya bila env berisi `EDUTREN_MODULES=sidecar`; `reset-failed` tanpa pesan
- [x] Panduan deploy menjelaskan pertanyaan pemasang

## Solusi & Rencana
- Konflik PR #20 dengan `main` diselesaikan dengan memakai versi `main` untuk `install.sh` dan `installer.rs`, lalu menerapkan ulang perbaikan di atas. Fitur PR #20 yang sudah ada di `main` (pertanyaan interaktif, IP publik, pelengkapan env, kunci `k4.public`) tidak diduplikasi. Pembuatan admin pertama dari pemasang tidak dibawa karena rancangan di `main` membuat admin di `/setup`.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
### Belum Dikerjakan
- Belum diuji di Debian 13 dan di server cloud sungguhan.
