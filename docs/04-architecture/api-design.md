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
- **304** endpoint tulis ber-guard dan teraudit (`check_endpoint_guards.py`, 2026-12-21).
- **260** endpoint baca terautentikasi, semuanya ber-guard (`check_endpoint_guards.py`, 2026-12-21).
- Hutang scope pada `scope_lint.py`: **0 temuan** pada 250 tabel ber-scope (baseline 0).

---

## 5. Katalog per Modul

Jumlah path dari `module_openapi_paths.json` (**63 modul, 386 path**; diperiksa `gen_module_openapi.py --check`). `inventory.py` menghitung **570 pasangan metode-path** (`561` terautentikasi, `301` tulis); kedua angka tidak dibandingkan langsung.

| Kode modul | Jumlah path | Contoh path |
|---|---:|---|
| `academic` | 35 | `/api/v1/academic/calendar-events`, `/api/v1/academic/curricula` |
| `accounting` | 5 | `/api/v1/accounting/accounts`, `/api/v1/accounting/budgets` |
| `admissions` | 3 | `/api/v1/students/ppdb-applications`, `/api/v1/students/ppdb-applications/{id}` |
| `ai_assistant` | 3 | `/api/v1/ai_assistant/ask`, `/api/v1/ai_assistant/settings` |
| `alumni` | 4 | `/api/v1/alumni`, `/api/v1/alumni/posts` |
| `appraisals` | 3 | `/api/v1/appraisals/cycles`, `/api/v1/appraisals/records` |
| `approvals` | 6 | `/api/v1/approvals`, `/api/v1/approvals/categories` |
| `assets` | 5 | `/api/v1/assets`, `/api/v1/assets/loans/{id}/return` |
| `attendance` | 3 | `/api/v1/attendance`, `/api/v1/attendance/fingerprint` |
| `blog` | 3 | `/api/v1/blog/categories`, `/api/v1/blog/posts` |
| `boarding` | 7 | `/api/v1/boarding/dormitories`, `/api/v1/boarding/kitabs` |
| `cashless_card` | 2 | `/api/v1/wallet/{id}/limit`, `/api/v1/wallet/{id}/pin` |
| `cbt` | 12 | `/api/v1/cbt/attempts`, `/api/v1/cbt/exams` |
| `cooperative` | 5 | `/api/v1/cooperative/loans`, `/api/v1/cooperative/loans/{id}/pay` |
| `counseling` | 15 | `/api/v1/counseling/cases`, `/api/v1/counseling/cases/homeroom` |
| `course_registration` | 5 | `/api/v1/higher_ed/grades`, `/api/v1/higher_ed/krs` |
| `courses` | 7 | `/api/v1/courses/assessments`, `/api/v1/courses/batches` |
| `dapodik_emis` | 3 | `/api/v1/dapodik_emis/settings`, `/api/v1/dapodik_emis/status` |
| `discipline` | 5 | `/api/v1/discipline/points`, `/api/v1/discipline/points/{id}/refer` |
| `elearning` | 10 | `/api/v1/elearning/assignments/{id}/submit`, `/api/v1/elearning/courses` |
| `employees` | 22 | `/api/v1/employees`, `/api/v1/employees/export` |
| `evote` | 6 | `/api/v1/evote/elections`, `/api/v1/evote/elections/{id}/results` |
| `expenses` | 3 | `/api/v1/expenses`, `/api/v1/expenses/{id}/pay` |
| `front_office` | 3 | `/api/v1/front_office/today`, `/api/v1/front_office/visitors` |
| `guest_house` | 4 | `/api/v1/guest_house/availability`, `/api/v1/guest_house/bookings` |
| `health` | 1 | `/api/v1/boarding/health-visits` |
| `id_cards` | 6 | `/api/v1/id_cards`, `/api/v1/id_cards/print-data` |
| `industry` | 6 | `/api/v1/industry/bkk-jobs`, `/api/v1/industry/journals/{id}/validate` |
| `installments` | 5 | `/api/v1/installments`, `/api/v1/installments/arrears` |
| `inventory` | 4 | `/api/v1/inventory/items`, `/api/v1/inventory/items/{id}/adjust` |
| `invoicing` | 9 | `/api/v1/invoicing`, `/api/v1/invoicing/export` |
| `journal` | 7 | `/api/v1/journal/journals`, `/api/v1/journal/journals/{id}/issues` |
| `kiosk` | 4 | `/api/v1/kiosk/devices`, `/api/v1/kiosk/devices/{id}/code` |
| `lecturer_workload` | 1 | `/api/v1/lppm/bkd` |
| `letters` | 8 | `/api/v1/letters`, `/api/v1/letters/dispositions` |
| `library` | 7 | `/api/v1/library/books`, `/api/v1/library/books/{id}/copies` |
| `lppm_activities` | 5 | `/api/v1/lppm/activities`, `/api/v1/lppm/activities/{id}/status` |
| `obe` | 4 | `/api/v1/obe/attainments`, `/api/v1/obe/course-maps` |
| `open_api` | 4 | `/api/v1/open_api/deliveries`, `/api/v1/open_api/webhooks` |
| `parent_shop` | 6 | `/api/v1/parent_shop/order-items`, `/api/v1/parent_shop/orders` |
| `payments` | 2 | `/api/v1/invoicing/payment-channels`, `/api/v1/invoicing/{id}/gateway-charge` |
| `payroll` | 9 | `/api/v1/payroll`, `/api/v1/payroll/payslips` |
| `pddikti_connector` | 6 | `/api/v1/pddikti/configs`, `/api/v1/pddikti/jobs` |
| `permits` | 5 | `/api/v1/boarding/leave-permits`, `/api/v1/boarding/leave-permits/{id}/status` |
| `pos` | 5 | `/api/v1/pos`, `/api/v1/pos/outlets` |
| `quality_assurance` | 11 | `/api/v1/qa/accreditations`, `/api/v1/qa/accreditations/{id}/lkps/{table_code}/generate` |
| `question_bank` | 2 | `/api/v1/cbt/banks`, `/api/v1/cbt/banks/{id}/questions` |
| `recruitment` | 3 | `/api/v1/recruitment`, `/api/v1/recruitment/{id}/convert` |
| `report_cards` | 7 | `/api/v1/academic/report-cards`, `/api/v1/academic/report-cards/{id}/dispensations` |
| `repository` | 7 | `/api/v1/public/repository/items`, `/api/v1/public/repository/oai` |
| `sign` | 5 | `/api/v1/public/verify/{id}`, `/api/v1/public/verify/{id}/check-file` |
| `student_affairs` | 2 | `/api/v1/student_affairs/extracurriculars`, `/api/v1/student_affairs/orgs` |
| `students` | 8 | `/api/v1/students`, `/api/v1/students/export` |
| `tahfidz` | 3 | `/api/v1/boarding/halaqahs`, `/api/v1/boarding/tahfidz` |
| `teaching_modules` | 4 | `/api/v1/teaching_modules`, `/api/v1/teaching_modules/{id}/approve` |
| `thesis` | 4 | `/api/v1/higher_ed/ceremonies`, `/api/v1/higher_ed/theses` |
| `time_off` | 5 | `/api/v1/portal/time_off/requests`, `/api/v1/time_off` |
| `timetable` | 3 | `/api/v1/academic/schedules`, `/api/v1/academic/schedules/{id}/substitutions` |
| `transport` | 5 | `/api/v1/transport/boardings`, `/api/v1/transport/passengers` |
| `wallet` | 13 | `/api/v1/portal/wallet`, `/api/v1/wallet` |
| `website` | 12 | `/api/v1/public/websites`, `/api/v1/public/websites/{slug}` |
| `whatsapp` | 4 | `/api/v1/whatsapp/send-test`, `/api/v1/whatsapp/settings` |
| `ziswaf` | 5 | `/api/v1/ziswaf/distributions`, `/api/v1/ziswaf/programs` |

Daftar lengkap metode HTTP per path ada di `07-endpoint-inventory.md`.

---

## 6. Target

| Item | Tugas |
|---|---|
| Paginasi keyset untuk 71 daftar `LIMIT 200` | F4.01 |
| Pembatasan scope untuk empat endpoint | F1.02 |
| Kode `MODULE_HAS_DATA` untuk pencopotan modul | F2.01 |
| Spesifikasi OpenAPI sinkron dengan klien | F7.01 |
