# Penggajian (Payroll) — `payroll`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `payroll` |
| Nama tampil | Penggajian |
| Tier / kategori | Plugin / SDM |
| Prefix API | `/api/v1/payroll` |
| Crate | `mod-payroll` |
| Rute web | `/modules/payroll` (slip), `/modules/payroll/payroll-runs/{id}` (target); blok "Penggajian" di `/operasional` |
| Menu | Plugin › SDM › Penggajian |
| Prasyarat (informasi) | `employees`, `attendance`, `time_off`, `expenses` |
| Status implementasi | Backend: periode gaji (+ cutoff klaim), slip per pegawai (gaji pokok, honor mengajar & pengganti, klaim, PPh21 & BPJS otomatis dari tarif berlaku-tanggal, hitung massal, posting periode terkunci). UI web: generik + blok periode di `/operasional`. Mobile: `operasional.tsx`. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Menghitung dan menerbitkan slip gaji bulanan GTK: gaji pokok, honor jam mengajar dan
guru pengganti, penggantian klaim biaya, potongan pajak, serta biaya pemberi kerja.

**Termasuk.** Periode gaji, komponen gaji per pegawai, slip, posting (kunci) periode, cetak slip,
tarif honor per lembaga, PPh21/BPJS berbasis tarif berlaku-tanggal (K-21).

**Tidak termasuk.** Transfer bank (target integrasi), jurnal (`accounting`, target).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Periode gaji | Satu periode per bulan per ruang kerja, opsional tanggal cutoff klaim. | Ada | FR-HR-04 |
| F-02 | Slip gaji | Satu slip per pegawai per periode; bruto = pokok + honor mengajar + honor pengganti + klaim; neto = bruto − BPJS pegawai − PPh21; BPJS pemberi kerja tidak memotong neto. | Ada | FR-HR-04 |
| F-03 | Klaim ikut gaji | Klaim `APPROVED` sampai cutoff dijumlahkan ke slip lalu ditandai `REIMBURSED_IN_PAYROLL`. | Ada | T-033, BR-FIN-03 |
| F-04 | Tarif honor | Honor mengajar dan pengganti per jam dari konfigurasi tarif berlaku-tanggal. | Ada | K-21 |
| F-05 | Jam dari jadwal/presensi | Jam mengajar & pengganti dihitung dari `edu_schedules`/`edu_schedule_substitutions`; hari alpa dari `mod_attendance` (`LEAVE` tidak dihitung alpa). | Ada (hitung massal) | BR-HR-04, BR-SCH-02 |
| F-06 | PPh21 & BPJS otomatis | Dari tabel tarif berlaku-tanggal (`mod_payroll_rate_configs` + `mod_payroll_ter_brackets`); snapshot tarif disimpan di slip. | Ada | K-21, WP-10.1 |
| F-07 | Posting periode | `DRAFT → POSTED` lewat `POST /payroll/runs/{id}/post` (izin `PayrollPost`), slip terkunci, cutoff dicatat, audit domain; jurnal otomatis `payroll_run` (debit SALARY_EXPENSE bruto, kredit SALARY_PAYABLE neto + TAX_PAYABLE pajak). | Ada | T-090, T-092 |
| F-08 | Cetak & kirim slip | PDF slip per pegawai, portal pegawai. | Belum | T-112 |
| F-09 | Komponen kustom | Tunjangan/potongan tambahan per lembaga. | Belum | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Periode gaji | `mod_payroll_runs` | unik `(scope_id, period)` | `DRAFT`, `POSTED` |
| Slip gaji | `mod_payslips` | unik `(run_id, employee_id)` | ikut periode |
| Tarif payroll | `mod_payroll_rate_configs` | unik `(scope_id, effective_from)` | berlaku-tanggal |
| Bracket TER | `mod_payroll_ter_brackets` | unik `(config_id, category, lower_minor)` | ikut tarif |

Relasi: `mod_payslips.run_id` → periode; `employee_id` → `mod_employees`. Membaca/menulis
`mod_expense_claims` (lintas modul `expenses`); jam/hari alpa lewat helper `mod-academic`/`mod-attendance`.

```mermaid
erDiagram
    mod_payroll_runs ||--o{ mod_payslips : slip
    mod_payroll_rate_configs ||--o{ mod_payroll_ter_brackets : bracket
    mod_employees ||--o{ mod_payslips : pegawai
    mod_expense_claims }o--|| mod_payslips : "diganti lewat slip"
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/payroll` | list periode | `FinanceRead`/`HrRead` | Sebagian (UI generik menampilkan slip; blok periode di `/operasional`) |
| H-02 | `/modules/payroll/payroll-runs/{id}` | detail (tabel slip, total, tombol Posting) | `FinanceRead` | Belum |
| H-03 | `/modules/payroll/payslips/{id}` | detail slip + PDF | `FinanceRead` / pegawai pemilik | Belum |
| H-04 | `/modules/payroll/tarif` (target, view belum ada di konfigurasi) | form tarif honor & pajak | `Manage` | API Ada (UI belum) |
| H-05 | `/teacher/payslips` untuk guru, `/staff/payslips` untuk pegawai lain (portal; API `/portal/payroll/payslips`) | list slip sendiri | `SelfService` | Ada |

**H-02:** kartu total bruto, PPh21, neto, BPJS pemberi kerja, jumlah pegawai; tabel Pegawai, Pokok,
Jam mengajar, Jam pengganti, Klaim, Bruto, PPh21, Neto; tombol **Tambah slip**, **Hitung semua
pegawai aktif** (target), **Posting periode**, **Ekspor**.

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Periode | `POST /payroll/runs` (alias `POST /payroll`) | Periode (`period`, bulan YYYY-MM; ya), Cutoff klaim (`cutoff_date`, tanggal) | `PERIOD_REQUIRED`, `INVALID_CUTOFF`, `RUN_EXISTS` | Ada |
| FM-02 Slip | `POST /payroll/runs/{id}/payslips` | Pegawai (picker; ya), Gaji pokok (`base_minor`, `MoneyInput`; ya), Jam mengajar (`teaching_hours`), Jam pengganti (`substitute_hours`); BPJS & PPh21 dihitung server dari tarif | `RUN_NOT_FOUND`, `EMPLOYEE_NOT_FOUND`, `RUN_POSTED`, `PAYROLL_RATE_NOT_FOUND`; slip unik per pegawai | Ada (UI: UUID pegawai; periode tidak dipilih di form generik) |
| FM-03 Tarif | `POST /payroll/rates` | Berlaku mulai/sampai (`effective_from`/`effective_to`; mulai ya), sumber regulasi (`source`; ya), tarif honor mengajar/pengganti, tarif BPJS (basis poin) + batas upah, kategori TER bawaan, bracket TER per kategori | `RATE_EXISTS`, `INVALID_EFFECTIVE_DATE`, `INVALID_EFFECTIVE_RANGE`, `INVALID_RATE`, `INVALID_TER_CATEGORY`, `INVALID_TER_BRACKET`, `DUPLICATE_TER_BRACKET`, `SOURCE_REQUIRED` | Ada (API) |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Konfirmasi | Endpoint | Status |
|---|---|---|---|---|---|
| A-01 | Lihat periode | `FinanceRead` | — | `GET /payroll/runs` (alias `GET /payroll`) | Ada (tanpa izin baca khusus) |
| A-02 | Buat periode | `FinanceWrite` | — | `POST /payroll/runs` (alias `POST /payroll`) | Ada |
| A-03 | Lihat slip periode | `FinanceRead` | — | `GET /payroll/runs/{id}/payslips` | Ada (API) |
| A-04 | Tambah slip | `FinanceWrite` | — | `POST /payroll/runs/{id}/payslips` | Ada |
| A-05 | Posting periode | `PayrollPost` | ya: total neto | `POST /payroll/runs/{id}/post` | Ada (API) |
| A-06 | Ubah slip (DRAFT) | `FinanceWrite` | — | `PATCH /payroll/payslips/{id}` | Ada (API) |
| A-07 | Cetak slip | `FinanceRead`/pemilik | — | target `GET /payroll/payslips/{id}/pdf` | Belum |
| A-08 | Portal pegawai: slip sendiri | `SelfService` | — | `GET /portal/payroll/payslips` (hanya periode yang sudah diposting) | API Ada |
| A-09 | Hitung semua pegawai aktif | `FinanceWrite` | — | `POST /payroll/runs/{id}/calculate` | Ada (API) |
| A-10 | Lihat tarif | `FinanceRead`/`HrRead` | — | `GET /payroll/rates` | Ada (API) |
| A-11 | Atur tarif | `Manage` | — | `POST /payroll/rates` | Ada (API) |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Hitung semua pegawai aktif | Buat slip untuk semua pegawai aktif dengan gaji pokok dari data pegawai, jam dari jadwal/presensi, klaim sampai cutoff, tarif berlaku. | Ada (API; idempoten melewati slip yang sudah ada) |
| B-02 | Impor komponen | CSV NIK + pokok + jam + potongan. | Belum |
| B-03 | Ekspor transfer bank | Berkas transfer massal (format bank). | Belum |
| B-04 | Kirim slip massal | Ke portal/e-mail pegawai. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Periode | Ada | Ada | Belum | posting Ada | hapus hanya DRAFT tanpa slip (Belum) |
| Slip | Ada | Ada (per periode) | Belum | Ada (hanya DRAFT) | **Tidak boleh** setelah POSTED |

## 10. Alur Status

Periode `DRAFT → POSTED` lewat `POST /payroll/runs/{id}/post`; posting kedua ditolak (`RUN_ALREADY_POSTED`).
Slip mengikuti periode: dapat ditambah/diubah saat DRAFT, ditolak (`RUN_POSTED`) saat POSTED.
Klaim yang ikut slip berubah `APPROVED → REIMBURSED_IN_PAYROLL` saat slip dibuat.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Satu periode per bulan; cutoff valid. | `RUN_EXISTS`, `PERIOD_REQUIRED`, `INVALID_CUTOFF` | Ada |
| R-02 | Bruto/neto dihitung server; BPJS pegawai & PPh21 memotong neto, BPJS pemberi kerja tidak; nilai negatif diperlakukan 0; neto tidak negatif. | `calculate_pay` | Ada |
| R-03 | Klaim hanya sekali diganti (slip atau kas). | `REIMBURSED_IN_PAYROLL` (BR-FIN-03) | Ada |
| R-04 | Tarif honor/pajak berasal dari tabel tarif berlaku-tanggal, bukan konstanta. | `mod_payroll_rate_configs`/`mod_payroll_ter_brackets`, `PAYROLL_RATE_NOT_FOUND` | Ada (nilai regulasi diisi admin, K-21) |
| R-05 | Slip periode POSTED tidak dapat diubah. | `RUN_POSTED` | Ada |
| R-06 | Hitung massal memakai jadwal (jam pindah ke guru pengganti, BR-SCH-02) dan presensi (`LEAVE` bukan alpa, BR-HR-04). | helper `mod-academic`/`mod-attendance` | Ada |

## 12. Hak Akses

Lihat: `FinanceRead`/`HrRead`. Tulis:
`FinanceWrite` (ADMIN, peran keuangan). Posting periode: `PayrollPost` (ADMIN, TREASURER, BENDAHARA,
FINANCE). Atur tarif: `Manage`. Pegawai melihat slip sendiri (`PortalSelf`/`SelfService`).

## 13. Integrasi, Audit, dan Notifikasi

`employees` (pegawai), `expenses` (klaim), `academic` (jadwal & guru pengganti), `attendance`/`time_off`
(presensi & cuti), `accounting` (jurnal `payroll_run` saat posting: debit SALARY_EXPENSE bruto,
kredit SALARY_PAYABLE neto + TAX_PAYABLE potongan). Audit gateway; posting periode
mencatat audit domain (sebelum/sesudah status). Notifikasi (target): pegawai - slip terbit.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-02 | Data gaji terbaca semua pengguna login. | Kebocoran data gaji. | P0 | §10 standar |
| G-05 | Slip PDF & portal pegawai belum ada. | Distribusi slip manual. | P2 | T-112 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `payroll` |
| Nama manifest | Penggajian |
| Tier | Plugin |
| Kategori | SDM (`HumanResources`) |
| Crate | `mod-payroll` |
| Prefix API | `/api/v1/payroll`, `/api/v1/portal/payroll` |
| Prasyarat (informasi, tidak ditegakkan) | `employees`, `attendance`, `time_off`, `expenses` |
| Peran terkait | — |
| UI web generik `/modules/payroll` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/app/panels/SmartDetailPanel.svelte`, `frontend/apps/web/src/lib/modules/hr/screens/PayslipDialog.svelte` |
| Jumlah endpoint / tabel | 13 / 4 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/payroll` | `list_runs` | staff | FinanceRead + HrRead | — | daftar `RunRow` | — | — |
| POST | `/payroll` | `create_run` | staff | FinanceWrite | RunRequest | `RunRow` | gateway | — |
| GET | `/payroll/runs` | `list_runs` | staff | FinanceRead + HrRead | — | daftar `RunRow` | — | — |
| POST | `/payroll/runs` | `create_run` | staff | FinanceWrite | RunRequest | `RunRow` | gateway | — |
| GET | `/payroll/payslips` | `list_all_payslips` | staff | FinanceRead | KeysetQuery | halaman `PayslipRow` | — | — |
| PATCH | `/payroll/payslips/{id}` | `update_payslip` | staff | FinanceWrite | PayslipUpdateRequest | `PayslipRow` | gateway | — |
| GET | `/payroll/rates` | `list_rates` | staff | FinanceRead + HrRead | — | daftar `RateConfigView` | — | — |
| POST | `/payroll/rates` | `create_rate` | staff | Manage | RateConfigRequest | `RateConfigView` | gateway | — |
| GET | `/payroll/runs/{id}/payslips` | `list_payslips` | staff | FinanceRead + HrRead | path:Uuid | daftar `PayslipRow` | — | — |
| POST | `/payroll/runs/{id}/payslips` | `create_payslip` | staff | FinanceWrite | PayslipRequest | `PayslipRow` | gateway | — |
| POST | `/payroll/runs/{id}/post` | `post_run` | staff | PayrollPost | path:Uuid | `RunRow` | domain + gateway | — |
| POST | `/payroll/runs/{id}/calculate` | `calculate_run` | staff | FinanceWrite | path:Uuid | daftar `PayslipRow` | gateway | — |
| GET | `/portal/payroll/payslips` | `portal_payslips` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | Response | — | — |

### A.3 DTO request

**`RunRequest`** — dipakai `POST /payroll`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `period` | `String` | ya | — |
| `cutoff_date` | `Option<String>` | tidak | Cutoff date for expense claims included in this period's payroll. |

**`KeysetQuery`** — dipakai `GET /payroll/payslips`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`PayslipUpdateRequest`** — dipakai `PATCH /payroll/payslips/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `base_minor` | `i64` | ya | — |
| `teaching_hours` | `i32` | ya | — |
| `substitute_hours` | `i32` | ya | — |

**`RateConfigRequest`** — dipakai `POST /payroll/rates`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `effective_from` | `String` | ya | — |
| `effective_to` | `Option<String>` | tidak | — |
| `source` | `String` | ya | — |
| `teaching_rate_minor` | `i64` | ya | — |
| `substitute_rate_minor` | `i64` | ya | — |
| `bpjs_kesehatan_employee_bp` | `i32` | ya | — |
| `bpjs_kesehatan_employer_bp` | `i32` | ya | — |
| `bpjs_kesehatan_cap_minor` | `i64` | ya | — |
| `bpjs_jht_employee_bp` | `i32` | ya | — |
| `bpjs_jht_employer_bp` | `i32` | ya | — |
| `bpjs_jp_employee_bp` | `i32` | ya | — |
| `bpjs_jp_employer_bp` | `i32` | ya | — |
| `bpjs_jp_cap_minor` | `i64` | ya | — |
| `bpjs_jkk_employer_bp` | `i32` | ya | — |
| `bpjs_jkm_employer_bp` | `i32` | ya | — |
| `default_ter_category` | `Option<String>` | tidak | — |
| `ter_brackets` | `Vec<TerBracketRequest>` | tidak | — |

**`PayslipRequest`** — dipakai `POST /payroll/runs/{id}/payslips`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `employee_id` | `Uuid` | ya | — |
| `base_minor` | `i64` | ya | — |
| `teaching_hours` | `i32` | ya | — |
| `substitute_hours` | `i32` | ya | — |

### A.4 DTO response

- **`RunRow`**: `id`, `period`, `cutoff_date`?, `status`, `created_at`
- **`PayslipRow`**: `id`, `run_id`, `employee_id`, `base_minor`, `teaching_hours`, `substitute_hours`, `expenses_minor`, `employer_bpjs_minor`, `employee_bpjs_minor`, `pph21_minor`, `gross_minor`, `net_minor`, `alpha_days`
- **`RateConfigView`**: `config`, `brackets`

### A.5 Tabel dan kolom

**`mod_payroll_rate_configs`** — migrasi `20261210000073_payroll_rates_and_hours.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `effective_from` | `DATE` | ya | — | — | — |
| `effective_to` | `DATE` | tidak | — | — | — |
| `source` | `VARCHAR(200)` | ya | — | — | — |
| `teaching_rate_minor` | `BIGINT` | ya | — | — | — |
| `substitute_rate_minor` | `BIGINT` | ya | — | — | — |
| `bpjs_kesehatan_employee_bp` | `INTEGER` | ya | — | — | — |
| `bpjs_kesehatan_employer_bp` | `INTEGER` | ya | — | — | — |
| `bpjs_kesehatan_cap_minor` | `BIGINT` | ya | — | — | — |
| `bpjs_jht_employee_bp` | `INTEGER` | ya | — | — | — |
| `bpjs_jht_employer_bp` | `INTEGER` | ya | — | — | — |
| `bpjs_jp_employee_bp` | `INTEGER` | ya | — | — | — |
| `bpjs_jp_employer_bp` | `INTEGER` | ya | — | — | — |
| `bpjs_jp_cap_minor` | `BIGINT` | ya | — | — | — |
| `bpjs_jkk_employer_bp` | `INTEGER` | ya | — | — | — |
| `bpjs_jkm_employer_bp` | `INTEGER` | ya | — | — | — |
| `default_ter_category` | `VARCHAR(1)` | ya | 'A' | `A`, `B`, `C` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, effective_from)`

**`mod_payroll_runs`** — migrasi `20261205000001_fase3_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `period` | `VARCHAR(20)` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'DRAFT' | `DRAFT`, `POSTED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `cutoff_date` | `DATE` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, period)`

**`mod_payroll_ter_brackets`** — migrasi `20261210000073_payroll_rates_and_hours.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `config_id` | `UUID` | ya | — | — | `mod_payroll_rate_configs` |
| `category` | `VARCHAR(1)` | ya | — | `A`, `B`, `C` | — |
| `lower_minor` | `BIGINT` | ya | — | — | — |
| `upper_minor` | `BIGINT` | tidak | — | — | — |
| `rate_bp` | `INTEGER` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (config_id, category, lower_minor)`

**`mod_payslips`** — migrasi `20261205000001_fase3_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `run_id` | `UUID` | ya | — | — | `mod_payroll_runs` |
| `employee_id` | `UUID` | ya | — | — | `mod_employees` |
| `base_minor` | `BIGINT` | ya | — | — | — |
| `teaching_hours` | `INTEGER` | ya | 0 | — | — |
| `substitute_hours` | `INTEGER` | ya | 0 | — | — |
| `expenses_minor` | `BIGINT` | ya | 0 | — | — |
| `employer_bpjs_minor` | `BIGINT` | ya | 0 | — | — |
| `pph21_minor` | `BIGINT` | ya | 0 | — | — |
| `gross_minor` | `BIGINT` | ya | — | — | — |
| `net_minor` | `BIGINT` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `employee_bpjs_minor` | `BIGINT` | ya | 0 | — | — |
| `alpha_days` | `INTEGER` | ya | 0 | — | — |
| `rate_snapshot` | `JSONB` | tidak | — | — | — |

Unik: `UNIQUE (run_id, employee_id)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_payroll_ter_brackets.config_id` | `mod_payroll_rate_configs` | `payroll` | tidak |
| `mod_payslips.run_id` | `mod_payroll_runs` | `payroll` | tidak |
| `mod_payslips.employee_id` | `mod_employees` | `employees` | ya |
| `mod_payslips.person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `DUPLICATE_TER_BRACKET` | — | Bracket TER untuk kategori dan batas bawah yang sama sudah ada. | POST /payroll/rates |
| `EMPLOYEE_NOT_FOUND` | — | Pegawai tidak ditemukan. | PATCH /payroll/payslips/{id}; POST /payroll/runs/{id}/payslips |
| `INVALID_EFFECTIVE_DATE` | — | Tanggal mulai harus YYYY-MM-DD. | POST /payroll/rates |
| `INVALID_EFFECTIVE_RANGE` | — | Tanggal akhir harus >= tanggal mulai. | POST /payroll/rates |
| `INVALID_PERIOD` | — | Periode harus YYYY-MM. | PATCH /payroll/payslips/{id}; POST /payroll; POST /payroll/runs; POST /payroll/runs/{id}/calculate; POST /payroll/runs/{id}/payslips; POST /payroll/runs/{id}/post |
| `INVALID_RATE` | — | Tarif tidak boleh negatif. | POST /payroll/rates |
| `INVALID_TER_BRACKET` | — | Batas atas bracket harus >= batas bawah. | POST /payroll/rates |
| `INVALID_TER_CATEGORY` | — | Kategori TER harus A, B, atau C. | POST /payroll/rates |
| `PAYROLL_RATE_NOT_FOUND` | — | Tarif payroll untuk periode ini belum diatur. | PATCH /payroll/payslips/{id}; POST /payroll/runs/{id}/calculate; POST /payroll/runs/{id}/payslips |
| `PAYSLIP_NOT_FOUND` | — | Slip gaji tidak ditemukan. | PATCH /payroll/payslips/{id} |
| `PERIOD_REQUIRED` | — | Periode wajib diisi. | POST /payroll; POST /payroll/runs |
| `RATE_EXISTS` | — | Tarif untuk tanggal mulai tersebut sudah ada. | POST /payroll/rates |
| `RUN_ALREADY_POSTED` | — | Periode gaji sudah diposting. | POST /payroll/runs/{id}/post |
| `RUN_EXISTS` | — | Periode ini sudah ada. | POST /payroll; POST /payroll/runs |
| `RUN_NOT_FOUND` | — | Periode gaji tidak ditemukan. | GET /payroll/runs/{id}/payslips; POST /payroll/runs/{id}/calculate; POST /payroll/runs/{id}/payslips; POST /payroll/runs/{id}/post |
| `RUN_POSTED` | — | Periode gaji sudah diposting; slip terkunci. | PATCH /payroll/payslips/{id}; POST /payroll/runs/{id}/calculate; POST /payroll/runs/{id}/payslips |
| `SOURCE_REQUIRED` | — | Sumber regulasi wajib diisi. | POST /payroll/rates |

### A.8 Konfigurasi UI web generik

Judul: **Penggajian** — layar `/payroll/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `periode` | Periode gaji | `mod_payroll_runs` | ya |
| `slip` | Slip gaji | `mod_payslips` | ya |
| `tarif` | Tarif honor & potongan | `mod_payroll_rate_configs` | ya |

<!-- AUTO:END -->
