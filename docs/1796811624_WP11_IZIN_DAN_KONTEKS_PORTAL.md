# WP-1.1 — Model Izin, Konteks Portal, dan Harness Uji Otorisasi

## Informasi Task
- ID: 1796811624
- WP: WP-1.1
- Tugas: T-010, T-011, T-015
- Status: DONE
- Dibuat: 2026-12-09T17:20:24+07:00
- Agent/Pengembang: AI agent (OpenCode)

## Deskripsi Permasalahan
Terverifikasi sebelum perubahan:
- `edutren-core/src/middleware.rs` hanya punya `require_roles` dengan pencocokan substring; tidak ada model izin (`Permission`) sehingga domain keuangan/SDM/akademik tidak dapat dibedakan dan tidak ada sumber tunggal role → izin.
- `module_guard` hanya menolak `PPDB_APPLICANT` (`has_restricted_role`); konteks `Guardian`/`Student` lolos ke seluruh rute modul staf, meskipun `require_roles` menolaknya untuk aksi tertentu.
- Tidak ada uji otorisasi berbasis token; satu-satunya gerbang adalah `tools/analysis/check_endpoint_guards.py` (statis, hanya endpoint tulis).
- Role string `GUARDIAN`/`STUDENT` sudah dipetakan di `auth/mod.rs:1313-1314`, tetapi belum ada izin eksplisit; `COUNSELOR` dan `PRINCIPAL` belum punya pemetaan izin.

## Fitur/Target
- [x] `enum Permission` + peta statis role → permission di satu berkas; `require_permission(&auth, Permission::X)`.
- [x] Konteks `Guardian`/`Student` hanya boleh `PORTAL_SELF`; izin staf ditolak `ROLE_NOT_ALLOWED`.
- [x] `module_guard` menerima `RouteAudience` (`Staff`/`Portal`); seluruh rute modul staf memakai `Staff` dan menolak konteks portal.
- [x] Tabel kanonik role → permission di `04-roles-permissions-api.md` §4.0; uji membaca tabel itu dan gagal bila berbeda dengan kode.
- [x] Harness uji token per peran (`backend/tests/authz`) memakai ekstraktor `AuthContext` asli; harapan ada di satu tabel `CASES`, tiap peran punya minimal satu izin diterima dan satu ditolak.
- [x] Role `COUNSELOR`, `PRINCIPAL`/`HEAD`/`KEPALA`, `GUARDIAN`, `STUDENT` punya pemetaan izin eksplisit.

## Solusi & Rencana
1. `edutren-core/src/permissions.rs`: `Permission` (11 varian), `ROLE_GRANTS`, `role_grants`, `require_permission`; superadmin melewati semua izin seperti `require_roles`.
2. `middleware.rs`: `RouteAudience::admits`; `module_guard` memeriksa audience **sebelum** scope/modul agar token wali tidak menyentuh DB modul.
3. 28 pemanggilan `module_guard` di `bins/edutren-server/src/main.rs` dan 1 di `module_host.rs` diberi `RouteAudience::Staff`.
4. Dokter: §4.0 tabel kanonik + catatan aturan portal; §1/§2 diperbarui ke keadaan kode.
5. Harness: crate `backend/tests/authz` (dev-dependencies) dengan router uji `/perm/{permission}`, token HS256 nyata, 12 kasus peran.
6. Kompatibilitas: `require_roles` dan konstanta lama tetap ada; tidak ada perubahan endpoint/API. `module_guard` hanya menambah satu argumen.
7. Pembatalan: hapus `permissions.rs` dan crate uji, kembalikan `module_guard` ke tanda tangan lama.

## Progress
### Sudah Dikerjakan
- Semua target di atas.
- Daftar endpoint portal: **belum ada satu pun endpoint modul portal** di kode. `RouteAudience::Portal` disiapkan untuk rute swalayan yang direncanakan (tagihan anak, rapor, absensi, kartu, dompet sendiri); pengikatan identitas wali → siswa adalah T-016 (WP-1.3). Saat ini `GET /auth/me` satu-satunya endpoint swalayan, dan tidak memakai `module_guard`.

### Belum Dikerjakan
- Pemasangan `require_permission` pada 169 endpoint tulis yang masih tanpa guard: WP-1.2 (T-012–T-014), per domain.
- Sapuan endpoint nyata per peran (bukan hanya lapisan izin) membutuhkan data uji per modul; harness saat ini menguji decode token → `AuthContext` → `require_permission`. Gerbang "endpoint baru wajib punya baris harapan" tetap dijaga `check_endpoint_guards.py`.
- Filter "wali hanya anaknya" dan "pegawai hanya datanya sendiri" menunggu T-016/T-021.

## Riwayat Pengerjaan
- 2026-12-09T17:20:24+07:00 — `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0.
- 2026-12-09T17:20:24+07:00 — `cargo test --workspace -j 1` → **144 lulus / 0 gagal / 117 suite** (baseline WP-0.2: 133/114); tambahan: 6 uji `permissions`, 2 uji `RouteAudience`, 3 uji harness.
- 2026-12-09T17:20:24+07:00 — `cargo test -p edutren-authz-tests -j 1` → 3 lulus: `role_matrix_is_enforced`, `every_case_expects_both_outcomes`, `missing_token_is_unauthorized`.
- 2026-12-09T17:20:24+07:00 — `python tools/analysis/inventory.py` + `check_endpoint_guards.py` → 179 endpoint tulis, baseline 179, ber-guard 10, exit 0; `check_plan.py` exit 0.
- 2026-12-09T17:20:24+07:00 — `grep module_guard` → 28 pemanggilan di `main.rs` + 1 di `module_host.rs`, semuanya `RouteAudience::Staff`.
