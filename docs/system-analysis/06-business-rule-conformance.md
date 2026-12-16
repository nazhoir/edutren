# 06 — Kesesuaian Aturan Bisnis (BR) terhadap Kode

`docs/01-business/business-rules.md` mendefinisikan aturan bisnis bernomor yang "wajib ditegakkan oleh logika backend dan antarmuka". Dokumen ini memeriksa tiap aturan terhadap kode aktual, sehingga terlihat **seberapa jauh aplikasi menjalankan maksud produknya**, bukan hanya apakah fiturnya ada.

**Status**
- **Terpenuhi**: ditegakkan di kode atau skema, ada bukti.
- **Sebagian**: ada penegakan, tetapi ada celah yang disebut.
- **Belum**: tidak ditemukan penegakan.
- **Verifikasi**: ada indikasi, perilaku belum dapat dipastikan dari pembacaan.

Metode: membaca handler, migrasi, dan pencarian kata kunci. Tidak ada test dijalankan.

## Ringkasan

| Status | Jumlah | Aturan |
|---|---:|---|
| Terpenuhi | 16 | ORG-01, ORG-02, ORG-03, MOD-01, MOD-02, MOD-03, MOD-04, MOD-05, IDN-02, HR-01, CUR-01, SCH-01, FIN-05, OPS-01, CARD-01, GRD-01 |
| Sebagian | 19 | ORG-04, ORG-05, IDN-01, HR-02, HR-03, HR-04, GOV-01, GOV-02, CUR-02, RPT-01, SCH-02, VOTE-01, PT-01, PT-02, PT-03, PT-04, FIN-01, FIN-03, FIN-04 |
| Belum | 10 | PPDB-01, PPDB-02, GRD-02, BK-01, CBT-01, ATT-FACE-01, BOS-01, LIB-01, FIN-02, CARD-02 |
| **Total** | **45** | |

Pola umum: **aturan yang dapat dinyatakan sebagai constraint atau trigger database ditegakkan dengan baik** (jurnal append-only, dokumen tersegel, audit append-only, rombel induk unik, bentrok jadwal `EXCLUDE USING gist`, NIK unik, stok tidak negatif). **Aturan yang memerlukan peran, kepemilikan, atau alur lintas modul sering tidak ditegakkan** (BK, CBT, persetujuan, pembayaran).

---

## 1. Organisasi (`BR-ORG`)

| BR | Status | Bukti | Gap / tugas |
|---|---|---|---|
| ORG-01 Lembaga mandiri tanpa yayasan | Terpenuhi | `core_institutions.chk_standalone_no_foundation` | — |
| ORG-02 Tepat satu mode | Terpenuhi | CHECK `governance_mode`; `core_foundation_institution_links.proposed_mode` | — |
| ORG-03 Persetujuan dua arah | Terpenuhi (skema + endpoint) | status `PENDING_INSTITUTION`, `PENDING_FOUNDATION`; `invite_link`, `respond_link` | Alur belum diuji end-to-end |
| ORG-04 Isolasi mode AFFILIATED | Sebagian | scope per institusi; `sharing_policy` JSON | Kebijakan berbagi data tidak ditegakkan; isolasi bergantung pada filter scope (lihat T-020…T-023) |
| ORG-05 Histori tetap saat lepas | Sebagian | status `DETACH_REQUESTED`/`DETACHED`; data tersimpan per scope institusi | Perilaku lepas belum diuji |

## 2. Modul dan lisensi (`BR-MOD`)

| BR | Status | Bukti | Gap / tugas |
|---|---|---|---|
| MOD-01 Dependensi otomatis | Terpenuhi | `ModuleRegistry::install_module`, `resolve_install_order` | Dilakukan juga saat request baca (T-122) |
| MOD-02 Aman copot | Terpenuhi | `disable_module` + `find_active_dependents`; tabel tidak dihapus | — |
| MOD-03 One-App-Free | Terpenuhi | `apps/mod.rs:168-171` (`ONE_APP_FREE → 1`, selain itu `max_paid_modules`) | — |
| MOD-04 Mobile berbayar | Terpenuhi | cek `mobile_app_enabled` pada setiap request mobile (`AuthContext`) dan saat login | — |
| MOD-05 Kunci tenant white-label | Terpenuhi | `brand_slug` dicocokkan (`BRAND_TENANT_MISMATCH`) | — |

## 3. Identitas dan SDM (`BR-IDN`, `BR-HR`)

| BR | Status | Bukti | Gap / tugas |
|---|---|---|---|
| IDN-01 Satu NIK = satu profil induk | Sebagian | `core_persons` + `edutren_ensure_person()` dipakai `employees`, `students`, `recruitment`; `person_id` pada tiga tabel | `mod_*` tetap menyimpan salinan nik/nama; pencarian orang berdasarkan scope aktif (institusi), bukan yayasan, untuk institusi `MANAGED` (T-102) |
| IDN-02 Satu akun multi-konteks | Terpenuhi | `core_context_memberships`, `switch_context` | — |
| HR-01 Biodata dan ≥ 2 pendidikan | Terpenuhi | `validate_hr_profile`: ≥ 2 riwayat, SD + pendidikan akhir, ijazah wajib SLTA+, `year_in` kuliah | Unggah scan hanya berupa kunci (`diploma_key`) |
| HR-02 SK `MANAGED` lewat approval | Sebagian | `create_sk` membuat approval `SK_REVIEW` bila `MANAGED` | Setelah disetujui **tidak ada** yang menerbitkan SK atau mengubah status pegawai; pegawai langsung `ACTIVE` sejak dibuat (T-030, T-031) |
| HR-03 Kuota cuti | Sebagian | cek kuota saat pengajuan dan saat keputusan (`used_days + $1 <= quota_days`) | Jenis cuti tanpa baris kuota tidak dapat disetujui; keputusan ganda dapat memotong dua kali (T-035) |
| HR-04 Cuti, presensi, payroll | Sebagian | cuti disetujui menjadi presensi `LEAVE`; `mod_payroll_runs.cutoff_date` ada | Payroll tidak menarik presensi; input jam manual (T-091) |

## 4. Tata kelola dokumen (`BR-GOV`)

| BR | Status | Bukti | Gap / tugas |
|---|---|---|---|
| GOV-01 Urutan dan kuorum approval | Sebagian | langkah berurutan dan `role_matches_step`; `REVISION_REQUESTED`; `resubmit` oleh pemohon saja | Request tanpa kategori tidak diperiksa perannya; pengaju dapat menyetujui sendiri; tidak ada multi-approver per langkah (kuorum); tidak ada pembatalan (T-032, T-034) |
| GOV-02 Dokumen tersegel tak berubah | Sebagian | trigger `edutren_block_sealed_change` (isi, hash, penanda tangan, IP); `status SEALED/REVOKED` + catatan pencabutan; `pdf_sha256`; verifikasi publik dan cek berkas | Hanya satu penanda tangan (`signed_by`); BR menyebut "seluruh penanda tangan"; PDF disimpan sebagai `BYTEA` di tabel |

## 5. PPDB, kurikulum, penilaian, BK, rapor (`BR-PPDB` … `BR-SCH`)

| BR | Status | Bukti | Gap / tugas |
|---|---|---|---|
| PPDB-01 Hibrida | Belum | hanya `POST /auth/ppdb-register` (akun pendaftar `PPDB_APPLICANT`); tidak ada gelombang, kuota, atau pilihan 1/2 | Rancang modul admisi (di luar tugas saat ini; usul epik baru) |
| PPDB-02 Aktivasi siswa | Belum | tidak ada alur daftar ulang → siswa aktif | idem |
| CUR-01 Multi-rombel, satu rombel induk | Terpenuhi | `uq_edu_study_group_primary` (partial unique index) | — |
| CUR-02 Asrama dan SKS | Sebagian | asrama bertipe `PUTRA`/`PUTRI`; KRS dibatasi 1–30 SKS | Tidak ada batas SKS berdasarkan IPS atau persetujuan Dosen PA |
| GRD-01 Remedial | Terpenuhi | `final_score` menghitung nilai akhir per `remedial_policy` (`HIGHEST`/`CAPPED_KKM`/`AVERAGE`, alias nama panjang diterima); setiap nilai asli tercatat di `grd_remedial_logs.raw_score` (`grd_scores.score` = nilai akhir); hasil CBT (`mod_cbt::submit_attempt`) dan nilai tugas LMS (`mod_elearning::grade_submission`) mengalir lewat `mod_academic::sync_external_score_tx` (T-053, migrasi `000078`) | Kuis LMS belum punya pengerjaan (G-04 `elearning`); skor akademik `f64` di API; penugasan remedial otomatis ke siswa belum ada |
| GRD-02 Sertifikat | Belum | tidak ditemukan | — |
| BK-01 Visibilitas BK | Belum | tidak ada guard peran, tidak ada filter `share_with_guardian` pada pembacaan (`mod-counseling` `list_cases` memilih semua baris scope) | **High** (H-10, T-052) |
| RPT-01 Multi-rapor dan dispensasi | Sebagian | `rpt_templates`, `rpt_cards`, `rpt_dispensations`, `grant_dispensation` | Gerbang akses portal wali tidak ada (portal belum ada) |
| SCH-01 Anti-bentrok jadwal | Terpenuhi | constraint `EXCLUDE USING gist` pada `edu_schedules` (`20261209000030`) | Lintas unit yayasan perlu diuji |
| SCH-02 Honor guru pengganti | Sebagian | `mod_payslips.substitute_hours`; `edu_schedule_substitutions` | Pengalihan otomatis jam ke guru pengganti belum ada; input manual |

## 6. CBT, absensi wajah, E-Vote, BOS, Perpustakaan (`BR-CBT`, `BR-ATT-FACE`, `BR-VOTE`, `BR-BOS`, `BR-LIB`)

| BR | Status | Bukti | Gap / tugas |
|---|---|---|---|
| CBT-01 Kerahasiaan paket soal | Belum | `list_questions` mengembalikan `answer_key` ke siapa pun; tidak ada enkripsi paket; `submit_attempt` menerima skor dari klien | **Critical** (C-05, T-050) |
| ATT-FACE-01 Absensi wajah | Belum | `services/face-recognition` 138 baris; tidak terhubung ke `attendance` | Fitur masa depan |
| VOTE-01 Rahasia dan satu suara | Sebagian | `saf_evote_ballots` tanpa identitas; `has_voted` ditandai atomik dalam transaksi yang sama | `student_id` diambil dari body: siapa pun dapat memilih atas nama siswa lain (T-051) |
| BOS-01 SPJ BOS | Belum | hanya disebut di `modules.rs` | — |
| LIB-01 Booking aset, bebas pustaka | Belum | tidak ada deteksi bentrok peminjaman ruang; tidak ada status Bebas Pustaka ditemukan | — |

## 7. Perguruan tinggi (`BR-PT`)

| BR | Status | Bukti | Gap / tugas |
|---|---|---|---|
| PT-01 Pohon struktural | Sebagian | `pt_faculties.dean_employee_id`, `pt_study_programs.head_employee_id` | Pembatasan akses Dekan/Kaprodi tidak ditegakkan (tidak ada guard) |
| PT-02 Pre-flight dan idempotensi Feeder | Sebagian | `pddikti_entity_mappings.pddikti_uuid`; job sinkron | Pre-flight validator: verifikasi |
| PT-03 Auto-ingest dan double-blind | Sebagian | `repo_items`, `embargo_until`; `ingest_thesis`; peer review jurnal | Penyamaran identitas pada tampilan reviewer: verifikasi |
| PT-04 Penutupan temuan dan snapshot LKPS | Sebagian | `qa_ptk_actions` + `verify_ptk`; `qa_lkps_snapshots` | Pencegahan penutupan tanpa bukti PTK: verifikasi |

## 8. Keuangan dan operasional (`BR-FIN`, `BR-OPS`, `BR-CARD`)

| BR | Status | Bukti | Gap / tugas |
|---|---|---|---|
| FIN-01 Transaksi tak berubah | Sebagian | jurnal: trigger append-only + `reverse_journal`; wallet: tipe `REVERSAL`; audit append-only | Tagihan dan klaim dibayar tidak punya mekanisme pembatalan (T-043); POS tanpa void (T-046) |
| FIN-02 Single Invoice dan split ledger | Belum | tidak ditemukan | T-044 |
| FIN-03 Dompet vs tabungan, kartu/sidik jari | Sebagian | dua kantong (`mod_wallets`, `mod_savings`), batas harian, `internal_transfer`, penarikan tabungan wajib diotorisasi pengguna login, PIN Argon2, kartu dicabut ditolak, `FOR UPDATE` | Auto-debit memakai mandat wali aktif, `FINANCE_WRITE`, batas periode, dan satu transaksi (WP-2.2); verifikasi sidik jari berupa pencocokan hash (`fingerprint_hash`), bukan minutiae terenkripsi (**verifikasi**); PIN tanpa lockout (T-062) |
| FIN-04 Anti klaim ganda | Sebagian | kolom `receipt_sha256`/`receipt_number`/`duplicate_of_claim_id`; pengecekan `receipt_key` ganda | Hash dan nomor nota tidak dihitung/dicek (T-105) |
| FIN-05 Jurnal seimbang | Terpenuhi | `balanced()` pada `create_journal`; kolom integer | — |
| OPS-01 Stok tak negatif, POS tanpa Inventory | Terpenuhi | `apply_delta` menolak stok negatif; `pos.create_sale` memotong stok dan mendebit dompet dalam satu transaksi, tetap jalan saat Inventory nonaktif | Gudang dengan backorder eksplisit belum ada; harga item dari klien (T-046) |
| CARD-01 Pencabutan kartu lama | Terpenuhi | `issue` mencabut kartu aktif orang tersebut; `card_version`; wallet menolak kartu tidak aktif | Penerapan di gerbang/perpustakaan: verifikasi |
| CARD-02 Verifikasi QR publik | Belum | tidak ada router publik untuk kartu (`mod-id-cards` tanpa endpoint publik) | Tambah endpoint verifikasi dengan data minimal |

---

## Kesimpulan tentang maksud aplikasi

Edutren dirancang sebagai **ERP modular untuk yayasan pendidikan Indonesia** yang mengikat tiga hal: (1) **tata kelola** berlapis yayasan–lembaga dengan persetujuan dan tanda tangan elektronik, (2) **keuangan sekolah/pesantren** yang konkret (SPP, dompet cashless, koperasi, klaim biaya, payroll), dan (3) **akademik empat rumpun** sampai perguruan tinggi (SIAKAD, PDDIKTI, SPMI). Nilai jualnya adalah *satu identitas, satu aliran persetujuan, satu buku besar*.

Hasil pemeriksaan: **fondasi data (skema, constraint, trigger) sangat dekat dengan maksud itu**. Kekurangan terbesar ada pada **penegakan di lapisan aplikasi**: siapa yang boleh melakukan apa (otorisasi), pada data siapa (isolasi tenant yang sesungguhnya), dan apa yang terjadi setelah suatu keputusan (penyelesaian approval). Karena nilai produk bertumpu pada ketiga hal itulah, tugas di `TASKS.md` memprioritaskan Epic 1–4 sebelum menambah fitur.
