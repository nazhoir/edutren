# Merek aplikasi dari dashboard

## Tujuan
Lembaga mengatur nama, logo, dan warna aplikasinya di dashboard Edutren. Instalasi menerima hasilnya lewat lisensi, sehingga layanan berbayar tidak bisa dinyalakan dari server pelanggan (K-74).

## Target
- [x] Lisensi membawa `entity.brand` (`edutren-website`); instalasi menyimpannya, mengunduh gambar, dan mencocokkan SHA-256 (`branding.rs`, migrasi `20261222000128`).
- [x] Lembaga MANAGED tanpa merek memakai merek Yayasan; hanya merek `store_app` yang mengunci aplikasi (BR-MOD-05).
- [x] Halaman masuk dan halaman publik web memakai logo dan nama lembaga. Host tanpa domain khusus memakai merek organisasi satu-satunya di instalasi.
- [x] `/site.webmanifest` dan `/apple-touch-icon.png` mengikuti lembaga hanya bila PWA sudah dipesan.
- [x] Pengaturan, tab **Merek aplikasi**: lihat saja, tombol **Ambil merek terbaru**, tautan ke dashboard. `PUT /settings/mobile-branding` dihapus.
- [x] `edutren-mobile`: nama, logo, dan warna lembaga setelah masuk; warna teks dihitung agar terbaca.
- [x] Admin Yayasan mengisi data dasar akademik di ruang kerja yayasan (K-73 butir 1).

## Cacat lama yang ikut diperbaiki
- `GET /dashboard` selalu 500 bila modul dompet aktif, atau bila ada tagihan belum lunas: `SUM` atas `bigint` bertipe `numeric`. Terlihat saat uji di peramban.

## Belum Dikerjakan
- Harga PWA belum ditetapkan pemilik. Tarif 0 berarti belum dijual.
- Tampilan di perangkat Android/iOS dan pemasangan PWA di ponsel belum dicoba.
- Uji sambungan memakai console tiruan; API dashboard dan instalasi diuji terpisah dengan kontrak yang sama.

## Gate
| Perintah | Hasil |
|---|---|
| `cargo test --workspace` (PostgreSQL 17) | 689 lulus, 0 gagal |
| `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` | OK |
| `tools/analysis/*` sesuai CI | OK |
| `bun run check-types`, `bun test src`, `bun run build` | 0 galat; 297 lulus; OK |
| Peramban (server uji, console tiruan): masuk, verifikasi, pengaturan merek, lebar 375px | OK |
| Server uji: Admin Yayasan menambah mapel di ruang kerja yayasan (200), rombel ditolak (403) | OK |

## Riwayat Pengerjaan
- 2026-12-23T00:23:05+07:00 — merek lewat lisensi dan izin data dasar akademik; bukti: tabel Gate.
