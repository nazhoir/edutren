# Edutren

Monorepo aplikasi utama Edutren (platform ERP modular untuk yayasan dan lembaga pendidikan):

- `backend/`: Rust workspace (Axum, SQLx, PostgreSQL 17) — gateway `edutren-server`, `edutren-core`, 39 crate `mod-*` (64 `ModuleCode`).
- `frontend/apps/web`: aplikasi web SvelteKit 5 (adapter-node).
- `../edutren-mobile`: aplikasi mobile Expo (dipisah ke repositori privat tersendiri).
- `infra/`: installer Linux, Dockerfile, dan template Docker Compose; skrip dev Podman di `infra/dev/`.
- `Makefile`: perintah harian (`make` menampilkan daftarnya).

Dokumentasi teknis dan produk ada di [docs/README.md](./docs/README.md). Situs dokumentasi (Fumadocs) berada di repositori terpisah `edutren-docs`.