# Alur Kerja Bertahap di Dalam Aplikasi

## Informasi Task
- ID: 1798385960
- Tugas: permintaan pemilik (2026-12-27): keterangan alur penyiapan semester, cetak rapor, dan semua fungsi yang berjenjang
- Status: DONE
- Dibuat: 2026-12-27T22:39:20+07:00
- Agent/Pengembang: Claude (AI agent)

## Fitur/Target
- [x] Panel **Alur** di bawah judul layar: tertutup saat dibuka pertama, berisi langkah berurutan, tanda **Layar ini**, dan tautan ke layar langkah lain
- [x] Bagian **Alur kerja** di beranda modul
- [x] Isi alur mengikuti jenis lembaga, modul aktif, peran, dan data yang diatur Yayasan
- [x] Uji otomatis: layar yang dirujuk ada, nama tombol sama dengan antarmuka

## Catatan
- Isi alur ada di `frontend/apps/web/src/lib/app/workflows.ts`. Bila aturan atau nama tombol berubah, ubah juga teksnya.
- Portal siswa dan wali tidak menampilkan panel karena langkahnya dikerjakan petugas.
- Studio Surat dan pengelola situs tidak memakai kepala halaman umum, jadi alurnya dibaca di beranda modul.
- Batas 21 SKS untuk IPS di bawah 3,00 hanya petunjuk di formulir KRS; server belum memeriksanya.
