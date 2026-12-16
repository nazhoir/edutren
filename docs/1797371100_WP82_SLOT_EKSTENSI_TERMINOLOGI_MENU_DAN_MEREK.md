# WP-8.2 — Slot ekstensi, terminologi per jenis, menu dari manifest, merek per domain (T-262, T-263, T-233, T-234)

Tanggal: 2026-12-16. Milestone M8. Lingkup: WP-8.2 di `00-MASTER-PLAN.md` (slot ekstensi; terminologi per jenis; shell menu dari manifest; merek per domain).

## 1. Lingkup dan kondisi awal

| Tugas | Kondisi sebelum sesi | Yang dikerjakan |
|---|---|---|
| T-262 slot ekstensi | Belum ada mekanisme slot; `RecordDetail` hanya menampilkan tab anak dari `ViewConfig.children`/FK | `lib/app/slots.ts` + tab slot di `RecordDetail` (bagian 2) |
| T-263 terminologi per jenis | Paket `@edutren/i18n-terms` + `terminology_overrides` di server sudah ada; sesi web belum memakai kamus dari `/auth/me` | `session.terminology`/`session.terms` memakai kamus server (bagian 3) |
| T-233 menu dari manifest | `buildLiveNav` sudah menyusun menu dari registri modul; batas domain modul/grup belum ada | Endpoint publik `host-context` + saringan menu (bagian 4) |
| T-234 merek per domain | `core_mobile_brand_configs` ada untuk aplikasi mobile; halaman masuk belum mengenal merek | `brand` di `host-context` + merek di `/login` (bagian 5) |

## 2. Slot ekstensi lintas modul (T-262)

`frontend/apps/web/src/lib/app/slots.ts`:

- `SLOTS` — entri slot baku: `label`, `table`, `fk`, `requires_module`, `permission?`, `columns`.
- `SUBJECT_SLOTS` — tabel induk → slot yang boleh mengisi tab detailnya.
- `visibleSlots(name, ctx)` — saringan modul terpasang dan izin; izin kosong = belum dimuat, UI optimistis (sama dengan pola `Permission` lain).
- `slotsForTable(table, ctx)` — dipakai `RecordDetail.svelte`.

Slot yang terpasang:

| Slot | Tabel induk | Entri | Syarat |
|---|---|---|---|
| `student.detail.tabs` | `mod_students` | `bk_sessions` (Bimbingan & konseling) | modul `counseling` + `COUNSELING_READ` |
| `person.profile.sections` | `core_persons` | `mod_employees` (Data kepegawaian) | modul `employees` + `HR_READ` |

`RecordDetail` menambah tab slot, memuat baris lewat `readEndpointForTable(<tabel>, <modul pemilik slot>)` (bukan modul tampilan induk), dan memakai `LoadingState`/`EmptyState` yang sudah ada. Slot kosong atau modul tidak terpasang tidak pernah tampil.

**Belum**: `dashboard.widgets` dan `invoice.row.actions` disebut daftar slot baku di TASKS, tetapi belum ada konsumen UI-nya; keduanya tidak dideklarasikan agar tidak menjadi konfigurasi mati (dicatat sebagai celah, bukan dikerjakan).

## 3. Terminologi per jenis lembaga (T-263)

Server (`auth/mod.rs`) sudah mengirim `terminology` hasil `terminology_for(category, terminology_overrides)` — preset jenis lembaga ditimpa penimpaan lembaga. Perubahan web:

- `SessionStore.terminology` baru, diisi dari `/auth/me`, dikosongkan saat logout.
- `session.terms = getTerminology(activeContext.institution_category, terminology)` sehingga "Siswa/Santri/Peserta/Mahasiswa" berganti tanpa mengubah kode modul.

Uji: `apps/web/src/lib/stores/terminology.test.ts` (4 uji).

## 4. Shell menu dari manifest (T-233)

- Menu modul memang disusun dari registri (`MODULES` hasil `schema.generated.ts` + konfigurasi tampilan), bukan daftar tautan di kode shell; modul baru yang ada di manifest langsung muncul.
- `LiveNavInput.hostModules` baru + `lib/app/hostScope.ts` (`hostsModule`) menyaring modul pada domain modul/grup.
- Endpoint publik baru `GET /api/v1/public/host-context?host=&path=` (`domains::host_context`, helper `domains::host_modules`) memakai resolver Host yang sudah ada (T-231): `WORKSPACE` → tanpa batas, `MODULE` → satu modul, `GROUP` → anggota `core_module_group_members`. Endpoint ini hanya petunjuk tampilan; otorisasi tetap token + middleware `HOST_CONTEXT_MISMATCH`.
- `LiveShell` memuat konteks Host dan memuatnya ulang saat segmen path pertama berubah (domain bersama `/keuangan/...`).

Uji: `hostScope.test.ts` (3 uji) + uji DB `menu_domain_grup_hanya_anggotanya` di `backend/tests/tenant/tests/domain_bindings.rs`.

**Celah**: rute berprefiks (`/keuangan/...`) belum dialihkan ke `/modules/<kode>/<tampilan>`; yang dikerjakan adalah penyaringan menu saat Host/path cocok dengan binding grup/modul.

## 5. Merek per halaman masuk (T-234)

`host_context` mengembalikan `brand` dari `core_mobile_brand_configs` milik scope binding Host: `display_name` (`app_display_name`) dan `primary_color` (`primary_color_hex`). `/login` menampilkan nama merek dan garis warna aksen; warna hanya dipakai bila cocok `^#[0-9a-fA-F]{6}$`.

**Belum**: unggah logo web dan istilah per domain pada halaman masuk (butuh aset/tabel merek web). Dasar white-label web sudah tersedia di endpoint publik yang sama.

## 6. Berkas yang berubah

| Berkas | Perubahan |
|---|---|
| `backend/crates/edutren-core/src/domains.rs` | `host_context`, `host_modules`, DTO `HostContextDto`/`HostBrandDto`/`HostContextQuery` |
| `backend/crates/edutren-core/src/lib.rs` | daftar path OpenAPI `domains::host_context` |
| `backend/tests/tenant/tests/domain_bindings.rs` | uji `menu_domain_grup_hanya_anggotanya` |
| `frontend/apps/web/src/lib/app/slots.ts` baru | daftar slot + saringan |
| `frontend/apps/web/src/lib/app/slots.test.ts` baru | 6 uji slot |
| `frontend/apps/web/src/lib/app/RecordDetail.svelte` | tab slot + modul pemilik baris |
| `frontend/apps/web/src/lib/app/hostScope.ts` baru | `hostsModule` |
| `frontend/apps/web/src/lib/app/hostScope.test.ts` baru | 3 uji |
| `frontend/apps/web/src/lib/app/liveNav.ts` | `hostModules` + saringan |
| `frontend/apps/web/src/lib/app/LiveShell.svelte` | muat `/api/v1/public/host-context`, teruskan `hostModules` |
| `frontend/apps/web/src/lib/stores/session.svelte.ts` | `terminology` dari `/auth/me` |
| `frontend/apps/web/src/lib/stores/terminology.test.ts` baru | 4 uji |
| `frontend/apps/web/src/routes/login/+page.svelte` | merek (nama + warna aksen) |

## 7. Gerbang yang dijalankan

| Perintah | Hasil |
|---|---|
| `cargo check -p edutren-core -j 2` | selesai, tanpa galat |
| `cargo clippy -p edutren-core -p edutren-tenant-tests --all-targets -j 1 -- -D warnings` | selesai, tanpa peringatan |
| `cargo fmt --all -- --check` | bersih setelah `cargo fmt -p edutren-core -p edutren-tenant-tests` |
| `cargo test -p edutren-tenant-tests --test domain_bindings -j 1` (DB hidup) | 6 lulus, 0 gagal (termasuk uji baru) |
| `bun run check-types` (frontend, turbo) | 5 tugas sukses; `svelte-check` 0 galat 0 peringatan |
| `bun run test` (frontend, turbo) | 64 lulus, 0 gagal (1 tugas turbo) |
| `python tools/analysis/inventory.py` + `gen_inventory_md.py` | OK; `docs/system-analysis/07-endpoint-inventory.md` diperbarui |
| `python tools/analysis/check_endpoint_guards.py` | tulis 207/207 (ber-guard 206), baca 179/179 — OK |
| `python tools/analysis/db_lint.py` | OK, tanpa pelanggaran baru |
| `python tools/analysis/fkscan.py` | OK |
| `python tools/analysis/scope_lint.py` | OK (1 temuan lebih sedikit dari baseline) |
| `python tools/analysis/check_plan.py` | 129 tugas terjadwal/129, 46 WP — OK |
| `python tools/analysis/gen_module_specs.py --check` | 36/36 modul, 0 masalah |
| `python docs/system-analysis/specs/validate_manifests.py` | OK (peringatan placeholder `pddikti_connector` sudah lama) |
| `python tools/analysis/check_module_conformance.py` | 36/36 modul lulus |

Tanpa build (tidak ada `bun run build`, `cargo build`, atau image container), sesuai arahan pengguna.

## 8. Temuan di luar lingkup (dicatat, tidak diperbaiki)

1. `/audit` masih membaca `module_code`/`entity` padahal `AuditRow` menyerialkan `entity_table`/`entity_id`/`action` (temuan sesi WP-8.1, belum disentuh).
2. `gen_module_specs.py --check` sesekali gagal karena urutan daftar galat `module_facts.py` tidak tetap.
3. Rute berprefiks domain bersama belum ada (lihat bagian 4).
4. Slot `dashboard.widgets`/`invoice.row.actions` belum punya konsumen (bagian 2).
5. Merek web masih memakai tabel merek mobile; belum ada tabel/aset merek web.

## 9. Langkah berikutnya

WP-8.3 — UI modul prioritas (T-111): academic → elearning → cbt → library → counseling → student_affairs → boarding.
