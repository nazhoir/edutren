# Edutren

Monorepo aplikasi utama Edutren (platform ERP modular untuk yayasan dan lembaga pendidikan):

- `backend/`: Rust workspace (Axum, SQLx, PostgreSQL 17) — gateway `edutren-server`, `edutren-core`, 38 crate `mod-*` (63 `ModuleCode`).
- `frontend/apps/web`: aplikasi web SvelteKit 5 (adapter-node).
- `../edutren-mobile`: aplikasi mobile Expo (dipisah ke repositori privat tersendiri).
- `infra/`: skrip dev Podman, installer Linux, Dockerfile, dan template Docker Compose.

Dokumentasi teknis dan produk ada di [docs/README.md](./docs/README.md). Situs dokumentasi (Fumadocs) berada di repositori terpisah `edutren-docs`.