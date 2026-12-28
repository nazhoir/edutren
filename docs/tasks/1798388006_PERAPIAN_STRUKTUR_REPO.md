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

Langkah 2 (`refactor/web-modules`):
- [x] `lib/shared/modules/*.ts` pindah ke `lib/modules/`; tiap modul punya berkas `<kode>.ts` sendiri, `views.ts` menggabungkan per kelompok
- [x] `lib/app/actions.ts` dipecah ke `lib/modules/<kelompok>/actions.ts` (85 tabel); pembantu bersama di `lib/app/actionFields.ts`
- [x] Layar dan panel khusus modul (rapor, surat, kartu identitas, website, ujian, jadwal, toko, Google Workspace, dsb.) pindah ke kelompoknya
- [x] `module_facts.py` membaca konfigurasi dari lokasi baru

## Progress
- Langkah 1: `make check` lulus semua (keamanan, modul, rencana, berkas hasil generator); 0 tautan Markdown rusak.
- Langkah 2: registri modul, aksi, layar khusus (48), dan panel (18) dibandingkan sebelum/sesudah lewat foto JSON: identik. `module_facts.json` identik kecuali path berkas yang pindah. `make check` lulus, 485 uji web lulus, check-types 0 galat, build OK.
- Catatan (tidak diperbaiki, aturan 7): 4 pelanggaran format tanggal lama di kartu identitas, surat, dan rapor kini terlihat oleh uji keseragaman UI dan dicatat sebagai daftar `known` yang hanya boleh menyusut.
