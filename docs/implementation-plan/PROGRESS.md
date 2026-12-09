# PROGRESS — Status Paket Kerja

Satu-satunya tempat status WP. Diperbarui di akhir setiap sesi kerja (03-AGENT-WORKFLOW §5).

Status: `TODO` · `IN_PROGRESS` · `BLOCKED` (sebutkan penghalang) · `REVIEW` (kode selesai, menunggu tinjauan/keputusan) · `DONE` (gate lulus, bukti di task file).

Aturan: satu WP `IN_PROGRESS` per agent; WP baru dimulai hanya bila WP prasyarat (00-MASTER-PLAN §3) `DONE` atau tercatat alasannya di kolom Catatan.

## Milestone Aktif

**M2 — Integritas Alur Kerja** — berjalan. WP-2.1 dan WP-2.2 selesai; berikutnya **WP-2.3** (T-050, T-051, T-052).

## Status WP

| WP | Milestone | Tugas | Status | Task file | Catatan |
|---|---|---|---|---|---|
| WP-0.1 | M0 | T-001, T-002 | DONE | [1796808022](../1796808022_WP01_GITIGNORE_RAHASIA_ARTEFAK.md) | D-12 terlaksana (arsip 147 entri); K-01 terlaksana; git `5360b78`, gitleaks bersih |
| WP-0.2 | M0 | T-000, T-123 | DONE | [1796809734](../1796809734_WP02_BASELINE_DAN_CI.md) | Baseline 133 test lulus; gerbang guard endpoint tulis aktif (`endpoint_guards.json`) |
| WP-0.3 | M0 | T-003 | DONE | [1796809735](../1796809735_WP03_SWAGGER_HEADER_BATAS_BODY.md) | Produksi: Swagger 404, body 3 MiB → 413, timeout 60 dtk, header keamanan |
| WP-0.4 | M0 | T-104, T-124, T-200 | DONE | [1796810079](../1796810079_WP04_DOKUMENTASI_DAN_MANIFEST.md) | Dokumentasi akar sinkron 34 kode modul; skema manifest v1 punya lokasi tetap + kebijakan versi |
| WP-0.5 | M0 | T-220, T-226 | DONE | [1796810080](../1796810080_WP05_HUTANG_FK_DAN_LINT_DB.md) | Daftar hutang beku (45 FK, 21 SQL lintas modul); `db_lint.py` di CI |
| WP-1.1 | M1 | T-010, T-011, T-015 | DONE | [1796811624](../1796811624_WP11_IZIN_DAN_KONTEKS_PORTAL.md) | `Permission` + `require_permission`; 29 rute modul staf menolak konteks wali/siswa; harness 12 kasus peran |
| WP-1.2 | M1 | T-012, T-013, T-014 | DONE | [1796812873](../1796812873_WP12_GUARD_ENDPOINT_TULIS.md) | 178/179 endpoint tulis ber-guard; sisa endpoint publik; SELF_SERVICE + tolak self-approval; identitas swalayan menunggu T-016 |
| WP-1.3 | M1 | T-016 | DONE | [1796813540](../1796813540_WP13_PENGIKATAN_USER_ORANG.md) | `core_guardianships` + helper `owns_employee`/`guardian_of`; 6 endpoint swalayan memakai identitas token; endpoint pengikatan admin & rute portal dicatat sebagai celah |
| WP-1.4 | M1 | T-022, T-023 | DONE | [1796814984](../1796814984_WP14_SCOPE_DAN_UJI_TENANT.md) | Predikat scope pada 9 UPDATE + helper baca 14 modul; gerbang `scope_lint.py` (125 pembacaan ulang dibekukan); crate uji lintas tenant 2 uji di CI; matriks penuh endpoint dicatat sebagai celah |
| WP-1.5 | M1 | T-020, T-021 | DONE | [1796842331](../1796842331_WP15_RLS_DAN_KONTEKS_TENANT.md) | `postren_app` (non-owner, NOBYPASSRLS) + `postren_migrator`; FORCE RLS 129 tabel; `MIGRATION_DATABASE_URL`; konteks tenant per checkout dari token; bypass publik eksplisit; jalur sidecar belum dijalankan end-to-end (celah tercatat) |
| WP-1.6 | M1 | T-290 (bagian A), T-296, T-122 | DONE (T-296 parsial) | [1796818404](../1796818404_WP16_SIDECAR_SYSTEMD_GUARD.md) | Sidecar `env_clear` tanpa `JWT_*`, soket Unix + UID peer, identitas Ed25519; unit gateway diperkeras (cgroup/IP menunggu manifest WP-3.1 + host Linux); `module_guard` tanpa tulis |
| WP-1.7 | M1 | T-060, T-061, T-062, T-063 | DONE (uji runtime browser tercatat) | [1796818967](../1796818967_WP17_SESI_TOKEN_RATELIMIT_IP.md) | Cookie `HttpOnly` dari proksi, token tidak ke JS; `token_version` + logout mencabut; lockout login 429 + PIN dompet beku; `TRUSTED_PROXIES` |
| WP-2.1 | M2 | T-030, T-031, T-032, T-034, T-035 | DONE | [1796845732](../1796845732_WP21_OUTBOX_APPROVAL.md) | Outbox tahan lama (`FOR UPDATE SKIP LOCKED`, backoff, dead-letter) + worker gateway; efek keputusan `expenses`/`employees`/`time_off` idempoten; kategori default modul; `POST /approvals/{id}/cancel`; cuti lewat engine approval + guard `status='PENDING'` |
| WP-2.2 | M2 | T-033, T-040, T-041, T-042, T-043 | DONE | [1796822443](../1796822443_WP22_BILLING_INTEGRITY.md) | `mod_invoice_payments` + kunci baris `FOR UPDATE` dan idempotensi; rute portal wali `GET /portal/invoicing`; mandat auto-debit + satu transaksi; void/credit note lewat approval `INVOICE_ADJUSTMENT` + outbox; klaim `REIMBURSED_IN_PAYROLL` |
| WP-2.3 | M2 | T-050, T-051, T-052 | TODO | — | K-19: tambah `counselor_user_id` + `bk_case_access` |
| WP-2.4 | M2 | T-070, T-100, T-103, T-105 | TODO | — | K-20: `fine_amount_minor` (expand–migrate–contract) |
| WP-3.1 | M3 | T-215, T-201, T-202, T-203, T-204, T-205 | TODO | — | — |
| WP-3.2 | M3 | T-210, T-212, T-245, T-121, T-120 | TODO | — | K-06: satu modul Academic, profil per rumpun |
| WP-3.3 | M3 | T-280, T-211, T-281, T-282 | TODO | — | — |
| WP-3.4 | M3 | T-213, T-216 | TODO | — | D-03 |
| WP-3.5 | M3 | T-080, T-081, T-082 | TODO | — | — |
| WP-4.1 | M4 | T-294 | TODO | — | — |
| WP-4.2 | M4 | T-304, T-291, T-292, T-293 | TODO | — | — |
| WP-4.3 | M4 | T-298, T-303, T-299, T-125 | TODO | — | D-10 |
| WP-4.4 | M4 | T-217 | TODO | — | D-03 |
| WP-4.5 | M4 | T-126 | TODO | — | — |
| WP-5.1 | M5 | T-102, T-223, T-101 | TODO | — | K-22, K-23 |
| WP-5.2 | M5 | T-221, T-224 | TODO | — | — |
| WP-5.3 | M5 | T-222 (+ T-290 bagian B) | TODO | — | D-09 |
| WP-5.4 | M5 | T-225, T-214, T-227 | TODO | — | D-07 |
| WP-6.1 | M6 | T-230, T-231, T-232 | TODO | — | — |
| WP-6.2 | M6 | T-247, T-240, T-241, T-243, T-242, T-244, T-246 | TODO | — | D-05: spike T-247 + OpenID Conformance Suite |
| WP-7.1 | M7 | T-250, T-251, T-252 | TODO | — | — |
| WP-7.2 | M7 | T-255, T-254 | TODO | — | — |
| WP-7.3 | M7 | T-253 | TODO | — | — |
| WP-8.1 | M8 | T-260, T-261, T-110, T-264 | TODO | — | — |
| WP-8.2 | M8 | T-262, T-263, T-233, T-234 | TODO | — | — |
| WP-8.3 | M8 | T-111 | TODO | — | — |
| WP-8.4 | M8 | T-112, T-113 | TODO | — | — |
| WP-9.1 | M9 | T-270, T-272, T-273 | TODO | — | D-08 |
| WP-9.2 | M9 | T-271, T-274, T-275 | TODO | — | — |
| WP-10.1 | M10 | T-090, T-091 | TODO | — | K-21: verifikasi nilai tarif ke sumber resmi |
| WP-10.2 | M10 | T-045, T-046, T-092, T-044 | TODO | — | K-10: pilih penyedia (kontrak bisnis) |
| WP-10.3 | M10 | T-053 | TODO | — | — |
| WP-11.1 | M11 | T-295, T-297 | TODO | — | — |
| WP-11.2 | M11 | T-301, T-302 | TODO | — | — |

## Log Sesi (append-only, terbaru di bawah)

| Waktu (+07:00) | Agent/Orang | WP | Ringkasan | Task file |
|---|---|---|---|---|
| 2026-12-09 | Claude (perencanaan) | — | Audit sistem (`docs/system-analysis/`), rencana implementasi M0–M11, GUIDELINE revisi 2, alat `tools/analysis/` | `docs/1796800793_RENCANA_PERBAIKAN_DAN_PENYESUAIAN_KODE.md` |
| 2026-12-09 | Claude (keputusan) | — | Pemilik mendelegasikan keputusan terbuka; D-03, D-05, D-07..D-10, D-12, K-01, K-06, K-10, K-19..K-23 diputuskan di DECISIONS.md | `docs/1796800793_RENCANA_PERBAIKAN_DAN_PENYESUAIAN_KODE.md` |
| 2026-12-09T16:20:22+07:00 | AI agent | WP-0.1 | `.gitignore` root, gitleaks CI, rotasi JWT+DB (backend & self-hosted), artefak 207 MB dipindah ke backup luar repo, `frontend/postren` diarsip+hapus, git init `5360b78` | `docs/1796808022_WP01_GITIGNORE_RAHASIA_ARTEFAK.md` |
| 2026-12-09T16:48:54+07:00 | AI agent | WP-0.2 | Baseline: 133 test lulus/0 gagal, 36 migrasi dari DB kosong, frontend build hijau; CI audit/analysis/guard/smoke; fix clippy `manual_contains` | `docs/1796809734_WP02_BASELINE_DAN_CI.md` |
| 2026-12-09T16:48:54+07:00 | AI agent | WP-0.3 | Swagger hanya non-produksi (404 di produksi), body limit 2 MiB (413), timeout 60 dtk (408), header keamanan gateway + CSP web | `docs/1796809735_WP03_SWAGGER_HEADER_BATAS_BODY.md` |
| 2026-12-09T16:54:40+07:00 | AI agent | WP-0.4 | GLOSARIUM/BRD/PRD/SRS/arsitektur disinkronkan ke 34 kode modul; status fase; lokasi tetap + kebijakan versi skema manifest v1 | `docs/1796810079_WP04_DOKUMENTASI_DAN_MANIFEST.md` |
| 2026-12-09T16:54:40+07:00 | AI agent | WP-0.5 | Daftar hutang modularitas DB dibekukan (45 FK, 21 SQL, 5 tanpa RLS, 129 tanpa FORCE, 0 uang pecahan, 4 migrasi campur); `db_lint.py` di CI; uji negatif lulus | `docs/1796810080_WP05_HUTANG_FK_DAN_LINT_DB.md` |
| 2026-12-09T17:20:24+07:00 | AI agent | WP-1.1 | `Permission`/`ROLE_GRANTS`/`require_permission`; `RouteAudience` pada `module_guard` (29 rute staf); tabel §4.0 diuji identik dengan kode; harness 12 kasus peran di `backend/tests/authz`; 144 test lulus | `docs/1796811624_WP11_IZIN_DAN_KONTEKS_PORTAL.md` |
| 2026-12-09T17:21:13+07:00 | AI agent | WP-1.2 | 162 guard disisipkan + 16 sudah ada = 178/179 endpoint tulis; Permission::SelfService; SELF_APPROVAL_FORBIDDEN; inventaris & dokumen sinkron | docs/1796812873_WP12_GUARD_ENDPOINT_TULIS.md |
| 2026-12-09T17:32:20+07:00 | AI agent | WP-1.3 | Migrasi `core_guardianships`; `AuthContext::{current_person,owns_employee,guardian_of,require_self_student}`; 6 endpoint swalayan tidak lagi percaya body | `docs/1796813540_WP13_PENGIKATAN_USER_ORANG.md` |
| 2026-12-09T17:58:00+07:00 | AI agent | WP-1.4 | Scope pada query berbasis ID + gerbang `scope_lint.py`; harness `tests/tenant` (tagihan & stok lintas tenant) | `docs/1796814984_WP14_SCOPE_DAN_UJI_TENANT.md` |
| 2026-12-09T18:52:11+07:00 | AI agent | WP-1.5 | Role DB non-owner + FORCE RLS + konteks tenant per koneksi (pool GUC), installer/compose dua role, uji role aplikasi 0 baris, database kosong 38 migrasi | `docs/1796842331_WP15_RLS_DAN_KONTEKS_TENANT.md` |
| 2026-12-09T19:13:24+07:00 | AI agent | WP-1.6 | Sidecar `env_clear` tanpa `JWT_*`, soket Unix + UID peer, identitas Ed25519 gateway→modul; unit gateway diperkeras (cgroup/IP menunggu manifest) | `docs/1796818404_WP16_SIDECAR_SYSTEMD_GUARD.md` |
| 2026-12-09T19:22:47+07:00 | AI agent | WP-1.7 | Cookie `HttpOnly` dari proksi (token tidak ke JS), `token_version`+logout mencabut, lockout login 429, PIN dompet beku, `TRUSTED_PROXIES` | `docs/1796818967_WP17_SESI_TOKEN_RATELIMIT_IP.md` |
| 2026-12-09T19:56:00+07:00 | AI agent | WP-2.1 | Worker outbox (klaim SKIP LOCKED, backoff, dead-letter), handler keputusan `expenses`/`employees`/`time_off`, kategori default, cancel approval, cuti terkunci status | `docs/1796845732_WP21_OUTBOX_APPROVAL.md` |

| 2026-12-09T21:39:37+07:00 | AI agent | WP-2.2 | Pembayaran tagihan atomik + idempoten, riwayat pembayaran, akses wali portal, mandat auto-debit satu transaksi, void/credit note ber-approval, klaim reimburse payroll; gate 162 test lulus (122 suite) | `docs/1796822443_WP22_BILLING_INTEGRITY.md` |
