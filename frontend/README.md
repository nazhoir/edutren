# Frontend For Edutren
Containing:
- Website/app: SvelteKit 5 (`apps/web`)
- Shared packages: `packages/*`

Aplikasi mobile Expo sudah dipisahkan ke repositori privat tersendiri (`../edutren-mobile`).
Situs dokumentasi (Fumadocs) juga berada di repositori terpisah (`../edutren-docs`).

```
bun run dev:web          # jalankan aplikasi web lokal (butuh backend API)
```

Rute `/demo` dan `apps/web/src/lib/demo` sudah dihapus (K-53). Seluruh modul dijalankan melalui aplikasi nyata (`/apps`, `/modules/<kode>`).
