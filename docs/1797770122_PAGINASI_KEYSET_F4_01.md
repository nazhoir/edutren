# F4.01 — Paginasi server untuk semua daftar

- **Status**: SEBAGIAN (generik + backend selesai; layar bertipe web belum). Backend: seluruh `LIMIT 200` dan `LIMIT` ≥100 di `backend/crates` sudah diubah (`grep` = 0); ekspor CSV per halaman lewat `X-Next-Cursor`; OAI ListRecords memakai `resumptionToken`. Verifikasi terakhir: `cargo fmt --check` OK, `cargo clippy --workspace --all-targets -D warnings` OK, uji tenant peran produksi 156 lulus / 0 gagal / 55 suite; `infra/dev-web.sh check` OK (0 error svelte-check). Web: jalur generik (`DynamicModuleView` via `adapter.listRows`, `ServerModuleView` untuk tabel paket) kini memuat halaman berikutnya lewat `meta.next_cursor` (tombol "Muat lebih banyak"). Jalur generik `/api/v1/rows` kini memakai cursor keyset `(sort, id)`; tabel tanpa kolom `id` (urut `ctid`) dan tabel paket tetap satu halaman. Uji baru `jalur_generik_memberi_halaman_keyset` (crud_module_gate, peran produksi) lulus. BELUM: layar web bertipe (rute `/student/*`, `/teacher/*`, `/guardian/*` dan portal) belum memuat halaman berikutnya; daftar di layar tersebut masih terpotong 25 baris. Ini wajib selesai sebelum F4.01 DONE.
- **Waktu**: 2026-12-20T19:35:22+07:00
- **Pelaksana**: Claude (AI agent)
- **Dependensi**: F1.03 (DONE).

## Pola yang dipakai
- Parameter `KeysetQuery` (cursor UUID + limit) dan respons `PaginatedResponse` (`data` + `meta`), sehingga `data`
  tetap seperti sebelumnya.
- Urutan `(kolom urut, id)`. Posisi halaman dicari dari baris cursor:
  `AND ($n::uuid IS NULL OR (kolom, id) > (SELECT kolom, id FROM tabel WHERE id = $n))`.
  Untuk kolom DESC memakai `<`.
- Kueri dengan join perlu subkueri yang memakai join yang sama.

## Yang selesai
- `mod-cbt` `list_banks` (`/banks`): diurutkan `name`. Uji `keyset_cbt_banks.rs` (peran produksi, 1/1): 5 bank dalam
  3 halaman ukuran 2, tanpa duplikat, bank ruang lain tidak ikut.
- Hanya `cargo check` (belum diuji kontrak/tenant), `mod-pos` `list_products`, `mod-library` `list_copies`, `mod-inventory` `list_items` juga termasuk:
  - `mod-academic`: `list_grade_levels`, `list_specializations`, `list_curricula`, `list_study_groups` (join: subkueri mengulang join).
  - `mod-appraisals`: `list_appraisals`.
  - `mod-approvals`: `list_categories` (langkah per kategori tetap diambil untuk semua kategori ruang).
  - `mod-assets`: `list`.
  - `mod-boarding` (`pesantren.rs`): `list_violations` (`occurred_on`), `list_visits` (`visit_date`); keduanya memakai `&mut *tx`.

## Status terbaru (2026-12-20 sesi lanjutan)
- `grep "LIMIT 200"` di `backend/crates`: 0. Batas keras lain (`LIMIT 100`..`LIMIT 10000`) masih ada: 32 baris. Ini belum
  diubah; sebagian sudah dicakup skrip otomatis (lihat di bawah), sisanya perlu keputusan per endpoint (ekspor/laporan).
- Verifikasi terakhir yang lulus: `cargo check --workspace`, `cargo clippy --workspace --all-targets -D warnings`, `cargo fmt --check`.
- Uji tenant peran produksi 155/155 lulus setelah seluruh batch dan setelah 8 konversi multi-kolom (`list_schedules` dan lain-lain) (termasuk helper `rows_paged`). Sebelumnya uji kena
  rustc ICE (`rustc_query_system/serialized.rs:243`, rustc 1.91.1, incremental); atas persetujuan pemilik, cache
  `debug/incremental` di volume `edutren_target` dihapus, lalu uji dijalankan ulang tanpa ICE.
- Komponen web daftar belum diubah. Batas default halaman 25 akan memotong daftar di layar sampai web memuat halaman berikutnya.

## Perubahan perilaku yang harus ditangani sebelum selesai
- Batas default halaman `KeysetQuery` adalah 25 (maks 100). Sebelumnya daftar memuat hingga 200 baris. Tanpa komponen web
  yang memuat halaman berikutnya, daftar di layar terpotong. Ini wajib diatasi di web sebelum F4.01 dianggap DONE.
- Respons tetap `{data, meta}`, sehingga klien yang membaca `data` tidak rusak.

## Konversi otomatis (`/tmp/claude-1000/kx_auto.py`, skrip sementara)
- Mengubah handler yang punya satu `ORDER BY kolom [DESC] LIMIT 200` dengan jumlah bind = jumlah placeholder dan respons `Vec`.
- Hasil diperiksa: `cargo check`, `cargo clippy -D warnings` (crate yang tersentuh), `cargo fmt --check`, dan uji tenant peran produksi (155/155).
- Baris JSON (`to_jsonb`) memakai `row["id"]` pada closure cursor.
- Test yang memanggil handler langsung diberi argumen `Query` (`personal_data.rs`, `wp23_integrity.rs`).

## Sisa (riwayat, sudah sebagian diselesaikan)
- `mod-cbt` `portal_attempts`: format dengan `owned_person`, bind tidak cocok (3 vs 2).
- `mod-courses` `portal_assessments`: `NULLS LAST`.
- `mod-employees` `hr_admin::history`: tipe kembalian bukan `Vec` (tiga daftar).
- `mod-expenses` `portal_claims`, `mod-time-off` `portal_requests`, `mod-student-affairs` `portal_points`: memakai helper `portal_self::rows` yang mengembalikan `Value`.
- `mod-qa` `list_standards` (`doc_type, title`), `list_bkd` (`period_label DESC, employee_id`): urutan ganda.
- `mod-higher-ed` `portal` (`semester_no DESC`), `mod-website` `list_blocks` (`position, created_at`).

## Sisa (lama)
58 kueri `LIMIT 200` lain (hasil `grep` terbaru) di 30-an berkas (daftar lengkap: hasil `grep -rn "LIMIT 200"` di `backend/crates`), serta komponen
daftar web yang harus memuat halaman berikutnya. Kriteria selesai: `grep "LIMIT 200"` di handler daftar = 0.

## Gerbang untuk pilot
| Perintah | Hasil |
|---|---|
| `infra/dev-rust.sh cargo fmt --all -- --check` | OK |
| `infra/dev-rust.sh cargo clippy -p mod-cbt -p edutren-tenant-tests --all-targets -- -D warnings` | OK |
| peran produksi, `keyset_cbt_banks` | 1/1 |

## Keputusan pemilik
- Batas besar (1000–10000) pada daftar siswa, pegawai, faktur, dompet, dan penggajian ikut dipaginasi (bukan dibiarkan sebagai ekspor).

## Status verifikasi terakhir (2026-12-20 sesi lanjutan)
- Batas `LIMIT` 100 ke atas yang tersisa: 18 baris. Termasuk: empat ekspor (`export_employees`, `export_invoices`,
  `export_students`, `export_wallets`, mengembalikan file, bukan daftar halaman), OAI (`oai`, protokol dengan resumption
  token), dan beberapa fungsi yang belum dikonversi (`list_members`, `participant_questions`, `list_cases`, `list_assessments`,
  `portal_courses`, `portal_prayer`, `expiring_sk`, `unverified`, `list_all_payslips`, `list_orgs`, `public_items`, `public_journals`).
- Verifikasi: `cargo clippy --workspace --all-targets -D warnings` lulus; uji tenant peran produksi 155/155 lulus setelah
  `cargo clean --profile dev` (galat link `rust-lld` berisi byte acak diselesaikan sesuai AGENTS.md).
- Web belum diubah.

## Pembaruan: halaman log audit

- `/audit-logs` (keyset, `{data, meta}`) sebelumnya hanya memuat 200 baris pertama; `meta.next_cursor` dibuang oleh `request()`.
- Ditambahkan `auditLogsPage()` di `frontend/packages/api-client` (mengembalikan body utuh) dan tombol "Muat lebih banyak" di `routes/audit/+page.svelte`.
- Verifikasi: `infra/dev-web.sh check` 0 error / 0 warning, 166 uji web lulus. Belum ada uji E2E browser.

## Pembaruan: ekspor CSV berhalaman

- Tombol "Ekspor CSV" (`DynamicModuleView.svelte`) sebelumnya tautan langsung yang hanya mengunduh halaman pertama.
- Ditambahkan `exportCsvAll()` di `frontend/packages/api-client`: mengikuti header `X-Next-Cursor` (`limit=100`), menggabungkan halaman, dan membuang baris judul halaman berikutnya. Batas 1000 halaman.
- Semua ekspor backend memakai `export_csv_page` (0 pemakaian `export_csv` non-halaman).
- Verifikasi: `infra/dev-web.sh check` 0/0, uji web 0 gagal. Belum: uji browser end-to-end ekspor dataset >100 baris.

## Hasil uji browser (2026-12-20T23:11:47+07:00)

- Gateway dev dibangun ulang dan dipasang (binary lama disimpan sebagai `edutren-server.prev`). Binary sebelumnya tertinggal dari kode, sehingga ekspor masih mengembalikan 120 baris dalam satu halaman.
- Data uji: 120 siswa diimpor ke lembaga dev lewat `POST /students/import` (nama "Uji Siswa 001–120"). Penambahan data, belum dihapus.
- API ekspor `/students/export`: 2 halaman (100 + 20), cursor benar, 120 baris unik, terurut.
- Browser `/modules/students/students`: "Muat lebih banyak" 25→50→75→100→120, tombol hilang di akhir, 120 siswa uji tampil.
- Browser "Ekspor CSV": unduhan `mod_students.csv` 121 baris (header + 120), tanpa duplikat, terurut.
- Log audit `/audit`: halaman memuat 4 baris tanpa galat. Cursor API `/audit-logs` diuji dengan `limit=2`: 2 halaman, 4 baris unik.
- Belum: "Muat lebih banyak" di log audit di browser (butuh >200 baris audit).
- Temuan (belum diperbaiki): `/audit-logs` tidak mengembalikan baris `SETUP` (ada di `core_audit_logs`). Perlu diperiksa filter scope.
