# Dokumen Bisnis dan Produk

## Informasi Task
- ID: 1797691596
- Tugas: F0.04
- Keputusan terkait: K-67
- Status: DONE
- Dibuat: 2026-12-19T21:46:36+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
Dokumen bisnis dan produk masih memuat model lama dan tidak selaras dengan K-67 maupun kode:
- `business-rules.md`: BR-ORG-02 dan BR-ORG-04 mengatur mode `AFFILIATED` yang sudah dihapus. BR-HR-02 menyebut
  `AFFILIATED`. Lima kode BR yang dirujuk kode (`BR-ATT-01`, `BR-EMP-01`, `BR-IDN-03`, `BR-REC-01`, `BR-STU-01`)
  tidak terdefinisi.
- `brd.md`, `business-process.md`: mode `AFFILIATED` dan alur "persetujuan dua arah" penggabungan lembaga.
- `roadmap.md`: peta jalan 4 fase lama, bukan F0–F7 dan 72 tugas.
- `user-stories.md`: tidak ada cerita yang menunjuk modul atau endpoint. US-104 memakai mode `AFFILIATED`.
- `user-personas.md`: "berlangganan" untuk white-label, padahal K-67 menyebut white-label berbayar tanpa langganan.

## Fitur/Target
- [x] Setiap kode BR yang dirujuk kode terdefinisi di `business-rules.md`. Pemeriksaan: `grep -rhoE 'BR-[A-Z]+-[0-9]{2}' backend frontend tools` dibandingkan dengan `business-rules.md`, selisihnya kosong.
- [x] Setiap user story menunjuk modul dan endpoint yang ada. Path diverifikasi terhadap `backend/crates/edutren-core/src/module_openapi_paths.json` atau rute di kode (`auth/login`, `mobile/bootstrap`, `institutions`, `students/ppdb-*`).
- [x] Peta jalan = fase F0–F7.

## Solusi & Rencana
1. `business-rules.md`: BR-ORG-02 ditulis ulang sebagai dua mode (`MANAGED` dan `STANDALONE`). BR-ORG-04 dihapus dengan catatan; kode tidak merujuknya. BR-HR-02 tanpa `AFFILIATED`. Lima BR yang hilang ditambahkan dengan pesan galat dari kode.
2. `brd.md`, `business-process.md`: referensi `AFFILIATED` dihapus. Penggabungan lembaga mandiri ke Yayasan di instalasi lain ditandai sebagai pertanyaan pemilik, karena tidak ada tugas F0–F7 yang mendukungnya.
3. `roadmap.md`: ditulis ulang dengan F0–F7, kriteria keluar dari `00-MASTER-PLAN.md`, dan ID tugas dari `TASKS.md`.
4. `user-stories.md`: setiap US diberi baris `**Modul:**` dengan path endpoint yang diverifikasi. US-104 diganti judulnya.
5. `user-personas.md`: "berlangganan" menjadi "membeli (white-label, berbayar)".

## Progress
### Sudah Dikerjakan
- Semua butir solusi 1–5.
- Pemeriksaan tautan `docs/` (skrip scratchpad): 0 tautan rusak.

### Belum Dikerjakan
- Penulisan ulang penuh dari kode untuk `brd.md`, `prd.md`, dan `user-personas.md` di luar koreksi di atas. Kriteria F0.04 tercapai, tetapi perubahan di tiga dokumen itu bersifat koreksi terarah, bukan penurunan ulang dari kode.
- Pertanyaan pemilik: apakah Lembaga Mandiri boleh bergabung ke Yayasan di instalasi lain. Tidak ada tugas yang mendukungnya.

## Gate
| Perintah | Hasil |
|---|---|
| Selisih BR kode vs `business-rules.md` (`comm -23`) | kosong |
| `python3` pemeriksa tautan `docs/` | 0 tautan rusak |
| `python3 tools/analysis/check_plan.py` | OK |
