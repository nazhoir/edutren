# FASE 4 — STRUKTUR INTI MOD-ACADEMIC

## 1. Informasi Task

- Task ID: 1796752404
- Nama Task: Fase 4 — Struktur Inti Mod-Academic (Periode, Tingkat, Peminatan, Rombel, Anggota)
- Tanggal Dibuat: 2026-12-09T00:53:24+07:00
- Terakhir Dikerjakan: 2026-12-09T01:03:13+07:00
- Status: COMPLETED
- Prioritas: HIGH

## 2. Deskripsi Permasalahan

### Kondisi Saat Ini
Fase 0–3 sudah terimplementasi: 18 crate `mod-*` ada di `backend/crates/modules/`. Fase 4 (akademik 4 rumpun, LMS, CBT, BK, kesiswaan, industri, perpus, pesantren) belum punya satu pun tabel maupun crate. Di database hanya ada 54 tabel fase 1–3.

### Permasalahan
Tidak ada fondasi akademik sama sekali: belum ada periode akademik, tingkat, peminatan, rombel, maupun keanggotaan siswa di rombel. Semua modul Fase 4 lain (`elearning`, `cbt`, `teaching_modules`, `counseling`, `student_affairs`, `industry`, `boarding`) bergantung pada struktur ini.

### Penyebab
Fase 4 belum dimulai; `ModuleCode::Academic` sudah ada di enum 34 modul dan deklarasinya (`depends_on`: Students + Employees), tetapi crate dan tabelnya belum dibuat.

### Dampak
Tanpa struktur akademik: tidak mungkin membuat jadwal, penilaian, rapor, kelas LMS, bank soal per rombel, maupun sinkronisasi PDDIKTI. Endpoint `/api/v1/academic` belum ada sehingga aplikasi tidak bisa mengaktifkan modul `academic` secara bermakna.

### Hasil Analisis
- `edutren-shared/src/modules.rs:112` — `Academic` bergantung pada `Students` dan `Employees` (keduanya sudah ada).
- `docs/04-architecture/database-design.md:122-128` — nama tabel yang dirancang: `edu_grade_levels`, `edu_specializations`, `edu_study_groups` (`group_type`: `PRIMARY_HOMEROOM` | `ELECTIVE_MOVING_CLASS`), `edu_study_group_memberships` (unik 1 `PRIMARY_HOMEROOM` per peserta per periode), `edu_academic_periods`.
- `docs/03-requirements/functional-requirements.md:85` — FR-EDU-04 multi-level/peminatan/rombel/moving class.
- Tidak ada integration test harness di repo; verifikasi mengandalkan `cargo test` (unit) + smoke test HTTP nyata.

## 3. Fitur atau Target Pekerjaan

### Tujuan
Membuat fondasi akademik yang lengkap dan dapat dipakai modul Fase 4 berikutnya, dengan invarian data yang ditegakkan database.

### Fitur yang Akan Dibuat atau Diperbaiki
- CRUD baca/tulis periode akademik (+ aktivasi satu periode aktif per workspace).
- Tingkat/level (`edu_grade_levels`).
- Peminatan/jurusan (`edu_specializations`).
- Rombel/kelas (`edu_study_groups`) dengan tipe `PRIMARY_HOMEROOM` dan `ELECTIVE_MOVING_CLASS`, kuota, wali kelas opsional, peminatan opsional.
- Keanggotaan siswa di rombel (`edu_study_group_memberships`) dengan kuota dan invarian satu rombel induk per siswa per periode.
- Modul `mod-academic`, route `/api/v1/academic`, migrasi tabel + RLS.

### Perilaku yang Diharapkan
- Hanya satu periode `is_active` per workspace; aktivasi periode lain menonaktifkan yang lama dalam satu transaksi.
- Rombel tidak bisa melebihi `quota`; siswa tidak bisa masuk dua kali di rombel yang sama; siswa hanya boleh punya satu `PRIMARY_HOMEROOM` per periode (ditegakkan partial unique index, bukan hanya kode).
- Semua query difilter `scope_type` + `scope_id` aktif; data lintas lembaga tidak terlihat.
- Kode unik per workspace: nama periode, nama tingkat, kode peminatan, dan nama rombel per periode.

### Scope Pekerjaan
Termasuk: `mod-academic` (struktur inti) + migrasi `20261209000010_fase4_academic.sql`.
Tidak termasuk (dicatat di §5): `cur_curricula` + preset kurikulum, jadwal anti-bentrok (`edu_schedules`, FR-EDU-05), asesmen/nilai/rapor (FR-EDU-06), modul Fase 4 lainnya, dan UI web.

### Acceptance Criteria
- [x] Migrasi membuat 5 tabel (`edu_academic_periods`, `edu_grade_levels`, `edu_specializations`, `edu_study_groups`, `edu_study_group_memberships`), index, dan RLS, serta tercatat sukses di `_sqlx_migrations`.
- [x] Crate `mod-academic` terdaftar di workspace dan dipasang pada route `/api/v1/academic` dengan `module_guard(ModuleCode::Academic)`.
- [x] Endpoint: `GET/POST /periods`, `POST /periods/{id}/activate`, `GET/POST /grade-levels`, `GET/POST /specializations`, `GET/POST /study-groups`, `GET/POST /study-groups/{id}/members`, `DELETE /study-groups/{id}/members/{student_id}`.
- [x] Kuota rombel dan invarian satu rombel induk per periode ditolak dengan 409 dan kode galat yang jelas.
- [x] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, dan `cargo test --workspace` lulus.
- [x] Smoke test HTTP nyata: register → buat lembaga → aktifkan `academic` → buat periode/tingkat/rombel → daftarkan siswa → verifikasi status dan penolakan 409 (51 assertion lulus).
- [x] Dokumentasi diperbarui (`DESIGN.md`, `GLOSARIUM.md`, `docs/README.md`, task ini).

## 4. Solusi dan Rencana Pengerjaan

### Solusi
Tambah crate `mod-academic` mengikuti pola crate modul yang ada (`mod-students`): router tipis, DTO serde snake_case, query sqlx runtime dengan filter scope eksplisit, `begin_tenant_tx` untuk operasi tulis. Migrasi menambahkan tabel + partial unique index untuk invarian rombel induk.

### Pendekatan Teknis
- Invarian "satu rombel induk per siswa per periode" ditegakkan partial unique index pada kolom `primary_period_id` (diisi hanya saat rombel bertipe `PRIMARY_HOMEROOM`), sehingga aman terhadap request bersamaan. Kode tetap memberi pesan 409 yang ramah.
- Kuota rombel dicek di dalam transaksi dengan `SELECT ... FOR UPDATE` pada baris rombel.
- Operasi join diserialisasi per siswa dengan `pg_advisory_xact_lock` agar dua request bersamaan tidak lolos bersamaan.
- RLS: `ENABLE ROW LEVEL SECURITY` + policy `edutren_scope_allowed(scope_type, scope_id)` untuk semua tabel baru (pola migrasi `20261206000040_rls_modules.sql`). Query tetap memfilter scope eksplisit karena aplikasi terhubung sebagai owner tabel.

### File atau Modul yang Terdampak
| File | Perubahan |
|---|---|
| `backend/migrations/20261209000010_fase4_academic.sql` | 5 tabel baru + index + RLS |
| `backend/crates/modules/mod-academic/Cargo.toml` | crate baru |
| `backend/crates/modules/mod-academic/src/lib.rs` | router, DTO, handler, validasi, unit test |
| `backend/Cargo.toml` | daftar member workspace |
| `backend/bins/edutren-server/Cargo.toml` | dependensi `mod-academic` |
| `backend/bins/edutren-server/src/main.rs` | nest `/academic` + `module_guard(Academic)` |
| `backend/crates/modules/mod-time-off/src/lib.rs` | perbaikan lint clippy (collapse if) agar gate CI hijau |
| `backend/crates/modules/mod-wallet/src/lib.rs` | `#[allow(clippy::too_many_arguments)]` pada `pos_debit_tx` |
| `DESIGN.md`, `GLOSARIUM.md`, `docs/README.md` | dokumentasi arsitektur, istilah, indeks |

### Tahapan Implementasi
- [x] Tulis migrasi dan jalankan (`APP_MODE=migrate`).
- [x] Buat crate `mod-academic` + daftarkan di workspace dan bin.
- [x] Implementasi handler periode, tingkat, peminatan, rombel, anggota.
- [x] Pasang route + module guard.
- [x] Jalankan fmt, clippy, test.
- [x] Smoke test HTTP end-to-end pada DB pengembangan.
- [x] Perbarui dokumentasi.

### Risiko dan Dependensi
- Risiko: tabel `mod_employees`/`mod_students` dipakai sebagai FK; data uji harus ada di scope yang sama.
- Risiko: `pg_advisory_xact_lock` memakai hash 32-bit sehingga tabrakan hash hanya membuat lock bersama (lebih lambat), tidak membuat data salah.
- Dependensi: PostgreSQL 17 di container `edutren-db`; migrasi fase 1–3 sudah diterapkan.

## 5. Progress Pengerjaan

### Sudah Dikerjakan
- [x] Migrasi `20261209000010_fase4_academic.sql`: 5 tabel, 5 partial/unique index pendukung, 3 index query, RLS + policy; diterapkan dan tercatat `success = t` di `_sqlx_migrations`.
- [x] Crate `mod-academic` (router, 7 grup endpoint, DTO, validasi, 4 unit test) + didaftarkan di workspace dan `edutren-server`.
- [x] Route `/api/v1/academic` dengan `module_guard(ModuleCode::Academic)`.
- [x] Invarian database: index parsial `uq_edu_study_group_primary`; percobaan INSERT langsung via `psql` untuk siswa dengan rombel induk kedua ditolak `duplicate key value violates unique constraint "uq_edu_study_group_primary"`.
- [x] Perbaikan bug yang ditemukan smoke test: aktivasi periode memakai satu `UPDATE ... SET is_active = (id = $1)` sehingga memicu pelanggaran index parsial (HTTP 500) saat mengaktifkan kembali periode lama. Diganti dua langkah (nonaktifkan semua, lalu aktifkan target) di dalam transaksi yang sama.
- [x] Gate: `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace` exit 0.
- [x] Dua lint clippy lama (`mod-time-off`, `mod-wallet`) diperbaiki agar gate CI (`-D warnings`) benar-benar hijau.
- [x] Smoke test HTTP nyata terhadap server `:3020` di DB pengembangan: 51 assertion lulus, 0 gagal. Cakupan: registrasi, buat lembaga, aktivasi modul (dependensi ikut terpasang), periode (aktif/nonaktif/duplikat/rentang salah), tingkat, peminatan (kode dinormalisasi huruf besar), rombel (tipe salah, duplikat nama), join anggota (duplikat, kuota penuh, rombel induk kedua), moving class, daftar anggota, keluar, dan join ulang setelah keluar, serta 401 tanpa token.
- [x] Dokumentasi diperbarui.

### Belum Dikerjakan
- [x] Kurikulum (`cur_curricula`, multi-framework + `grading_scale_config`), penautan `curriculum_id` pada rombel — selesai di `docs/1796753592_FASE4_MESIN_KURIKULUM.md`.
- [ ] Jadwal anti-bentrok lintas unit + guru pengganti (`edu_schedules`, `edu_schedule_substitutions`, FR-EDU-05).
- [ ] Assessment engine, multi-rapor, dispensasi (FR-EDU-06).
- [ ] Sisa modul Fase 4: `teaching_modules`, `elearning`, `cbt` + sidecar LAN, `counseling`, `student_affairs`, `industry`, `library`, `boarding`, sidecar `face-recognition`.
- [ ] Modul Fase 4 belum didaftarkan ke OpenAPI (`CoreApiDoc`) karena `edutren-core` tidak boleh bergantung pada crate modul; perlu crate agregator dokumentasi. Modul fase 1–3 juga belum terdaftar (kondisi lama).
- [ ] UI web/mobile untuk struktur akademik belum ada (web baru punya shell + halaman modul generik).

## 6. Riwayat Pengerjaan

### 2026-12-09T00:53:24+07:00
- Aktivitas: Analisis fase berikutnya dan perancangan struktur inti `mod-academic`.
- File atau Modul: `docs/04-architecture/database-design.md`, `docs/03-requirements/functional-requirements.md`, `edutren-shared/src/modules.rs`.
- Hasil: Fase 0–3 selesai (18 crate); Fase 4 dimulai dari struktur akademik. Rencana dan acceptance criteria ditetapkan.
- Status: IN_PROGRESS

### 2026-12-09T00:57:00+07:00
- Aktivitas: Menulis migrasi Fase 4 dan crate `mod-academic`, mendaftarkan ke workspace/bin/route.
- File atau Modul: `backend/migrations/20261209000010_fase4_academic.sql`, `crates/modules/mod-academic/*`, `backend/Cargo.toml`, `bins/edutren-server/{Cargo.toml,src/main.rs}`.
- Hasil: `cargo check --workspace --all-targets` exit 0 setelah menambahkan dependensi `serde_json`.
- Status: IN_PROGRESS

### 2026-12-09T01:00:00+07:00
- Aktivitas: Menjalankan migrasi, memverifikasi tabel/index/RLS, dan menjalankan fmt/clippy/test.
- File atau Modul: `_sqlx_migrations`, `pg_tables`, `pg_indexes`.
- Hasil: Migrasi `20261209000010` `success = t`; 5 tabel `rowsecurity = t`; 15 index. fmt/test lulus. Clippy gagal karena dua lint lama (`mod-time-off`, `mod-wallet`), lalu keduanya diperbaiki; clippy ulang exit 0.
- Status: IN_PROGRESS

### 2026-12-09T01:01:00+07:00
- Aktivitas: Smoke test HTTP pertama.
- File atau Modul: `docs`-luar: `C:\Users\njs\AppData\Local\Temp\opencode\smoke-academic.ps1`.
- Hasil: Ditemukan bug nyata — mengaktifkan kembali periode lama gagal HTTP 500 karena partial unique index dievaluasi per baris dalam satu `UPDATE`. Perbaikan: dua langkah update terpisah dalam transaksi. Ditemukan juga bahwa handler modul mengembalikan 200 (bukan 201) sesuai konvensi crate lain; ekspektasi test disesuaikan.
- Status: IN_PROGRESS

### 2026-12-09T01:02:00+07:00
- Aktivitas: Menjalankan ulang smoke test setelah rebuild.
- File atau Modul: `mod-academic/src/lib.rs` (aktivasi periode).
- Hasil: 51 assertion lulus, 0 gagal. Bukti tambahan: INSERT langsung ke DB untuk rombel induk kedua ditolak oleh `uq_edu_study_group_primary`.
- Status: IN_PROGRESS

### 2026-12-09T01:03:13+07:00
- Aktivitas: Menjalankan ulang seluruh gate dan memperbarui dokumentasi.
- File atau Modul: `cargo fmt/clippy/test`, `DESIGN.md`, `GLOSARIUM.md`, `docs/README.md`, task ini.
- Hasil: fmt/clippy/test exit 0; dokumentasi sinkron dengan implementasi. Task selesai untuk scope struktur inti.
- Status: COMPLETED