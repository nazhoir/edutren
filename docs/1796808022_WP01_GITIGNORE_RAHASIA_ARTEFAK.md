# WP-0.1 — `.gitignore`, Rotasi Rahasia, dan Pembersihan Artefak

## Informasi Task
- ID: 1796808022
- WP: WP-0.1
- Tugas: T-001, T-002
- Status: DONE
- Dibuat: 2026-12-09T16:20:22+07:00
- Agent/Pengembang: AI agent (OpenCode)

## Deskripsi Permasalahan
Terverifikasi 2026-12-09 sebelum perubahan:
- `.gitignore` root berukuran 0 byte, sedangkan `backend/.env` dan `infra/.env` berisi rahasia nyata (nama key: `JWT_ACCESS_SECRET`, `JWT_REFRESH_SECRET`, kata sandi DB).
- Root repo berisi 51 berkas `*.log`, `taste.tar` (38 MB), `dist/`, dan `_pkg_backup/` (total artefak ±207 MB), serta `frontend/postren/` (scaffold duplikat 113 berkas).
- Belum ada git repository dan belum ada pemindaian rahasia di CI.
- Rujukan: `docs/system-analysis/05-gap-and-recommendations.md` (C-02, P-01…P-03, M-01), `TASKS.md` T-001/T-002, `DECISIONS.md` D-12/K-01.

## Fitur/Target
- [x] `.gitignore` root memuat `.env`, `**/.env`, `*.log`, `taste.tar`, `*.tar`, `dist/`, `target/`, `node_modules/`, `.turbo/`, `.svelte-kit/`, `build/`; `.env.example` tetap dilacak.
- [x] `git check-ignore backend/.env infra/.env` mengembalikan kedua path.
- [x] Rahasia dirotasi: `JWT_ACCESS_SECRET`, `JWT_REFRESH_SECRET`, kata sandi DB pada `backend/.env` dan `infra/.env` (nilai tidak pernah dicetak).
- [x] Pemindaian rahasia (gitleaks) berjalan di CI dan lulus pada commit awal.
- [x] Artefak root dipindahkan ke luar repo (bukan dihapus); `frontend/postren/` diarsipkan lalu dihapus (D-12).
- [x] `git init` + commit awal; `git status` bersih; ukuran repo < 50 MB tanpa `node_modules`.

## Solusi & Rencana
1. Tulis ulang `.gitignore` root dan tambahkan `.gitleaks.toml` (aturan bawaan + allowlist `.env.example` dan `docs/`).
2. Arsipkan `frontend/postren/` ke `D:\project\rust\postren-backup-20261209\frontend\postren-scaffold.tar.gz`, verifikasi 147 entri arsip, lalu hapus folder.
3. Pindahkan 51 log, `taste.tar`, `dist/`, `_pkg_backup/` ke `D:\project\rust\postren-backup-20261209\artifacts\`.
4. Rotasi rahasia dengan nilai acak kriptografis; `ALTER ROLE` pada container dev `postren-db` (port 5434) dan container self-hosted `postren-selfhosted-db-1`; container API self-hosted dibuat ulang dengan `DATABASE_URL`/JWT baru dan diverifikasi `/health/ready` 200.
5. Tambah job `secret-scan` (gitleaks-action, `fetch-depth: 0`) ke `.github/workflows/ci.yml`.
6. `git init -b main`, `git add -A`, commit awal.
7. Kompatibilitas: sesi JWT lama tidak berlaku (dampak yang diterima di K-01), tidak ada perubahan skema/API.
8. Pembatalan: arsip artefak tersedia di folder backup di luar repo; rahasia dapat dirotasi ulang.

## Progress
### Sudah Dikerjakan
- `.gitignore` root lengkap + pengecualian perkakas agent lokal (`.agents/`, `.claude/`, `.commandcode/`, `.hermes/`).
- `.gitleaks.toml` dan job `secret-scan` di CI.
- Arsip dan penghapusan `frontend/postren/`.
- Pemindahan seluruh artefak root ke folder backup luar repo.
- Rotasi 3 jenis rahasia pada kedua berkas env dan kedua database dev.
- `git init`, commit awal `5360b78`, 415 berkas terlacak, `git status` bersih.

### Belum Dikerjakan
- Tidak ada. Rotasi pada lingkungan produksi/eksternal di luar mesin dev bukan cakupan WP ini.

## Riwayat Pengerjaan
- 2026-12-09T16:20:22+07:00 — Menulis `.gitignore` root; `git check-ignore backend/.env infra/.env` → `backend/.env`, `infra/.env` (keduanya terabaikan), `backend/.env.example` tidak terabaikan.
- 2026-12-09T16:20:22+07:00 — Arsip `frontend/postren/`: `tar -czf ... -C frontend postren` → 1.086.624 byte, 147 entri; folder dihapus, `Test-Path frontend/postren` → `False`.
- 2026-12-09T16:20:22+07:00 — Pindahkan artefak: 51 `*.log` + `taste.tar` + `dist/` + `_pkg_backup/` → `moved items: 53`, `logs left: 0`.
- 2026-12-09T16:20:22+07:00 — Rotasi JWT & kata sandi DB pada `backend/.env`; `ALTER ROLE` di `postren-db` → `ALTER ROLE`; koneksi dengan kredensial baru `select 1` → `1`.
- 2026-12-09T16:20:22+07:00 — Rotasi `infra/.env` + `postren-selfhosted-db-1`; container API dibuat ulang dengan env baru → status `Up`, `GET http://localhost:8095/health/ready` → `200`, `GET http://localhost:3096/` → `200`.
- 2026-12-09T16:20:22+07:00 — Tambah job `secret-scan`; jalankan gitleaks lokal (`podman run ... gitleaks detect --source=/repo`) → `1 commits scanned`, `no leaks found`.
- 2026-12-09T16:20:22+07:00 — `git init -b main`; commit `5360b78`; `git status --porcelain` → 0 baris; `.git` 13,8 MB; 415 berkas terlacak (berkas terbesar `infra/tools/docker-compose.exe` 32,76 MB, total terlacak < 50 MB tanpa `node_modules`).
