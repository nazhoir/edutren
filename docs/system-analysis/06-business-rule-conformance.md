# 06 — Kesesuaian Aturan Bisnis (BR) terhadap Kode (revisi 2026-12-19)

`docs/01-business/business-rules.md` mendefinisikan 49 aturan bisnis bernomor yang wajib ditegakkan oleh logika
backend dan antarmuka. Dokumen ini memeriksa tiap aturan terhadap kode.

**Status**
- **Terpenuhi**: ditegakkan di kode atau skema, dengan bukti.
- **Sebagian**: ada penegakan, dengan celah yang disebut.
- **Belum**: tidak ditemukan penegakan.
- **Tidak berlaku**: aturan dihapus oleh K-67.

**Kolom "Dicek ulang"**: *Ya* berarti bukti di kolom Bukti diperiksa pada 2026-12-19. *Warisan* berarti status
diambil dari revisi 2026-12-09 dan belum diperiksa ulang. Jangan dianggap benar atau salah sampai dicek.

Metode: pembacaan kode, pencarian kata kunci, dan inspeksi skema basis data dev. Uji tidak dijalankan untuk dokumen ini.

---

## Ringkasan

| Status | Jumlah baris | Keterangan |
|---|---:|---|
| Terpenuhi | 18 | Ditegakkan di kode atau skema, dengan bukti |
| Sebagian | 22 | Ada penegakan, dengan celah yang disebut |
| Belum | 9 | Tidak ditemukan penegakan |
| Tidak berlaku | 1 | `BR-ORG-04` (dihapus K-67); baris dipertahankan sebagai catatan |

Total 50 baris: 49 aturan aktif di `business-rules.md` ditambah `BR-ORG-04` sebagai catatan penghapusan.

Pola umum: aturan yang dinyatakan sebagai constraint atau trigger basis data ditegakkan dengan baik (jurnal
append-only, dokumen tersegel, audit append-only, rombel induk unik, bentrok jadwal `EXCLUDE USING gist`, NIK unik).
Kekurangan terbesar ada di penegakan lapisan aplikasi: pengambilan keputusan approval dan pembayaran.

---

## 1. Organisasi (`BR-ORG`)

| BR | Status | Bukti | Dicek ulang | Gap / tugas |
|---|---|---|---|---|
| ORG-01 Lembaga mandiri tanpa yayasan | Terpenuhi | CHECK `chk_standalone_no_foundation` pada `core_institutions` | Ya | — |
| ORG-02 Dua mode tata kelola (`MANAGED`, `STANDALONE`) | Sebagian | CHECK `governance_mode IN ('STANDALONE','MANAGED')` ditambahkan. CHECK lama yang masih mengizinkan `AFFILIATED` tetap ada di tabel | Ya | Bersihkan constraint lama lewat migrasi baru, bukan edit migrasi lama. Tugas: F2.x (K-67) |
| ORG-03 Satu instalasi satu ruang kerja | Sebagian | `WORKSPACE_CREATION_LOCK` di `org/mod.rs` (AGENTS.md §2) | Warisan | Validasi di tingkat basis data belum ada |
| ORG-04 | **Tidak berlaku** | Dihapus K-67 | Ya | — |
| ORG-05 Data terikat Yayasan; keluar lewat ekspor | Belum | Ekspor dan impor arsip belum ada untuk lembaga keluar | Ya | F2.03, F2.04 |

## 2. Modul dan lisensi (`BR-MOD`)

| BR | Status | Bukti | Dicek ulang | Gap / tugas |
|---|---|---|---|---|
| MOD-01 Dependensi otomatis | Terpenuhi | `ModuleRegistry::install_module`, `resolve_install_order` di `registry.rs` | Warisan | — |
| MOD-02 Aman dicopot | Sebagian | `disable_module` dan `find_active_dependents`. Pencopotan modul berdata (BR-MOD-02 di K-67) belum ditegakkan | Ya | F2.01 (`MODULE_HAS_DATA` belum ada di kode) |
| MOD-03 Semua modul gratis (K-67) | Terpenuhi | Kode One-App-Free tidak ditemukan (0 hasil `ONE_APP_FREE`/`max_paid_modules`) | Ya | — |
| MOD-04 Aplikasi mobile resmi gratis | Terpenuhi | Kode `MOBILE_SUBSCRIPTION_REQUIRED` tidak ditemukan | Ya | — |
| MOD-05 Kunci merek white-label | Terpenuhi | `BRAND_TENANT_MISMATCH` pada `middleware.rs` dan `auth/mod.rs` | Ya | Cache merek 60 detik belum diinvalidasi (F1.08) |

## 3. Identitas dan SDM (`BR-IDN`, `BR-HR`, `BR-EMP`, `BR-STU`, `BR-REC`)

| BR | Status | Bukti | Dicek ulang | Gap / tugas |
|---|---|---|---|---|
| IDN-01 Satu NIK, satu profil induk | Sebagian | `core_persons` dan `edutren_ensure_person()` dipakai `employees`, `students`, `recruitment`. Kolom NIK salinan masih ada di `mod_*` | Warisan | — |
| IDN-02 Satu akun, banyak peran | Terpenuhi | `core_context_memberships`, `switch_context` | Warisan | — |
| IDN-03 Pemilihan ruang kerja tergantung akses | Terpenuhi | `CONTEXT_NOT_ACCESSIBLE` dan pencocokan merek di `auth/mod.rs` | Ya | — |
| HR-01 Biodata dan minimal dua pendidikan | Terpenuhi | `validate_hr_profile`: minimal dua riwayat, SD dan pendidikan akhir, ijazah wajib SLTA ke atas | Warisan | Unggahan scan hanya kunci (`diploma_key`) |
| HR-02 SK `MANAGED` lewat approval | Sebagian | `create_sk` memanggil `issue_request(... "SK_REVIEW")` | Ya | Setelah disetujui, SK tidak otomatis terbit (C-03 di 05) |
| HR-03 Kuota cuti | Sebagian | Pemeriksaan kuota saat pengajuan dan keputusan | Warisan | Keputusan ganda dapat memotong dua kali |
| HR-04 Cuti, presensi, payroll | Sebagian | Cuti disetujui menjadi presensi `LEAVE` | Warisan | Payroll belum menarik presensi |
| EMP-01 NIK 16 digit dan nama wajib | Terpenuhi | `INVALID_NIK`, `NAME_REQUIRED` di `issue_employee` | Ya | — |
| STU-01 Identitas siswa dan wali | Terpenuhi | `INVALID_NIK` dan wali wajib di `mod-students` | Ya | — |
| REC-01 Konversi pelamar ke pegawai | Terpenuhi | `CONVERSION_NIK_REQUIRED`, `CONVERSION_BIRTH_DATE_REQUIRED` di `mod-recruitment` | Ya | — |

## 4. Tata kelola dokumen (`BR-GOV`)

| BR | Status | Bukti | Dicek ulang | Gap / tugas |
|---|---|---|---|---|
| GOV-01 Urutan dan kuorum approval | Sebagian | Langkah berurutan dan `role_matches_step`. Permintaan tanpa kategori (`category_id = NULL`) tidak diperiksa perannya | Ya | C-03 di 05 (F4.08) |
| GOV-02 Dokumen tersegel tak berubah | Sebagian | Trigger `edutren_block_sealed_change` (isi, hash, penanda tangan, IP) | Warisan | Hanya satu penanda tangan (M-11) |

## 5. PPDB, kurikulum, penilaian, BK, rapor (`BR-PPDB`, `BR-CUR`, `BR-GRD`, `BR-BK`, `BR-RPT`, `BR-SCH`)

| BR | Status | Bukti | Dicek ulang | Gap / tugas |
|---|---|---|---|---|
| PPDB-01 Hibrida (gelombang, kuota, pilihan 1 dan 2) | Sebagian | `ppdb-waves` dan `ppdb-applications` di `mod-students` | Ya | Kesesuaian dengan rincian PPDB belum diverifikasi (F4.04) |
| PPDB-02 Aktivasi siswa setelah daftar ulang | Belum | Alur daftar ulang belum ditemukan | Ya | F4.04 |
| CUR-01 Multi-rombel, satu rombel induk | Terpenuhi | `uq_edu_study_group_primary` (partial unique index) | Warisan | — |
| CUR-02 Asrama dan SKS | Sebagian | Asrama `PUTRA`/`PUTRI`; KRS dibatasi 1–30 SKS | Warisan | Batas berdasarkan IPS atau Dosen PA belum ada |
| GRD-01 Remedial | Terpenuhi | `final_score` dengan `remedial_policy`; nilai asli di `grd_remedial_logs` | Warisan | — |
| GRD-02 Sertifikat | Belum | Tidak ditemukan | Warisan | F4.02 atau F4.03 |
| BK-01 Visibilitas BK | Belum | `mod-counseling` `list_cases` tanpa filter `share_with_guardian` dan tanpa guard peran (H-10 di 05) | Ya | F1.06 |
| RPT-01 Multi-rapor dan dispensasi | Sebagian | `rpt_templates`, `rpt_cards`, `grant_dispensation` | Warisan | Gerbang portal wali belum ada (F5.03) |
| SCH-01 Anti-bentrok jadwal | Terpenuhi | `EXCLUDE USING gist` pada `edu_schedules` | Warisan | Lintas unit Yayasan belum diuji |
| SCH-02 Honor guru pengganti | Sebagian | `mod_payslips.substitute_hours`; `edu_schedule_substitutions` | Warisan | Pengalihan otomatis belum ada |

## 6. CBT, absensi wajah, E-Vote, BOS, Perpustakaan, Lokasi (`BR-CBT`, `BR-ATT`, `BR-VOTE`, `BR-BOS`, `BR-LIB`)

| BR | Status | Bukti | Dicek ulang | Gap / tugas |
|---|---|---|---|---|
| CBT-01 Kerahasiaan paket soal | Sebagian | `list_questions` memerlukan `AcademicWrite`. Skor dihitung server dari `answers`. `start_attempt` masih menerima `student_id` dari body | Ya | C-05 di 05 (F4.03) |
| ATT-01 Geofence absensi | Terpenuhi | `OUTSIDE_GEOFENCE` di `mod-attendance` | Ya | — |
| ATT-FACE-01 Absensi wajah | Belum | Sidecar `face-recognition` berisi logika tanpa binary dan belum terhubung ke `attendance` | Ya | F3.05 (sidecar) |
| VOTE-01 Rahasia dan satu suara | Sebagian | `has_voted` atomik. `student_id` dari body: siapa pun dapat memilih atas nama siswa | Warisan | F4.08 atau F1.02 |
| BOS-01 SPJ BOS | Belum | Hanya disebut di katalog modul | Warisan | F4.07 |
| LIB-01 Booking aset dan bebas pustaka | Belum | Tidak ada deteksi bentrok peminjaman ruang dan status bebas pustaka | Warisan | F4.02 atau F4.08 |

## 7. Perguruan tinggi (`BR-PT`)

| BR | Status | Bukti | Dicek ulang | Gap / tugas |
|---|---|---|---|---|
| PT-01 Pohon struktural | Sebagian | `pt_faculties.dean_employee_id`, `pt_study_programs.head_employee_id` | Warisan | Pembatasan akses Dekan dan Kaprodi belum ditegakkan (F4.09) |
| PT-02 Pre-flight dan idempotensi Feeder | Sebagian | `pddikti_entity_mappings.pddikti_uuid` | Warisan | Verifikasi pre-flight (F4.09) |
| PT-03 Auto-ingest dan double-blind | Sebagian | `repo_items`, `embargo_until`, `ingest_thesis` | Warisan | Penyamaran identitas reviewer belum diverifikasi (F4.09) |
| PT-04 Penutupan temuan dan snapshot LKPS | Sebagian | `qa_ptk_actions`, `verify_ptk`, `qa_lkps_snapshots` | Warisan | Pencegahan penutupan tanpa bukti (F4.09) |

## 8. Keuangan, operasional, dan kartu (`BR-FIN`, `BR-OPS`, `BR-CARD`)

| BR | Status | Bukti | Dicek ulang | Gap / tugas |
|---|---|---|---|---|
| FIN-01 Transaksi tak berubah | Sebagian | Jurnal: trigger append-only dan `reverse_journal`. Tagihan dan klaim belum punya pembatalan | Warisan | M-14 di 05 (F4.07) |
| FIN-02 Single Invoice dan split ledger | Belum | Tidak ditemukan | Ya | F4.07 |
| FIN-03 Dompet vs tabungan, kartu, dan sidik jari | Sebagian | Dua kantong, batas harian, penarikan tabungan wajib otorisasi login, PIN Argon2 | Warisan | Sidik jari diverifikasi lewat hash (M-12) |
| FIN-04 Anti klaim ganda | Sebagian | Kolom `receipt_sha256`, `duplicate_of_claim_id`, dan pengecekan `receipt_key` | Warisan | Hash dan nomor nota belum dihitung dan dicek (F4.07) |
| FIN-05 Jurnal seimbang | Terpenuhi | `balanced()` pada `create_journal`; kolom integer | Warisan | — |
| OPS-01 Stok tak negatif dan POS tanpa Inventory | Terpenuhi | `apply_delta` menolak stok negatif; `pos.create_sale` atomik dengan debit dompet | Warisan | Harga POS masih dari klien (H-13 di 05) |
| CARD-01 Pencabutan kartu lama | Terpenuhi | `issue` mencabut kartu aktif; wallet menolak kartu tidak aktif | Warisan | — |
| CARD-02 Verifikasi QR publik (data minimal) | Belum | Tidak ada endpoint verifikasi publik untuk kartu. Halaman yang diminta harus menampilkan data minimal | Ya | F4.04 (kartu ID) |

---

## Kesimpulan

Fondasi data (skema, constraint, trigger) sangat sesuai dengan aturan bisnis. Kekurangan terbesar ada di penegakan
lapisan aplikasi: keputusan approval tanpa kategori, identitas dalam body (CBT dan E-Vote), dan pembatalan tagihan.
Aturan yang berubah karena K-67 (ORG-03, ORG-04, ORG-05, MOD-03, MOD-04) sudah diselaraskan dengan kode, kecuali
ekspor arsip lembaga (ORG-05) yang belum ada.
