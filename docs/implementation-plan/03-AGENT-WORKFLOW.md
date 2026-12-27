# 03 — Protokol Kerja AI Agent (dan Pengembang)

Tujuan: setiap sesi baru dapat melanjutkan pekerjaan **tanpa ingatan sesi sebelumnya**, hanya dari berkas di repo.

## 1. Lingkungan (fakta, 2026-12-19)

| Hal | Nilai |
|---|---|
| Mesin pengembangan | Debian 13 (trixie), bash, Podman rootless. Toolchain Rust dan Bun **tidak** dipasang di host: Rust lewat `infra/dev/rust.sh`, web lewat `infra/dev/web.sh` |
| Artefak build Rust | volume Podman `edutren_target` (`~/.local/share/containers/storage/volumes/edutren_target/_data/`), **bukan** `backend/target/` |
| Target produksi | Linux Ubuntu LTS / Debian stabil (D-11), dipasang lewat biner (systemd) atau image Docker (K-67) |
| Database dev | PostgreSQL 17 di container Podman `edutren-db`, port host **5434** (`infra/dev/db-podman.sh`); `backend/.env` dibuat `infra/dev/env-write.sh` |
| Layanan dev | gateway `edutren.service` (:8080, `infra/dev/gateway-unit.sh`), web `edutren-web.service` (:3096, `infra/dev/web.sh up`), tunnel publik `edutren-tunnel.service` |
| Git | Repository git lokal tanpa remote (F0.12). Jangan commit/push kecuali diminta |
| Rahasia | `backend/.env`, `infra/compose/.env` (dulu `infra/.env`), `~/.config/edutren/*` berisi rahasia nyata. Tampilkan **nama key saja**, jangan pernah nilainya |
| Python | `python3` untuk `tools/analysis/`; validator manifest butuh paket `jsonschema` |

## 2. Memulai Sesi (urutan baca wajib)

1. `AGENTS.md` (root) — konteks singkat dan aturan keras.
2. `docs/implementation-plan/PROGRESS.md` — fase aktif, status tugas, catatan penghalang.
3. Blok tugas `### F<x>.<yy>` di `TASKS.md` (lingkup dan kriteria selesai) dan kriteria keluar fasenya di `00-MASTER-PLAN.md`.
4. Task file tugas itu bila sudah ada (`docs/tasks/<UNIX>_<NAMA>.md`): bagian Progress dan Riwayat.
5. Keputusan yang disebut tugas di `DECISIONS.md` (`K-xx`, `D-xx`).
6. `GUIDELINE.md` + `02-ENGINEERING-STANDARDS.md` bagian yang relevan dengan berkas yang akan diubah.
7. Dokumen rancangan (`docs/system-analysis/08…11`, `docs/modules/<modul>.md`) — **hanya bagian yang relevan**.

## 3. Verifikasi Sebelum Bertindak

Dokumen dapat tertinggal dari kode. Sebelum mengubah:
1. Baca kode yang akan diubah; pastikan masalah yang dideskripsikan tugas **masih ada**. Bila sudah beres, catat di task file, tandai tugas sesuai bukti di PROGRESS, dan jangan mengulang pekerjaan.
2. Untuk tugas yang menyentuh endpoint/skema, catat angka awal:
   ```
   python3 tools/check/check_endpoint_guards.py
   python3 tools/check/scope_lint.py
   python3 tools/check/db_lint.py
   python3 tools/analysis/fkscan.py
   ```
3. Bila dokumen bertentangan dengan kode, **kode benar**; perbaiki dokumennya (GUIDELINE §1).

## 4. Mengerjakan Tugas

1. **Pilih**: tugas `TODO`/`SEBAGIAN` di fase aktif yang semua dependensinya `DONE`, mulai dari prioritas tertinggi (`P0` dulu). Permintaan eksplisit pemilik boleh mendahului; catat di task file dan Log Sesi. Jangan lompat fase tanpa catatan alasan.
2. **Pecah tugas `XL`** menjadi beberapa tugas baru (nomor berikutnya di fase yang sama) sebelum mulai; perbarui `TASKS.md`, `PROGRESS.md`, lalu jalankan `check_plan.py`.
3. **Task file**: buat `docs/tasks/<UNIX_DETIK>_<NAMA_UPPER_SNAKE>.md` (templat §7) atau lanjutkan yang ada. Ubah status tugas di PROGRESS menjadi `IN_PROGRESS`.
4. **Implementasi kecil bertahap**: satu langkah koheren per iterasi; build hijau sebelum lanjut. Ikuti templat 02-ENGINEERING-STANDARDS.
5. **Test dulu untuk perbaikan bug**: tulis test yang gagal, perbaiki, test lulus.
6. **Gate** (GUIDELINE §13) — jalankan yang relevan, minimal:
   ```
   infra/dev/rust.sh cargo fmt --all -- --check
   infra/dev/rust.sh cargo clippy --workspace --all-targets -- -D warnings
   infra/dev/rust.sh cargo test --workspace
   infra/dev/web.sh check
   ```
   Perubahan migrasi: `infra/dev/rust.sh env APP_MODE=migrate cargo run --quiet --bin edutren-server` (DB dev). Build web: `infra/dev/web.sh build`. Generator artefak dijalankan dengan `--check`; alat analisis diulang bila endpoint/skema berubah dan angka sesudahnya dicatat.
7. **Catat bukti**: perintah + ringkasan hasil (jumlah test lulus, angka sebelum/sesudah) di bagian Gate dan Riwayat task file.
8. **Tutup**: semua kriteria selesai terbukti → status `DONE` di PROGRESS dengan tautan task file. Belum terpenuhi di akhir sesi → `SEBAGIAN` (atau `BLOCKED` beserta penghalangnya) dengan "Belum Dikerjakan" yang jelas. Jalankan `python3 tools/check/check_plan.py`.
9. **Pasang ulang layanan dev** bila kode gateway/web berubah dan pemilik memakai lingkungan dev: biner dari volume `edutren_target` ke `~/.local/share/edutren/bin/` (simpan `.prev`), `infra/dev/gateway-unit.sh restart`, `infra/dev/web.sh build && infra/dev/web.sh up`, lalu periksa `/health/ready`.

## 5. Mengakhiri Sesi (selalu, juga bila terputus di tengah)

1. Task file: perbarui Progress (Sudah/Belum Dikerjakan), Gate, dan tambahkan entri Riwayat (`2026-12-19T14:30:00+07:00`).
2. PROGRESS.md: status tugas, bagian Fase Aktif bila berubah, dan satu baris Log Sesi.
3. DECISIONS.md: keputusan baru (entri `K-68`, …) atau asumsi yang dipakai.
4. GUIDELINE §15 bila angka pelanggaran berubah; `docs/README.md` bila ada dokumen baru.
5. Ringkasan serah terima ke pengguna (§8).

## 6. Kapan Berhenti dan Bertanya

- Tugas membutuhkan keputusan berstatus `REKOMENDASI` yang belum dikonfirmasi pemilik dan hasilnya sulit dibalik.
- Perubahan akan menghapus data, berkas di luar lingkup tugas, atau mengubah perilaku yang dipakai pengguna tanpa jalur kompatibilitas.
- Perlu mengosongkan DB dev (`infra/dev/db-reset.sh`), rotasi rahasia, akses produksi, atau operasi git ke remote.
- Temuan baru yang mengubah urutan fase: catat di task file, tambahkan tugas baru di `TASKS.md` bila perlu, dan tanyakan.

## 7. Templat Task File

```markdown
# <Judul Ringkas>

## Informasi Task
- ID: <UNIX_DETIK>
- Tugas: F<x>.<yy>[, F<x>.<zz>] | permintaan pemilik
- Keputusan terkait: K-xx, D-xx | —
- Status: IN_PROGRESS
- Dibuat: <ISO 8601 +07:00>
- Agent/Pengembang: <nama>

## Deskripsi Permasalahan
<kondisi aktual terverifikasi di kode, dengan berkas:baris>

## Fitur/Target
<kriteria selesai dari TASKS.md, sebagai daftar periksa>
- [ ] ...

## Solusi & Rencana
<langkah, berkas yang diubah, migrasi, dampak kompatibilitas, rencana pembatalan>

## Progress
### Sudah Dikerjakan
### Belum Dikerjakan

## Gate
| Perintah | Hasil |
|---|---|
| `infra/dev/rust.sh cargo test --workspace` | N lulus, M gagal (sebutkan) |

## Riwayat Pengerjaan
- <ISO 8601 +07:00> — <apa yang dilakukan>; bukti: `<perintah>` → <hasil>
```

## 8. Templat Serah Terima (pesan akhir sesi)

```
Tugas: F<x>.<yy> (status: ...)
Selesai: kriteria 1–3 ...
Bukti: cargo test --workspace → N lulus; scope_lint 112→100
Belum: ...
Perlu keputusan: K-xx (...)
Langkah berikutnya: F<x>.<zz>
Task file: docs/<...>.md
```

## 9. Larangan Proses

- Mengubah kode tanpa task file (kecuali perbaikan typo dokumen).
- Menjalankan `bun run check` tanpa sengaja (Biome menulis ulang berkas); gunakan `check-types`.
- Mengedit migrasi lama; mengubah `bun.lock`/`Cargo.lock` manual.
- Mencetak nilai rahasia; menyalin `.env` ke dokumen/log.
- Menulis klaim "sudah diuji/diverifikasi" tanpa menjalankan perintah.
- Menghapus berkas di luar lingkup tugas tanpa konfirmasi pemilik.
- Commit/push tanpa diminta.
- Menulis ID tugas (`F…`) di kode atau komentar kode; rujuk aturan (`BR-…`) atau keputusan (`K-…`).
