# FASE 4 — MESIN KURIKULUM & PENAUTAN ROMBEL

## 1. Informasi Task

- Task ID: 1796753592
- Nama Task: Fase 4 — Mesin Kurikulum Multi-Framework (`cur_curricula`) dan Penautan `curriculum_id` pada Rombel
- Tanggal Dibuat: 2026-12-09T01:13:12+07:00
- Terakhir Dikerjakan: 2026-12-09T01:13:12+07:00
- Status: COMPLETED
- Prioritas: HIGH

## 2. Deskripsi Permasalahan

### Kondisi Saat Ini
`mod-academic` sudah punya periode akademik, tingkat, peminatan, rombel, dan keanggotaan (task 1796752404). Namun belum ada mesin kurikulum: satu lembaga belum bisa menjalankan beberapa kurikulum sekaligus (`MERDEKA`, `K13`, `PESANTREN_KMI`, `SKKNI_COURSE`, `OBE_HIGHER_ED`, dan seterusnya), dan rombel belum bisa ditautkan ke kurikulum yang dipakainya.

### Permasalahan
Tanpa `cur_curricula`, modul berikutnya tidak punya tempat menautkan kompetensi (`cur_competency_nodes`), modul ajar, komponen penilaian, maupun format rapor. Rombel juga tidak tahu skala penilaian mana yang berlaku, sehingga nilai dari dua kurikulum berbeda tidak bisa dipisahkan.

### Penyebab
Struktur inti akademik sengaja dipecah: kurikulum ditunda pada task sebelumnya dan dicatat sebagai pekerjaan berikutnya.

### Dampak
Lembaga multi-kurikulum (mis. SMK K13 + pesantren KMI, atau kampus OBE + kursus SKKNI) tidak bisa dibedakan penilaian dan rapornya. Implementasi `grd_*` dan `rpt_*` akan menebak kurikulum tanpa dasar bila tidak ditautkan.

### Hasil Analisis
- `docs/04-architecture/database-design.md:107` — `cur_curricula`: `framework_type` (8 nilai), `name`, `grading_scale_config JSONB`, dan `edu_study_groups.curriculum_id`.
- `edutren-shared/src/modules.rs` — `ModuleCode::Academic` sudah mencakup kurikulum; tidak perlu modul baru.
- Kode JSONB yang ada (`mod_id-cards`) memakai `serde_json::Value` untuk kolom `*_json`, sehingga pola yang sama dipakai untuk `grading_scale_config`.

## 3. Fitur atau Target Pekerjaan

### Tujuan
Menyediakan mesin kurikulum minimal yang membuat rombel menunjuk kurikulum aktif, dengan framework tervalidasi dan skala penilaian tersimpan sebagai JSONB.

### Fitur yang Akan Dibuat atau Diperbaiki
- Tabel `cur_curricula` (`framework_type`, `name`, `grading_scale_config`) + RLS.
- Kolom `edu_study_groups.curriculum_id` (FK `ON DELETE SET NULL`) + index.
- Endpoint `GET/POST /api/v1/academic/curricula`.
- `curriculum_id` opsional pada `POST /academic/study-groups`, divalidasi harus berada pada scope aktif, dan dikembalikan pada daftar/detail rombel.

### Perilaku yang Diharapkan
- `framework_type` dinormalisasi huruf besar dan ditolak 422 bila tidak ada di 8 nilai resmi.
- `grading_scale_config` opsional, default `{}`, ditolak 422 bila bukan objek JSON.
- Nama kurikulum unik per workspace (409 bila duplikat).
- Kurikulum dari workspace lain tidak bisa dipakai rombel (404).

### Scope Pekerjaan
Termasuk: `cur_curricula` + penautan rombel di `mod-academic`.
Tidak termasuk (dicatat di §5): `cur_competency_nodes`/`cur_p5_projects`, `cur_teaching_modules`, komponen penilaian, rapor.

### Acceptance Criteria
- [x] Migrasi `20261209000020_fase4_curriculum.sql` membuat `cur_curricula`, index, RLS, dan kolom `curriculum_id`, tercatat `success = t`.
- [x] `GET/POST /api/v1/academic/curricula` berjalan dengan `module_guard(ModuleCode::Academic)` yang sudah ada.
- [x] Rombel menyimpan dan mengembalikan `curriculum_id`; kurikulum lintas scope ditolak 404.
- [x] Validasi framework dan skala penilaian punya unit test.
- [x] `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` lulus.
- [x] Smoke test HTTP nyata diperluas dan lulus.
- [x] Dokumentasi diperbarui.

## 4. Solusi dan Rencana Pengerjaan

### Solusi
Tambah satu tabel + satu kolom FK di migrasi baru, lalu perluas `mod-academic` dengan dua handler kurikulum dan satu validasi tambahan di `create_study_group`. Tidak menambah crate baru karena kurikulum masih bagian modul `academic`.

### Pendekatan Teknis
- `framework_type` divalidasi di Rust terhadap daftar 8 nilai dan oleh `CHECK` constraint di database (pertahanan berlapis; DB menolak nilai di luar daftar meski kode dilewati).
- `grading_scale_config` dikirim sebagai `serde_json::Value`; `ON CONFLICT (scope_id, name) DO NOTHING` dipakai untuk deteksi duplikat tanpa transaksi tambahan.
- FK rombel → kurikulum memakai `ON DELETE SET NULL` agar penghapusan kurikulum tidak memutus data rombel (penghapusan kurikulum belum diekspos sebagai endpoint, jadi perilaku ini hanya jaring pengaman).
- Query tetap menulis filter `scope_type`/`scope_id` eksplisit; RLS hanya lapisan kedua karena aplikasi terhubung sebagai owner tabel.

### File atau Modul yang Terdampak
| File | Perubahan |
|---|---|
| `backend/migrations/20261209000020_fase4_curriculum.sql` | Tabel `cur_curricula`, index, RLS, kolom `curriculum_id` |
| `backend/crates/modules/mod-academic/src/lib.rs` | DTO, `parse_framework_type`, handler kurikulum, validasi + `curriculum_id` pada rombel, unit test |
| `DESIGN.md`, `GLOSARIUM.md`, `docs/README.md`, task sebelumnya | dokumentasi |

### Tahapan Implementasi
- [x] Tulis migrasi dan jalankan (`APP_MODE=migrate`).
- [x] Implementasi handler kurikulum + penautan rombel.
- [x] Unit test validasi.
- [x] Jalankan fmt, clippy, test.
- [x] Perluas smoke test HTTP dan jalankan ulang end-to-end.
- [x] Perbarui dokumentasi.

### Risiko dan Dependensi
- Risiko: `CHECK` constraint dan validasi Rust harus diubah bersamaan bila daftar framework bertambah.
- Dependensi: migrasi `20261209000010_fase4_academic.sql` (kolom baru menempel pada `edu_study_groups`).

## 5. Progress Pengerjaan

### Sudah Dikerjakan
- [x] Migrasi `20261209000020_fase4_curriculum.sql` diterapkan: `cur_curricula` (`rowsecurity = t`), 2 index baru, kolom `edu_study_groups.curriculum_id` (nullable, uuid); `_sqlx_migrations` mencatat `20261209000020 | fase4 curriculum | t`.
- [x] Endpoint `GET/POST /api/v1/academic/curricula`; framework dinormalisasi (`merdeka` → `MERDEKA`), 8 nilai resmi.
- [x] `POST /academic/study-groups` menerima `curriculum_id` opsional, memvalidasi kepemilikan scope, dan `GET /study-groups` mengembalikan nilainya.
- [x] Unit test baru `normalizes_framework_types`; total 5 unit test `mod-academic` lulus.
- [x] Gate: fmt 0, clippy 0, `cargo test --workspace` 0.
- [x] Smoke test HTTP end-to-end diperluas menjadi 62 assertion, 0 gagal. Kasus baru: buat kurikulum + skala penilaian, framework huruf besar, duplikat 409, framework tidak dikenal 422, skala non-objek 422, default skala `{}`, daftar kurikulum, dan rombel dengan kurikulum lintas scope 404 + `curriculum_id` benar pada daftar rombel.
- [x] Dokumentasi diperbarui.

### Belum Dikerjakan
- [ ] `cur_competency_nodes` (pohon Fase/Elemen/CP/TP/KI/KD/Fan/Kitab/Unit-SKKNI/CPL/CPMK) dan `cur_p5_projects`.
- [x] `cur_teaching_modules` (modul ajar: CP/ATP/Prota/Promes/RPP/LKPD/Rubrik, terbit ke `lms_lessons`) — selesai di task 1796779819.
- [x] `grd_*` (komponen penilaian, skor, remedial) dan `rpt_*` (template + rapor) — selesai di task 1796779819.
- [x] `edu_schedules` + anti-bentrok + `edu_schedule_substitutions` (FR-EDU-05) — selesai di task 1796779819.
- [ ] Sisa modul Fase 4: `counseling`, `student_affairs`, `industry`, `library`, `boarding`, sidecar `face-recognition` dan `cbt-lan-node`. (`elearning` dan `cbt` selesai di task 1796779819.)
- [ ] Endpoint hapus/ubah untuk periode, tingkat, peminatan, rombel, dan kurikulum (saat ini hanya buat + baca + aktivasi periode, menyesuaikan pola minimal).
- [ ] Modul Fase 4 belum terdaftar di OpenAPI (`CoreApiDoc`) — butuh crate agregator.

## 6. Riwayat Pengerjaan

### 2026-12-09T01:13:12+07:00
- Aktivitas: Menambah mesin kurikulum dan penautan rombel.
- File atau Modul: `backend/migrations/20261209000020_fase4_curriculum.sql`, `mod-academic/src/lib.rs`, smoke test.
- Hasil: Migrasi sukses; 62 assertion smoke lulus; fmt/clippy/test exit 0; dokumentasi diperbarui.
- Status: COMPLETED