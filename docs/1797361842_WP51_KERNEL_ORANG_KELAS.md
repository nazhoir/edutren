# WP-5.1 — Kernel orang dan kelas siswa dari rombel (T-223, T-102, T-101)

- Tanggal: 2026-12-16
- Milestone: M5
- Task: T-223, T-102, T-101
- Status: **SEBAGIAN** — kernel orang berjalan (peran, penjaminan `person_id`, aliran identitas, port `people.*`) dan kelas siswa mengikuti rombel; `person_id NOT NULL` belum dapat dipasang karena baris lama menunjuk ruang kerja yang sudah tidak ada.

## 1. Kernel orang (T-223/T-102)

Migrasi `20261210000056_person_kernel.sql`:

- **`core_person_roles`** — `person_id`, `role` (`STUDENT|EMPLOYEE|GUARDIAN|ALUMNI`), `scope_type/scope_id`, `organization_unit`, `valid_from/valid_to`; satu peran aktif per orang per ruang kerja (`uq_person_roles_active` parsial), RLS + `FORCE` dengan `edutren_scope_allowed`.
- **Backfill** `person_id` pada `mod_students`, `mod_employees`, `mod_applicants` lewat `edutren_ensure_person` (NIK + ruang kerja). Baris dengan `scope_id` yang tidak ada di `core_institutions`/`core_foundations` dilewati: profil tanpa pemilik tidak akan terlihat tenant mana pun (RLS) dan melanggar FK.
- **Trigger isi** `edutren_fill_person` (BEFORE INSERT pada siswa/pegawai): penulisan yang tidak mengisi `person_id` — termasuk jalur generik `/rows` — mendapat profil otomatis. Bila ruang kerjanya fiktif, baris ditulis seperti sebelumnya tanpa profil.
- **Trigger aliran identitas** `edutren_sync_person_identity` (AFTER UPDATE OF `full_name, birth_date, birth_place, gender`): perubahan nama/tanggal lahir di modul mengalir ke `core_persons` (T-102).
- **Trigger peran** `edutren_record_person_role` (AFTER INSERT/UPDATE OF `person_id`): mencatat peran `STUDENT`/`EMPLOYEE`; backfill peran untuk baris lama dari `created_at`.

`backend/crates/edutren-core/src/people.rs` — port `people.*` (K-23):

| Fungsi | Isi |
|---|---|
| `people::lookup` | `PersonSummary { person_id, full_name, foundation_id, institution_id }`; tanpa NIK, KK, telepon, alamat (BR-CARD-02) |
| `people::assert_role` | galat `403 PERSON_ROLE_MISSING` bila peran aktif tidak ada pada ruang kerja tersebut |

Keduanya menerima executor sqlx sehingga berjalan di dalam `begin_tenant_tx` (RLS berlaku).

## 2. Kelas siswa dari rombel (T-101)

- `20261210000057_students_grade_relation.sql`: trigger `trg_membership_grade` pada `edu_study_group_memberships` mengisi cache `mod_students.grade` dari rombel induk (`primary_period_id` terisi → `edu_study_groups → edu_grade_levels.name`); saat keanggotaan dilepas, cache dikosongkan.
- `20261210000058_grade_level_check.sql`: fungsi inti `edutren_grade_level_known(scope_type, scope_id, name)` agar `mod-students` dapat memeriksa nama tingkat kelas tanpa SQL lintas modul (db_lint).
- `mod-students`: `create` dan `import_students` menolak nama kelas yang bukan tingkat kelas terdaftar (`400 GRADE_UNKNOWN`); kelas lain diisi trigger saat siswa masuk rombel.

## 3. Uji

| Perintah | Hasil |
|---|---|
| `cargo test -p edutren-tenant-tests --test people_kernel -- --test-threads=1` | **5 lulus** |
| `cargo test -p edutren-tenant-tests --test billing --test crud_export --test split_groups_and_schedules --test wp24_data -- --test-threads=1` | 6 + 2 + 2 + 3 lulus (tanpa regresi pada penulisan siswa/pegawai tanpa `person_id`) |
| `cargo test -p edutren-core -p mod-students --lib -j 1` | 71 + 2 lulus |
| `cargo clippy --workspace --all-targets -j 1 -- -D warnings` | 0 |
| `cargo fmt --all -- --check` | 0 |
| `check_endpoint_guards.py` | 200/200 tulis, 177/177 baca |
| `db_lint.py` | OK (fungsi `edutren_grade_level_known` menggantikan SQL lintas modul) |
| `scope_lint.py` | 121 (baseline 122) |
| `check_plan.py` | 129/129 tugas, 46 WP |

Uji `people_kernel`:

- `semua_baris_ber_ruang_kerja_sah_punya_person_id` — 0 baris siswa/pegawai ber-ruang-kerja sah tanpa `person_id`.
- `penulisan_tanpa_person_id_mengisi_profil_dan_peran` — INSERT tanpa `person_id` (gaya `/rows`) mengisi profil; `lookup` mengembalikan identitas minimal; `assert_role(STUDENT)` lulus; `assert_role(EMPLOYEE)` → `PERSON_ROLE_MISSING`.
- `satu_orang_bisa_punya_beberapa_peran` — NIK sama pada siswa dan pegawai = satu orang dengan peran `EMPLOYEE` + `STUDENT`.
- `pembaruan_identitas_mengalir_ke_core_persons` — `UPDATE mod_students.full_name` terlihat di `core_persons`.
- `kelas_mengikuti_rombel_dan_teks_bebas_ditolak` — keanggotaan rombel induk mengisi `grade`, pelepasannya mengosongkan, `create` menolak `"VII A"` (`GRADE_UNKNOWN`) dan menerima `"KELAS-UJI"`.

## 4. Belum selesai

- **`person_id NOT NULL`** (T-223/T-102): data dev memuat siswa/pegawai dengan `scope_id` yang tidak ada di `core_institutions`/`core_foundations` (sisa uji/impor sebelum validasi scope). Memberi mereka profil ber-RLS tidak mungkin; `NOT NULL` menunggu profil data bersih di produksi (langkah "profil data" T-223).
- **`core_person_links`** (K-22/K-23) belum dibuat; identitas lintas lembaga untuk satu NIK tetap berupa baris `core_persons` terpisah per pemilik sampai T-255.
- **`people.assert_role` belum dipakai pada penulisan modul**: modul masih menyimpan `student_id`/`employee_id`, bukan `person_id`; penggantian kolom ada di T-222.
- **Peran `GUARDIAN`/`ALUMNI`** belum punya penulis; tabel peran sudah menerimanya.
- **Perubahan `scope_type/scope_id` tanpa perubahan `person_id`** tidak menutup peran lama (`shortcut:` di migrasi); ditutup bersama T-222.
- **Impor** belum memetakan nama rombel ke `edu_study_groups`; impor hanya menerima nama tingkat kelas terdaftar, rombel diisi setelahnya.
