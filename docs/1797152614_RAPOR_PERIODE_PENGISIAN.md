# Rapor: periode pengisian 10 jenis (backend, API, web)

## Informasi Task
- ID: 1797152614
- WP: — (permintaan pemilik; fitur Rapor di aplikasi nyata)
- Tugas terkait: FR-EDU-06 (rapor multi-format) di `mod-academic`, modul Academic
- Status: DONE
- Dibuat: 2026-12-13T09:23:34+07:00
- Agent/Pengembang: DeepSeek V4 (AI agent)

## Deskripsi Permasalahan
Pemilik meminta fitur **Rapor** yang benar-benar berfungsi (bukan UI demo/data dummy): CRUD 10 jenis
rapor (Harian, Mingguan, Bulanan, PTS, PAS, PAT, Semester Ganjil, Semester Genap, Kenaikan Kelas,
Projek/Kokurikuler), aktif/nonaktif, filter tahun ajaran/semester/kelas/jenis, status
Draft/Aktif/Selesai, unduh/cetak PDF, ringkasan jumlah, dan hak akses admin/guru.

Sebelumnya hanya ada `rpt_cards` (rapor per siswa) dan `rpt_templates`; tidak ada entitas yang
mengelola jadwal pengisian rapor per jenis/kelas. Halaman `/demo/guru/rapor` memakai data
localStorage, bukan database.

## Solusi & Rencana
- Migrasi baru `20261210000024_report_periods.sql`: tabel `rpt_report_periods` (nama, `report_type`
  10 nilai, `period_id` → tahun ajaran, `semester`, `study_group_id` → kelas opsional,
  `fill_starts_on`, `fill_ends_on`, `status` DRAFT/ACTIVE/COMPLETED, `note`, timestamps), cek rentang
  tanggal, `UNIQUE (scope_id, name)`, indeks, dan RLS `edutren_scope_allowed` + FORCE.
- `mod-academic` endpoint baru (prefix `/api/v1/academic`):
  - `GET /report-periods` — filter `period_id`, `study_group_id`, `semester`, `report_type`,
    `status`, `q`; kode dinormalisasi ke huruf besar.
  - `POST /report-periods` — validasi nama/jenis/semester/tanggal, referensi tahun ajaran & kelas
    dibatasi scope token dalam transaksi tenant; nama duplikat → 409.
  - `GET|PATCH|DELETE /report-periods/{id}` — baca, ubah sebagian (termasuk transisi status), hapus.
  - `GET /report-periods/{id}/pdf` — PDF dari `DocumentPdfQrEngine` (judul, jenis, tahun ajaran,
    semester, kelas, rentang pengisian, status, keterangan, hash SHA-256 + QR).
- Semua handler baca `AcademicRead`, semua tulis `AcademicWrite` (ADMIN/KEPALA/TEACHER/GURU/STAFF
  memegangnya; HUMAS/kontrak portal ditolak). Scope dari token, bukan body. Audit tulis otomatis
  lewat `module_guard` gateway.
- Web: halaman `/rapor` — kartu ringkasan (total/aktif/selesai/draft), form tambah/ubah, filter
  pencarian + tahun ajaran/semester/kelas/jenis/status, tabel dengan aksi Aktifkan/Selesaikan/
  Nonaktifkan/Ubah/Hapus/PDF. Tautan nav muncul bila modul `academic` aktif; kartu Apps "Academic"
  membuka `/rapor`. `/rapor` masuk daftar halaman terproteksi sesi.

## Lanjutan: demo, login demo, dan akses publik
- Demo: `rpt_report_periods` masuk skema demo (regenerasi `schema.generated.ts` lewat
  `tools/analysis/module_facts.py` → `gen_demo_schema.py`, 134 tabel), 10 baris contoh di
  `data/seed.ts` (SMA, semua jenis, status campuran), view khusus
  `lib/demo/views/academic/ReportPeriods.svelte` (`custom: "academic/report-periods"`) yang
  mencerminkan `/rapor`: ringkasan, form tambah/ubah, filter tahun ajaran/semester/kelas/jenis/
  status, aksi Aktifkan/Selesaikan/Nonaktifkan/Ubah/Hapus/Pratinjau PDF. Tombol mengikuti izin
  (`ACADEMIC_READ/WRITE` + akses fitur per peran); mode "semua lembaga" hanya-baca (lihat bagian
  aturan tulis di bawah).
- Login demo sungguhan: `lib/demo/state/auth.svelte.ts` (akun contoh, kata sandi `rahasia123`,
  kondisi `INVITED`/`LOCKED`/PPDB, sesi `localStorage`, `signIn`/`expire`/`signOut`). Rute
  `routes/demo/+layout.svelte` mengalihkan area admin/guru/siswa/wali ke `/demo/masuk?next=…` bila
  belum masuk; `routes/demo/masuk/+page.svelte` memverifikasi sandi (5 percobaan → 429), menerima
  `?sesi=habis`, dan pemilihan ruang kerja untuk akun multi-konteks. Bilah demo menampilkan akun aktif
  + tombol Keluar. Halaman publik, `masuk`, `aktivasi`, `setup`, `kondisi` tetap terbuka.
- Cloudflare Tunnel: `cloudflared tunnel create edutren` (`1c752b06-4f66-44cc-bd25-35f5eb3f92bd`),
  ingress `infra/cloudflared/config.yml` (`edutren.raporta.web.id` → `http://localhost:3096`), CNAME
  dibuat lewat `tunnel route dns`. Compose self-hosted memakai `ORIGIN` publik (`PUBLIC_ORIGIN`) dan
  `PROTOCOL_HEADER`/`HOST_HEADER` `x-forwarded-*` karena berada di belakang tunnel.

## Aturan tulis: Admin Yayasan melihat semua, mengubah setelah memilih lembaga
- Demo sebelumnya membiarkan Admin Yayasan (mode "semua lembaga") mengubah/menghapus baris lembaga
  mana pun lewat halaman generik (Ubah/Arsip/Hapus) dan lewat layar Rapor (Ubah/Aktifkan/Selesaikan/
  Nonaktifkan/Hapus). Itu menyimpang dari janji banner "pilih satu lembaga" dan dari `scopeForNew`
  yang sudah menolak tambah data lembaga tanpa lembaga aktif.
- Perbaikan di lapisan bersama `lib/demo/data/scope.ts` → `writeBlockedReason(table, row)`: baris
  lembaga hanya boleh diubah bila lembaga pemiliknya sedang dipilih; data yayasan hanya dari tampilan
  seluruh yayasan; tampilan seluruh yayasan menolak ubah/hapus data lembaga. `updateRow`, `deleteRow`,
  dan `archiveRow` (`data/api.ts`) memanggilnya (422 `UNIT_REQUIRED` / 403 `OUT_OF_SCOPE`) sebelum
  menyentuh data atau mengantre persetujuan, sehingga tautan `/ubah` langsung pun tertolak.
  `EntityDetail.svelte` menonaktifkan Ubah/Arsipkan/Hapus dengan alasan yang sama, dan
  `ReportPeriods.svelte` memakai `canEdit`/`canDelete` + penjaga simpan yang sadar mode semua lembaga.
- Aksi alur kerja (persetujuan, mutasi/terima siswa, cuti) **tidak** dibatasi oleh aturan ini karena
  memang lintas lembaga (mis. lembaga tujuan menerima mutasi); batasnya adalah CRUD langsung.
- Backend nyata tidak diubah: `create/update/delete_report_period` sudah memakai
  `auth.active_module_scope()` (scope dari token) dan RLS `edutren_scope_allowed` + predikat
  `scope_type/scope_id` pada UPDATE/DELETE, jadi tulis lintas lembaga sudah tertolak di server.

## Verifikasi
| Perintah | Hasil |
|---|---|
| `cargo fmt -p mod-academic -- --check` | exit 0 |
| `cargo clippy -p mod-academic --all-targets -- -D warnings` | exit 0 |
| `cargo test -p mod-academic` | 6 lulus |
| `cargo fmt -p edutren-tenant-tests -- --check` | exit 0 |
| `cargo clippy -p edutren-tenant-tests --all-targets -- -D warnings` | exit 0 |
| `cargo test -p edutren-tenant-tests --test report_periods` (DB `edutren-db` :5434) | 2 lulus: CRUD/filter/status/PDF dan validasi/batas tenant/RBAC |
| `python tools/analysis/inventory.py` + `check_endpoint_guards.py --write` lalu cek ulang | 187/187 endpoint tulis ber-guard, 187/187 teraudit, OK |
| `bun run check-types` (dari `frontend/`) | 5/5 paket, 0 galat 0 peringatan |
| `bun run build` (dari `frontend/`) | 2/2 tugas, exit 0 |
| Uji peramban `/demo` (login → pilih ruang kerja → Periode rapor) | Masuk `admin@alhikmah.sch.id` + `rahasia123` → pemilih 3 ruang kerja; "Periode rapor" 10 baris, ringkasan 10/4/4/2; pilih SMA → Ubah/Aktifkan/Hapus aktif, tambah rapor menaikkan total 10→11; Keluar → `/demo/masuk?next=…`; `/demo/admin` tanpa sesi → masuk; `/demo/publik` tetap terbuka |
| Uji peramban aturan tulis (Admin Yayasan, mode semua lembaga) | Periode rapor: Ubah/Aktifkan/Selesaikan/Hapus nonaktif dengan alasan "Pilih satu lembaga…"; detail peserta didik: Ubah/Arsipkan/Hapus nonaktif; `/mapel/{id}/ubah` langsung lalu Simpan → "Aksi gagal … (UNIT_REQUIRED)"; pilih SMA → Ubah mapel berhasil ("Mata pelajaran diperbarui") |
| `podman build -f infra/Dockerfile.backend` / `Dockerfile.web` | exit 0, image `edutren-selfhosted-api:latest` `341e585b` dan `edutren-selfhosted-web:latest` `4c6d2f0b` (rebuild aturan tulis) |
| Log API container baru | `PostgreSQL migrations verified` (termasuk `20261210000024`), listen `0.0.0.0:8080` |
| `GET /api/v1/academic/report-periods` tanpa token (langsung & lewat proksi web) | 401 (rute terpasang, ber-guard); `/health/ready` 200 |
| `curl https://edutren.raporta.web.id/{login,rapor,demo/masuk}` | 200 semua |
| Uji peramban lewat tunnel setelah container web baru | Admin Yayasan "Semua lembaga" → Ubah/Aktifkan/Selesaikan/Hapus nonaktif (alasan tampil di `title`); pilih SMA → semua aksi aktif; 10 baris rapor |

## Catatan
- Tidak menjalankan `cargo test --workspace` penuh; gate dijalankan untuk paket yang berubah
  (`mod-academic`, `edutren-tenant-tests`) plus uji DB. Risiko regresi lintas crate dinilai rendah
  karena perubahan hanya menambah rute/handler dan satu migrasi aditif.
- `rpt_cards` lama tidak diubah; tautan otomatis "periode rapor → kartu siswa" belum dibuat (belum
  diminta). Status pengisian yang tampil adalah status periode (Draft/Aktif/Selesai).
- Filter tabel dilakukan di klien atas daftar terbaru agar ringkasan tetap benar; endpoint server
  juga mendukung filter untuk klien lain.
- Container dev `edutren-db` (:5434) sebelumnya berhenti; dinyalakan untuk menjalankan uji DB.
- Deploy self-hosted: image API & web dibangun ulang dan container dijalankan ulang manual (`podman
  run`) karena `podman compose` tidak tersedia di mesin ini. Container web baru bernama
  `edutren-web` (bukan `edutren-selfhosted-web-1`): nama lama tidak bisa dipakai ulang karena sisa
  overlay storage Podman Windows yang gagal dibersihkan (`replacing mount point … directory not
  empty`). Port tetap `3096`.
- Tunnel berjalan sebagai proses latar (`cloudflared tunnel --config infra/cloudflared/config.yml run
  edutren`). Bila mesin reboot, jalankan lagi. Untuk permanen tanpa admin: buat tugas *Task
  Scheduler* "At logon" → `cloudflared.exe tunnel --no-autoupdate --config
  D:\project\rust\edutren\infra\cloudflared\config.yml run edutren` (butuh hak admin untuk
  mendaftarkannya). Layanan `Cloudflared` yang sudah ada memakai tunnel lain (token remote), jadi
  jangan menimpa config layanan itu. Config ada di repo, kredensial tunnel di `C:\Users\njs\.cloudflared`.
- `PUBLIC_ORIGIN=https://edutren.raporta.web.id` di `infra/.env` dipakai `ORIGIN` web; web juga
  memakai `x-forwarded-proto`/`x-forwarded-host` dari Cloudflare. `CORS_ALLOWED_ORIGINS` API memuat
  origin publik + `http://localhost:3096`.
