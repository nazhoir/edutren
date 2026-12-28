# F0.10 — Audit kurasi modul kesiswaan (students, counseling, boarding, id_cards)

- **Status**: SEBAGIAN. Empat modul diperiksa pada tingkat nama, rute, dan kode galat. Audit aturan bisnis dan matriks izin belum.
- **Waktu**: 2026-12-20T23:14:54+07:00
- **Pelaksana**: Claude (AI agent)
- **Dasar**: `docs/implementation-plan/TASKS.md` F0.10 dan grup F4.04.

## Pemeriksaan
| Pemeriksaan | students | counseling | boarding | id_cards |
|---|---|---|---|---|
| Nama tabel di bagian kurasi ada di migrasi | ya | ya | ya | ya |
| Rute API (reverse check) | 3 tak dikenal: `/auth/*` (core) dan `ppdb-waves` (router terpisah) | 0 | 1 false positive (`/rows` generik, core) | 0 |
| Kode galat disebut ada di kode | 2 rencana (`ADMISSION_QUOTA_FULL` diberi label; `ADMISSION_COMMITTEE` peran target) | semua ada | `BOARDING_INVALID` salah (diganti) | semua ada |
| Rute web (`/modules/...`) ada | ya | 1 tak ada (H-06, diberi label target) | ya | ya |

## Perbaikan
- `docs/modules/boarding.md` FM-07: kode galat `BOARDING_INVALID` (dari rute yang sudah tidak ada) diganti `INVALID_PAYLOAD`, `REFERENCE_NOT_FOUND` (galat `/rows` generik).
- `docs/modules/students.md` R-09: `ADMISSION_QUOTA_FULL` diberi label "target, belum ada di kode".
- `docs/modules/counseling.md` H-06: `/modules/counseling/wali-kelas` diberi label "target, belum ada di kode".
- Gerbang `gen_module_specs.py --check` OK 36/36; `check_plan.py` OK.

## Belum
- Aturan bisnis, mesin status, dan matriks izin pada bagian kurasi 1–14 belum diverifikasi satu per satu terhadap kode.
- 28 modul lain belum diaudit.
- Temuan `/audit-logs` yang tidak menampilkan baris `SETUP` bukan bug: baris itu tanpa scope ruang kerja, jadi tidak pernah masuk query per ruang kerja (isolasi tenant).
