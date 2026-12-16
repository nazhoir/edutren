# Spesifikasi lengkap 34 modul (halaman, UI, form, relasi, fitur, tombol, bulk, CRUD)

## Informasi Task
- ID: 1796934112
- WP: — (permintaan pemilik; dokumentasi lintas WP, menjadi masukan WP-3.1 manifest `ui.web.pages` dan WP-8.x UI)
- Tugas terkait: T-110, T-111, T-112, T-200, T-261 (spesifikasi ini menjadi sumber isinya)
- Status: DONE
- Dibuat: 2026-12-11T03:21:52+07:00
- Selesai: 2026-12-11T04:03:24+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
Pemilik meminta dokumen spesifikasi untuk semua modul, lengkap dengan ketentuan halaman, UI,
form, relasi, fitur, input, tombol, operasi massal (bulk), dan CRUD.

Kondisi sebelum perubahan (terverifikasi 2026-12-11):
- Tidak ada spesifikasi per modul. Yang ada `docs/system-analysis/01-module-catalog.md`
  (snapshot audit 2026-12-09, A–E per modul) yang sebagian sudah tertinggal dari kode
  (mis. masih menyebut endpoint tanpa guard dan pembayaran tanpa kunci; keduanya sudah
  diperbaiki di WP-1.2 dan WP-2.2).
- Dokumen produk lama (`docs/01-…07-`) berisi rancangan, bukan kondisi kode.
- UI web generik (`/modules/[code]`) hanya mencakup 18 dari 34 modul: form tambah, tabel, aksi
  baris, impor CSV untuk `students`. Belum ada halaman detail, ubah, hapus/arsip, pencarian,
  filter, ekspor, ataupun aksi massal.
- Kode punya 317 rute dan 133 tabel milik modul (`module_facts.py`).

## Fitur/Target
- [x] `tools/analysis/module_facts.py`: fakta per modul dari kode (rute, guard, DTO, galat, tabel, enum, FK, UI).
- [x] `tools/analysis/gen_module_specs.py`: Lampiran A otomatis, indeks, `--brief`, `--check`.
- [x] `docs/modules/README.md` (indeks + cara pakai) dan `docs/modules/00-standar-ui-crud.md` (standar bersama).
- [x] 34 berkas `docs/modules/<kode>.md` dengan 14 bagian wajib + Lampiran A.
- [x] `--check` lulus: setiap endpoint dan tabel kode dibahas di bagian kurasi; lampiran sinkron.
- [x] Gerbang CI menjalankan `gen_module_specs.py --check`.
- [x] Dokumen lama diberi rujukan ke spesifikasi baru (README docs, 01-module-catalog, tools/analysis/README).

## Solusi & Rencana
1. Ekstrak fakta dari kode (bukan dari dokumen lama) agar spesifikasi tidak bertentangan dengan
   kode (AGENTS.md §4).
2. Setiap dokumen modul memisahkan **ketentuan** (bagian 1–14, kolom Status: Ada/Sebagian/Belum)
   dari **fakta kode** (Lampiran A, dibangkitkan). Gap = ketentuan berstatus Belum.
3. Standar yang berlaku untuk semua modul ditulis sekali di `00-standar-ui-crud.md`
   (selaras `DESIGN.md`, GUIDELINE §10, blueprint §9.4, skema manifest `ui.web.pages`).
4. Pemeriksa `--check` dipasang di CI agar endpoint/tabel baru tanpa spesifikasi menggagalkan gerbang.

## Progress
### Sudah Dikerjakan
- `tools/analysis/module_facts.py`, `tools/analysis/gen_module_specs.py` (`--brief`, `--check`, Lampiran A, indeks).
  Generator menulis akhir baris LF di semua OS (`newline="\n"`) agar hasil Windows dan CI Linux identik.
- `docs/modules/README.md`, `docs/modules/00-standar-ui-crud.md`.
- 34 dokumen modul, semuanya lulus `--check`: students, employees, approvals, invoicing, academic,
  accounting, expenses, wallet, assets, inventory, pos, appraisals, payroll, recruitment, time_off,
  attendance, id_cards, letters, sign, website, blog, elearning, cbt, library, teaching_modules,
  counseling, student_affairs, boarding, industry, pddikti_connector, repository, journal,
  lppm_activities, quality_assurance.
- CI: job `analysis` memasang Node 22 (untuk membaca konfigurasi UI generik) dan menjalankan
  `python tools/analysis/gen_module_specs.py --check`.
- Rujukan: `docs/README.md` (Mulai di Sini), `tools/analysis/README.md` (dua skrip baru),
  catatan "digantikan sebagian" di `docs/system-analysis/01-module-catalog.md`.
- Koreksi dokumen sesuai kode (AGENTS §4): GUIDELINE §7.5 tidak lagi menyebut `/public/sign/verify/*`
  sebagai endpoint publik aktif; router itu belum dipasang.

### Belum Dikerjakan
Tidak ada untuk task ini. Gap kode yang ditemukan dicatat di bagian 14 tiap dokumen modul
(4 P0, 76 P1, 66 P2, 9 P3) dan **tidak diperbaiki** di sini (GUIDELINE §15); perlu dijadwalkan ke WP:
- P0 `sign` G-01: `mod_sign::public_router()` tidak di-merge di gateway maupun sidecar; URL QR
  `${PUBLIC_APP_URL}/verify/{id}` tidak punya halaman web → verifikasi dokumen tidak dapat diakses.
- P0 `employees` G-01: form UI generik mengirim 5 field, API mewajibkan `birth_place`, `gender`,
  `marital_status`, `educations` → tambah pegawai dari web gagal.
- P0 `payroll` G-02: data gaji terbaca semua pengguna login.
- P0 `academic` G-01: modul inti (50 rute) belum punya UI web sama sekali.
- P1 terpilih: `elearning` `enroll` mewajibkan identitas siswa tetapi dipasang di router staf
  (pola sama pada `library` baca e-book, P2); `time_off` cek bentrok membandingkan `employee_id` dengan `person_id`;
  `attendance` presensi mandiri memakai `AcademicWrite`; `appraisals` memakai siklus terbaru
  (`MAX(id)`); `academic` KRS/TA tanpa aturan transisi; `wallet` tanpa endpoint riwayat transaksi;
  banyak `GET` hanya butuh login tanpa izin baca.
- P2 `lppm_activities` G-01: anggaran `NUMERIC(14,2)` dengan DTO `f64` (pola K-20).
- `tools/analysis/inventory.py` (dan `07-endpoint-inventory.md`) masih mencantumkan `/public/sign`
  sebagai prefiks publik karena membaca crate, bukan mount gateway.

Catatan penulisan: ringkasan fakta per modul memakai
`python tools/analysis/gen_module_specs.py --no-refresh --brief <kode>`; setelah menulis jalankan
`python tools/analysis/gen_module_specs.py` lalu `--check`.

## Riwayat Pengerjaan
- 2026-12-11T03:21:52+07:00 — Inventaris dokumen; `module_facts.py` → 34 modul, 317 rute, 133 tabel, 18 UI generik.
- 2026-12-11T04:03:24+07:00 — 34/34 dokumen modul selesai. Gerbang dijalankan dari akar repo
  (`PYTHONIOENCODING=utf-8`), semuanya exit 0:
  - `python tools/analysis/gen_module_specs.py --check` (fakta dibangkitkan ulang dari kode) →
    `spesifikasi: 34/34 modul; 0 masalah` `OK`
  - `python tools/analysis/inventory.py` → `unscoped authenticated endpoints: []`
  - `python tools/analysis/check_endpoint_guards.py` → `endpoint tulis: 184; baseline: 184; ber-guard: 184` `OK`
  - `python tools/analysis/fkscan.py` → selesai
  - `python tools/analysis/db_lint.py` → `Status: OK`
  - `python tools/analysis/scope_lint.py` → `temuan: 122 (baseline 122)` `Status: OK`
  - `python tools/analysis/check_plan.py` → `tugas di TASKS.md: 129; tugas terjadwal: 129; WP: 46` `OK`
  - `python docs/system-analysis/specs/validate_manifests.py` → OK (peringatan lama: sha256 biner
    `pddikti_connector` masih placeholder)
  - Tidak ada perubahan kode Rust/frontend di task ini, jadi gerbang cargo/bun tidak dijalankan.
    Langkah CI baru belum dijalankan di GitHub (repo belum punya remote).
