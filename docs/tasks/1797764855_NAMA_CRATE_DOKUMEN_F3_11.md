# F3.11 — Selaraskan nama crate dan kode modul di dokumen

- **Status**: DONE. Kriteria: `gen_module_specs.py --check` OK; tidak ada nama crate usang di `docs/` (`grep -rnw`).
- **Waktu**: 2026-12-20T18:07:35+07:00
- **Pelaksana**: Claude (AI agent)
- **Dependensi**: F3.04 (DONE).

## Fakta kode yang dipakai
- `lppm_activities`: tidak punya crate sendiri. Modul ini ada di crate `mod-qa` (`lppm_activities.module.json`,
  `lppm_router` di `mod-qa/src/lib.rs`).
- `quality_assurance`: crate `mod-qa`.
- `blog`: tidak punya crate sendiri; berbagi crate `website` (dokumen 09 bagian 9).

## Yang diubah
- `docs/00 REFERENCE/05-Katalog-30-Modul-dan-Rekayasa-Performa.md`: tiga baris pemetaan ditulis ulang dengan nama kode
  dan crate sebenarnya; nama lama hanya disebut sebagai "nama lama" tanpa nama crate.
- `docs/implementation-plan/TASKS.md` (uraian F3.11) dan `docs/tasks/1797695000_REFERENSI_PEMILIK_BAGIAN1.md` (dua rujukan):
  nama crate lama diganti dengan "LPPM"/"blog". Teks lain di berkas referensi pemilik tidak diubah.
- `gen_module_specs.py` menulis ulang Lampiran A lima spesifikasi (`employees`, `students`, `wallet`, `pos`,
  `recruitment`) yang tertinggal dari kode. Hanya bagian Lampiran A yang berubah.

## Perintah dan hasil
| Perintah | Hasil |
|---|---|
| `python3 tools/analysis/gen_module_specs.py --check` | OK (36/36 modul, 0 masalah) |
| `grep -rnw "mod-lppm\|mod-blog\|mod-qa-spmi" docs` | 0 baris |
| `python3 tools/analysis/check_plan.py` | OK |
