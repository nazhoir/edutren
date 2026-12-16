# 03 — Protokol Kerja AI Agent (dan Pengembang)

Tujuan: setiap sesi baru dapat melanjutkan pekerjaan **tanpa ingatan sesi sebelumnya**, hanya dari berkas di repo.

## 1. Lingkungan (fakta, 2026-12-09)

| Hal | Nilai |
|---|---|
| Mesin pengembangan | Windows 11; shell PowerShell 5.1 dan Git Bash |
| Target produksi | Linux Ubuntu LTS / Debian stabil (D-11). Kode khusus Linux (soket Unix, `SO_PEERCRED`, systemd) ditulis dengan `#[cfg(target_os = "linux")]` dan pengganti dev di Windows |
| Database dev | PostgreSQL 17 di container Podman `edutren-db`, port host **5434** (`.env.example` masih 5432 — ikuti `backend/.env` lokal) |
| Git | **Belum repository git** sampai WP-0.1. Jangan commit/push kecuali diminta |
| Rahasia | `backend/.env`, `infra/.env` berisi rahasia nyata. Tampilkan **nama key saja**, jangan pernah nilainya |
| Python | untuk `tools/analysis/`; validator manifest butuh paket `jsonschema` |

## 2. Memulai Sesi (urutan baca wajib)

1. `AGENTS.md` (root) — konteks singkat dan aturan keras.
2. `docs/implementation-plan/PROGRESS.md` — WP aktif, status, catatan penghalang.
3. Baris WP di `00-MASTER-PLAN.md` §4 → daftar T-xxx → blok tugas tersebut di `docs/system-analysis/TASKS.md` (kriteria penerimaan).
4. Task file WP bila sudah ada (`docs/<UNIX>_<NAMA>.md`): bagian Progress dan Riwayat.
5. Dokumen yang dirujuk tugas (05-gap, 06-business-rule, 08–11) — **hanya bagian yang dirujuk**.
6. `GUIDELINE.md` + `02-ENGINEERING-STANDARDS.md` bagian yang relevan dengan berkas yang akan diubah.
7. `DECISIONS.md` bila WP ber-catatan "butuh D-xx/K-xx".

## 3. Verifikasi Sebelum Bertindak

Dokumen dapat tertinggal dari kode. Sebelum mengubah:
1. Baca kode yang akan diubah; pastikan masalah yang dideskripsikan TASKS.md **masih ada**. Bila sudah diperbaiki, catat di task file dan perbarui TASKS/PROGRESS — jangan mengulang pekerjaan.
2. Untuk WP yang menyentuh endpoint/skema, jalankan alat analisis untuk angka awal (baseline):
   ```
   python tools/analysis/inventory.py
   python tools/analysis/gen_inventory_md.py
   python tools/analysis/fkscan.py
   ```
3. Bila dokumen bertentangan dengan kode, **kode benar**; perbaiki dokumennya (GUIDELINE §1).

## 4. Mengerjakan WP

1. **Pilih**: WP pertama berstatus `TODO`/`IN_PROGRESS` di milestone aktif yang prasyaratnya terpenuhi. Jangan lompat milestone tanpa catatan alasan.
2. **Task file**: buat `docs/<UNIX_DETIK>_<NAMA_UPPER_SNAKE>.md` (templat §7) atau lanjutkan yang ada. Ubah status WP di PROGRESS menjadi `IN_PROGRESS`.
3. **Implementasi kecil bertahap**: satu T-xxx atau satu langkah koheren per iterasi; build hijau sebelum lanjut. Ikuti templat 02-ENGINEERING-STANDARDS.
4. **Test dulu untuk perbaikan bug**: tulis test yang gagal, perbaiki, test lulus.
5. **Gate** (GUIDELINE §13) — jalankan yang relevan, minimal:
   ```
   cd backend
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
   Perubahan migrasi: `APP_MODE=migrate cargo run --quiet --bin edutren-server` (DB dev). Frontend: `bun run check-types`, `bun run build` di `frontend/`. Alat analisis diulang bila endpoint/skema berubah; angka sesudah dicatat.
6. **Catat bukti**: perintah + ringkasan hasil (jumlah test lulus, angka inventaris sebelum/sesudah) di Riwayat task file.
7. **Tutup**: kriteria penerimaan semua T-xxx terpenuhi → status `DONE` di PROGRESS dan kolom Status di TASKS.md. Belum terpenuhi → tetap `IN_PROGRESS` dengan "Belum Dikerjakan" yang jelas.

## 5. Mengakhiri Sesi (selalu, juga bila terputus di tengah)

1. Task file: perbarui Progress (Sudah/Belum Dikerjakan) dan tambahkan entri Riwayat (`2026-12-09T14:30:00+07:00`).
2. PROGRESS.md: status WP + satu baris Log Sesi.
3. DECISIONS.md: keputusan baru atau asumsi yang dipakai.
4. Dokumen rancangan/GUIDELINE bila standar berubah; `docs/README.md` bila ada dokumen baru.
5. Ringkasan serah terima ke pengguna (§8).

## 6. Kapan Berhenti dan Bertanya

- WP membutuhkan keputusan `TERBUKA` (DECISIONS) atau K-xx tanpa jawaban.
- Perubahan akan menghapus data, berkas di luar rencana, atau mengubah perilaku yang dipakai pengguna tanpa jalur kompatibilitas.
- Perlu rotasi rahasia, akses produksi, atau operasi git ke remote.
- Temuan baru yang mengubah urutan milestone (catat sebagai temuan di 05-gap dan tanyakan).

## 7. Templat Task File

```markdown
# <Judul Ringkas>

## Informasi Task
- ID: <UNIX_DETIK>
- WP: WP-x.y
- Tugas: T-xxx, T-yyy
- Status: IN_PROGRESS
- Dibuat: <ISO 8601 +07:00>
- Agent/Pengembang: <nama>

## Deskripsi Permasalahan
<kondisi aktual terverifikasi + rujukan temuan (C-/H-/M-…) dan berkas:baris>

## Fitur/Target
<kriteria penerimaan dari TASKS.md, sebagai daftar periksa>
- [ ] ...

## Solusi & Rencana
<langkah, berkas yang diubah, migrasi, dampak kompatibilitas, rencana pembatalan>

## Progress
### Sudah Dikerjakan
### Belum Dikerjakan

## Riwayat Pengerjaan
- <ISO 8601 +07:00> — <apa yang dilakukan>; bukti: `<perintah>` → <hasil>
```

## 8. Templat Serah Terima (pesan akhir sesi)

```
WP: WP-x.y (status: ...)
Selesai: T-xxx (kriteria 1–3), ...
Bukti: cargo test --workspace → N lulus; inventory: guard 10→45
Belum: ...
Perlu keputusan: D-xx / K-xx (...)
Langkah berikutnya: ...
Task file: docs/<...>.md
```

## 9. Larangan Proses

- Mengubah kode tanpa WP/task file (kecuali perbaikan typo dokumen).
- Menjalankan `bun run check` tanpa sengaja (Biome menulis ulang berkas); gunakan `check-types`.
- Mengedit migrasi lama; mengubah `bun.lock`/`Cargo.lock` manual.
- Mencetak nilai rahasia; menyalin `.env` ke dokumen/log.
- Menulis klaim "sudah diuji/diverifikasi" tanpa menjalankan perintah.
- Menghapus berkas di luar daftar WP-0.1 tanpa konfirmasi pemilik.
- Commit/push tanpa diminta.
