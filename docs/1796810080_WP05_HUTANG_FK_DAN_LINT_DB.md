# WP-0.5 — Daftar Hutang Lintas Modul dan Lint DB di CI

## Informasi Task
- ID: 1796810080
- WP: WP-0.5
- Tugas: T-220, T-226
- Status: DONE
- Dibuat: 2026-12-09T16:54:40+07:00
- Agent/Pengembang: AI agent (OpenCode)

## Deskripsi Permasalahan
Terverifikasi sebelum perubahan:
- `tools/analysis/fkscan.py` hanya mencetak FK lintas modul; tidak dapat diulang sebagai gerbang dan tidak membandingkan dengan daftar beku.
- Pembacaan SQL lintas modul (21 pasangan modul-tabel di `10-database-modularity-plan.md` A$5.2) tidak dipindai sama sekali.
- Belum ada pemeriksaan RLS/FORCE, kolom uang pecahan, tabel tanpa pemilik, atau migrasi yang membuat tabel beberapa modul sekaligus. Akibatnya pelanggaran baru tidak menggagalkan CI.

## Fitur/Target
- [x] Hasil pindai (45 FK, 21 pembacaan SQL) tersimpan sebagai data di repo.
- [x] Skrip pemindai dapat diulang dan menghasilkan daftar yang sama dengan dokumen §5.1/§5.2.
- [x] Daftar hutang dibekukan dan hanya boleh berkurang; entri baru menggagalkan CI.
- [x] Lint DB mencakup tabel tanpa pemilik, RLS/FORCE, FK, SQL lintas modul, `f64`/pecahan untuk uang, migrasi campur modul.

## Solusi & Rencana
1. Refaktor `fkscan.py`: pisahkan `scan()`/`owner()` dari pencetakan agar dapat diimpor tanpa efek samping.
2. Tambah `tools/analysis/db_lint.py`: hitung fakta dari migrasi + kode, bandingkan dengan `tools/analysis/db_debt.json`, `--write` untuk memperbarui daftar setelah ditinjau.
3. Bekukan baseline awal: 45 FK, 21 SQL, 5 tabel ber-scope tanpa RLS, 129 tabel ber-RLS tanpa FORCE, 0 uang pecahan, 4 migrasi campur modul.
4. Pasang `db_lint.py` di job CI `analysis`.
5. Kompatibilitas: tidak ada perubahan skema/API; hanya perkakas dan CI.
6. Pembatalan: hapus `db_lint.py` + `db_debt.json`, kembalikan langkah CI.

## Progress
### Sudah Dikerjakan
- Semua target, termasuk uji negatif gerbang.

### Belum Dikerjakan
- Perbaikan hutangnya sendiri bukan lingkup WP ini: RLS/FORCE ditangani T-020 (WP-1.5), FK ke `person_id` ditangani T-022/T-023 dan WP-5.1, SQL lintas modul diganti port/event di milestone terkait.

## Riwayat Pengerjaan
- 2026-12-09T16:54:40+07:00 — `python tools/analysis/db_lint.py --write` → `unmapped_tables=0, cross_fks=45, cross_sql=21, rls_missing=5, rls_no_force=129, money_float=0, mixed_migrations=4`; angka FK dan SQL sama dengan `10-database-modularity-plan.md` §5.1-§5.2.
- 2026-12-09T16:54:40+07:00 — `python tools/analysis/db_lint.py` → exit 0 "tidak ada pelanggaran modularitas baru".
- 2026-12-09T16:54:40+07:00 — Uji negatif: hapus entri `wallet: mod_id_cards` dari `db_debt.json` → exit 1 "GAGAL cross_sql: 1 entri baru"; `--write` memulihkan daftar beku.
- 2026-12-09T16:54:40+07:00 — `fkscan.py` tetap menghasilkan 145 tabel, 45 FK lintas modul, 26 pasangan modul setelah refaktor. CI job `analysis` menjalankan `db_lint.py`.
