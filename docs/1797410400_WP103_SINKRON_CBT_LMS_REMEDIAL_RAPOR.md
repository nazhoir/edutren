# WP-10.3 - Sinkron CBT/LMS ke Remedial dan Rapor (T-053)

- **Tanggal**: 2026-12-16
- **Milestone**: M10
- **Tugas**: T-053
- **Keputusan terkait**: K-42, BR-GRD-01, FR-EDU-06, FR-EDU-08

## Tujuan

Kebijakan remedial pada komponen nilai benar-benar menghitung nilai akhir, nilai asli
setiap percobaan tersimpan utuh, dan hasil CBT/LMS mengalir ke buku nilai akademik
yang dipakai rapor.

## Solusi

| Berkas | Perubahan |
|---|---|
| `backend/migrations/20261210000078_wp103_remedial_score_sync.sql` | Kolom `raw_score NUMERIC(6,2) NOT NULL`, `source_type` (`MANUAL`/`CBT`/`LMS`, default `MANUAL`), `source_id UUID` pada `grd_remedial_logs`; backfill `raw_score = new_score`; indeks unik parsial `(score_id, source_type, source_id) WHERE source_id IS NOT NULL` untuk idempotensi sumber eksternal; indeks `(score_id, created_at)` |
| `backend/crates/modules/mod-academic/src/lib.rs` | Normalisasi alias kebijakan (`HIGHEST_SCORE`→`HIGHEST`, `CAPPED_AT_KKM`→`CAPPED_KKM`, kanonik sesuai CHECK); fungsi murni `final_score(policy, kktp, attempts)`; `write_score_in_tx` mencatat tiap percobaan manual/eksternal ke `grd_remedial_logs` dan menyimpan nilai akhir di `grd_scores.score`; port publik `sync_external_score_tx` + `ExternalScore`; `upsert_score` memakai jalur yang sama |
| `backend/crates/modules/mod-cbt/src/lib.rs` | Setelah `submit_attempt` menilai otomatis, panggil `mod_academic::sync_external_score_tx` dengan `source_type = 'CBT'`, `source_id = attempt_id`, `study_group_id` sesi dan `subject` bank soal |
| `backend/crates/modules/mod-elearning/src/submissions.rs` | Setelah `grade_submission` menyimpan nilai, panggil `mod_academic::sync_external_score_tx` dengan nilai ternormalisasi `score / max_score * 100`, `source_type = 'LMS'`, `source_id = submission_id`, rombel dan mapel dari kursus |
| `backend/crates/modules/mod-cbt/Cargo.toml`, `mod-elearning/Cargo.toml`, `tests/tenant/Cargo.toml` | Dependensi `mod-academic` (pola sama dengan `mod-payroll`); crate uji tenant menambah `mod-elearning` |

### Aturan perhitungan

- **`HIGHEST`**: nilai tertinggi dari seluruh percobaan.
- **`CAPPED_KKM`**: bila nilai asli pertama `>= kktp` hasilnya nilai tertinggi; bila di
  bawah KKTP, hasilnya `min(nilai tertinggi, kktp)`.
- **`AVERAGE`**: rata-rata seluruh percobaan, dibulatkan 2 desimal.
- Nilai terbaik/akhir disimpan di `grd_scores.score`; setiap nilai asli (manual maupun
  `CBT`/`LMS`) tercatat di `grd_remedial_logs.raw_score`. `previous_score`/`new_score`
  menyimpan nilai akhir sebelum/sesudah percobaan.
- Upsert manual dengan nilai sama dengan percobaan terakhir tidak menambah baris log
  (idempoten); sumber eksternal memakai kunci `(score_id, source_type, source_id)`
  sehingga penilaian ulang memperbarui `raw_score` lalu menghitung ulang, tanpa
  menggandakan percobaan.
- Komponen dicocokkan berdasarkan `scope` + `study_group_id` + `subject` (tanpa peka
  huruf besar/kecil, komponen tertua lebih dulu). Bila komponen belum ada, sinkron
  dilewati (`Ok(None)`) tanpa menggagalkan penilaian CBT/LMS.
- Rapor membaca `grd_scores.score` sehingga otomatis memakai nilai akhir kebijakan
  remedial.

## Uji

- Unit `mod-academic`: `remedial_policy_computes_final_score` (tiga kebijakan + alias).
- Unit `mod-cbt` 8 lulus, `mod-elearning` (lib) lulus.
- Tenant `wp103_grades` 3/3: `kebijakan_remedial_dan_jejak_nilai_asli`,
  `nilai_cbt_mengalir_ke_buku_nilai`, `nilai_lms_mengalir_ke_buku_nilai`.
- Regresi `wp23_integrity` lulus (CBT tetap dinilai server dan terikat identitas).
- Gate: `cargo fmt --all -- --check` bersih, `cargo clippy -p mod-academic -p mod-cbt -p mod-elearning -p postren-tenant-tests --all-targets -- -D warnings` bersih,
  `check_endpoint_guards` 217 tulis (216 ber-guard)/181 baca, `db_lint` OK,
  `scope_lint` 119 = baseline, `fkscan` OK, `check_plan` 129 tugas/46 WP,
  `gen_module_manifests` 0 berubah, `check_module_conformance` 36/36 (0 masalah),
  `validate_manifests` OK.

## Celah yang diterima

- Kuis LMS (`lms_quizzes`) belum punya tabel soal/pengerjaan (G-04 `docs/modules/elearning.md`);
  yang tersinkron baru penilaian tugas (`lms_submissions`). Sinkron kuis menunggu
  pengerjaan kuis dibuat.
- Remedial "otomatis" berupa perhitungan nilai akhir sesuai `remedial_policy`; belum ada
  penugasan/undangan remedial otomatis ke siswa.
- Skor akademik masih `f64` di API (DB `NUMERIC(6,2)`); perubahan tipe ditunda.
