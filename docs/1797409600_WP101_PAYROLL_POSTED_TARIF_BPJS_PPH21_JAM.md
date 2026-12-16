# WP-10.1 — Payroll `DRAFT → POSTED`, Tarif BPJS/PPh 21, dan Jam Mengajar (T-090, T-091)

- **Tanggal**: 2026-12-16
- **Milestone**: M10
- **Tugas**: T-090, T-091
- **Keputusan terkait**: K-21 (tarif berlaku-tanggal sebagai data), BR-HR-04, BR-SCH-02, K-10

## Tujuan

Periode gaji dapat diposting sehingga slip terkunci dan teraudit, dan seluruh komponen gaji
(gaji pokok, honor mengajar/pengganti, BPJS, PPh 21) dihitung server dari data jadwal, presensi,
klaim, serta tarif berlaku-tanggal yang dapat diatur admin.

## Solusi

| Berkas | Perubahan |
|---|---|
| `backend/crates/postren-core/src/permissions.rs` | Izin `PayrollPost` (`PAYROLL_POST`) untuk ADMIN dan keluarga keuangan (`TREASURER`, `BENDAHARA`, `FINANCE`); tabel §4.0 dokumen peran disinkronkan |
| `backend/migrations/20261210000073_payroll_rates_and_hours.sql` | Tabel `mod_payroll_rate_configs` dan `mod_payroll_ter_brackets` (RLS + FORCE + policy, tarif BPJS basis poin, batas upah, sumber regulasi); kolom `mod_payslips.employee_bpjs_minor`, `alpha_days`, `rate_snapshot`; kolom `mod_employees.base_salary_minor`, `ter_category` |
| `backend/crates/modules/mod-payroll/src/lib.rs` | `POST /payroll/runs/{id}/post` (transisi `DRAFT → POSTED`, tolak posting ganda `RUN_ALREADY_POSTED`, catat `cutoff_date` akhir bulan bila kosong, audit domain sebelum/sesudah); tolak tambah/ubah slip pada periode POSTED (`RUN_POSTED`); `PATCH /payroll/payslips/{id}` hitung ulang saat DRAFT; `GET/POST /payroll/rates` (konfigurasi + bracket TER dalam satu transaksi, `RATE_EXISTS`); `POST /payroll/runs/{id}/calculate` hitung massal pegawai aktif (lewati slip yang sudah ada); perhitungan server BPJS Kesehatan/JHT/JP/JKK/JKM, PPh 21 TER, batas upah, pembulatan half-up, neto tidak negatif, snapshot tarif di slip; `PayslipRequest` tidak lagi menerima BPJS/PPh 21 dari klien |
| `backend/crates/modules/mod-academic/src/lib.rs` | Port `teaching_hours_for_period`: hitung sesi cocok `edu_schedule_matches_date`, tanggal yang digantikan dialihkan ke guru pengganti (BR-SCH-02) |
| `backend/crates/modules/mod-attendance/src/lib.rs` | Port `attendance_summary`: hitung hadir/cuti/alpa GTK; baris `LEAVE` tidak dihitung alpa (BR-HR-04) |
| `backend/crates/modules/mod-payroll/Cargo.toml` | Dependensi `mod-academic`, `mod-attendance` |
| `backend/tests/tenant/tests/payroll.rs` | Uji DB baru: tarif via endpoint, hitung massal (jam pengganti pindah, `LEAVE` bukan alpa), nominal acuan, posting mengunci slip dan menolak posting ganda, cutoff bawaan |
| `backend/tests/tenant/tests/billing.rs` | Uji klaim menanam tarif uji; bentuk `PayslipRequest` baru |
| `tools/analysis/gen_module_manifests.py` | Pemetaan izin `PayrollPost` untuk manifest/OpenAPI |
| `docs/modules/payroll.md`, `docs/system-analysis/04-roles-permissions-api.md`, manifest/OpenAPI/endpoint guard/scope baseline/spec/UI capability/writable columns | Diperbarui/dibangkitkan ulang |

## Fitur/Target

- [x] Slip tidak dapat dibuat/diubah pada periode `POSTED`; posting dua kali ditolak (`RUN_ALREADY_POSTED`).
- [x] Posting mencatat `cutoff_date` dan audit domain.
- [x] Tarif honor/BPJS/PPh 21 berasal dari tabel berlaku-tanggal; nilai tidak dikonstanta di kode.
- [x] Jam mengajar dari jadwal (`edu_schedules`), guru pengganti menerima jam dan guru asal tidak.
- [x] Hari `LEAVE` tidak dihitung alpa.
- [x] Hitung massal pegawai aktif dengan klaim sampai cutoff.
- [x] Snapshot tarif disimpan di slip.

## Gate

- `cargo test -p mod-payroll --lib` — 4 lulus (formula BPJS/TER acuan, batas upah, neto ≥ 0, parsing periode).
- `cargo test -p postren-tenant-tests --test payroll` — 1 lulus.
- `cargo test -p postren-tenant-tests --test billing klaim_masuk_slip` — 1 lulus.
- `cargo test -p postren-core --lib permissions` — 7 lulus.
- `cargo fmt --all -- --check` — 0.
- `cargo clippy -p mod-payroll -p mod-academic -p mod-attendance -p postren-core -p postren-tenant-tests --all-targets -- -D warnings` — 0.
- `check_endpoint_guards.py` — 211 endpoint tulis (210 ber-guard + jalur generik), 180 baca ber-guard, OK.
- `db_lint.py` — OK; `scope_lint.py` — OK (temuan turun 122 → 120, baseline diperbarui); `fkscan.py` — OK.
- `check_plan.py` — 129/129 tugas, 46 WP, OK.
- `gen_module_manifests.py --check` — 0 basi; `gen_module_openapi.py --check` — 0 basi; `gen_module_specs.py --check` — 36/36 modul, 0 masalah; `check_module_conformance.py` — 36/36 lulus; `validate_manifests.py` — OK; `check_event_contracts.py` — 0 masalah.

## Catatan / Keterbatasan

- K-21: nilai tarif resmi (PP 58/2023, PMK 168/2023, BPJS) tidak diverifikasi ke sumber primer karena jaringan terbatas; implementasi menyimpan tarif sebagai data yang diisi admin/lembaga beserta sumber regulasi dan snapshot per slip, tanpa konstanta tarif keras. Verifikasi angka resmi tetap tugas lanjutan saat akses sumber tersedia.
- `calculate_run` melewati pegawai yang sudah punya slip (idempoten); klaim yang sudah ditandai tidak dihitung ulang. Jurnal otomatis payroll tetap di T-092 (WP-10.2).
- UI khusus tarif (`H-04`) dan detail periode (`H-02`) belum dibuat; API tersedia.
