# Rencana Induk — Edutren Menuju Siap Produksi

Dibuat: 2026-12-19. Menggantikan seluruh rencana lama (M0–M12, WP-x.y, T-xxx) yang sudah dihapus.
Status setiap tugas **hanya** dicatat di [PROGRESS.md](PROGRESS.md); rincian tugas di [TASKS.md](TASKS.md);
keputusan yang mengikat di [DECISIONS.md](DECISIONS.md). Validator: `python3 tools/analysis/check_plan.py`.

## 1. Tujuan

Rilis **Edutren 1.0** yang dapat dipasang dan dioperasikan sendiri oleh satu Yayasan atau satu lembaga
mandiri, sesuai model produk **K-67**:

| Keinginan pemilik | Ukuran "siap produksi" |
|---|---|
| Bebas dipakai; semua modul gratis; aplikasi mobile resmi gratis | Tidak ada kunci berbayar di gateway, web, maupun mobile resmi. Yang berbayar adalah Edutren managed dan layanan tambahan aplikasi mobile (UI kustom, publikasi Play Store), sesuai `edutren-website/packages/data/pricing.json`. |
| Token lisensi gratis tetap wajib | Yayasan/lembaga hanya bisa dibuat dengan token `v4.public` yang sah dari dashboard Edutren; token tidak membatasi jumlah modul. |
| Satu instalasi = satu Yayasan **atau** satu lembaga mandiri | Bentuk ruang kerja kedua ditolak; data lembaga di instalasi Yayasan terikat ke Yayasan; lembaga yang keluar memakai ekspor arsip lalu impor di instalasi mandiri baru. |
| Pasang lewat biner **atau** image Docker | Dua jalur resmi teruji: biner + systemd (Ubuntu/Debian) dan image Docker + Compose, dengan panduan setara dan prosedur upgrade/rollback. |
| Modul dapat dilepas-pasang selama belum berdata | Copot ditolak `MODULE_HAS_DATA` bila ada data; nonaktif selalu boleh; copot setelah arsip + hapus permanen. |
| Satu pengguna, satu akun, banyak peran | Satu akun berpindah konteks Yayasan, lembaga, dan portal tanpa akun kedua. |
| Modul dapat dijalankan di server lain | Driver `REMOTE` teruji lintas mesin dengan pemasang node modul (biner/Docker). |
| Satu domain, atau domain/subdomain per modul | `cbt.domain.example` dan domain tunggal sama-sama teruji, dengan satu sesi login. |
| UI berbahasa Indonesia; URL dan kode berbahasa Inggris | Gerbang otomatis menolak URL berbahasa Indonesia dan teks UI berbahasa Inggris. |

Selain itu produksi menuntut: keamanan (rahasia, isolasi tenant, data pribadi), keandalan (backup teruji,
observabilitas, upgrade aman), kinerja terukur, uji otomatis yang menutup alur kritis, dan dokumentasi
pengguna.

## 2. Fase

Fase dikerjakan berurutan menurut kriteria keluar. Tugas dalam satu fase boleh dikerjakan paralel selama
dependensinya terpenuhi. Prioritas: **P0** pemblokir rilis, **P1** wajib untuk 1.0, **P2** sebaiknya ada
di 1.0, **P3** setelah 1.0.

| Fase | Nama | Tujuan | Kriteria keluar |
|---|---|---|---|
| F0 | Pembersihan dan fondasi | Repo bebas berkas/kode yang bertentangan dengan K-67; dokumen ditulis ulang dari kode; gerbang uji hijau dan andal. | Semua dokumen di `docs/` sesuai kode; `cargo test --workspace` dan `bun run test` hijau tanpa uji rapuh; CI berjalan di remote. |
| F1 | Keamanan dan integritas data | Menutup pemblokir keamanan sebelum ada data nyata. | Produksi menolak konfigurasi tidak aman; hutang scope/RLS nol; header keamanan aktif; data pribadi termasker; tinjauan ASVS L2 tanpa temuan tinggi terbuka. |
| F2 | Model produk K-67 tuntas | Seluruh perilaku produk sesuai keinginan pemilik. | Setiap baris tabel §1 terbukti oleh uji otomatis atau uji ujung-ke-ujung tercatat. |
| F3 | Modularitas dan runtime modul | Modul benar-benar dapat dipasang, dicopot, dipisah server, dan di-upgrade sendiri. | FK/SQL/impor lintas modul nol (kecuali lewat port); sidecar dan node `REMOTE` teruji; paket bertanda tangan dengan pencabutan kunci. |
| F4 | Kelengkapan fungsional modul | Setiap modul memenuhi spesifikasinya di `docs/modules/`. | Tiap kelompok modul lulus audit spesifikasi, punya uji tenant + matriks izin, dan memakai paginasi server. |
| F5 | Antarmuka web, portal, dan mobile | Layar konsisten, aksesibel, dan teruji ujung-ke-ujung; aplikasi mobile resmi terbit. | Uji E2E alur kritis hijau; WCAG 2.1 AA; aplikasi resmi terbit di toko aplikasi. |
| F6 | Instalasi, operasi, dan kinerja | Instalasi, upgrade, backup, pemantauan, dan kapasitas terbukti. | Instal bersih + upgrade + restore teruji di Ubuntu 24.04 dan Debian 13 (biner) serta Docker; target kinerja tercapai. |
| F7 | Kualitas, rilis, dan go-live | Rilis 1.0 bertanda tangan dengan dokumentasi pengguna dan uji pilot. | Checklist go-live terpenuhi; pilot lembaga berjalan tanpa insiden kritis selama masa uji. |

## 3. Urutan dan Jalur Kritis

```mermaid
flowchart LR
  F0[F0 Fondasi] --> F1[F1 Keamanan]
  F0 --> F2[F2 Model K-67]
  F1 --> F3[F3 Modularitas]
  F2 --> F3
  F1 --> F4[F4 Fungsional modul]
  F3 --> F4
  F4 --> F5[F5 Web, portal, mobile]
  F3 --> F6[F6 Instalasi dan operasi]
  F5 --> F7[F7 Rilis 1.0]
  F6 --> F7
```

Jalur kritis rilis: F0.11 (gerbang andal) → F1.01/F1.02/F1.03 (keamanan inti) → F2.01–F2.04 (lepas-pasang
dan ekspor lembaga) → F3.05–F3.07 (runtime dan node modul) → F6.01/F6.02 (dua jalur instalasi) →
F6.04 (backup teruji) → F7.05 (pilot) → F7.06 (go-live).

## 4. Aturan Rencana

1. Satu sesi kerja mengambil satu atau beberapa tugas yang dependensinya sudah `DONE`, berurutan menurut
   fase dan prioritas, kecuali pemilik meminta lain.
2. Setiap pekerjaan punya task file `docs/<UNIX>_<NAMA>.md` (templat GUIDELINE §14.2) yang ditautkan dari
   baris status di PROGRESS. Tugas `DONE` wajib menautkan task file yang memuat perintah gerbang dan hasilnya.
3. Tugas baru, pemecahan tugas, atau perubahan kriteria selesai ditulis di TASKS.md lalu
   `check_plan.py` dijalankan. ID tugas tidak pernah dipakai ulang.
4. Bila keputusan pemilik dibutuhkan, tugas berstatus `BLOCKED` dengan pertanyaan yang jelas di kolom
   catatan PROGRESS.
5. Angka di dokumen (jumlah modul, tabel, endpoint, hutang) diambil dari keluaran alat di
   `tools/analysis/`, bukan disalin dari dokumen lain.

## 5. Kondisi Awal (diukur 2026-12-19)

| Ukuran | Nilai | Sumber |
|---|---|---|
| Kode modul (`ModuleCode`) / crate `mod-*` | 36 / 35 | `edutren-shared/src/modules.rs`, `backend/crates/modules/` |
| Manifest modul + platform | 36 + 4 | `python3 tools/analysis/gen_module_manifests.py --check` |
| Endpoint terinventaris / tulis ber-guard | 416 / 221 | `inventory.py`, `check_endpoint_guards.py` |
| Tabel di katalog kolom tulis | 273 | `gen_writable_columns.py` |
| FK lintas modul / SQL lintas modul | 85 / 2 | `fkscan.py`, `db_lint.py` |
| Tabel inti ber-scope tanpa RLS | 4 | `db_debt.json` |
| Temuan scope (kueri ID tanpa predikat scope) | 112 | `scope_lint.py` |
| Crate modul yang mengimpor crate modul lain | 15 | `Cargo.toml` modul |
| Kueri daftar dengan `LIMIT 200` tetap | 71 | `grep "LIMIT 200"` |
| Uji Rust lulus / gagal | 493 / 4 (1 ekspektasi usang, 3 rapuh saat paralel) | `cargo test --workspace --no-fail-fast` |
| Uji web | 164 lulus; `check-types` 0 galat | `infra/dev-web.sh check` |
| Migrasi inti terakhir | `20261210000093_k67_cleanup.sql` | `backend/migrations/` |
