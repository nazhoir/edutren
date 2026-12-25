# Pembersihan Repo

## Informasi Task
- ID: 1798203345
- Tugas: permintaan pemilik (2026-12-25): cari dan hapus berkas, kode, uji, dan dokumen yang ganda, tidak dipakai, atau tidak seharusnya masuk repo
- Keputusan terkait: K-68, K-70, K-97
- Status: DONE
- Dibuat: 2026-12-25T19:55:45+07:00
- Agent/Pengembang: Claude (AI agent)

## Fitur/Target
- [x] Berkas kosong, laporan ZAP mentah, `infra/cloudflared/config.yml`, dan dua skrip tanpa pemakai dihapus
- [x] `services/face-recognition` dihapus
- [x] Fungsi, tipe, dan dependensi tanpa pemakai dihapus (Rust dan TypeScript)
- [x] Dua generator potongan migrasi digabung menjadi satu
- [x] Rincian mesin dev dipindah dari `AGENTS.md` ke `AGENTS.local.md`
- [x] `infra/scripts/backup-restore.sh` dicantumkan di runbook cadangan

## Catatan
- `mod_employees::create_sk` hanya sisa kode lama. SK kini dicatat, disetujui, dan diterbitkan lewat `hr_admin.rs`, yang juga mengaktifkan pegawai `PENDING_SK`.
- Cabang `feat/interactive-installer` (PR #20) disimpan. Perbaikannya belum ada di `main`: penggantian biner saat layanan berjalan, `useradd` yang diulang, dan peringatan sidecar yang tidak perlu.
- Uji yang isinya tumpang tindih belum dibandingkan satu per satu.

## Gate
| Perintah | Hasil |
|---|---|
| `cargo clippy --workspace --all-targets -- -D warnings`, `cargo clippy -p edutren-server --no-default-features`, `cargo fmt --check` | OK |
| `cargo test --lib` untuk 8 crate yang tersentuh | 363 lulus, 0 gagal, 1 dilewati |
| `bun run check-types`, `bun run test`, `bun run build` | OK; 473 uji lulus |
| Gerbang `tools/analysis` | OK |
| Uji database (`backend/tests/tenant`) | belum dijalankan di lokal; menunggu CI |
