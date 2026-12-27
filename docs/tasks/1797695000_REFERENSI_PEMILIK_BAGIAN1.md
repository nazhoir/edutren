# F0.09 — Tulis ulang rujukan kebutuhan pemilik (`docs/00 REFERENCE`)

- **Tugas:** F0.09
- **Status:** SEBAGIAN
- **Fase:** F0
- **Tanggal:** 2026-12-19 (sesi lanjutan)

## Lingkup

Enam berkas `docs/00 REFERENCE/`:

| Berkas | Status | Catatan |
|---|---|---|
| `01-Alur Tambah GTK.md` | Ditulis ulang | Mode Afiliasi dihapus; identifier dan rute diverifikasi; celah ditautkan ke F4.06, F4.08, F4.10, F4.12, F5.03, F1.06 |
| `02. Alur Tambah Siswa.md` | Ditulis ulang | Kondisi kode dari `ppdb_waves`, `ppdb_applications`, `mod_students`, `core_guardianships`, `stu_transfers`; celah ditautkan ke F4.03, F4.04, F4.05, F4.07, F4.09, F4.11, F4.12, F2.05, F5.03, F1.06 |
| `03-Kurikulum-Penilaian-BK-Rapor.md` | Ditulis ulang | Kondisi kode per bagian; celah ke F4.02–F4.08, F5.03; beberapa celah ditandai keputusan pemilik (CBT LAN, absensi wajah, AI) |
| `04-Perguruan-Tinggi-SIAKAD-SPMI-Repository.md` | Ditulis ulang | Termasuk `mod-journal` (portal jurnal) yang sebelumnya terlewat; celah ke F4.08–F4.09; Local Bridge, SISTER, dan DOI Crossref ditandai keputusan pemilik |
| `05-Katalog-30-Modul-dan-Rekayasa-Performa.md` | Ditulis ulang | Katalog 40 entri manifest (36 modul bisnis); nama crate lama dikoreksi; Redis/MinIO tidak ada di kode (profil `scale` ditandai keputusan) |
| `06-Wallet-Cashless-dan-ID-Card-Studio.md` | Ditulis ulang | Klaim template sidik jari AES-256-GCM / `wal_biometric_templates` tidak ada di kode (kode menyimpan hash); dikoreksi |

## Gate yang dijalankan

- Pemeriksaan kode untuk `02`: `grep` pada `backend/crates/modules/mod-students/src/` untuk nama tabel, kolom, dan rute
  (hasil: `ppdb_waves`, `ppdb_applications`, `mod_students`, `stu_transfers`, `/ppdb-waves`, `/ppdb-applications`,
  `/transfers` ada; `edu_guardian_links`, `edu_student_enrollments` tidak ada).
- Tautan lokal di `docs/` belum diperiksa ulang setelah penulisan `02` (dijadwalkan bersama 03–06).

## Kriteria selesai (F0.09)

- Enam berkas ditulis ulang — **6 dari 6** (terpenuhi).
- Setiap celah tertaut ke tugas F — **terpenuhi** sejak enam tugas baru (F1.11, F3.11, F4.13, F4.14, F4.15, F6.08) dibuat.

## Log

- Sesi lanjutan: 01–02 selesai; 03–06 ditulis ulang setelah verifikasi kode.
- Koreksi yang ditemukan saat verifikasi: `mod-journal` ada (sebelumnya dianggap tidak ada); klaim AES/ISO 19794 dan
  `wal_biometric_templates` tidak ada; Redis dan MinIO tidak ada; `edu_attendance_records`, `pos_orders` tidak ada.

## Keputusan pemilik: sudah menjadi tugas (2026-12-20)

Pemilik memilih "tambahkan sebagai tugas baru". Enam celah kini tertaut:

- Profil `scale` (Redis, S3/MinIO) → F6.08.
- Local Bridge untuk Neo Feeder → F4.13.
- Ekspor SISTER dan DOI Crossref → F4.14.
- Absensi wajah AI, CBT LAN luring, AI penyusun perangkat ajar → F4.15 (kajian dan keputusan).
- Template sidik jari terenkripsi vs hash → F1.11.
- Nama crate lama (LPPM, blog) → F3.11.

Daftar lama di bawah ini dipertahankan sebagai riwayat.

## Keputusan pemilik yang belum punya tugas (riwayat)

- Profil `scale` (Redis, S3/MinIO) — `05` §3.
- Local Bridge untuk Neo Feeder di jaringan kampus — `04` §3.2.
- Ekspor SISTER dan DOI Crossref — `04` §4.2, §6.
- Absensi wajah AI, CBT LAN luring, AI penyusun perangkat ajar — `03` §5.2, §5.4; `04` §2.2.
- Template sidik jari terenkripsi vs hash — `06` §2.2.
- Pemetaan nama crate lama (LPPM, blog) — `05` §2.
