# Peta produk: menu 63 item dipetakan ke 36 modul

- **Status**: SELESAI untuk lingkup dokumen. Setelah verifikasi ke kode: 7 Fitur, 7 Sebagian, 10 Belum ada (lihat bagian Verifikasi).
- **Waktu**: 2026-12-20T18:46:19+07:00
- **Pelaksana**: Claude (AI agent)
- **Tugas F**: tidak ada (di luar `TASKS.md`; pekerjaan dokumen untuk menata menu).
- **Dependensi**: K-67 (satu instalasi, semua modul gratis), K-39 (federasi dihapus).

## Yang dibuat
- `docs/modules/README.md`, bagian "Peta Produk (Rencana Menu)" di bawah penanda `INDEX:END`. Berisi delapan
  kelompok menu (Pendidikan 19, Keuangan 9, SDM 3, Tata kelola 5, Pembelajaran digital 5, Operasional 9,
  Pendidikan tinggi 9, Integrasi 4) dengan kolom modul di kode dan status.
- Status yang dipakai: Modul, Fitur, Sebagian, Belum ada, Dihapus.

## Cara pemetaan
- Pencarian kata kunci awal di `docs/modules` dan `backend/crates/modules`, lalu verifikasi ke kode untuk 15 item
  yang sebelumnya "Perlu verifikasi" (lihat bagian Verifikasi).
- Federasi ditandai Dihapus (K-39).

## Hasil pemeriksaan
| Perintah | Hasil |
|---|---|
| `python3 tools/analysis/gen_module_specs.py --check` | OK, 36/36 modul, 0 masalah |
| `python3 tools/analysis/check_plan.py` | exit 0 |

## Verifikasi 15 item (kode)
| Item | Hasil | Bukti di kode |
|---|---|---|
| Tahfidz & Hafalan | Fitur (`boarding`) | `mod-boarding/src/lib.rs`: setoran hafalan, rekap hafalan |
| Perizinan & Kunjungan | Fitur (`boarding`) | izin pulang dan sambang (`/visits`) |
| Kesehatan Santri | Fitur (`boarding`) | `/health-visits`, `HealthRow` |
| Poin Pelanggaran & Pengasuhan | Fitur (`student_affairs`) | `/discipline-points` |
| Alumni & Tracer Study | Sebagian | tabel `pt_tracer_studies` di `academic`; data alumni belum dipastikan |
| Pembayaran Online | Sebagian | port `PaymentGateway` dan adapter sandbox; provider nyata (Midtrans/Xendit/DOKU) belum ada |
| Bank Soal & Konten Belajar | Sebagian | bank soal `/banks` di `cbt`; konten belajar belum dipastikan |
| Koperasi & Unit Usaha | Sebagian | outlet koperasi di `pos`; unit usaha belum ada |
| Perkuliahan & KRS | Fitur (`academic`) | `/krs` untuk mahasiswa |
| Tugas Akhir & Wisuda | Fitur (`academic`) | `create_thesis`, `graduation-ceremonies` |
| Kurikulum OBE | Sebagian | `/curricula` di `academic`; CPL/OBE tidak ditemukan |
| BKD Dosen | Fitur (`quality_assurance`) | `/bkd` |
| Konektor Dapodik & EMIS | Sebagian | EMIS Pendis di `mod-pddikti`; Dapodik tidak ditemukan |
| Notifikasi WhatsApp | Belum ada | hanya nilai enum `WHATSAPP` di `mod-counseling`; tidak ada gateway |
| API & Webhook | Sebagian | manifest platform `webhooks` ada; implementasi rute belum ditemukan |

## Sisa
1. Tujuh item "Sebagian" dan sepuluh item "Belum ada" (termasuk ZISWAF, Anjungan Mandiri, Antar Jemput, Buku Tamu,
   Penginapan Tamu, Toko Online Wali, Asisten AI, Kartu Non-Tunai, Cicilan & Tunggakan, dan Notifikasi WhatsApp)
   belum punya tugas F. Menunggu keputusan pemilik.
2. Perubahan katalog modul di kode (`module_catalog::builtin`) belum dilakukan; di luar lingkup dokumen ini.
