# Perbaikan Uji yang Gagal di Peran Produksi

## Informasi Task
- ID: 1798642800
- Tugas: permintaan pemilik (2026-12-30): kerjakan yang masih error
- Status: DONE
- Dibuat: 2026-12-30T22:00:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Akar Masalah dan Perbaikan

| Uji | Akar masalah | Perbaikan |
|---|---|---|
| `password_reset::an_admin_resets_people_of_the_school_but_not_above_it` | **Bug produk.** Login Google/Microsoft membuat keanggotaan dengan `scope_type` STUDENT atau GUARDIAN, tetapi kebijakan RLS `core_context_memberships` hanya mengenal FOUNDATION dan INSTITUTION. Peran `edutren_app` tidak melihat akun itu: hilang dari daftar pengguna, dan wali tidak menerima pemberitahuan. | Migrasi `20261230000157_portal_membership_visibility.sql` |
| `portal_and_shop::a_student_takes_an_exam_from_start_to_grade` (kadang gagal) | **Bug produk.** Simpan jawaban yang ditolak menahan kunci baris sampai transaksi yang dibuang selesai di-rollback di latar. `finish_overdue` melewati baris terkunci, sehingga ujian yang habis waktunya sesaat masih tampil berjalan. | `exam_room::open_attempt` me-rollback sebelum menjawab |
| `mfa_totp::tebakan_kode_mfa_dikunci_setelah_ambang_gagal` (kadang gagal) | `auth_policy` menurunkan ambang login bersama menjadi 3 saat suite berjalan bersamaan. | Kunci basis data `common::lock_security_settings` di `auth_policy`, `personal_data`, `mfa_totp` |
| `classes_and_own_records::portal_accounts_read_their_own_rows_by_name`, `crud_export::ekspor_dompet_memvaskan_uid_kartu` | Data uji membuat orang tanpa pemilik. Aplikasi selalu mengisinya (`edutren_ensure_person`). | Data uji diberi `owner_institution_id` |
| `portal_and_shop::consignors_are_paid_for_what_was_sold` | Uji membaca tabel tanpa konteks tenant. | Dibaca lewat `tenant::scope` |

## Uji Regresi
- `cross_tenant::role_aplikasi_melihat_akun_portal_lembaganya_saja`: gagal sebelum migrasi, juga pada koneksi superuser karena memakai `SET ROLE edutren_app`; sekaligus memastikan lembaga lain tidak melihatnya.
- Pemeriksaan `FOR UPDATE NOWAIT` 20 kali di uji ujian: gagal sebelum perbaikan.

## Gerbang dan Hasil
Lingkungan: PostgreSQL 16 lokal sementara (produksi 17).

| Pemeriksaan | Hasil |
|---|---|
| `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` | OK |
| Suite tenant penuh, superuser | 78/78 suite lulus |
| Suite tenant penuh, `edutren_app`/`edutren_migrator` | 78/78 suite lulus |
| `cargo test --workspace --exclude edutren-tenant-tests` | 0 gagal |
| `auth_policy`, `mfa_totp`, `personal_data`, `portal_and_shop` bersamaan, 3 kali | lulus semua |
| `make check` | OK |

## Uji Peran Produksi di CI (disetujui pemilik 2026-12-31)
- Job `backend-prod-roles` di `.github/workflows/ci.yml`: suite tenant dijalankan sebagai `edutren_app`, migrasi sebagai `edutren_migrator`. Peran dibuat oleh `infra/postgres/init-rls-roles.sh`, skrip yang sama dengan pemasangan Docker.
- Berjalan pada setiap perubahan backend, termasuk perubahan satu modul saja, dan pada perubahan `infra/postgres/`.
- Dicoba lokal dengan langkah yang sama di server PostgreSQL 16 baru: `cargo test -p edutren-tenant-tests --no-fail-fast` lulus semua. Dengan kebijakan RLS lama dipasang kembali, `password_reset` dan `cross_tenant` gagal seperti seharusnya.
- Belum dijalankan di GitHub: CI berjalan pada pull request atau push ke `main`.
