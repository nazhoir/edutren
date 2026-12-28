# Perapian Struktur Repo

## Informasi Task
- ID: 1798388006
- Tugas: permintaan pemilik (2026-12-27): rapikan struktur folder agar mudah dirawat
- Keputusan terkait: K-100
- Status: IN_PROGRESS
- Dibuat: 2026-12-27T23:13:26+07:00
- Agent/Pengembang: Claude (AI agent)

## Temuan Awal
- Bentuk satu server bermodul sudah tepat untuk pemasangan mandiri; memecahnya menjadi service terpisah menambah beban operasi lembaga.
- Berkas pemasangan dirujuk dari luar repo (panel Dokploy/Coolify, `/opt/edutren/infra/` di server, raw URL katalog modul), jadi tidak boleh dipindah.
- `tools/analysis` tidak dipecah: skripnya saling mengimpor, dirujuk 346 kali, dan awalan `gen_`/`check_` sudah memisahkan jenisnya. Penggantinya target `make gen` dan `make check`.

## Fitur/Target
Langkah 1 (`refactor/repo-layout`):
- [x] `Makefile` di akar repo; job analisis CI memanggil `make check-*`
- [x] Skrip dan berkas khusus dev pindah ke `infra/dev/`
- [x] 111 task file pindah ke `docs/tasks/`; tautan dan `check_plan.py` disesuaikan
- [x] `.gitattributes` menandai berkas hasil generator

## Progress
- Langkah 1: `make check` lulus semua (keamanan, modul, rencana, berkas hasil generator); 0 tautan Markdown rusak.
