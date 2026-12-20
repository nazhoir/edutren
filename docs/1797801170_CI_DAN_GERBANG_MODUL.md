# CI tidak berjalan dan tiga endpoint tulis lolos gerbang guard/audit

## Informasi Task
- ID: 1797801170
- Tugas: permintaan pemilik (perbaiki dan kembangkan aplikasi utama)
- Keputusan terkait: —
- Status: DONE
- Dibuat: 2026-12-21T04:12:50+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `fix/ci-gerbang-modul`)

## Deskripsi Permasalahan
1. `.github/workflows/ci.yml:83`: nama langkah `Language gate: English routes, ...` berisi `: ` tanpa tanda kutip, sehingga YAML tidak valid. GitHub menolak seluruh workflow (run `.github/workflows/ci.yml` pada `main` gagal tanpa satu job pun). Akibatnya tidak ada gerbang CI yang berjalan sejak langkah itu ditambahkan.
2. `tools/analysis/inventory.py`: pola rute hanya mengenali `get(h)`, `post(h)`, dst. Rute yang ditulis `axum::routing::patch(h)` atau `axum::routing::delete(h)` tidak masuk inventaris, sehingga lolos `check_endpoint_guards.py`. Tiga rute terdampak:
   - `PATCH /academic/periods/{id}` (`mod-academic/src/lib.rs`, `update_period`)
   - `DELETE /academic/study-groups/{id}/members/{student_id}` (`leave_group`)
   - `DELETE /courses/programs/{id}` (`mod-courses/src/lib.rs`, `delete_program`)
3. `leave_group` tidak memanggil `require_permission`: pengguna mana pun yang masuk ke ruang kerja dapat mengeluarkan siswa dari rombel. Handler juga menulis lewat `state.pool`, bukan transaksi tenant.
4. `scope_lint.py` gagal (regresi 1 di `mod-academic`): subkueri kursor keyset di `list_periods` membaca `edu_academic_periods WHERE id = $4` tanpa predikat scope.
5. Artefak hasil generator tertinggal dari kode (CI memeriksa ini): OpenAPI `academic`, `courses`, `module_openapi_paths.json`, `capabilities.ts`, `writable_columns.rs`, Lampiran A `docs/modules/academic.md`, laporan `docs/modules/conformance.md` (2 modul gagal).

## Fitur/Target
- [x] Workflow CI valid YAML
- [x] Inventaris mengenali `axum::routing::<metode>(h)`; tiga rute masuk baseline setelah ditinjau
- [x] `leave_group` ber-guard `AcademicWrite` dan memakai transaksi tenant
- [x] Subkueri kursor `list_periods` ber-scope
- [x] Semua artefak generator diperbarui; semua gerbang analisis lulus
- [x] Uji regresi izin `leave_group`

## Solusi & Rencana
- Tanpa menghapus kode atau komentar; hanya menambah guard, transaksi, predikat scope, komentar, dan uji.
- Tanpa migrasi baru.
- Pembatalan: revert commit cabang ini.

## Progress
### Sudah Dikerjakan
- Perbaikan di atas, uji baru `backend/tests/tenant/tests/study_group_leave.rs`.
- Uji mutasi: guard `require_permission` di `leave_group` dihapus sementara, uji baru gagal (`PERMISSION_DENIED` tidak muncul); dikembalikan, uji lulus.
### Belum Dikerjakan
- Lingkungan uji sesi ini memakai PostgreSQL 16 (CI memakai 17). Uji DB lulus di 16; CI akan menguji di 17 setelah workflow valid.
- Mode peran produksi (`--prod-roles`) tidak dijalankan di sesi ini.

## Gate
| Perintah | Hasil |
|---|---|
| `python3 -c "import yaml; yaml.safe_load(open('.github/workflows/ci.yml'))"` | OK (sebelumnya `mapping values are not allowed here`, baris 83) |
| `cargo fmt --all -- --check` | OK |
| `cargo clippy --workspace --all-targets -- -D warnings` | OK |
| `cargo test --workspace` (DB `edutren_test`, PostgreSQL 16) | 585 lulus, 0 gagal, 1 diabaikan |
| `cargo test -p edutren-tenant-tests --test study_group_leave` | 1/1 lulus; tanpa guard gagal |
| `inventory.py`, `check_endpoint_guards.py` | 224 tulis, semua ber-guard; OK |
| `scope_lint.py` | 0 temuan |
| `gen_module_openapi.py --check`, `gen_module_manifests.py --check`, `gen_module_specs.py --check` | OK |
| `check_module_conformance.py` | 36/36 lulus |
| `db_lint.py`, `fkscan.py`, `pii_log_lint.py`, `lang_gate.py`, `check_plan.py`, `check_event_contracts.py`, `gen_event_catalog.py --check`, `validate_manifests.py` | OK |
| `bun run check-types`, `bun run test`, `bun run build` (frontend) | 0 galat, 166/0, build OK |

Catatan lingkungan: sesi ini tidak dapat mengunduh arsip Swagger UI dari GitHub; build memakai `SWAGGER_UI_DOWNLOAD_URL=file://…` berisi `swagger-ui-dist@5.32.6` dari npm. Tidak ada perubahan kode untuk itu.
