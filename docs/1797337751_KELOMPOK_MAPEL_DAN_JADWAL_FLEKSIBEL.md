# Pembagian Kelompok Mapel Per Guru (1 Kelas Rapor) & Jadwal Fleksibel Bergantian

**Tanggal:** 2026-12-15 (`1797337751`)  
**Cakupan:** Dukungan 1 mapel dalam 1 kelas dengan pembagian siswa antar guru tanpa memecah kelas rapor, serta jadwal pelajaran bergantian / siklus N-pekan atau tanggal tertentu yang fleksibel.

## 1. Masalah & Keputusan Desain

1. **Kasus 1 — 1 mapel, >1 guru dengan pembagian siswa (rapor & peringkat tetap 1 kelas):**
   - `study_group_id` tetap menunjuk rombel induk (`PRIMARY_HOMEROOM`), sehingga `grd_components`, `grd_scores`, dan `rpt_cards` (rapor serta peringkat kelas) tetap menyatu dalam satu kelas.
   - Pembagian kelompok siswa diikat ke `edu_teaching_assignments` (`group_label` + tabel `edu_teaching_group_members`), sehingga tiap mapel dalam kelas yang sama dapat memiliki pembagian siswa yang berbeda.
2. **Kasus 2 — 2+ mapel berbeda bergantian pada jam yang sama secara fleksibel:**
   - Mendukung 3 mode pada `edu_schedules`: `EVERY_WEEK` (setiap pekan), `CYCLE` (siklus 1..52 pekan dengan array `active_weeks` dan `cycle_anchor_date` opsional, mis. siklus 2 pekan `[1]` vs `[2]`, atau siklus 3–4 pekan), dan `CUSTOM_DATES` (daftar tanggal khusus `specific_dates`), plus `week_label`.

## 2. Perubahan Kode

- **Migrasi:** [20261210000047_academic_split_groups_and_flexible_schedules.sql](backend/migrations/20261210000047_academic_split_groups_and_flexible_schedules.sql)
  - Tambah `edu_teaching_assignments.group_label` (`VARCHAR(40)`).
  - Buat tabel `edu_teaching_group_members` (`assignment_id`, `student_id`) ber-RLS + `FORCE ROW LEVEL SECURITY` tanpa FK lintas modul baru (`db_lint` bersih).
  - Tambah `edu_schedules.{assignment_id, schedule_mode, cycle_length, active_weeks, cycle_anchor_date, specific_dates, week_label}`.
  - Ganti constraint `ex_edu_schedule_teacher` / `ex_edu_schedule_group` dengan fungsi & trigger PostgreSQL (`edu_schedule_matches_date`, `edu_schedule_periods_overlap`, `edu_schedule_students_overlap`, `edu_enforce_schedule_no_conflict`, `edu_enforce_group_member_disjoint`) menggunakan `pg_advisory_xact_lock` dan `SQLSTATE '23P01'`.
- **Backend:**
  - [mod-academic/src/lib.rs](backend/crates/modules/mod-academic/src/lib.rs): perbarui `list_schedules` (`?date=&employee_id=`), `create_schedule` (`starts_at`/`starts_minute`, mode & siklus, `assignment_id`), `portal_schedules` (filter anggota kelompok & `?date=`), serta tambah `POST /academic/teaching-assignments`, `GET /academic/teaching-assignments/{id}/members`, `PUT /academic/teaching-assignments/{id}/members`.
  - [generic_crud.rs](backend/crates/postren-core/src/generic_crud.rs), [writable_columns.rs](backend/crates/postren-core/src/writable_columns.rs), [refs.rs](backend/crates/postren-core/src/refs.rs): izinkan CRUD & rujukan `/api/v1/refs/teaching-assignments`, tangani `23P01` sebagai `409 Conflict`.
- **Frontend (aplikasi nyata + `/demo`):**
  - [schedule.ts](frontend/apps/web/src/lib/demo/core/schedule.ts), [labels.ts](frontend/apps/web/src/lib/demo/core/labels.ts), [titles.ts](frontend/apps/web/src/lib/demo/data/titles.ts), [education.ts](frontend/apps/web/src/lib/demo/modules/education.ts), [adapter.ts](frontend/apps/web/src/lib/app/adapter.ts), [form.ts](frontend/apps/web/src/lib/app/form.ts), [capabilities.ts](frontend/apps/web/src/lib/app/capabilities.ts), [schema.generated.ts](frontend/apps/web/src/lib/demo/data/schema.generated.ts).
  - [TimetableGrid.svelte](frontend/apps/web/src/lib/demo/widgets/TimetableGrid.svelte), [TakeAttendance.svelte](frontend/apps/web/src/lib/demo/pages/guru/TakeAttendance.svelte), [ctx.ts](frontend/apps/web/src/lib/demo/pages/guru/ctx.ts), [MerdekaGradebook.svelte](frontend/apps/web/src/lib/demo/widgets/MerdekaGradebook.svelte), [GradebookGrid.svelte](frontend/apps/web/src/lib/demo/widgets/GradebookGrid.svelte), [foundation.ts](frontend/apps/web/src/lib/demo/data/seed/foundation.ts) (contoh `Kelompok A`/`Kelompok B` di SMA X-1 dan jadwal bergantian `Translation`/`Tarjamah` di Madin).
- **Uji DB:** [split_groups_and_schedules.rs](backend/tests/tenant/tests/split_groups_and_schedules.rs).
- **Dokumen modul:** [academic.md](docs/modules/academic.md), [README.md](docs/modules/README.md), [endpoint_guards.json](tools/analysis/endpoint_guards.json).

## 3. Verifikasi & Gate

- `python tools/analysis/gen_module_specs.py --check`: `35/35 modul; 0 masalah` (exit 0).
- `python tools/analysis/check_endpoint_guards.py`: `200/200` endpoint tulis teraudit & ber-guard, `176/176` endpoint baca ber-guard (`OK`).
- `python tools/analysis/db_lint.py`: `Status: OK` (0 pelanggaran baru).
- `python tools/analysis/scope_lint.py`: `Status: OK` (`121` temuan < baseline `122`).
- `python tools/analysis/fkscan.py`: `226` tabel, `0` unmapped (exit 0).
- `python tools/analysis/check_plan.py`: `129/129` tugas, `46` WP (`OK`).
- `python docs/system-analysis/specs/validate_manifests.py`: `OK` (`6/6` manifest valid; 1 peringatan placeholder sha256 `pddikti_connector` lama).
- `bun run check-types` (`frontend/`): `5 successful, 5 total`, `0 errors, 0 warnings`.
- `bun run build` (`frontend/`): `2 successful, 2 total`, exit 0.
- `cargo fmt --all -- --check` (`backend/`): exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings` (`backend/`): exit 0.
- `cargo test -p postren-tenant-tests --test split_groups_and_schedules`: `2 passed; 0 failed` (pada `postren-db` port 5434).
- `cargo test --workspace` (`backend/`): `134` suite test `ok`, `0` gagal, exit 0.
