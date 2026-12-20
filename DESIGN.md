# Edutren design direction

Arah visual untuk shell web Edutren. Dokumen ini jadi rujukan keputusan UI, bukan daftar larangan.

## Identitas

Edutren adalah alat kerja harian yayasan dan lembaga pendidikan. Antarmukanya harus terasa seperti alat administrasi yang rapi dan tenang, bukan like produk konsumen yang riuh. Pengguna membuka layar ini untuk menyelesaikan tugas, bukan untuk dikagumi.

Dial: **ENERGY 1 / RHYTHM 1 / MOTION 1**. Alasan: layar operasional dibaca berulang kali setiap hari, jadi hirarki yang stabil lebih penting dari kejutan visual.

## Warna

- Netral utama: slate (`#0F172A` untuk teks, `#F8FAFC` untuk latar, `#E2E8F0` untuk garis). Alasan: kontras teks tinggi dan latar tidak melelahkan saat dipakai seharian.
- Aksen tunggal: teal (`#0F766E` untuk aksi utama dan fokus, `#F0FDFA` untuk konfirmasi). Alasan: teal membedakan aksi dari teks tanpa menjadi dekorasi, dan warnanya sudah dipakai skema identitas merek di `core_mobile_brand_configs`.
- Status memakai teks, bukan warna saja. Alasan: pembaca butuh makna saat warna tidak tersedia.

Tidak ada gradien, glow, atau latar berpola. Alasan: tidak ada hierarki yang perlu dinyatakan dengan efek itu pada layar ini.

## Tipografi

Font sistem UI (`system-ui, -apple-system, "Segoe UI", sans-serif`). Alasan: Edutren adalah aplikasi kerja, bukan produk yang menjual karakter tipografi; font sistem mengikuti pengaturan pembaca dan menghindari font yang dipilih karena tren.

Ukuran mengikuti skala kecil: 14px untuk isi formulir dan kartu, 20px untuk judul halaman, 30px untuk judul beranda di layar lebar. Alasan: kepadatan ini cocok untuk daftar modul dan tabel yang panjang.

## Komposisi

- Shell: header tetap, konten di dalam `main`, satu keputusan utama per layar. Alasan: pengguna tahu di mana navigasi dan di mana pekerjaan.
- Kartu modul memakai satu bentuk yang konsisten. Alasan: RHYTHM 1 berarti keseragaman memang disengaja, bukan hasil templat yang tidak dipikirkan.
- Ruang kerja, peran, dan modul aktif ditampilkan sebagai pasangan label dan nilai. Alasan: itu fakta yang perlu dibaca cepat, bukan metrik yang perlu dipamerkan.
- Navigasi hanya menuju halaman yang benar-benar ada. Alasan: tautan mati merusak kepercayaan.

## Interaksi

- Semua kontrol memakai elemen semantik (`button`, `a`, `label`, `input`, `select`), memiliki nama yang dapat diakses, dan dapat dipakai dengan keyboard.
- Fokus terlihat sebagai garis luar teal 2px dengan offset 2px.
- Target sentuh minimal 44px, termasuk di layar sempit.
- Tampilan data punya state kosong, memuat, dan gagal, masing-masing menyebut alasan dan tindakan lanjutan.

## Sistem Desain v1

Token dan komponen baku tinggal di `frontend/packages/ui` (`src/tokens.css` + `src/*.svelte`),
bukan di setiap layar. Alasan: satu nilai warna atau ukuran fokus yang ditulis ulang di
banyak berkas akan menyimpang tanpa ada yang menyadarinya.

| Lapisan | Isi | Dijaga oleh |
|---|---|---|
| Token | Warna, tipografi, radius, fokus, target sentuh sebagai CSS custom property | Uji kontras WCAG AA di `apps/web/src/lib/app/ui-conformance.test.ts` |
| Komponen status | `EmptyState`, `LoadingState`, `ErrorState`, `ContextSwitcher` | Uji nama yang dapat diakses + elemen semantik |
| Tampilan data | `DynamicModuleView` (daftar, form bertipe, detail, aksi) | Uji tiga state + larangan input UUID manual |

Konformansi per modul diperiksa `bun run test` (`lib/app/ui-conformance.test.ts`): kelengkapan identitas dan tabel
tampilan, izin baca/tulis yang dikenal, larangan input UUID manual, tiga state tampilan data,
dan nama tombol. Modul yang tidak lulus tidak dapat diterbitkan.

Pemakaian dan kontrak komponen: [`frontend/packages/ui/README.md`](./frontend/packages/ui/README.md).

## Aset

Belum ada logo resmi. Wordmark "Edutren" berupa teks dipakai sebagai penanda sementara dan tidak disamarkan sebagai logo final. Favicon yang ada dipakai apa adanya sampai ada aset resmi.

---

# Arsitektur Sistem

Ringkasan arsitektur tingkat root. Rincian ada di `docs/04-architecture/` dan `docs/system-analysis/08…11` (ditulis ulang dari kode di F0.06). Keputusan yang mengikat ada di `docs/implementation-plan/DECISIONS.md`.

## Model Produk (K-67)

- Satu instalasi melayani **satu ruang kerja**: satu Yayasan dengan lembaga di bawahnya (`MANAGED`), atau satu lembaga mandiri (`STANDALONE`). Pada instalasi Yayasan seluruh data terikat ke Yayasan.
- Semua modul dan aplikasi mobile resmi gratis. Satu-satunya layanan berbayar adalah aplikasi mobile white-label. Token lisensi gratis dari `edutren-console` wajib saat membuat ruang kerja.
- Pemasangan resmi lewat biner (`edutren-server install`, systemd) atau image Docker, hanya di Ubuntu/Debian.

## Bentuk Sistem

Edutren adalah **modular monolith** yang modulnya dapat dijalankan terpisah:

- `backend/` — Cargo workspace Rust (Axum + sqlx + utoipa).
  - `edutren-core`: auth, konteks tenant, organisasi, katalog dan siklus hidup modul, domain, SSO/MFA, berbagi data, arsip, scheduler, notifikasi, penomoran, lisensi, middleware.
  - `edutren-shared`: tipe dan engine lintas modul (`AppError`, `ModuleCode`/manifest, `MODULE_ROUTES`, PDF/QR, tabular, bridge approval, audit, uang, jurnal).
  - 35 crate `mod-*` untuk 36 kode modul. Dua modul katalog berbagi crate (`Blog` di `mod-website`, `LPPM` di `mod-qa`); `mod-higher-ed` digerbang `academic`.
  - `module-host`: biner sidecar per layanan modul. `edutren-agent`: agen root untuk pasang/copot modul. `services/`: layanan perangkat.
- `frontend/` — Bun workspace + Turborepo: `apps/web` (SvelteKit 5, adapter-node) dan `packages/*` (`api-client`, `schemas`, `i18n-terms`, `ui`, `config`). `apps/mobile` (Expo) dipasang terpisah dengan `bun.lock` sendiri. Situs dokumentasi ada di repo `edutren-docs`.
- `infra/` — skrip dev Podman (`dev-db-podman.sh`, `dev-rust.sh`, `dev-web.sh`, `dev-gateway-unit.sh`), `bootstrap-linux.sh`, unit `systemd/`, peran `postgres/`, tunnel `cloudflared/`, uji beban `loadtest/`, dan jalur Docker resmi: `Dockerfile.backend`, `Dockerfile.web`, `docker-compose.selfhosted.yml` (`db` + `api` + `web`).

## Runtime Modul

Setiap layanan modul punya runner di `core_module_placements` (K-31):

| Runner | Arti | Status |
|---|---|---|
| `EMBEDDED` | Modul ikut proses gateway (bawaan satu server, K-45) | berjalan |
| `PROCESS` | Sidecar `edutren-mod-*` diawasi gateway, rute diproksi lewat `MODULE_ROUTES` | berjalan; isolasi env/DB per modul menyusul (F3.05) |
| `REMOTE` | Node modul di server lain lewat `base_url` | berjalan; pemasang dan identitas node menyusul (F3.07) |
| `CONTAINER` | Modul tingkat 2 dalam container lewat `edutren-agent` | ditolak `MODULE_RUNNER_UNSUPPORTED` (F3.10) |

Paket modul `.pmod` bertanda tangan Ed25519 dipasang superadmin tanpa restart (K-26). Migrasi modul dicatat `core_module_migrations` (K-32).

## Alur dan Batas Kepercayaan

1. Klien (web/mobile) memanggil `/api/v1` dengan token JWT berisi konteks aktif (Yayasan/lembaga, peran, izin).
2. Urutan pemeriksaan: `tenant_scope` mengisi konteks RLS per koneksi → ekstraktor `AuthContext` memverifikasi token, gerbang merek white-label (`BRAND_TENANT_MISMATCH`, D-08), dan Host terhadap ruang kerja token (`HOST_CONTEXT_MISMATCH`, K-34) → idempotensi untuk router transaksi (`attendance`, `invoicing`, `wallet`, `pos`, `expenses`) → `module_guard` (modul aktif di ruang kerja, `MODULE_NOT_ENABLED`) → handler.
3. Handler `mod-*` hanya mengakses tabel modulnya. Interaksi lintas modul lewat port (fungsi publik bertipe) atau outbox/event. Pelanggaran yang masih ada dicatat di GUIDELINE §15.
4. Isolasi tenant ditegakkan dua lapis: predikat scope di query dan RLS PostgreSQL (`edutren_app` non-owner + `FORCE`).
5. Setiap endpoint tulis memeriksa izin, mengambil scope dari token, menulis dalam transaksi tenant, dan mencatat audit dalam transaksi yang sama.
6. Rute publik sengaja terbuka (daftar di GUIDELINE §7.5) berjalan di `public_scope` di luar `module_guard` dan menyaring status terbit sendiri.
7. Browser tidak memanggil API lintas origin: SvelteKit memproksikan `/api/v1/*` ke API internal (`PUBLIC_API_BASE_URL_INTERNAL`). Token web disimpan di cookie `HttpOnly` yang dipasang proksi.
8. Domain: satu domain untuk semua, atau subdomain/domain per modul atau grup lewat `core_domain_bindings`. Sesi dibagi lintas subdomain lewat cookie `Domain=.<domain-dasar>` (`/api/v1/public/domain-cookie`).

## Integrasi Eksternal

- `edutren-console`: penerbitan, aktivasi, dan status token lisensi (K-46, K-47).
- Gateway pembayaran VA/QRIS lewat port netral (K-10; penyedia nyata menyusul F4.07).
- FCM/APNs untuk push mobile; email lewat outbox notifikasi (F4.12).
- Neo Feeder/PDDIKTI dan EMIS Pendis untuk pelaporan.
- IdP eksternal Google/Microsoft (K-35).
- `pos-hardware-bridge` untuk perangkat RFID/sidik jari lokal.

Kredensial selalu lewat env atau berkas rahasia, tidak pernah di kode.

## Baseline Teknologi (terverifikasi 2026-12-19)

| Lapisan | Versi | Catatan |
|---|---|---|
| Rust | 1.91 (container dev `localhost/edutren-rust:1.91`), 1.100 (`infra/Dockerfile.backend`) | Edition 2024; versi dev dan image belum seragam (diseragamkan di F7.01) |
| PostgreSQL | 17 (`pgvector/pgvector:pg17`) | UUIDv7 + keyset pagination |
| Bun | 1.4.5 | `packageManager` di `frontend/package.json` |
| Turborepo | 2.11.14 | Task `build`, `check-types`, `test`, `dev` |
| Node.js | 22 (`node:22-alpine` untuk web) | Syarat SvelteKit `>=22.17` |
| Svelte / SvelteKit | 5.60.2 / 3.5.2 | Web |
| Vite | 8.4.2 | |
| Tailwind CSS | 4.3.5 | |
| TypeScript | 6.0.3 | Kit 3.5.2 hanya menerima `^6.0.0 \|\| ^7.1.0` |
| Biome | 2.6.10 | `bun run check` menulis ulang berkas; pakai `bun run check-types` |
| Expo SDK | 58.1.1 (React Native 0.88.1, React 19.3.0) | Mobile standalone; versi dikunci SDK |
| Babel | `@babel/core` 7.29.17 | Babel 8 belum didukung `babel-preset-expo@58` |

## Riwayat

Riwayat perubahan desain sebelum 2026-12-19 dihapus bersama task file lama saat pembersihan K-67 (F0.01); isinya yang masih berlaku sudah masuk `DECISIONS.md`. Arsip lengkap: `/mnt/backup/project/01/edutren/_arsip/edutren-platform-pra-pembersihan-20261219.tar.zst`.

- **2026-12-19** — Pembersihan K-67: modul `federation`, status lembaga `AFFILIATED`, tautan dan token integrasi yayasan–lembaga, entitlement modul/mobile berbayar, `RuntimeProfile`, kode demo web, dan sisa jalur Windows/SaaS dihapus (`docs/1797687566_PEMBERSIHAN_K67_DAN_RENCANA_PRODUKSI.md`).
