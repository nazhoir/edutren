# Referensi Domain Perguruan Tinggi: SIAKAD, Konektor Neo Feeder, Repository/Jurnal, SPMI/SPME, KKN, & LPPM

Dokumen ini menjadi cetak biru fungsional bagi rumpun **Perguruan Tinggi & Ma'had Aly** (Universitas, Institut, Sekolah Tinggi, Politeknik, Akademi, dan Ma'had Aly) di Edutren, yang seluruh fiturnya dikemas sebagai modul pasang-lepas bergaya Odoo sehingga hanya aktif pada lembaga pendidikan tinggi.

---

## 1. Struktur Organisasi Kampus Multi-Level

Setiap lembaga pada rumpun `HIGHER_ED` mendukung hierarki akademik dan non-akademik yang dapat dikonfigurasi bebas:

```mermaid
flowchart TD
    PT["Perguruan Tinggi / Universitas / STAI / Ma'had Aly"] --> Fak["Multi-Fakultas / Pascasarjana\n(Opsional untuk Sekolah Tinggi)"]
    PT --> Unit["Unit Lembaga Kampus\n(LPM/BPM Mutu, LPPM, BAAK, BAUK, UPT Perpus/Lab)"]
    Fak --> Jur["Multi-Jurusan / Departemen\n(Opsional)"]
    Jur --> Prodi["Multi-Program Studi / Takhasus\n(D3, D4, S1, Profesi, S2, S3, M1/M2 Ma'had Aly)"]
    Prodi --> Kons["Konsentrasi / Peminatan"]
```

- Setiap **Program Studi** memiliki Kode Prodi PDDIKTI/Kemenag, jenjang, status akreditasi aktif, Ketua Prodi, aturan beban SKS per IPS, serta kurikulum OBE/KKNI sendiri.
- Hak akses RBAC mendukung pembatasan ruang lingkup struktural (*Scoped Access*), misalnya Dekan hanya melihat seluruh Prodi di bawah Fakultasnya, dan Kaprodi hanya mengelola Prodi pimpinannya.

---

## 2. SIAKAD Lengkap, Bimbingan TA, & KKN/MBKM (`siakad`)

### 2.1 Siklus Perkuliahan Inti
1. **Kurikulum OBE / KKNI:** Pemetaan **CPL -> CPMK -> Sub-CPMK -> RPS**, mata kuliah wajib/pilihan, prasyarat, serta konversi SKS **MBKM** (Magang Berdampak, Pertukaran Pelajar, Riset) dan **RPL** (Rekognisi Pembelajaran Lampau).
2. **Perwalian & KRS Online:** Validasi status pembayaran UKT/SPP di `Invoicing` (dengan opsi dispensasi), validasi jatah maksimal SKS berdasarkan IPS semester lalu, deteksi bentrok jadwal kelas, dan persetujuan **Dosen Pembimbing Akademik (PA)**.
3. **Perkuliahan & BAP:** Jurnal pertemuan dosen (**Berita Acara Perkuliahan / BAP**), presensi mahasiswa (termasuk Absensi Wajah AI / QR / GPS), sinkronisasi tugas & ujian dari `LMS` / `CBT`, penilaian bobot CPL, hingga cetak **KHS (IPS/IPK)**.
4. **Yudisium, Wisuda, Ijazah (PISN), & SKPI:** Validasi syarat kelulusan (total SKS lulus, bebas pustaka `e-Perpus`, bebas tunggakan `Invoicing`, unggah naskah ke `Repository`), pengelolaan **PISN** (*Penomoran Ijazah dan Sertifikat Nasional*), cetak transkrip, serta **SKPI** (*Surat Keterangan Pendamping Ijazah*) yang otomatis menarik prestasi & organisasi dari modul `Kesiswaan`.

### 2.2 Bimbingan Tugas Akhir (Skripsi / Tesis / Disertasi / Risalah)
- Pengajuan judul/topik -> penunjukan Pembimbing 1 & 2 -> Seminar Proposal (Sempro) -> kartu bimbingan digital (catatan revisi per bab) -> pencatatan cek kemiripan (*similarity/plagiarism check*) -> penjadwalan Sidang/Munaqasyah & input nilai Dewan Penguji -> unggah naskah final tervalidasi yang **otomatis masuk ke `Repository` kampus** pasca yudisium.

### 2.3 KKN (Kuliah Kerja Nyata) & Pengabdian Mahasiswa
- Manajemen gelombang & tema KKN, pembagian kelompok lintas Prodi & penetapan lokasi desa/posko, penunjukan **Dosen Pembimbing Lapangan (DPL)**.
- **Pelaporan Kegiatan & Logbook Harian KKN:** Mahasiswa mengisi laporan kegiatan harian (foto dokumentasi, koordinat GPS posko, realisasi program kerja, kehadiran) melalui Web/Mobile; DPL dan tokoh mitra desa memantau & memberi nilai akhir KKN.

---

## 3. Konektor Neo Feeder PDDIKTI & EMIS Pendis (`pddikti_connector`)

```mermaid
flowchart LR
    SIAKAD["Edutren SIAKAD\n(Mahasiswa, Kurikulum, Kelas, KRS, Nilai, AKM, Lulusan, Dosen)"] --> Pre["1. Pre-Flight Validator\n(Cek NIK, NIDN, Prodi, SKS, Kelengkapan Wajib PDDIKTI)"]
    Pre -- "Valid" --> Mode{"Jalur Sinkronisasi"}
    Mode -- "API WebService Langsung\n(atau via Local Bridge LAN/VPN)" --> NF["Neo Feeder PDDIKTI / EMIS Pendis\n(Pull & Push Dua Arah + Log Per Baris)"]
    Mode -- "Fallback File" --> XLS["2. Ekspor / Impor Excel & CSV\n(Templat Resmi Siap Unggah)"]
```

- **Sinkronisasi Dua Arah (*Pull & Push*):** Menarik tabel referensi nasional (Wilayah, Agama, PT Asal, Prodi) dan menyinkronkan Mahasiswa Baru, Kurikulum, Kelas Kuliah, Pengajar, KRS, Nilai Perkuliahan, Aktivitas Kuliah Mahasiswa (AKM), Kelulusan/Drop Out, hingga Penugasan Dosen.
- **Pre-Flight Validator:** Sebelum antrean pekerja mengirim data ke API JSON Neo Feeder, sistem memvalidasi aturan ketat PDDIKTI terlebih dahulu dan menyajikan daftar baris bermasalah yang mudah diperbaiki operator PDDikti kampus.
- **Dukungan *Local Bridge Agent* & Fallback File:** Jika server Neo Feeder kampus hanya berjalan di jaringan lokal/VPN kampus, disediakan agen jembatan ringan (*Local Bridge*) untuk komunikasi terenkripsi dengan Edutren Cloud, ditambah opsi **Ekspor/Impor Excel/CSV** sebagai jalur cadangan penuh.

---

## 4. Website Repository & Portal Jurnal Ilmiah (`repository_journal`)

1. **Institutional Repository (OAI-PMH & Dublin Core):**
   - Menyimpan naskah digital Skripsi, Tesis, Disertasi, Risalah Ma'had Aly, Laporan KKN, serta Laporan Penelitian/PkM dosen.
   - Mendukung pengaturan akses dokumen per bagian (misal Bab 1 & Abstrak publik, Bab 2-5 hanya sivitas akademika / embargo penerbitan).
   - Menyediakan endpoint **OAI-PMH 2.0** dan metadata **Dublin Core** serta *Highwire Press Meta Tags* agar otomatis terindeks oleh **GARUDA, Google Scholar, BASE, dan Indonesia OneSearch**.
2. **Portal Jurnal Ilmiah (Native OJS-Style + Konektor OJS Eksternal):**
   - Mendukung pengelolaan multi-jurnal dalam satu kampus: pengajuan naskah (*Submission*), penugasan Editor & Reviewer (*Double-Blind Peer Review*), siklus revisi penulis, *Copyediting/Layout*, penerbitan *Volume/Issue*, serta pembangkitan XML deposit **DOI Crossref** & OAI-PMH.
   - Bagi kampus yang sudah mengoperasikan **OJS (Open Journal Systems)** eksternal, tersedia konektor sinkronisasi metadata publikasi dosen/mahasiswa dari OJS ke profil LPPM dan tabel akreditasi LKPS.

---

## 5. Modul Penjaminan Mutu Digital: SPMI & SPME (`quality_assurance`)

### 5.1 SPMI (Sistem Penjaminan Mutu Internal - Siklus PPEPP)
- **P (Penetapan):** Repositori versi dokumen Kebijakan SPMI, Manual Mutu, Standar Mutu (SN-Dikti + Standar Lampauan Kampus), dan Formulir Mutu bertanda tangan `Sign`.
- **P (Pelaksanaan):** Pelacakan ketercapaian indikator standar oleh setiap Fakultas, Prodi, dan Unit.
- **E (Evaluasi - AMI / Audit Mutu Internal):** Penjadwalan siklus AMI, penugasan Auditor Internal lintas unit, pengisian instrumen *checklist* audit, pencatatan temuan **KTS** (*Ketidaksesuaian*) dan **OB** (*Observasi*) beserta analisis akar masalah (*Root Cause Analysis*).
- **P (Pengendalian - PTK):** Penerbitan **Permintaan Tindakan Koreksi (PTK)** kepada auditee, pengunggahan bukti perbaikan, dan verifikasi penutupan temuan oleh auditor.
- **P (Peningkatan - RTM):** Pengelolaan agenda, notulen, dan keputusan **Rapat Tinjauan Manajemen (RTM)** untuk menaikkan standar mutu periode berikutnya.

### 5.2 SPME (Sistem Penjaminan Mutu Eksternal / Akreditasi BAN-PT & LAM)
- Mendukung templat instrumen **LED (Laporan Evaluasi Diri)** dan **LKPS (Laporan Kinerja Program Studi / Institusi)** untuk BAN-PT maupun berbagai LAM (LAMDIK, LAMEMBA, LAM-INFOKOM, LAM-PTKes, dll.).
- **Auto-Populasi Data LKPS Real-Time:** Menarik angka statistik langsung dari database terpadu Edutren tanpa rekap manual ulang:
  - Dari `SIAKAD`: jumlah pendaftar/mahasiswa baru, mahasiswa aktif, IPK lulusan, ketepatan masa studi, rasio dosen-mahasiswa.
  - Dari `Employees`: kualifikasi pendidikan (S2/S3), NIDN/NIDK/NUPTK, jabatan fungsional (Asisten Ahli s/d Guru Besar), sertifikasi dosen.
  - Dari `Repository` & `LPPM`: jumlah publikasi ilmiah, penelitian, PkM, dan HKI/Paten.
  - Dari `Accounting`: rasio dana operasional pendidikan, dana penelitian, dan dana PkM per dosen/mahasiswa per tahun.
- Dilengkapi **Simulasi Kalkulator Skor Akreditasi** dan **Gudang Bukti Fisik Digital** (tautan langsung ke dokumen `Sign`, SK, dan LPJ kegiatan).

---

## 6. LPPM, Rekap BKD/SISTER, & Pelaporan Kegiatan Kampus (`lppm_activities`)

1. **LPPM (Penelitian & Pengabdian Masyarakat Dosen):** Siklus pengajuan proposal hibah internal/eksternal, penilaian *reviewer*, kontrak penelitian (`Sign`), pencairan termin dana (`Accounting`), monitoring laporan kemajuan & laporan akhir, serta pencatatan luaran (Jurnal, Buku, HKI/Paten).
2. **Rekap Tridharma & BKD (Beban Kerja Dosen):** Mengagregasi otomatis beban SKS pengajaran (`SIAKAD`), bimbingan PA/TA/KKN, penelitian & PkM (`LPPM`), serta penunjang struktural (`Employees`) menjadi draf laporan **BKD** siap sinkronisasi/impor ke **SISTER**.
3. **Pelaporan Kegiatan Unit, Prodi, & Ormawa (BEM/UKM):** Alur terintegrasi dari pengajuan Proposal Kegiatan -> Persetujuan `Approvals` -> Realisasi Anggaran `Accounting` -> unggah **LPJ & Dokumentasi Foto Kegiatan** yang otomatis dapat ditautkan sebagai bukti fisik pelaksanaan standar di modul **SPMI/SPME**.
