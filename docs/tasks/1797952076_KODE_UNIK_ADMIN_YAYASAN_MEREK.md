# Kode unik lembaga, Admin Yayasan lihat dan setujui, logo dan ikon seragam

## Informasi Task
- ID: 1797952076
- Tugas: permintaan pemilik
- Keputusan terkait: K-73, K-67
- Status: DONE
- Dibuat: 2026-12-22T22:07:56+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
- Dialog "Tambah lembaga di bawah Yayasan" meminta data yang sudah ada di dashboard Edutren.
- `create_institution` tidak memeriksa izin: anggota mana pun yang konteksnya punya `foundation_id` bisa membuat lembaga.
- `FOUNDATION_ADMIN` memegang semua izin di semua modul, termasuk konseling dan kesehatan.
- Lisensi pengembangan tidak punya lembaga terdaftar, jadi tidak bisa membuat lembaga di bawah Yayasan.
- Ikon umum berbeda bentuk dan tebal dari edutren-website; edutren-mobile tidak punya ikon aplikasi dan layar pembukanya masih bertuliskan nama lama.

## Fitur/Target
- [x] Dialog satu kolom "Kode unik lembaga": periksa, pratinjau, simpan. Pilihan data contoh tetap ada untuk lisensi pengembangan.
- [x] Nama, jenis, dan nomor induk diambil dari dashboard; kode tak terdaftar ditolak (`INSTITUTION_NOT_REGISTERED_ON_CONSOLE`).
- [x] Hanya Admin Yayasan di ruang kerja yayasan yang boleh menambah lembaga.
- [x] Aturan Admin Yayasan ditegakkan di server dan dicerminkan di antarmuka.
- [x] Ikon umum disamakan dengan edutren-website (44 ikon, garis 2px); nama berkas `static/brand/` sama.
- [x] Pasangan di edutren-website: registri kode unik, lembaga uji pada lisensi pengembangan (migrasi 0014).
- [x] Pasangan di edutren-mobile: ikon aplikasi, layar pembuka, logo, ikon modul.

## Solusi & Rencana
- Tanpa migrasi di repo ini. `name` dan `category` pada `POST /institutions` menjadi opsional; klien lama tetap jalan.
- API lisensi (edutren-website) dipasang lebih dulu, karena lembaga uji dikirim dari sana.
- Instalasi tanpa lisensi bertanda tangan tetap memakai formulir lengkap.
- Pembatalan: kembalikan commit; tidak ada data yang diubah.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
### Belum Dikerjakan
- Tampilan belum dilihat di peramban atau perangkat; yang dijalankan adalah gate di bawah.

## Gate
| Perintah | Hasil |
|---|---|
| `cargo test --workspace` (PostgreSQL 17) | 673 lulus, 0 gagal |
| `cargo clippy --workspace --all-targets -- -D warnings` (Rust 1.96 dan 1.100.1), `cargo fmt --check` | OK |
| `tools/analysis/*` sesuai CI | OK |
| `bun run check-types`, `bun run test`, `bun run build` | 0 galat; 216 lulus; OK |
| edutren-website: `cargo test`, `typecheck`, `build` | 58 lulus; OK; OK |
| edutren-mobile: `check-types`, `bun test`, `expo export` (Android, web) | OK; 16 lulus; OK |

## Riwayat Pengerjaan
- 2026-12-22T22:30:00+07:00 — dialog kode unik, aturan Admin Yayasan, ikon; bukti: tabel Gate.
