# Peta Jalan Produk (Product Roadmap) — Edutren

Peta jalan ini menyusun jalan Edutren menuju rilis 1.0 yang siap produksi. Struktur fase dan tugas mengikuti
[`docs/implementation-plan/`](../implementation-plan/00-MASTER-PLAN.md): delapan fase (F0–F7) dan 72 tugas.
Status setiap tugas hanya tercatat di [PROGRESS.md](../implementation-plan/PROGRESS.md). Peta ini tidak menyimpan status.

Model produk mengikat mengikuti K-67 ([DECISIONS.md](../implementation-plan/DECISIONS.md)): semua modul gratis,
aplikasi mobile resmi gratis; berbayar: Edutren managed dan layanan tambahan aplikasi mobile (UI kustom, publikasi Play Store), sesuai `edutren-website/packages/data/pricing.json`. Satu instalasi berisi satu ruang kerja, yaitu satu
Yayasan beserta lembaga di bawahnya, atau satu lembaga mandiri.

## Ringkasan Fase

| Fase | Nama | Sasaran | Kriteria keluar |
|---|---|---|---|
| F0 | Pembersihan dan fondasi | Repo bebas dari kode yang bertentangan dengan K-67; dokumen ditulis ulang dari kode; gerbang uji hijau dan andal. | Semua dokumen di `docs/` sesuai kode; `cargo test --workspace` dan `bun run test` hijau tanpa uji rapuh; CI berjalan di remote. |
| F1 | Keamanan dan integritas data | Pemblokir keamanan ditutup sebelum ada data nyata. | Produksi menolak konfigurasi tidak aman; hutang scope dan RLS nol; header keamanan aktif; data pribadi termasker; tinjauan ASVS L2 tanpa temuan tinggi terbuka. |
| F2 | Model produk K-67 tuntas | Seluruh perilaku produk sesuai keputusan pemilik. | Setiap baris tabel K-67 terbukti oleh uji otomatis atau uji ujung-ke-ujung yang tercatat. |
| F3 | Modularitas dan runtime modul | Modul benar-benar dapat dipasang, dicopot, dipisah server, dan di-upgrade sendiri. | FK, SQL, dan impor lintas modul nol (kecuali lewat port); sidecar dan node `REMOTE` teruji; paket bertanda tangan dengan pencabutan kunci. |
| F4 | Kelengkapan fungsional modul | Setiap modul memenuhi spesifikasinya di [`docs/modules/`](../modules/README.md). | Tiap kelompok modul lulus audit spesifikasi, memiliki uji tenant dan matriks izin, serta memakai paginasi server. |
| F5 | Antarmuka web, portal, dan mobile | Layar konsisten, aksesibel, dan teruji ujung-ke-ujung; aplikasi mobile resmi terbit. | Uji E2E alur kritis hijau; WCAG 2.1 AA; aplikasi resmi terbit di toko aplikasi. |
| F6 | Instalasi, operasi, dan kinerja | Instalasi, upgrade, backup, pemantauan, dan kapasitas terbukti. | Instal bersih, upgrade, dan restore teruji di Ubuntu 24.04 dan Debian 13 (biner) serta Docker; target kinerja tercapai. |
| F7 | Kualitas, rilis, dan go-live | Rilis 1.0 bertanda tangan dengan dokumentasi pengguna dan uji pilot. | Checklist go-live terpenuhi; pilot lembaga berjalan tanpa insiden kritis selama masa uji. |

Urutan dan dependensi lengkap ada di [00-MASTER-PLAN.md](../implementation-plan/00-MASTER-PLAN.md) §3.

## Rincian Tugas per Fase

### F0 — Pembersihan dan fondasi
- **F0.01–F0.03** (selesai): penghapusan kode dan berkas usang, rencana F0–F7, konsolidasi keputusan dan dokumen akar.
- **F0.04–F0.10**: penulisan ulang dokumen bisnis, kebutuhan, arsitektur, pengembangan, deployment, rujukan pemilik, dan 36 spesifikasi modul dari kode.
- **F0.11** (selesai): gerbang uji andal; basis data uji terpisah dari basis data dev.
- **F0.12**: repositori remote dan CI. Menunggu pemilik membuat remote git.

### F1 — Keamanan dan integritas data
- **F1.01–F1.02**: validasi konfigurasi produksi saat start; scope dari token untuk endpoint yang belum punya scope.
- **F1.03–F1.04**: pelunasan hutang scope (112 temuan menjadi nol); RLS untuk empat tabel inti.
- **F1.05–F1.08**: header keamanan HTTP dan cookie; masking, akses, dan retensi data pribadi; kebijakan sandi, lockout, MFA admin, dan sesi; invalidasi cache merek, izin, dan modul.
- **F1.06**: perlindungan data pribadi, termasuk berkas privat dengan tautan sementara 10 menit.
- **F1.09–F1.10**: audit dependensi, pemindaian rahasia, dan SBOM di CI; tinjauan ASVS L2 dan uji penetrasi internal.

### F2 — Model produk K-67 tuntas
- **F2.01–F2.02**: copot modul hanya bila belum berdata (nonaktif selalu boleh); lisensi gratis wajib tanpa batas jumlah modul.
- **F2.03–F2.04**: ekspor arsip lembaga dari instalasi Yayasan, lalu impor ke instalasi mandiri baru.
- **F2.05–F2.06**: satu akun banyak peran lintas konteks; domain tunggal dan domain per modul diuji ujung-ke-ujung.
- **F2.07–F2.08**: gerbang bahasa (URL dan kode Inggris, teks UI Indonesia); hapus data contoh dan sisa demo di web.
- **F2.09–F2.10**: white-label berbayar dan aplikasi mobile resmi gratis, keduanya diuji ujung-ke-ujung.
- **F2.11**: lembaga mandiri bergabung ke Yayasan lewat impor arsip (kebalikan F2.03–F2.04).

### F3 — Modularitas dan runtime modul
- **F3.01–F3.04**: FK lintas modul diganti referensi lunak atau port; SQL lintas modul lewat port; impor crate antar-modul diganti port atau event; dependensi modul diselaraskan di Rust dan manifest.
- **F3.05–F3.07**: isolasi sidecar (env bersih, kredensial dan role DB per modul); supervisor dan unit multi-modul; node `REMOTE` di server lain.
- **F3.08–F3.10**: penandatanganan paket `.pmod` dengan rotasi dan pencabutan kunci; uji siklus pasang, copot, upgrade, dan instalasi bersih; driver container.

### F4 — Kelengkapan fungsional modul
- **F4.01**: paginasi server untuk seluruh daftar (`LIMIT 200` di 71 tempat).
- **F4.02–F4.09**: audit dan kelengkapan per kelompok modul: akademik inti, pembelajaran dan asesmen, kesiswaan, kursus/LKP, SDM, keuangan, administrasi/persetujuan/publikasi, dan perguruan tinggi.
- **F4.10–F4.12**: laporan dan dasbor Yayasan serta lembaga; impor data massal dengan validasi dan pembatalan; kanal notifikasi (email, push, WhatsApp).

### F5 — Antarmuka web, portal, dan mobile
- **F5.01–F5.02**: audit UX dan aksesibilitas WCAG 2.1 AA; uji ujung-ke-ujung browser untuk alur kritis.
- **F5.03**: portal wali, peserta didik, dan guru.
- **F5.04**: aplikasi mobile resmi terbit di toko aplikasi.
- **F5.05**: kinerja web (ukuran bundel, cache, SSR halaman publik).

### F6 — Instalasi, operasi, dan kinerja
- **F6.01–F6.03**: pemasang biner systemd (instal, upgrade, rollback, copot); image Docker dan Compose produksi; paket `.deb` dan repositori apt bertanda tangan.
- **F6.04–F6.05**: backup terjadwal dengan uji restore otomatis dan pemulihan bencana; observabilitas (log terstruktur, metrik, peringatan).
- **F6.06–F6.07**: uji beban dan penyetelan kapasitas; upgrade antar-versi aman dengan mode pemeliharaan.

### F7 — Kualitas, rilis, dan go-live
- **F7.01–F7.02**: CI penuh (gerbang, uji DB, web, mobile, artefak rilis); cakupan uji minimum per modul.
- **F7.03–F7.04**: versi, changelog, dan rilis bertanda tangan; dokumentasi pengguna di `edutren-docs`.
- **F7.05–F7.06**: uji penerimaan dengan lembaga pilot; checklist go-live dan rilis 1.0.

## Di Luar Rencana

Layanan yang disebut di rencana produk lama dan tidak masuk F0–F7 tidak dijadwalkan. Ini mencakup federasi antar-yayasan,
mode `AFFILIATED`, dan entitlement langganan. Ketiganya dihapus berdasarkan K-67.
