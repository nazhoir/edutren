# F2.07 — Gerbang bahasa: URL dan kode Inggris, teks UI Indonesia

- **Status**: SEBAGIAN. Gerbang untuk rute web, path API, dan kode galat sudah ada dan berjalan di CI. Pemeriksaan teks UI
  (label, pesan galat, teks tombol berbahasa Inggris) belum dibuat.
- **Waktu**: 2026-12-20T18:01:51+07:00
- **Pelaksana**: Claude (AI agent)
- **Dasar**: K-52 (UI dan teks untuk pengguna berbahasa Indonesia; URL, identifier kode, dan kode galat berbahasa Inggris).
- **Dependensi**: F0.11 (DONE).

## Yang dibuat
- `tools/analysis/lang_gate.py`: memeriksa (1) segmen rute web di `frontend/apps/web/src/routes`, (2) segmen path
  `/api/v1/...` di kode backend dan `module_manifests.json`, (3) argumen kode pertama pada `AppError::<fn>("KODE", ...)`.
  Kata Indonesia dicocokkan per segmen. Kata yang valid dalam bahasa Inggris (`data`, `semester`) tidak masuk daftar.
- `tools/analysis/lang_gate_allow.json`: pengecualian istilah baku dengan alasan tertulis: `yudisium` (istilah akademik
  baku, juga contoh di TASKS), `halaqah` dan `kitab` (istilah baku pesantren/diniyah, sudah dipakai di path API,
  klien, dan dokumen; mengubahnya berarti mengganti path API yang sudah dipakai).
- CI (`.github/workflows/ci.yml`, job `analysis`): langkah "Language gate" setelah gerbang data pribadi.

## Temuan awal dan perbaikan
- 14 kode galat `SK_*` di modul kepegawaian (`SK_NOT_FOUND`, `SK_TITLE_REQUIRED`, dan seterusnya) diganti menjadi
  `DECREE_*` di `mod-employees/src/hr_admin.rs`, `mod-employees/src/lib.rs`, dan `docs/modules/employees.md`.
  Nilai data `SK_LEMBAGA` / `SK_YAYASAN` (CHECK/enum di migrasi 091 dan skema web) **tidak** diubah: itu nilai
  tersimpan, bukan kode galat, dan migrasi lama tidak boleh diedit.
- Tidak ada rute atau path API lain yang memuat kata Indonesia di luar pengecualian.

## Perintah dan hasil
| Perintah | Hasil |
|---|---|
| `python3 tools/analysis/lang_gate.py` | OK |
| `infra/dev-test.sh cargo test -p mod-employees` | 23 lulus |
| `cargo fmt --all -- --check`, `cargo clippy -p mod-employees --all-targets -- -D warnings` | OK |
| `python3 tools/analysis/check_plan.py` | OK |

## Sisa
1. **Pemeriksaan teks UI** (label, pesan galat, teks tombol berbahasa Inggris di Svelte/TS): belum dibuat. Butuh daftar
   kata Inggris umum dan pengecualian merek/istilah; tidak dilakukan di sesi ini.
2. Kode galat yang dibangkitkan dari enum/konstanta (bukan literal `AppError::...("KODE")`) tidak tertangkap gerbang.
