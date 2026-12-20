# Dokumen Pengembangan dan Pengujian

## Informasi Task
- ID: 1797694304
- Tugas: F0.07
- Keputusan terkait: K-67
- Status: SEBAGIAN
- Dibuat: 2026-12-19T22:31:44+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
Empat berkas pengembangan dan pengujian memuat klaim yang tidak sesuai kode:
- `docs/05-development/git-workflow.md`: menyebut cakupan `entitlement` dan `apps-registry`, tag `vX.Y.Z` yang memicu build
  Docker (tidak ada di CI), `runtimeVersion` berbasis saluran (kode memakai `appVersion`), dan kebijakan kompatibilitas
  mobile yang tidak ditegakkan.
- `docs/05-development/coding-standards.md`: rujukan ke `WP-3.1`, `FlashList` (tidak ada di repositori), "28 modul", dan
  aturan `OFFSET`/`unwrap`/`f64` yang belum dipenuhi, tanpa status penegakan.
- `docs/06-testing/test-plan.md`: "37 kode modul", mode `AFFILIATED`, paket langganan mobile, dan E2E Playwright/Maestro
  yang belum ada, ditulis seolah sudah berjalan.
- `docs/06-testing/test-cases.md`: 30 kasus uji tanpa status otomasi; rujukan `WP-12.1`/`WP-12.2`.
- `docs/05-development/setup-guide.md`: sudah sesuai kode pada sebagian besar langkah (diperiksa: skrip `infra/*.sh`,
  skrip `dev:web`, rute `[...path]`, `/swagger-ui` non-produksi, nama env `BRAND_TENANT_SLUG` dan
  `PUBLIC_API_BASE_URL_INTERNAL`). Belum ada bagian uji basis data.

## Fitur/Target
- [x] `05-development/git-workflow.md` sesuai kode (CI, runtimeVersion, cakupan, migrasi). Kriteria F0.07 untuk komit
  dan rilis tercatat sebagai target bila belum ditegakkan.
- [x] `05-development/setup-guide.md` memuat langkah basis data uji (`infra/dev-db-test.sh`, `infra/dev-test.sh`) dan
  peringatan konfirmasi pemilik untuk `dev-db-reset.sh`.
- [x] `05-development/coding-standards.md` memuat status penegakan tiap aturan.
- [x] `06-testing/test-plan.md` memisahkan [AKTUAL] dan [TARGET]; tidak ada rujukan ke AFFILIATED atau langganan.
- [x] `06-testing/test-cases.md` memuat status otomasi untuk setiap dari 30 kasus uji (berkas uji atau tugas penutup).
- [ ] Pengembang baru dapat menyiapkan lingkungan dari dokumen tanpa bantuan. *Belum diuji oleh pengembang baru dan
  tidak dijalankan ulang pada sesi ini.*

## Solusi & Rencana
1. Tulis ulang `git-workflow.md` dari kondisi repositori (remote, CI, konvensi nama cabang sebagai konvensi).
2. Tambahkan bagian basis data uji ke `setup-guide.md`.
3. Beri status penegakan pada `coding-standards.md`; hapus rujukan tanpa dasar (WP, FlashList).
4. Pisahkan [AKTUAL] dan [TARGET] pada `test-plan.md`; ganti profil uji dengan profil K-67.
5. Beri status otomasi pada setiap kasus di `test-cases.md`.

## Progress
### Sudah Dikerjakan
- `git-workflow.md`: ditulis ulang (lihat butir 1). Rujukan CI diperiksa ke `.github/workflows/ci.yml`.
- `setup-guide.md`: ditambah bagian 7 basis data uji. Flag `--reset` dan variabel `DATABASE_URL` diperiksa ke skrip.
- `coding-standards.md`: status penegakan ditambahkan; referensi `WP-3.1` dan `FlashList` dicabut. Hitungan pelanggaran
  dengan grep: 42 `OFFSET` di crate; 63 `unwrap`/`expect` dan 75 `f64` di crate modul (perkiraan, termasuk non-uang).
- `test-plan.md`: ditulis ulang. Alat uji yang belum ada (Playwright, Maestro) ditandai [TARGET].
- `test-cases.md`: ditambah §5 status otomasi (30 kasus); dua baris dibersihkan dari rujukan WP.

### Belum Dikerjakan
- Uji "pengembang baru" untuk `setup-guide.md`.
- Pemetaan kasus uji ke berkas uji dilakukan dari pencarian kata kunci. Kasus berstatus "Sebagian" perlu ditinjau
  per langkah ketika kasus itu diotomasi (F4.x, F5.02).

## Gate
| Perintah | Hasil |
|---|---|
| `python3 tools/analysis/check_plan.py` | OK |
| Pemeriksaan tautan relatif di `docs/` (dengan decode URL) | 277 tautan, 0 rusak (setelah penulisan ulang) |
| `grep -rnw "WP-[0-9.]*\|T-[0-9]*\|FlashList\|AFFILIATED" docs/05-development docs/06-testing` | tidak ada rujukan aktif; satu kemunculan `FlashList` pada catatan bahwa istilah itu dicabut |
| `ls infra/dev-db-test.sh infra/dev-test.sh infra/license-contract-test.sh` | ketiganya ada |
| Pengujian pengembang baru | **Belum dilakukan** |

## Riwayat Pengerjaan
- 2026-12-19T22:31:44+07:00 — pemeriksaan kode untuk setiap klaim; penulisan ulang empat berkas dan tambahan bagian uji
  basis data; bukti: perintah di tabel Gate.

## Pemeriksaan tautan setup (2026-12-20)

- Semua berkas dan skrip yang disebut `docs/05-development/setup-guide.md` ada di repo (13 jalur, termasuk
  `infra/*.sh`), dan seluruh skrip `infra/*.sh` tersebut bisa dieksekusi.
- Belum: setup oleh pengembang baru tanpa bantuan (kriteria selesai F0.07). Ini hanya dapat dilakukan orang lain.
