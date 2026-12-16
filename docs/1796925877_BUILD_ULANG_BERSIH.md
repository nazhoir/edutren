# Build ulang bersih stack self-hosted + database baru

## Informasi Task
- ID: 1796925877
- WP: — (operasional, atas permintaan pemilik)
- Status: DONE
- Dibuat: 2026-12-11T01:04:38+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
Pemilik meminta seluruh build lama, cache, dan database lama dihapus lalu dibuat ulang agar
fitur WP-2.3/WP-2.4 tidak tertimpa artefak lama. Build ulang menemukan dua kerusakan yang
sudah ada sebelumnya dan tidak terlihat di Windows:
- `infra/Dockerfile.backend` tidak menyalin `backend/tests` (anggota workspace sejak WP-1.1)
  → `failed to load manifest for workspace member /src/tests/authz`.
- `bins/postren-server/src/installer.rs` (modul `unix_install`, hanya dikompilasi di Unix):
  helper `fn run(program, args)` bentrok nama dengan `pub fn run()` → E0428/E0061. Build
  Linux (target produksi) gagal sejak berkas ini ada; clippy/test di Windows tidak mengompilasinya.

## Solusi
- Dockerfile: `COPY backend/tests tests`.
- installer: helper diganti nama `run_cmd` (5 tempat, perilaku sama).

## Yang dihapus
- Container `postren-selfhosted-{web,api,db}-1`, `postren-db`; volume
  `postren-selfhosted_postgres_data` dan volume anonim DB dev (data lama hilang permanen).
- Image `postren-selfhosted-{api,web}` (localhost & docker.io), `postren-web:slim`,
  `postren-backend:phase6`, satu layer dangling build lama + container kerja buildah-nya.
  Tiga layer dangling lain dibiarkan (induk container kerja lain yang asalnya tidak pasti;
  tidak bertag, tidak dipakai build `--no-cache`).
- `backend/target` (`cargo clean`, 17,2 GiB); `node_modules`, `.turbo`, `.svelte-kit`,
  `build`, `dist` di workspace frontend (kecuali `apps/mobile`).

## Yang dibuat ulang
- DB dev `postren-db` (postgres:18, port 5434, volume `postren-dev-pgdata`); password role
  `postren` diselaraskan dengan `backend/.env` (rotasi WP-0.1). 49 migrasi, terakhir
  `20261210000022`.
- DB self-hosted (pgvector:pg17, volume baru, `init-rls-roles.sh` → role app/migrator +
  ekstensi). 49 migrasi lewat API.
- Image `postren-selfhosted-api` dan `-web` dengan `podman build --no-cache`; container
  dijalankan dengan `podman run` meniru `docker-compose.selfhosted.yml` (compose provider
  tidak terpasang di mesin ini).

## Riwayat Pengerjaan
- 2026-12-11T01:04:38+07:00 — `curl /health/ready` → 200; web `/login` → 200;
  `GET /api/v1/setup` → `needs_setup: true`; rute baru `/api/v1/audit-logs` dan
  `/api/v1/portal/cbt/...` → 401 tanpa token (rute ada), rute fiktif → 404; partisi audit 5.
