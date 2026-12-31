# Alur Kokurikuler, Ekstrakurikuler, SPMB, Tautan Akun, dan Dompet Yayasan

## Informasi Task
- ID: 1798675200
- Tugas: permintaan pemilik (2026-12-31): perbaiki jalur generik `/rows`, lalu enam perbaikan alur
- Keputusan terkait: K-106 s.d. K-110
- Status: DONE
- Dibuat: 2026-12-31T07:00:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Fitur/Target
- [x] `/rows`: rujukan ke data lembaga lain ditolak pada tambah dan ubah (K-106)
- [x] Kokurikuler: koordinator ditunjuk per rombel, dan hanya koordinator yang mengisi (K-107)
- [x] Ekstrakurikuler: data ekskul, lalu pembina, lalu pembina memilih peserta, lalu nilai (K-107)
- [x] SPMB: alamat formulir publik tampil di layar gelombang; tiap gelombang punya tahun ajaran (K-109)
- [x] "Presensi saya": akun terhubung ke data orang lewat NIK yang sama, atau dihubungkan admin di menu Pengguna (K-110)
- [x] Mandat auto-debit: pilihan pemberi mandat hanya wali pemilik dompet, atau pemiliknya sendiri
- [x] Dompet: satu per orang, dipakai di semua lembaga Yayasan, dengan rekap antarlembaga (K-108)

## Bug Serupa yang Ditemukan
- Membayar tagihan lewat kanal "Dompet siswa" di loket menandai lunas tanpa memotong saldo. Kanal itu kini ditolak (`PAY_FROM_WALLET`); pembayaran dari dompet lewat auto-debit yang memotong saldo.
- Auto-debit menerima tagihan orang lain. Kini ditolak (`BILL_OF_ANOTHER_PERSON`) dan pilihannya hanya tagihan pemilik dompet.
- Panel alamat pendaftaran tidak ikut berubah setelah gelombang ditambah atau dibuka. Kini dimuat ulang bersama daftarnya.

## Migrasi
- `20261230000158` s.d. `20261230000161`

## Gerbang dan Hasil
Lingkungan: PostgreSQL 16 lokal sementara (produksi 17).

| Pemeriksaan | Hasil |
|---|---|
| `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` | OK |
| Suite tenant penuh, superuser dan peran produksi | 79/79 berkas uji lulus di kedua mode |
| Setelah perbaikan terakhir (teks sisa tagihan): `one_foundation`, `billing`, `connected_flows` | lulus |
| `cargo test --workspace --exclude edutren-tenant-tests` | 585 lulus, 0 gagal |
| `bun run check-types` / `bun run test` / `bun run build` | 0 error / 494 lulus, 0 gagal / OK |
| Browser (Chromium, data contoh) | lihat di bawah |

Dijalankan di browser sampai tersimpan: tunjuk koordinator rombel lalu guru mengisi kokurikuler; tambah ekskul dengan pembina, pilih peserta, isi nilai; tambah dan buka gelombang lalu halaman publiknya; buka dompet, isi saldo, beri mandat. Dilihat saja: presensi saya (terhubung dan belum), dialog hubungkan akun, loket, rekap. Auto-debit di browser hanya sampai penolakan saldo kurang; jalur suksesnya diuji `one_foundation`.

## Batasan
- Formulir pendaftar publik dilihat di browser, tetapi tidak dikirim sampai selesai di sana.
- Rekap antarlembaga menunjukkan selisih; penyetoran uangnya dilakukan di luar sistem.
- Akun yang NIK-nya berbeda dengan data pegawai atau siswa perlu dihubungkan admin.
- Ekspor CSV dan ringkasan di ruang Yayasan belum memuat data lembaga.
