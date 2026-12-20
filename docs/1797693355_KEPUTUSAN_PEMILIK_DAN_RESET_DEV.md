# Keputusan Pemilik dan Reset Basis Data Dev

## Informasi Task
- ID: 1797693355
- Tugas: permintaan pemilik (empat keputusan setelah F0.05)
- Keputusan terkait: K-67
- Status: DONE
- Dibuat: 2026-12-19T22:15:55+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
Empat pertanyaan terbuka dari F0.04–F0.06 dijawab pemilik:
1. Lanjut penuh sampai 72 tugas selesai.
2. NFR-SEC-04 (berkas privat dengan tautan sementara) masuk lingkup F1.06.
3. Lembaga mandiri bergabung ke Yayasan dijadikan tugas.
4. Basis data dev `edutren_dev` dibersihkan.

## Fitur/Target
- [x] NFR-SEC-04 tercatat di F1.06 (lingkup dan kriteria uji).
- [x] Tugas F2.11 ditambahkan: lembaga mandiri bergabung ke Yayasan lewat impor arsip (kebalikan F2.03–F2.04).
- [x] `edutren_dev` dibersihkan dan dimigrasi ulang.

## Solusi & Rencana
1. `TASKS.md`: F1.06 diperluas dengan penyimpanan berkas privat dan tautan sementara 10 menit, dengan uji kedaluwarsa.
   F2.11 ditambahkan (L, P1, bergantung pada F2.04). Total tugas sekarang 73.
2. Dokumen terkait diselaraskan: NFR-SEC-04 di `non-functional-requirements.md`, pertanyaan bergabung di
   `business-process.md`, dan peta jalan di `roadmap.md`.
3. Reset: `infra/dev-db-reset.sh --ya`. Skrip ini menghentikan gateway, menghapus skema `public` dan seluruh
   `m_<modul>` di `edutren_dev`, menjalankan migrasi ulang, lalu menyalakan gateway lagi.

## Progress
### Sudah Dikerjakan
- Semua butir di atas.
- Verifikasi setelah reset: fixture `@example.test` = 0; skema `public` = 67 tabel; `_sqlx_migrations` = 120 baris;
  `GET /health/ready` = 200; unit `edutren.service` aktif; `GET /api/v1/setup` = `needs_setup: true`.

### Belum Dikerjakan
- Pembuatan admin pertama lewat `/setup` oleh pemilik. Basis data sekarang kosong dari akun uji.
- Desain konflik pada F2.11 (kode lembaga, nama unik, modul belum tersedia). Akan diputuskan saat F2.11 dikerjakan.

## Gate
| Perintah | Hasil |
|---|---|
| `infra/dev-db-reset.sh --ya` | exit 0; migrasi dan gateway berjalan |
| `python3 tools/analysis/check_plan.py` | OK; tugas 73; DONE 6 |
| Pemeriksaan tautan `docs/` | 0 tautan rusak |
