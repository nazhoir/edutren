# WP-1.2 — Guard Izin pada Seluruh Endpoint Tulis Modul

## Informasi Task
- ID: 1796812873
- WP: WP-1.2
- Tugas: T-012, T-013, T-014
- Status: DONE
- Dibuat: 2026-12-09T17:21:13+07:00
- Agent/Pengembang: AI agent (OpenCode)

## Deskripsi Permasalahan
Audit WP-0.2 mencatat 179 endpoint tulis pada crate modul; hanya 10 yang memanggil guard peran
(`approvals/decide`, `sign` ×2, `wallet` ×7). 169 sisanya hanya dilindungi autentikasi,
`module_guard` (menolak `PPDB_APPLICANT`), dan filter scope. Akibatnya anggota mana pun yang
punya modul aktif dapat membuat akun, tagihan, menandai tagihan lunas, memindahkan stok, atau
membayar klaim. C-01 di `docs/system-analysis/05-gap-and-recommendations.md`.

Prasyarat sudah tersedia dari WP-1.1: `Permission` (12 varian), `ROLE_GRANTS` sebagai sumber
tunggal, `require_permission`, dan `RouteAudience::Staff` pada `module_guard`.

## Fitur/Target
- [x] Setiap handler tulis di crate `mod-*` memanggil `require_permission` (atau `require_roles`
      yang sudah ada dan setara) sebagai pernyataan pertama di badan fungsi.
- [x] Pemetaan per domain mengikuti T-012/T-013/T-014 dan tabel §4.0.
- [x] Aksi swalayan (mengajukan cuti/klaim, mengikuti ujian, memilih, mencatat bacaan)
      memakai izin `SELF_SERVICE` yang boleh dimiliki staf maupun konteks portal.
- [x] `mod-approvals::decide` menolak pemohon yang menjadi penyetuju (BR-GOV-01).
- [x] Inventaris: kolom Guard tidak lagi `-` kecuali endpoint publik yang disengaja.
- [x] Dokumen dan gerbang (`endpoint_guards.json`) disinkronkan dengan keadaan kode.

## Solusi & Rencana
1. Tambah `Permission::SelfService` (izin ke-12) dan berikan ke seluruh role; portal tetap tidak
   mendapat izin staf. Tabel §4.0 dan `ROLE_GRANTS` diubah bersamaan, uji `role_grants_match_document`
   menjaga keduanya identik.
2. Petakan handler tulis per crate ke satu izin; terapkan lewat skrip sekali jalan yang menyisipkan
   `require_permission(&auth, Permission::X)?;` tepat setelah `{` badan fungsi. Handler yang sudah
   punya `require_roles`/`role_matches_step` dibiarkan (guard peran lebih dulu, bukan celah).
3. `mod-teaching-modules::submit` yang badan fungsinya hanya memanggil `transition(...)` diberi
   guard manual (`AcademicWrite`) karena skrip tidak menyentuh fungsi satu-baris.
4. `mod-assets`: `_auth` diganti `auth` agar guard dapat dibaca (tiga handler).
5. `mod-approvals`: `ApprovalState` membawa `requester_id`; `ensure_distinct_approver` menolak
   `requester_id == auth.user_id` dengan `SELF_APPROVAL_FORBIDDEN`/`BR-GOV-01`, plus uji unit.
6. `tools/analysis/inventory.py`: hitung `require_permission` sebagai guard agar angka inventaris
   mencerminkan kode.
7. Dokumen: §4.0 (tabel + `SELF_SERVICE`), §1.1, TASKS epic 1 + T-012..T-014, AGENTS §2,
   `05-gap` C-01, `SYSTEM_ANALYSIS`, `GUIDELINE` §5.1, `tools/analysis/README.md`.

### Pemetaan izin yang dipakai
| Domain | Izin |
|---|---|
| Keuangan: invoicing, accounting, payroll, pos, inventory, assets, wallet | `FINANCE_WRITE` |
| SDM: employees, recruitment, appraisals, time_off (saldo), id_cards, letters (buat) | `HR_WRITE` |
| Keputusan: time_off.decide, letters.sign_letter, teaching_modules.approve, journal.set_submission_status | `APPROVE` |
| Akademik: academic, attendance, boarding, higher_ed, students, elearning, cbt, library, industry, journal, repository, qa/lppm | `ACADEMIC_WRITE` |
| Bimbingan: counseling | `COUNSELING_WRITE` |
| Publikasi: website, blog, repository.set_item_status, teaching_modules.publish | `CONTENT_PUBLISH` |
| PDDIKTI | `MANAGE` |
| Swalayan: approvals.create/resubmit, expenses.create_claim, time_off.create_request, cbt.start/submit/log_anti_cheat, elearning.enroll, library.log_read, student_affairs.cast_ballot | `SELF_SERVICE` |
| Publik (tanpa auth) | `POST /public/sign/verify/{id}/check-file` |

### Kompatibilitas dan pembatalan
- Tidak ada perubahan bentuk API, hanya penolakan 403 untuk peran yang tidak berwenang.
- `require_roles` dan konstanta lama tetap ada; modul yang sudah memakainya tidak diubah.
- Pembatalan: hapus baris `require_permission` yang disisipkan dan `Permission::SelfService`;
  kembalikan `_auth` di `mod-assets` bila perlu.

## Progress
### Sudah Dikerjakan
- 162 guard disisipkan otomatis; 16 handler sudah ber-guard sebelumnya (sign, wallet, website,
  qa lama, teaching_modules) atau publik. Total 178/179 ber-guard.
- `mod-teaching-modules::submit` dan `mod-approvals::decide` ditangani manual seperti di atas.
- `Permission::SelfService` masuk `ALL`, `as_str`, `FromStr`, dan 20 baris `ROLE_GRANTS`.
- Baselines dan dokumen diperbarui; `endpoint_guards.json` ditulis ulang (179 entri).

### Belum Dikerjakan (sengaja, di luar WP ini)
- Identitas pelaku swalayan masih dari body/path: `expenses.create_claim`, `time_off.create_request`,
  `cbt.start_attempt`, `student_affairs.cast_ballot` belum memeriksa "itu benar orangnya".
  Pengikatan token ↔ pegawai/siswa/wali adalah T-016 (WP-1.3).
- Audit tulis tetap 6/179 (WP-2.4 / T-070).
- Uji endpoint nyata per peran (bukan lapisan izin) menunggu T-023; harness WP-1.1 menguji
  token → `AuthContext` → `require_permission`.
- `mod-wallet` (topup, debit, savings, dll.) tetap memakai `require_roles(FINANCE_ROLES)`;
  setara untuk tujuan C-01 dan tidak diubah agar tidak memperluas WP.

## Bukti
- `cargo fmt --all -- --check` → exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings` → exit 0.
- `cargo test --workspace -j 1` → **145 lulus / 0 gagal / 117 suite** (WP-1.1: 144); tambahan
  `requester_cannot_approve_own_request`.
- `python tools/analysis/inventory.py` → 303 endpoint-method, 179 tulis, **178 ber-guard**,
  5 tanpa scope, 6 diaudit.
- `python tools/analysis/gen_inventory_md.py` → `07-endpoint-inventory.md` 519 baris.
- `python tools/analysis/check_endpoint_guards.py` → 179 tulis / baseline 179 / 178 ber-guard, OK.
- `python tools/analysis/db_lint.py` → OK; `python tools/analysis/check_plan.py` → OK.
- Audit silang: setiap handler tulis diperiksa ulang — tidak ada yang tanpa guard di 300 karakter
  pertama badan fungsi; satu-satunya `-` adalah endpoint publik verifikasi tanda tangan.

## Riwayat Pengerjaan
- 2026-12-09T17:21:13+07:00 — guard dipasang, dokumen disinkronkan, seluruh gerbang hijau.
