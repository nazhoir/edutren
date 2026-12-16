# Revisi UI demo: multi-lembaga, nomor induk, dan kelengkapan fitur A–Z

## Informasi Task
- ID: 1796977994
- WP: — (permintaan pemilik; lanjutan task 1796941466 UI demo lengkap)
- Tugas terkait: T-110, T-111, T-112, T-113, T-260, T-261 (UI rujukan)
- Status: DONE
- Dibuat: 2026-12-11T15:33:14+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
Tinjauan pemilik atas `/demo` (2026-12-11) menemukan 15 kekurangan:
1. Tidak ada switch antar lembaga untuk pegawai/GTK yang bertugas di banyak lembaga.
2. Pengguna belum punya nomor induk yayasan.
3. Pengguna di lembaga belum punya nomor induk lembaga.
4. Belum ada fitur naik kelas.
5. Belum ada fitur pindah lembaga (mis. setelah lulus).
6. Belum ada fitur toko; kasir masih tercatat di bawah bendahara/keuangan.
7. Fitur dan UI modul BK belum lengkap.
8. Fungsi peran Staf belum jelas.
9. Modul pesantren belum lengkap.
10. Modul kursus belum lengkap.
11. Modul perguruan tinggi belum lengkap.
12. Belum ada pengaturan tahun ajaran, semester aktif, mata pelajaran, penugasan, jabatan, dll.
13. Belum ada ajuan/editor surat.
14. Input nilai belum mengikuti regulasi yang berlaku.
15. Banyak UI belum responsif (melebihi lebar layar).

Akar masalah poin 1, 5, 9–11: data contoh hanya dibangkitkan untuk SMA (unit lain hanya baris
`core_units` tanpa isi) dan semua baris memakai `scope_id = unit-sma`; UI tidak punya konteks lembaga aktif.

## Solusi & Rencana
- **Konteks lembaga aktif** per area (`demo.unitId`, `guruUnitId`, `studentUnitId`, `waliUnitId`): switch
  di topbar admin/guru dan portal siswa, pilihan anak+lembaga di portal wali; daftar generik disaring
  `scope_id` (tabel anak lewat FK induk); menu modul/layar, label, dan kolom menyesuaikan jenis lembaga.
- **Data per lembaga**: SMA, SMP, Pondok Pesantren, STAI, LKP — generator terpisah (`data/seed/`).
- **Nomor induk**: NIY di `core_persons.foundation_number`, nomor induk lembaga di
  `core_context_memberships.member_number`, format di `core_number_formats`.
- Pengaturan akademik, penilaian sesuai regulasi, kenaikan & kelulusan, mutasi & pindah lembaga, toko
  terpisah dari keuangan, BK lengkap, persuratan, peran staf berikut tugas, dan perbaikan responsif.

## Progress
### Sudah Dikerjakan
| # | Poin | Wujud di `/demo` |
|---|---|---|
| 1 | Switch lembaga GTK | `shell/UnitSwitcher.svelte` di topbar admin & ruang guru (opsi dari `core_context_memberships`); Ahmad Fauzi satu akun bertugas di 5 lembaga; Admin Yayasan punya tampilan "Semua lembaga"; `?lembaga=` untuk tautan langsung; layar yang tidak berlaku menampilkan penjelasan + tombol pindah (`pages/UnitGate.svelte`). Menu, beranda, istilah, dan data mengikuti lembaga aktif. |
| 2 | Nomor induk yayasan | NIY `YPAH-{TAHUN}-{SEQ:5}` untuk semua orang (pegawai, siswa, wali); tampil di profil, kartu, daftar pengguna; tetap saat pindah lembaga. |
| 3 | Nomor induk lembaga | Nomor per penugasan (NIS/NIM/nomor santri/nomor peserta/nomor pegawai); halaman `/demo/admin/penomoran` (format bertoken, pratinjau, terbitkan massal yang kosong). |
| 4 | Naik kelas | `academic/kenaikan` (wizard: kriteria, usulan wali kelas, rapat dewan guru, persetujuan kepala, terapkan ke rombel tahun berikutnya; kelulusan); usulan wali kelas di `/demo/guru/kenaikan`; pondok: kenaikan marhalah. |
| 5 | Pindah lembaga | `students/pindah-lembaga` (internal yayasan dengan nomor induk baru & NIY tetap, keluar, masuk; mis. lulus SMP → SMA, lulus SMA → STAI); mutasi pegawai di `employees/mutasi` + `lintas-lembaga`. |
| 6 | Toko terpisah | Modul `pos`: outlet, produk, kategori, stok & opname, pembelian, pemasok, shift kasir + setoran, laporan; peran Kasir Toko (`STORE_SELL` saja) dan Pengelola Toko; setoran diverifikasi Bendahara. Outlet SMA, SMP, Pondok, STAI; LKP menampilkan keadaan "belum ada toko". |
| 7 | BK lengkap | Beranda BK, permintaan konseling siswa, kasus, sesi (jenis/bidang), akses data sensitif, rujukan/alih tangan, kontrak perilaku, kunjungan rumah, panggilan orang tua, program tahunan, layanan klasikal, asesmen (AUM/DCM/sosiometri/minat), catatan anekdot, laporan; portal siswa & wali. |
| 8 | Fungsi staf jelas | 16 peran admin dengan deskripsi, tugas, batasan, dan daftar modul (`core/permissions.ts`); halaman Peran; beranda admin per peran (kartu "Peran Anda" + antrean kerja: ajuan surat, surat masuk, disposisi, mutasi, pendaftar, setoran kasir, stok minimum, izin santri, sambang, buku terlambat, tiket sarpras, dll.); modul di luar daftar peran ditolak dengan penjelasan. |
| 9 | Pesantren | Modul `boarding`: hunian, asrama & penempatan, kebersihan kamar, halaqah & anggota, setoran (ziyadah/muraja'ah/tasmi'), ujian juz + syahadah, kitab & progres, absensi sholat berjamaah, pelanggaran & takzir, perizinan keluar/pulang/berobat ber-QR, sambang, poskestren; ruang ustadz (jadwal ngaji, nilai diniyah, kitab, halaqah); portal santri & wali (tahfidz, ibadah, asrama, izin pulang, sambang berkuota + QR, syahriah, uang saku). |
| 10 | Kursus | Modul `courses`: papan angkatan, program, unit kompetensi, angkatan, peserta, sesi & presensi, penilaian K/BK, rekap kompetensi, sertifikat ber-QR, penyaluran kerja, evaluasi instruktur; ruang instruktur; portal peserta. |
| 11 | Perguruan tinggi | Fakultas, prodi, mata kuliah, kelas kuliah, KRS + batas SKS dari IPS + prasyarat, perwalian dosen PA, BAP, nilai mutu (A–E), KHS/IPS/IPK, transkrip, status semester, cuti akademik, tugas akhir, yudisium, wisuda, tracer study, MBKM, KKN; PDDIKTI, LPPM/BKD, jurnal, repositori, penjaminan mutu. |
| 12 | Pengaturan akademik | `academic/pengaturan` (ringkasan + checklist pergantian tahun per jenis lembaga), tahun ajaran, semester aktif (aktivasi), mapel, penugasan mengajar, beban mengajar (24–40 JP), jam pelajaran, ruang, kalender, kebijakan penilaian; jabatan & penugasan jabatan di `employees`. |
| 13 | Ajuan & editor surat | `letters/editor` (templat + kolom gabung `{{…}}`, pratinjau, penomoran bertoken), templat, ajuan (dari portal siswa/wali/guru), surat masuk, disposisi, verifikasi QR; templat per lembaga (SMA, SMP, Pondok, STAI, LKP). |
| 14 | Nilai sesuai regulasi | Kurikulum Merdeka (formatif tidak masuk rapor; sumatif LM 60% + SAS 40%; interval KKTP; deskripsi capaian otomatis; kokurikuler 8 dimensi BB/MB/BSH/SB; ekstrakurikuler), diniyah (mumtaz–rasib), tahfidz (kelancaran 50/tajwid 30/fashahah 20), PT (huruf mutu & bobot SN-Dikti, KHS, IPK, predikat lulus), kursus (kompeten ≥ 70). |
| 15 | Responsif | Diuji otomatis pada lebar 390 px untuk semua sampel halaman per konteks lembaga/persona; lihat Verifikasi. |

Pekerjaan sesi lanjutan (2026-12-11 malam):
- Portal wali per pendaftaran anak (anak + lembaga, tersimpan; `?lembaga=` didukung), menu berganti
  sekolah/pondok, beranda pondok, halaman baru tahfidz, ibadah, sambang (`pages/wali/Visits.svelte`),
  ajuan surat; izin pulang wali lewat perizinan asrama (jenis PULANG/KELUAR/BEROBAT dengan aturan).
- Dompet dicari per orang (`walletOf` di `data/scope.ts`) sehingga uang saku santri = dompet yang sama
  di semua lembaga (portal, bayar tagihan, ringkasan siswa, auto-debit).
- Beranda admin baru (`pages/admin/Home.svelte`) per lembaga & peran; beranda guru per jenis lembaga;
  ringkasan modul hanya menampilkan layar yang berlaku dan angka lembaga aktif; katalog modul menandai
  modul yang tidak dipakai di lembaga aktif; ruang kerja menampilkan angka per lembaga + "Kelola".
- Pengumuman per lembaga (SMP, Pondok) dan templat surat SMP/Pondok/LKP; outlet SMP & STAI.

### Kebutuhan backend (target; ditandai `target: true` di `data/schema.extra.ts` dan `data/schema.targets.ts`)
- **Tabel baru (62)**:
  - core: `core_context_memberships`, `core_number_formats`
  - academic: `edu_academic_years`, `edu_subjects`, `edu_teaching_assignments`, `edu_time_slots`, `edu_rooms`, `edu_calendar_events`, `grd_learning_objectives`, `rpt_cocurricular`, `rpt_extracurricular_grades`, `edu_promotion_batches`, `edu_promotion_items`, `pt_courses`, `pt_class_offerings`, `pt_krs_items`, `pt_grades`, `pt_student_semesters`, `pt_academic_leaves`, `pt_ceremonies`, `pt_tracer_studies`
  - students: `stu_transfers`
  - employees: `hr_positions`, `hr_position_assignments`, `hr_transfers`
  - pos: `pos_outlets`, `pos_categories`, `pos_products`, `pos_suppliers`, `pos_purchases`, `pos_purchase_items`, `pos_stock_moves`, `pos_shifts`
  - counseling: `bk_programs`, `bk_classical_services`, `bk_referrals`, `bk_anecdotal_notes`, `bk_behavior_contracts`, `bk_requests`
  - letters: `ltr_templates`, `ltr_requests`, `ltr_incoming`, `ltr_dispositions`
  - boarding: `pst_halaqahs`, `pst_halaqah_members`, `pst_tahfidz_exams`, `pst_kitabs`, `pst_kitab_progress`, `pst_prayer_attendance`, `pst_violations`, `pst_visits`, `pst_room_inspections`
  - courses: `crs_programs`, `crs_competency_units`, `crs_batches`, `crs_enrollments`, `crs_sessions`, `crs_session_attendance`, `crs_assessments`, `crs_certificates`, `crs_placements`, `crs_ratings`
- **Kolom tambahan**: `core_persons.foundation_number`; `core_units.short_name`; `mod_employees.member_number/nidn/functional_position`; `mod_students.boarding_status/study_program_id/entry_year/advisor_employee_id`; `edu_academic_periods.academic_year_id/semester`; `edu_schedules.subject_id`; `grd_components.kind/objective_code/assessed_on`; `grd_scores.mark`; `edu_tahfidz_logs.kind/juz/halaqah_id`; `edu_leave_permits.kind`; `bk_sessions.kind/field/topic/case_id/follow_up`; `bk_interest_assessments.assessed_on/summary/status`; `mod_pos_sales.outlet_id/shift_id/buyer_name`; `mod_pos_sale_items.product_id`; `mod_letters.template_id/recipient/classification_code/letter_date`; `ppdb_applications.study_program_id`; `pt_yudisium_graduations.ceremony_id/predicate`.
- **Izin baru**: `LETTER_PROCESS`, `STORE_SELL`, `STORE_MANAGE`, `ASSET_MANAGE` (pemisahan tugas staf & toko; Kasir tidak lagi memegang `FINANCE_*`).
- **Peran baru/diubah**: Kasir Toko (dulu kasir di keuangan), Pengelola Toko, Staf Tata Usaha (tugas & batasan eksplisit), Operator Data, Pustakawan, Sarpras, Musyrif, Petugas UKS/Poskestren; daftar modul per peran (menu & penolakan modul di luar tugas).
- Scope lembaga di server tetap dari token/penugasan (GUIDELINE §5); `?lembaga=` hanya untuk demo.

### Belum Dikerjakan
- Implementasi backend untuk daftar target di atas (WP masing-masing; tidak dikerjakan di task ini).

## Verifikasi
Semua dijalankan 2026-12-11 dari `frontend/apps/web` (build produksi `node build`, port lokal 4796).

| Gate | Perintah | Hasil |
|---|---|---|
| Tipe | `bun run check-types` | 789 berkas, 0 galat, 0 peringatan |
| Build | `bun run build` | exit 0, 0 peringatan |
| SSR per konteks | `python crawl2.py http://127.0.0.1:4796 <out>` (18 konteks: admin × 6 lembaga, guru × 5, siswa × 5 persona/lembaga, wali × 3, publik/akun; `?lembaga=`/`?persona=` diteruskan ke tautan area yang sama) | 3.589 halaman, semua HTTP 200; bertanda hanya `/demo/kondisi` (galeri galat yang disengaja) |
| Ponsel 390 px | `node cdp-mobile3.mjs <chrome> <base> <out> pages-mobile.json 6` (2.783 sampel: satu per pola rute per konteks) | sebelum perbaikan 203 halaman bergeser horizontal → sesudah 0, galat 0 |
| Ponsel 360 px | `WIDTH=360 node cdp-width.mjs …` (2.783 sampel) | 0 bergeser, galat 0 |
| Tablet 768 px | `WIDTH=768 node cdp-width.mjs …` (2.776 sampel dari crawl akhir) | 0 bergeser, galat 0 |
| Klien (klik) | `node cdp-monkey2.mjs <chrome> <base> <out> 6 "" pages-monkey.json` (509 halaman lintas konteks: semua halaman portal/guru + layar khusus admin per lembaga) | 3.828 klik; 5 gagal (`derived_inert` di profil portal siswa: "Simpan kontak" lalu "Keluar dari semua" saat latensi simulasi) → diperbaiki; 13 tanda hidrasi di bawah beban 6 worker |
| Klien (uji ulang) | idem, 1 worker, 18 halaman yang bertanda | 18/18 ok, 0 galat, 0 masalah hidrasi (tanda hidrasi sebelumnya positif palsu akibat beban) |
| Portal (setelah perbaikan label & tata letak) | 125 halaman siswa/wali: lebar 360 & 390 px + uji klik 3 worker | 0 bergeser di kedua lebar; 281 klik, 0 galat; tanda hidrasi diuji ulang 1 worker (sisa 1, waktu interaktif halaman itu ±400 ms hangat/±1 dtk dingin — sejalan dengan halaman lain, hanya karena beban build image bersamaan) |

Deploy (2026-12-11): image `localhost/edutren-selfhosted-web:demo` (`689905770e9c`) dibangun dari
`infra/Dockerfile.web`; container `edutren-selfhosted-web-1` diganti dengan konfigurasi sama (jaringan
`edutren-selfhosted_default` alias `web`, `127.0.0.1:3096->3000`, restart `unless-stopped`, healthcheck
`wget /login`) → healthy. Lewat Tailscale `https://desktop-8ipfilb.tailc45f49.ts.net`: `/demo`,
`/demo/admin?lembaga=yayasan`, `/demo/admin/penomoran`, `/demo/guru?lembaga=pondok`,
`/demo/siswa?persona=zaki`, `/demo/wali?lembaga=pondok`, `/demo/wali/sambang?lembaga=pondok`,
`/demo/admin/modules/pos/kasir?lembaga=lkp`, `/login` → semua 200. Rollback:
`IMAGE=localhost/edutren-selfhosted-web:demo-prev` (image sebelumnya `ea47cb1f96ce`).

Temuan yang diperbaiki selama verifikasi:
- Grid tanpa kolom eksplisit di ponsel melebar mengikuti isi (nama + NIK di pemilih referensi, hash,
  opsi panjang) → aturan `[data-demo] .grid { grid-auto-columns: minmax(0, 1fr) }` di `@layer base`
  (utilitas `auto-cols-*` tetap menang) + `overflow-wrap: anywhere` untuk `dd`.
- Label nilai grafik batang, kartu daftar ponsel (nomor surat panjang + badge), select halaqah, kartu
  identitas CR80 (mengecil mengikuti wadah), templat checklist pergantian tahun per jenis lembaga.
- Ringkasan modul menampilkan layar yang tidak berlaku di lembaga aktif (mis. Fakultas di SMA) dan
  menghitung data semua lembaga → disaring `viewAvailableIn` + `scoped()`; katalog modul menandai modul
  yang tidak dipakai; tautan beranda/notifikasi ke layar lembaga lain membawa `?lembaga=`.
- Pengumuman belum punya `scope_id` sehingga pengumuman pondok tampil di beranda wali SMP → kolom scope
  ditambahkan (target) dan semua tampilan pengumuman disaring per lembaga.
- Kasir di lembaga tanpa outlet menampilkan galat 404 → keadaan kosong "Belum ada toko di …".
- Profil: `saveContact` membaca `$derived` setelah menunggu latensi; bila pengguna keluar halaman selama
  itu Svelte memperingatkan `derived_inert` → nilai diambil sebelum menunggu.
- Tinjauan tangkapan layar 390 px: judul "Izin izin pulang" (label enum sudah memuat "Izin"), jam sesi
  sambang tampil ganda, tombol Demo menutupi "Lainnya" di navigasi bawah portal, anak terpilih tidak
  terlihat di bilah atas wali → semua diperbaiki.

## Catatan insiden
- Saat uji klien pertama, skrip CDP memakai port tetap 9333 yang ternyata milik WebView Android
  (diteruskan `adb`), dan perintah `Browser.setDownloadBehavior deny` sempat terkirim ke sana. Sudah
  dikembalikan ke `default` (respons `{"id":1,"result":{}}`). Skrip uji kini memakai
  `--remote-debugging-port=0` + `DevToolsActivePort` dan menolak endpoint yang bukan HeadlessChrome.

## Riwayat Pengerjaan
- 2026-12-11T15:33:14+07:00 — Analisis kode demo; rencana di atas.
- 2026-12-11 sore — Data per lembaga, konteks lembaga, nomor induk, peran, modul target, portal siswa.
- 2026-12-11 malam — Portal wali, beranda admin/guru, penyaringan layar per lembaga, verifikasi.
- 2026-12-11 malam — Perbaikan responsif (390/360/768 px: 0 halaman bergeser), uji klik, deploy ulang ke Tailscale; status DONE.
