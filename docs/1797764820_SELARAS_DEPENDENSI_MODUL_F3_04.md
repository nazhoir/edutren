# F3.04 — Selaraskan dependensi modul di Rust dan manifest

- **Status**: DONE (kriteria: satu sumber kebenaran; generator tanpa catatan selisih).
- **Waktu**: 2026-12-20T18:07:00+07:00
- **Pelaksana**: Claude (AI agent)
- **Dependensi**: F0.11 (DONE).

## Masalah
`tools/analysis/gen_module_manifests.py` mencatat delapan selisih antara `ModuleCode::depends_on` (kode) dan tabel
"target" di dokumen 09 bagian 9. Docstring generator menyebut tabel itu "koreksi yang disetujui", tetapi bagian 9
sendiri menulis bahwa kolom target adalah **usulan dan perlu persetujuan**. Tidak ada persetujuan tercatat, jadi
usulan tidak boleh mengubah perilaku runtime.

## Keputusan
- `requires` manifest diambil dari `ModuleCode::depends_on` (kode), sumber kebenaran runtime.
- `recommends` tetap dari tabel dokumen (tidak ada di kode), dengan modul yang sudah `requires` dibuang dari
  `recommends` agar tidak tumpang tindih.
- Laporan selisih dihapus dari generator. Usulan koreksi (8 modul) tetap ada di dokumen 09 sebagai usulan. Bila
  disetujui, perubahannya dilakukan di **kode** (`depends_on`) lalu generator dijalankan ulang; tidak ada jalur
  lain.

## Yang berubah
- `tools/analysis/gen_module_manifests.py`: `requires` dari kode; fungsi `dependency_report` dan cetakannya dihapus.
- Manifest yang ditulis ulang (9): `*.module.json` di crate modul, dan `edutren-core/src/module_manifests.json`
  (ikut ditulis generator). Hanya bagian `dependencies` yang berbeda dari keluaran sebelumnya.

## Perintah dan hasil
| Perintah | Hasil |
|---|---|
| `python3 tools/analysis/gen_module_manifests.py` | manifest 36 + platform 4; ditulis 9; basi 0 |
| `python3 tools/analysis/gen_module_manifests.py --check` | exit 0 |
| `infra/dev-test.sh cargo test -p edutren-core` | 163 lulus, 0 gagal |
| `python3 docs/system-analysis/specs/validate_manifests.py` | **tidak dapat dijalankan**: paket `jsonschema` tidak terpasang. Ini bagian dari F0.12 yang ditunda pemilik. |

## Sisa
1. Persetujuan usulan koreksi dokumen 09 bagian 9 (keputusan pemilik). Sampai disetujui, kode tetap sumber kebenaran.
2. Validasi skema manifest (`validate_manifests.py`) menunggu paket `jsonschema` (F0.12).
