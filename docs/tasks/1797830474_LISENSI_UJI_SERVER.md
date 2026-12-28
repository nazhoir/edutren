# Lisensi pengembangan di server uji ber-IP publik

## Informasi Task
- ID: 1797830474
- Tugas: permintaan pemilik (2026-12-21): "sekarang perbaiki edutren-website untuk bagian uji lisensi bisa digunakna juga untuk uji coba di server yang punya ip publik dan bisa ujicoba domain dan lain-lain". Bagian situs selesai di `tanisya-labs/edutren-website` PR #14; task ini menyesuaikan aplikasi utama.
- Status: DONE
- Dibuat: 2026-12-21T12:21:38+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `fix/dev-license-server-scope`)

## Deskripsi Permasalahan
Situs kini menerbitkan lisensi pengembangan dengan tempat uji `local` (localhost dan jaringan lokal) atau `server` (ditambah domain atau IP publik terdaftar, maks 30 hari, bawaan 100 pengguna; lihat `docs/LICENSE-API.md` di repo situs). Bentuk jawaban aktivasi dan heartbeat tetap sama, tetapi aplikasi utama:

- menampilkan "Lisensi pengembangan hanya berlaku di localhost atau jaringan lokal." untuk setiap penolakan domain, padahal server uji juga diterima;
- belum mengenal galat baru `development_ip_not_allowed` dan `development_user_limit_exceeded` (jatuh ke "Aktivasi lisensi ditolak");
- menampilkan "Server ini belum berhasil melapor ke Edutren" saat heartbeat menjawab `user_limit_exceeded`, padahal sebabnya jumlah pengguna.

## Fitur/Target
- [x] `license_console.rs`: `development_domain_required` → `LICENSE_DEVELOPMENT_DOMAIN_REQUIRED`; `development_domain_not_allowed` dengan teks yang menyebut lisensi uji lokal dan server uji; `development_ip_not_allowed` → `LICENSE_DEVELOPMENT_IP_NOT_ALLOWED`; `development_user_limit_exceeded` → `LICENSE_DEVELOPMENT_USER_LIMIT`
- [x] Jawaban heartbeat `user_limit_exceeded` disimpan sebagai peringatan `development_user_limit_exceeded` (`params.total`, `params.quota`); status tetap `PENDING` dengan `lock_after` sehingga aplikasi tetap terkunci seperti sebelumnya
- [x] Web: teks galat yang sama di `setup.ts`; pemberitahuan admin "Batas pengguna lisensi uji terlampaui" menggantikan pesan koneksi; teks "Mode pengembangan" mengingatkan server uji yang bisa dibuka dari internet
- [x] Panduan deploy menjelaskan dua tempat uji dan kode galatnya

## Solusi & Rencana
- Tanpa migrasi: peringatan memakai kolom `warning` yang sudah ada.
- Kode `LICENSE_DEVELOPMENT_DOMAIN_NOT_ALLOWED` tidak berubah, jadi klien lama tetap mengenalinya.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x]. Gate: `cargo fmt --check`, `cargo clippy -p edutren-core --all-targets -D warnings`, `cargo test -p edutren-core --lib license` 22 lulus, `bun test src/lib/app` 158 lulus, check-types 0 galat, biome, gate analisis.
- Susulan PR #18 (temuan review Codex, PR #18 sudah di-merge): layar kustom yang belum dibuat tidak lagi mewarisi rute dan teks tombol tambah dari tampilan kembarannya, jadi "Tambah" di Penugasan Lintas Lembaga membuka form layar itu, bukan onboarding pegawai (`customScreens.ts`). Uji web 163 lulus.
### Belum Dikerjakan
- Belum diuji melawan `api.edutren.com` sungguhan dengan lisensi server uji.
