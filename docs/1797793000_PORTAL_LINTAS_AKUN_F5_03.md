# F5.03 — Portal wali, peserta didik, dan guru (uji lintas akun)

- **Status**: SEBAGIAN. Penyaringan identitas di backend diuji lintas akun dan hijau. Cakupan fitur portal lengkap dan uji lintas akun di layar belum selesai.
- **Waktu**: 2026-12-21T01:56:40+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F5.03. Lingkup: informasi nilai, jadwal, presensi, tagihan, pengumuman, izin; tugas guru (presensi, nilai, jurnal mengajar). Kriteria: setiap portal hanya menampilkan data miliknya (uji lintas akun).

## Audit
- Rute portal web: `routes/student/*`, `routes/guardian/*`, `routes/teacher/*`. Peta rute di `lib/app/portalRoutes.ts`.
- Data portal dibaca lewat `/api/v1/portal/<modul>/...`. Identitas pelaku diambil dari token (`core_users.person_id`) oleh `edutren-core/src/portal_self.rs`, bukan dari input klien.
- Predikat siswa milik pelaku (`OWNED_STUDENT`): dirinya sendiri, atau anak yang terhubung lewat `core_guardianships`. Predikat pegawai (`OWNED_EMPLOYEE`): `person_id` sendiri.
- Sebelum tugas ini tidak ada uji lintas akun untuk portal.

## Yang dikerjakan
- Uji baru `backend/tests/tenant/tests/portal_owned_scope.rs` (`portal_hanya_menampilkan_siswa_milik_pelaku`). Empat pelaku di satu ruang kerja:
  - wali A hanya melihat anaknya;
  - wali B hanya melihat anaknya, dan tidak melihat anak wali A;
  - siswa mandiri hanya melihat dirinya;
  - akun tanpa hubungan tidak melihat siswa.
- Uji memanggil `portal_self::owned_student_ids`, jalur yang sama dengan endpoint portal. Uji berjalan dengan bypass tenant, jadi yang diuji adalah predikat kepemilikan, bukan RLS.

## Perintah dan hasil
- `infra/dev-db-test.sh`: basis data `edutren_test` siap.
- `infra/dev-test.sh cargo test -p edutren-tenant-tests --test portal_owned_scope`: **1 lulus, 0 gagal** (sebelum dan sesudah format).
- `infra/dev-rust.sh cargo fmt --all -- --check`: exit 0 setelah `cargo fmt -p edutren-tenant-tests`.
- `infra/dev-rust.sh cargo clippy -p edutren-tenant-tests --all-targets -- -D warnings`: exit 0.

## Belum dikerjakan
- **Cakupan fitur**: portal belum diaudit per fitur (nilai, jadwal, presensi, tagihan, pengumuman, izin, dan tugas guru). Belum ada uji untuk endpoint portal modul lain selain predikat siswa.
- **Uji lintas akun di layar**: butuh minimal akun wali, siswa, dan guru yang terhubung ke data uji. Dev hanya punya satu akun uji. Membuat akun dan data di dev perlu persetujuan pemilik.
- **Pegawai/guru**: predikat `OWNED_EMPLOYEE` belum diuji lintas akun.
- Uji HTTP end-to-end ke `/api/v1/portal/*` belum ada.
