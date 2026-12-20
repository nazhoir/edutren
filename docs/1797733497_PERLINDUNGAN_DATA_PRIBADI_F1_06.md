# Perlindungan data pribadi: masking, akses, retensi, berkas privat (F1.06)

## Informasi Task
- ID: 1797733497
- Tugas: F1.06 (termasuk NFR-SEC-04)
- Keputusan terkait: K-K (masker NIK pegawai), D-09 (RLS)
- Status: DONE
- Dibuat: 2026-12-20T09:24:57+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
Lingkup (TASKS.md): masker NIK/telepon/alamat/data kesehatan di daftar dan ekspor; larangan data pribadi di log;
akses penuh hanya untuk izin tertentu dan teraudit; retensi audit dan purge data terhapus (UU PDP); berkas privat
(SK, ijazah, KK, nota, lampiran pelamar) terpisah dari aset publik dengan tautan unduh ≤ 10 menit.

Kondisi awal (diperiksa dari kode):
- Masker hanya di modul pegawai (`mask_nik`, `mask_contact`, `mask_email` lokal). Daftar dan detail siswa serta daftar
  pelamar mengembalikan NIK/kontak penuh ke semua pemegang izin baca. Tampilan penuh tidak diaudit.
- Berkas pribadi (KTP, KK, akta, ijazah, SK pegawai) disimpan sebagai **data URL di kolom basis data**; SK pegawai
  bahkan mewajibkan data URL. Tidak ada penyimpanan privat atau tautan sementara.
- `TraceLayer` bawaan mencatat URI lengkap (termasuk `?nik=` milik `/persons/lookup`) pada level debug; log
  notifikasi mencetak alamat email penerima.
- Tidak ada retensi: log audit append-only tanpa jalur purge; token kedaluwarsa menumpuk.

## Fitur/Target
- [x] Helper masker bersama `edutren-shared/src/pii.rs` (`mask_nik`, `mask_phone`, `mask_email`, `mask_text`,
  aksi `PII_VIEWED`) + 3 uji unit.
- [x] Siswa: daftar memasker NIK tanpa `ACADEMIC_WRITE`; detail memasker NIK/tempat lahir/alamat untuk baca-saja,
  penuh untuk `ACADEMIC_WRITE` dengan audit `PII_VIEWED`. Ekspor CSV siswa memang tanpa NIK.
- [x] Pegawai: detail penuh (`HR_WRITE`) kini diaudit `PII_VIEWED`.
- [x] Pelamar: daftar memasker email/telepon tanpa `HR_WRITE`.
- [x] Log: span HTTP hanya metode + path; email penerima di log notifikasi dimasker; lint baru
  `tools/analysis/pii_log_lint.py` (0 temuan, diuji dengan probe) dan langkah CI.
- [x] Retensi: migrasi 097 menambah `audit_retention_days` (bawaan 1825, 365–3650) dan
  `deleted_person_retention_days` (bawaan 30, 7–3650) ke setelan keamanan; trigger audit hanya mengizinkan DELETE
  oleh job retensi (`edutren.audit_purge`) untuk baris > 365 hari; job harian `core.data_retention` menghapus audit
  lama, token sesi/aktivasi usang, hitungan login usang, dan menganonimkan `core_persons` yang dihapus.
  Setelan dapat diubah superadmin (UI `/server`).
- [x] Berkas privat: `core_private_files` (RLS) + `EDUTREN_PRIVATE_STORAGE_DIR` (mode 0700, nama di disk tanpa
  nama asli); `POST /api/v1/files`, `POST /api/v1/files/{id}/link` (HMAC-SHA256, ≤ 600 detik, izin per tujuan,
  audit), `GET /api/v1/files/download/{token}` (`no-store`, `attachment`).
- [x] Dokumen identitas orang wajib `file:<uuid>` (foto tetap data URL); `receipt_key` klaim dan `diploma_key`
  pelamar menolak isi mentah `data:` dan rujukan asing; SK pegawai dipindah server ke berkas privat dan diunduh
  lewat tautan (data URL lama tetap terbaca).
- [x] Web: unggah KTP/KK/akta/ijazah lewat berkas privat, unduh lewat tautan; unduh SK memakai `download_url`;
  kartu setelan menampilkan dua setelan retensi.
- [x] Dokumen kebijakan `docs/07-deployment/kebijakan-data-pribadi.md`; runbook cadangan dan `infrastructure.md`
  diperbarui.

## Solusi & Rencana
Berkas utama:
- `backend/migrations/20261210000097_personal_data_protection.sql`
- `backend/crates/edutren-shared/src/pii.rs`, `backend/crates/edutren-core/src/files.rs` (baru)
- `edutren-core`: `security.rs` (setelan retensi), `scheduler/jobs.rs` (`data_retention`), `documents.rs`,
  `config.rs` (`private_storage_dir`), `lib.rs` (rute `/files`)
- Modul: `mod-students`, `mod-employees` (`lib.rs`, `hr_admin.rs`), `mod-recruitment`, `mod-expenses`
- Gateway: `main.rs` (span HTTP), `notifications.rs`
- Uji: `backend/tests/tenant/tests/personal_data.rs` (5 uji), uji unit `pii` dan `files`
- Web: `api-client` (`uploadPrivateFile`, `privateFileLink`, tipe), `PersonDocumentsCard.svelte`,
  `SecuritySettingsCard.svelte`, `routes/employees/[id]/+page.svelte`
- Dev: `infra/dev-gateway-unit.sh` (`EDUTREN_PRIVATE_STORAGE_DIR=$DATA_DIR/private`), `backend/.env.example`,
  `.gitignore` (`backend/data/`)

Keputusan desain (rekomendasi agen, sesuai persetujuan umum pemilik):
- Nilai penuh = izin tulis modul pemilik data. Daftar untuk penulis tetap penuh (alur edit membutuhkannya); hanya
  tampilan detail satu rekaman yang diaudit agar log tidak banjir.
- Tautan unduh tidak butuh sesi (dapat dibuka di tab baru) tetapi terikat pengguna penerbit dan kedaluwarsa ≤ 10 menit.
- Anonimisasi, bukan hapus baris, untuk `core_persons` agar riwayat nilai/transaksi tetap utuh.

## Progress
### Sudah Dikerjakan
Semua target di atas.
### Belum Dikerjakan
- PDF modul `Sign` masih disimpan di basis data (dokumen bertanda tangan; perlu desain verifikasi publik). Dicatat
  untuk audit modul F4.
- Data kesehatan/BK: akses per kasus sudah ada (`bk_case_access`); tidak ada masker tambahan di tugas ini.
- Berkas privat yatim (diunggah lalu transaksi modul gagal) belum dibersihkan otomatis.
- Gateway dev belum dipasang ulang (migrasi 096 dan 097 akan diterapkan saat start; unit perlu
  `infra/dev-gateway-unit.sh install` agar `EDUTREN_PRIVATE_STORAGE_DIR` terpasang).

## Gate
| Perintah | Hasil |
|---|---|
| uji tenant `--test personal_data`, `DATABASE_URL`=`edutren_app`, `EDUTREN_TEST_MIGRATE_URL`=`edutren_migrator` | 5 lulus, 0 gagal |
| `python3 tools/analysis/pii_log_lint.py` | temuan 0; probe `tracing::info!(%nik)` dan `phone = %p` tertangkap |
| `infra/dev-web.sh check` | svelte-check 0 galat 0 peringatan; 166 uji lulus |
| `infra/dev-rust.sh cargo fmt --all -- --check` | exit 0 |
| `infra/dev-rust.sh cargo clippy -j 1 --workspace --all-targets -- -D warnings` | exit 0 (setelah alias tipe di uji) |
| `infra/dev-test.sh cargo test -j 1 --workspace --no-fail-fast` | 531 lulus, 0 gagal |
| suite tenant `edutren_app`/`edutren_migrator` (`-j 1`) | 138 lulus, 0 gagal |
| `check_endpoint_guards.py`, `scope_lint.py`, `db_lint.py`, `check_plan.py` | OK |

## Riwayat Pengerjaan
- 2026-12-20T09:24:57+07:00 — implementasi selesai, uji terarah lulus; gate penuh dijalankan.
- 2026-12-20T09:36+07:00 — gate penuh lulus (run pertama terputus karena server T3 restart; container uji yatim
  dihentikan berdasarkan nama lalu gate diulang). DONE.
