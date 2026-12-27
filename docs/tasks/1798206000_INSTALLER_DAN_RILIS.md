# Perbaikan Installer dan Alur Rilis

## Informasi Task
- ID: 1798206000
- Tugas: permintaan pemilik (2026-12-25): masukkan perbaikan installer yang belum ada di `main`; image dan biner cukup dibangun saat rilis; merge PR `edutren-website` tidak lagi men-deploy ke produksi
- Keputusan terkait: K-98
- Status: DONE
- Dibuat: 2026-12-25T20:29:09+07:00
- Agent/Pengembang: Claude (AI agent)

## Fitur/Target
- [x] Pemasangan ulang saat layanan berjalan tidak gagal dengan "Text file busy": biner disalin lalu ganti nama
- [x] `useradd` hanya dijalankan bila pengguna `edutren` belum ada
- [x] `systemctl reset-failed` tidak mencetak galat pada pemasangan baru
- [x] Peringatan sidecar hanya muncul bila berkas env memang memakai `EDUTREN_MODULES=sidecar`
- [x] Kunci publik lisensi yang gagal diambil otomatis wajib diisi dengan format yang benar; sebelumnya disebut opsional padahal API menolak berjalan tanpanya
- [x] `release.yml` hanya untuk tag `v*`; run manual menjadi bangun percobaan tanpa kirim
- [x] `ci.yml` memeriksa sintaks setiap skrip pemasang dan rilis. Pemeriksaan lama hanya membaca berkas pertama
- [x] `edutren-website`: deploy produksi hanya untuk tag `v*` atau run manual
- [x] Berkas dependensi Cargo (`edutren-mod-*.d`) tidak lagi ikut terbit di halaman rilis; ditemukan pada v0.1.5

## Catatan
- Pemasangan di server sungguhan belum diuji; yang diperiksa adalah kompilasi, uji unit, dan sintaks skrip.
- Kesalahan pada `infra/Dockerfile.*` tidak lagi terlihat di PR. Jalankan Release secara manual sebelum membuat tag.

## Gate
| Perintah | Hasil |
|---|---|
| `cargo clippy -p edutren-server --all-targets -- -D warnings`, juga dengan `--no-default-features`; `cargo fmt --check` | OK |
| `cargo test -p edutren-server --bins` | 32 lulus |
| `bash -n` setiap skrip; isian kunci lisensi dicoba dengan nilai kosong, salah, `k4.public.…`, hex, dan input terputus | OK |
| `python3 tools/analysis/check_plan.py` | OK |
