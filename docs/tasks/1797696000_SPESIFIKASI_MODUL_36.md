# F0.10 — Tulis ulang spesifikasi 36 modul

- **Tugas:** F0.10
- **Status:** SEBAGIAN
- **Fase:** F0
- **Tanggal:** 2026-12-19 (sesi lanjutan)

## Gerbang yang dijalankan

- `python3 tools/analysis/module_facts.py` → modul 36, rute 415, tabel 211.
- `python3 tools/analysis/gen_module_specs.py` → diperbarui `employees.md` (Lampiran A) dan `README.md` (indeks).
- `python3 tools/analysis/gen_module_specs.py --check` → `spesifikasi: 36/36 modul; 0 masalah` — **OK**.
  Sebelum regenerasi: 2 masalah (Lampiran A `employees` dan indeks README tertinggal).

## Yang belum terpenuhi

- Kriteria "setiap spesifikasi menyebut endpoint, tabel, dan layar yang benar-benar ada" hanya diverifikasi
  oleh `--check` (endpoint `METHOD /path` dan tabel). Bagian kurasi 1–14 per modul belum diaudit satu per satu
  terhadap kode (layar dan aturan).
- Celah tertaut ke tugas F4: belum diperiksa per modul.
- `docs/modules/*.md` belum disetujui isinya per modul; banyak berkas masih berisi bagian dari rencana lama.

## Log

- Sesi lanjutan: gerbang `--check` dijalankan dan lulus setelah regenerasi Lampiran A dan indeks.

## Pembaruan: grup F4.03 (pembelajaran dan asesmen)

- Reverse check: cbt 0; attendance 0 (setelah rute `PATCH /attendance/{id}` dan `GET /attendance/export` diberi label "target, belum ada di kode"); elearning 2 false positive (rute ada di `submissions::router()`, dinest terpisah dari generator fakta).
- Koreksi elearning: A-07 kini `POST /elearning/assignments/{id}/submit` (API Ada); A-08 kini `PATCH /elearning/submissions/{id}/grade` (API Ada).
- Belum: audit bagian kurasi 1–14 untuk cbt, attendance, elearning terhadap kode dan layar web; 30 modul lain.

## Pembaruan: grup F4.04 (kesiswaan dan layanan siswa), sebagian

- Reverse check: boarding 1 false positive (`/rows` generik, didefinisikan di core); counseling 0 setelah `PATCH cases/{id}` dan `notes` diberi label "belum ada di kode"; id_cards 0 setelah `PATCH templates/{id}` diberi label; students 3 (`/auth/*` core dan `ppdb-waves` di router terpisah, celah generator).
- Koreksi boarding: FM-07 dan A-09 tidak lagi menyebut `POST /boarding/prayer` (tidak ada); penulisan lewat `POST /api/v1/rows/boarding/pst_prayer_attendance`.
- Belum: audit kurasi 1–14 untuk students, counseling, boarding, id_cards.
