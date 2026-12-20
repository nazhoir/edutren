# Desain API (API Design) — Edutren

Dokumen ini menjelaskan kontrak REST JSON di `/api/v1` sebagaimana diimplementasikan oleh `edutren-server`. Daftar
endpoint lengkap dibangkitkan dari kode dan ada di [`docs/system-analysis/07-endpoint-inventory.md`](../system-analysis/07-endpoint-inventory.md).
Spesifikasi OpenAPI per modul ada di `backend/crates/edutren-core/src/module_openapi_paths.json`, dan diperiksa oleh
`tools/analysis/gen_module_openapi.py --check`.

---

## 1. Header

| Header | Kewajiban | Keterangan (sesuai kode) |
|---|---|---|
| `Authorization` | Wajib kecuali endpoint publik | `Bearer <jwt>`. Token memuat pengguna dan konteks aktif. Scope diambil dari token, bukan dari body. |
| `X-Client-Platform` | Dibaca bila ada | `web`, `android`, atau `ios`. Hanya dipakai untuk pemeriksaan merek (lihat `X-Brand-App-Id`). Aplikasi resmi tidak diperiksa langganannya (K-67). |
| `X-Brand-App-Id` | Hanya aplikasi white-label | Slug merek. Harus cocok dengan merek ruang kerja (`BRAND_TENANT_MISMATCH`). |
| `Idempotency-Key` | Wajib pada transaksi tertentu | String unik per transaksi. Permintaan ulang dengan kunci yang sama mengembalikan hasil tersimpan (`backend/crates/edutren-core/src/idempotency.rs`, NFR-INT-03). |

---

## 2. Kode Galat

Kode galat mengikuti format `AppError` (`edutren-shared`). Kode berikut diverifikasi ada di kode:

| Kode HTTP | Kode galat | Arti |
|---|---|---|
| 403 | `MODULE_NOT_ENABLED` | Modul tujuan belum dipasang pada ruang kerja aktif. |
| 403 | `BRAND_TENANT_MISMATCH` | Merek aplikasi tidak cocok dengan ruang kerja. |
| 403 | `CONTEXT_NOT_ACCESSIBLE` | Pengguna tidak memiliki akses ke ruang kerja yang dipilih (BR-IDN-03). |
| 403 | `OUTSIDE_GEOFENCE` | Lokasi absensi di luar radius lembaga (BR-ATT-01). |
| 422 | `INVALID_NIK` dan lainnya | Validasi domain; lihat setiap modul. |

Kode yang **tidak ada lagi** di kode dan tidak boleh didokumentasikan sebagai aktif: `MOBILE_SUBSCRIPTION_REQUIRED`
(dicabut dengan K-67).

Kode yang **direncanakan** tetapi belum ada: `MODULE_HAS_DATA` (modul berdata tidak dapat dicopot, F2.01).

---

## 3. Paginasi

Daftar memakai paginasi keyset. Respons `PaginatedResponse` (`backend/crates/edutren-shared/src/response.rs`)
memuat `items` dan `next_cursor`. `from_keyset` dan `from_keyset_with_total` adalah dua pembangkitnya. Pagination
dengan `OFFSET` besar tidak boleh dipakai untuk daftar baru (NFR-DB-01).

Status: 71 daftar masih memakai `LIMIT 200` tanpa paginasi keyset penuh. Penyelesaian ada di F4.01.

---

## 4. Otorisasi dan Scope

- Setiap endpoint tulis diperiksa izinnya (`require_permission`) dan dicatat di audit. Pemeriksaan
  `tools/analysis/check_endpoint_guards.py` menolak endpoint tulis tanpa guard atau audit.
- 221 endpoint tulis ber-guard dan teraudit (baseline 221).
- Endpoint baca terautentikasi: 189, semuanya ber-guard.
- Empat endpoint tulis masih menerima token tanpa pembatasan scope: `/invoicing/{id}/gateway-charge`,
  `/invoicing/parent-invoices`, `/invoicing/parent-invoices/{id}/pay`, dan `/letters/`. Ini hutang F1.02.

---

## 5. Katalog per Modul

Jumlah path dari `module_openapi_paths.json` (36 modul, 286 path). `inventory.py` menghitung 416 pasangan
metode-path, termasuk endpoint inti dan endpoint publik; kedua angka tidak dibandingkan langsung.

| Kode modul | Jumlah path | Contoh path |
|---|---:|---|
| `academic` | 42 | `/api/v1/academic/curricula`, `/api/v1/academic/grade-components` |
| `accounting` | 6 | `/api/v1/accounting`, `/api/v1/accounting/accounts` |
| `appraisals` | 4 | `/api/v1/appraisals`, `/api/v1/appraisals/cycles` |
| `approvals` | 6 | `/api/v1/approvals`, `/api/v1/approvals/categories` |
| `assets` | 5 | `/api/v1/assets`, `/api/v1/assets/loans/{id}/return` |
| `attendance` | 3 | `/api/v1/attendance`, `/api/v1/attendance/fingerprint` |
| `blog` | 3 | `/api/v1/blog/categories`, `/api/v1/blog/posts` |
| `boarding` | 13 | `/api/v1/boarding/dormitories`, `/api/v1/boarding/health-visits` |
| `cbt` | 14 | `/api/v1/cbt/attempts`, `/api/v1/cbt/banks` |
| `counseling` | 13 | `/api/v1/counseling/cases`, `/api/v1/counseling/cases/homeroom` |
| `courses` | 6 | `/api/v1/courses/assessments`, `/api/v1/courses/batches` |
| `elearning` | 7 | `/api/v1/elearning/courses`, `/api/v1/elearning/courses/{id}/announcements` |
| `employees` | 18 | `/api/v1/employees`, `/api/v1/employees/export` |
| `evote` | 6 | `/api/v1/evote/elections`, `/api/v1/evote/elections/{id}/results` |
| `expenses` | 3 | `/api/v1/expenses`, `/api/v1/expenses/{id}/pay` |
| `id_cards` | 4 | `/api/v1/id_cards`, `/api/v1/id_cards/templates` |
| `industry` | 6 | `/api/v1/industry/bkk-jobs`, `/api/v1/industry/journals/{id}/validate` |
| `inventory` | 5 | `/api/v1/inventory`, `/api/v1/inventory/items` |
| `invoicing` | 11 | `/api/v1/invoicing`, `/api/v1/invoicing/export` |
| `journal` | 7 | `/api/v1/journal/journals`, `/api/v1/journal/journals/{id}/issues` |
| `letters` | 3 | `/api/v1/letters`, `/api/v1/letters/{id}/sign` |
| `library` | 7 | `/api/v1/library/books`, `/api/v1/library/books/{id}/copies` |
| `lppm_activities` | 6 | `/api/v1/lppm/activities`, `/api/v1/lppm/activities/{id}/status` |
| `payroll` | 9 | `/api/v1/payroll`, `/api/v1/payroll/payslips` |
| `pddikti_connector` | 6 | `/api/v1/pddikti/configs`, `/api/v1/pddikti/jobs` |
| `pos` | 2 | `/api/v1/pos`, `/api/v1/pos/{id}/void` |
| `quality_assurance` | 11 | `/api/v1/qa/accreditations`, `/api/v1/qa/accreditations/{id}/lkps/{table_code}/generate` |
| `recruitment` | 3 | `/api/v1/recruitment`, `/api/v1/recruitment/{id}/convert` |
| `repository` | 7 | `/api/v1/public/repository/items`, `/api/v1/public/repository/oai` |
| `sign` | 5 | `/api/v1/public/verify/{id}`, `/api/v1/public/verify/{id}/check-file` |
| `student_affairs` | 5 | `/api/v1/portal/student_affairs/discipline-points`, `/api/v1/student_affairs/discipline-points` |
| `students` | 6 | `/api/v1/students`, `/api/v1/students/export` |
| `teaching_modules` | 4 | `/api/v1/teaching_modules`, `/api/v1/teaching_modules/{id}/approve` |
| `time_off` | 5 | `/api/v1/portal/time_off/requests`, `/api/v1/time_off` |
| `wallet` | 15 | `/api/v1/portal/wallet`, `/api/v1/wallet` |
| `website` | 10 | `/api/v1/public/websites`, `/api/v1/public/websites/{slug}` |

Daftar lengkap metode HTTP per path ada di `07-endpoint-inventory.md`.

---

## 6. Target

| Item | Tugas |
|---|---|
| Paginasi keyset untuk 71 daftar `LIMIT 200` | F4.01 |
| Pembatasan scope untuk empat endpoint | F1.02 |
| Kode `MODULE_HAS_DATA` untuk pencopotan modul | F2.01 |
| Spesifikasi OpenAPI sinkron dengan klien | F7.01 |
