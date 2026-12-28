# F4.09 — Audit perguruan tinggi (pddikti_connector, repository, journal, quality_assurance, lppm_activities)

- **Status**: SEBAGIAN. Audit kurasi tingkat rute, slug, kode galat, dan aturan. Kriteria selesai belum tercapai: pra-pemeriksaan PDDikti belum teruji terhadap data contoh per entitas.
- **Waktu**: 2026-12-20T23:36:23+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F4.09. Modul `academic`/`mod-higher-ed` (fitur PT) berada di F4.02 dan tidak diaudit di sini.

## Pemeriksaan
- Rute API: 2 temuan (`PATCH /pddikti/configs/{id}`, `PATCH /repository/items/{id}`), keduanya berlabel target/Belum di bagian A.
- Nama tabel: ada di migrasi. Kode galat yang disebut: semua ada di `backend/crates`.
- Pra-pemeriksaan PDDikti (kriteria F4.09): `preflight_rows` (`mod-pddikti/src/lib.rs`) hanya memeriksa bahwa setiap baris adalah objek JSON tidak kosong. Satu uji (`preflight_flags_empty_rows`) memakai data kosong. Tidak ada validasi field wajib atau format per entitas (mahasiswa, dosen, matakuliah, dan sebagainya), sehingga kriteria "teruji terhadap data contoh" belum terpenuhi.

## Perbaikan
- `pddikti_connector.md`: rute web sesuai view nyata (`configuration`, `mappings`, `jobs`; dashboard custom `pddikti/dashboard`). R-04 diberi status "Sebagian" dengan alasan di atas (sebelumnya "Ada").
- `repository.md`: katalog publik `/repository` (sebelumnya `/repositori`, tidak ada). H-03 `impor-ta` diberi label target.
- `journal.md`: publik `/journals` (ada). `/jurnal/{slug}` (tidak ada) diganti `/journals/{slug}` dan diberi label target. `naskah` → `submissions`. `/review/{token}` diberi label target (tidak ada rute `review`).
- `quality_assurance.md`: `documents`, `internal-audits`, `findings`, `accreditations`.
- `lppm_activities.md`: `research-grants`, `outputs`, `lecturer-workload` (custom `lppm/bkd`), `activities`.
- Gerbang `gen_module_specs.py --check` OK; `check_plan.py` OK.

## Belum / catatan
- Pra-pemeriksaan PDDikti: perlu validasi wajib dan format per entitas, lalu uji dengan data contoh. Ini pekerjaan implementasi, tidak diubah di audit ini.
- Ekspor/sinkron PDDikti end-to-end belum diuji (butuh `services/neofeeder-bridge` dan token Feeder).
- Alur review jurnal (blind review, `/review/{token}`) belum ada di kode.
- Kriteria selesai F4.09 belum dicapai.
