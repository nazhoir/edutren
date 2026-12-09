# WP-1.3 — Pengikatan User ↔ Orang dan Identitas Swalayan

## Informasi Task
- ID: 1796813540
- WP: WP-1.3
- Tugas: T-016
- Status: DONE (rute portal dan endpoint pengikatan admin dicatat sebagai celah)
- Dibuat: 2026-12-09T17:32:20+07:00
- Agent/Pengembang: AI agent (OpenCode)

## Deskripsi Permasalahan
`employee_id`, `student_id`, dan `person_id` dibaca dari body/path tanpa memastikan pemanggil
adalah orang itu. Setelah WP-1.2 semua endpoint tulis ber-guard izin, tetapi `SELF_SERVICE`
masih dapat dipakai siapa pun yang punya izin tersebut untuk mengatasnamakan pegawai/siswa lain:
`expenses.create_claim`, `time_off.create_request`, `cbt.start_attempt`, `elearning.enroll`,
`library.log_read`, `student_affairs.cast_ballot`. `core_users.person_id` sudah ada tetapi tidak
dipakai; belum ada relasi wali → siswa.

## Fitur/Target
- [x] Relasi `core_guardianships(guardian_person_id, student_person_id)`.
- [x] Helper `AuthContext::current_person()`, `owns_employee(id)`, `guardian_of(student)`.
- [x] Endpoint swalayan memakai identitas dari token (`user_id` → `core_users.person_id`),
      bukan mempercayai body.
- [x] Penolakan eksplisit: `PERSON_NOT_LINKED` (akun belum diikat), `NOT_YOUR_RECORD`
      (orang lain), `STUDENT_NOT_FOUND` (di luar ruang kerja).
- [x] Uji unit untuk aturan "orang kosong tidak pernah cocok".

## Solusi & Rencana
1. Migrasi `backend/migrations/20261210000010_user_person_binding.sql`: tabel
   `core_guardianships` (PK gabungan, FK ke `core_persons`, `ON DELETE CASCADE`, cek
   wali ≠ siswa, indeks per siswa).
2. `postren-core/src/binding.rs` (modul baru, `pub mod binding`):
   - `same_person(actor, target)` — `None` tidak pernah cocok, termasuk `None == None`.
   - `linked_person` privat membaca `core_users.person_id`.
   - `current_person` → 403 `PERSON_NOT_LINKED` bila belum diikat.
   - `owns_employee` / `guardian_of` membatasi pencarian pada `scope_type`/`scope_id` token
     sehingga pegawai/siswa tenant lain tidak pernah cocok.
   - `require_self_student` → 404 bila siswa di luar scope, 403 bila bukan orang pemanggil.
3. Pasang pemeriksaan:
   - `mod-expenses::create_claim` dan `mod-time-off::create_request` memakai `owns_employee`
     setelah pengecekan keberadaan pegawai (404 lama dipertahankan).
   - `mod-cbt::start_attempt`, `mod-elearning::enroll`, `mod-library::log_read`,
     `mod-student-affairs::cast_ballot` memakai `require_self_student`.
4. Kompatibilitas: tidak ada perubahan bentuk request/response; hanya 403/404 untuk akun yang
   belum diikat atau menyebut orang lain.
5. Pembatalan: hapus migrasi baru dan `binding.rs`, buang pemanggilan di enam endpoint.

## Progress
### Sudah Dikerjakan
- Migrasi dibuat dan diterapkan ke `postren_dev` (`_sqlx_migrations` versi `20261210000010`);
  `\d core_guardianships` menunjukkan PK, dua FK, cek, dan indeks.
- Enam endpoint swalayan memakai identitas dari token.
- Unit test `binding::tests::unlinked_user_never_matches` lulus.

### Belum Dikerjakan (celah tercatat)
- Belum ada endpoint admin untuk mengisi `core_users.person_id`; sampai ada, akun baru akan
  ditolak `PERSON_NOT_LINKED` pada aksi swalayan. Pengisian saat ini lewat data/operasi admin.
- Belum ada rute portal wali/siswa, sehingga "wali hanya melihat anaknya" belum dapat diuji
  end-to-end. `module_guard` (`RouteAudience::Staff`) masih menolak wali di seluruh rute modul;
  `guardian_of` siap dipakai saat rute portal dibuat.
- `mod-time-off` membandingkan `employee_id` dengan `mod_attendance.person_id` (perbedaan
  employee vs person). Tidak diubah di WP ini; dicatat untuk T-022/T-023.
- Uji DB nyata untuk `owns_employee`/`guardian_of` belum ada (tidak ada fixture DB di suite);
  menunggu harness T-023.

## Bukti
- `cargo fmt --all -- --check` → exit 0 (setelah `cargo fmt --all`).
- `cargo check --workspace --all-targets` → exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings` → exit 0.
- `cargo test -p postren-core -j 1` → 17 lulus (termasuk binding), 0 gagal.
- `cargo test --workspace -j 1` → **146 lulus / 0 gagal / 117 suite** (WP-1.2: 145), exit 0.
- `APP_MODE=migrate cargo run --quiet --bin postren-server` → "PostgreSQL migrations
  verified", exit 0.
- `\d core_guardianships` pada `postren_dev` → tabel, PK, 2 FK, cek distinct, indeks siswa.
- `python tools/analysis/db_lint.py` → OK; `check_plan.py` → 129 tugas/46 WP, OK.

## Riwayat Pengerjaan
- 2026-12-09T17:32:20+07:00 — migrasi + helper + wiring enam endpoint; gerbang hijau.
