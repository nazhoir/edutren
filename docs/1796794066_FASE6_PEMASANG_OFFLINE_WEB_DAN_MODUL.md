# FASE 6 - PEMASANG SATU PERINTAH, WEB DALAM BUNDEL, MODUL LEPAS-PASANG

## 1. Informasi Task

- Task ID: 1796794066
- Nama Task: Fase 6 - Pemasang Satu Perintah (Bundel Offline), Web dalam Bundel Compose, Modul Lepas-Pasang Tanpa Akses Server, dan Ukuran Bundel Mobile
- Tanggal Dibuat: 2026-12-09T05:27:46+07:00
- Terakhir Dikerjakan: 2026-12-09T06:07:49+07:00
- Status: COMPLETED
- Prioritas: HIGH

## 2. Deskripsi Permasalahan

### Kondisi Saat Ini
Bundel Compose `infra/docker-compose.selfhosted.yml` baru berisi `db` dan `api`. Belum pernah dijalankan penuh karena provider Compose tidak terpasang. Aplikasi web berjalan sebagai proses Node terpisah dan memanggil API lewat URL yang dipatri saat build. Pengguna non-IT harus mengkloning repo, menyiapkan `.env`, dan menjalankan Compose sendiri.

### Permasalahan
- Pemasangan butuh langkah teknis (klon repo, isi rahasia, build image) sehingga tidak bisa dilakukan operator non-IT.
- Setelah `up`, belum ada UI: URL yang dicetak hanya API, bukan halaman kerja.
- Base URL API di browser dipatri `http://localhost:8080/api/v1` saat build, sehingga port lain membuat UI tidak bisa memanggil API.
- Bundel pemasang belum membawa image, jadi mesin tujuan tetap butuh internet dan toolchain build.
- Belum ada bukti modul bisa dilepas-pasang dari UI tanpa menyentuh server.

### Penyebab
Fase 6 fokus pada artefak build dan gate performa; jalur distribusi ke operator non-IT belum dibuat. Compose tidak terpasang di mesin pengembangan sehingga validasi berhenti di `podman run`.

### Dampak
Operator bergantung pada tim teknis untuk memasang dan memutakhirkan; kesalahan port/URL membuat UI tampak rusak meski API sehat.

### Hasil Analisis
- Provider `docker-compose` v5.8.1 dapat dipakai Podman tanpa instalasi Docker daemon.
- Konteks build 4,9 GB karena `frontend/` dan `backend/target` ikut terkirim; `.dockerignore` memangkasnya ke 206 KB.
- SvelteKit `adapter-node` menghasilkan server mandiri; satu-satunya dependensi runtime eksternal yang wajib ada adalah paket `varlock` (dipanggil saat inisialisasi SSR), sehingga image web harus membawa `node_modules`.
- Browser cukup memakai origin yang sama bila web memproksikan `/api/v1/*` ke API; ini menghapus CORS dan URL yang dipatri.

## 3. Fitur atau Target Pekerjaan

### Tujuan
Operator non-IT memasang Edutren dengan satu klik, langsung mendapat UI di satu URL, dan dapat memasang/melepas modul dari UI tanpa akses server.

### Fitur yang Akan Dibuat atau Diperbaiki
- `infra/install.ps1`: cek Podman, unduh provider Compose, buat `.env` dengan rahasia acak, jalankan bundel (build dari sumber atau muat image dari tar), tunggu API dan web siap, cetak URL.
- `infra/scripts/make-installer.ps1`: menghasilkan `dist/edutren-installer.zip` berisi image API+web (tar), Compose, `install.ps1`, dan `BACA-SAYA.txt`.
- `infra/Dockerfile.web`: build web SvelteKit (adapter-node) menjadi image mandiri.
- Layanan `web` di Compose: port `${WEB_PORT:-3000}`, healthcheck `/login`, `ORIGIN` untuk CSRF SvelteKit.
- Proksi `src/routes/api/[...path]/+server.ts`: teruskan semua metode ke API internal.
- Base URL klien menjadi relatif `/api/v1`; SSR memakai `PUBLIC_API_BASE_URL_INTERNAL`.
- Mobile: menu disaring dari `/auth/me` (`enabled_modules`), `expo-build-properties` (R8 + shrink resource), ukuran bundel diukur.

### Perilaku yang Diharapkan
- `install.ps1` pada mesin bersih (tanpa image, tanpa volume) berakhir dengan `Edutren siap dipakai` dan URL web.
- `GET /health/ready` = 200 dan 32 migrasi diterapkan pada database baru.
- Halaman `/login`, `/register`, `/apps`, `/operasional` = 200; `/api/v1/apps` lewat proksi meneruskan 401 API.
- Katalog menampilkan 34 modul; pasang/lepas dari UI mengubah `core_workspace_modules`, tabel data tidak dihapus, dan modul yang masih dibutuhkan (BR-MOD-02) menolak dilepas dengan 409.

### Scope Pekerjaan
Termasuk: skrip pemasang, bundel offline, image web, layanan web di Compose, proksi API, penyaringan menu mobile, pengukuran bundel, dan verifikasi.
Tidak termasuk: build/submit EAS (butuh kredensial), registrasi DOI (butuh kredensial), dan Play Feature Delivery (butuh bare workflow Android).

### Acceptance Criteria
- [x] Provider Compose terpasang dan `podman compose ... up -d --build` sukses membangun + menjalankan `db`, `api`, `web`.
- [x] API `healthy`, `/health/ready` 200 `{"database":"ok","status":"ready"}`, 32 migrasi `success`.
- [x] Web `/login` 200; proksi `/api/v1/apps` meneruskan 401; `/situs/<slug>` tak dikenal 404.
- [x] `install.ps1` lulus pada mesin bersih (image + volume dihapus) memakai bundel offline, tanpa langkah build.
- [x] Bundel `dist/edutren-installer.zip` berisi dua image, Compose, skrip, dan petunjuk; ukuran 160,1 MB (image web 398 MB, API 169 MB).
- [x] Smoke akademik 449 assertion PASS pada instalasi hasil bundel.
- [x] Halaman web + proksi lolos 11 assertion (login, register, apps, operasional, 401/404, daftar, buat lembaga, pindah konteks, katalog 34 modul).
- [x] Lepas-pasang modul 15/15 assertion PASS (termasuk 409 dependensi dan tabel yang dipertahankan).
- [x] `bun run check-types` + `bun run build` web exit 0; `tsc --noEmit` mobile exit 0.
- [x] Bundel JS mobile Android terukur 2,51 MB (Hermes).

## 4. Solusi

### Pendekatan
Satu entry point untuk operator (`install.ps1`) dan satu entry point untuk membangun artefak (`make-installer.ps1`). Web ikut masuk bundel Compose supaya satu URL melayani UI dan API. Browser memakai path relatif agar port/domain bebas.

### Keputusan Teknis
- Image web hanya membawa dependensi produksi: tahap build memasang `bun install --production --ignore-scripts` setelah build, karena `postinstall` (`varlock codegen`) butuh toolchain dev. Hasilnya 398 MB (dari 659 MB) tanpa perlu memangkas manual.
- Proksi meneruskan seluruh header kecuali hop-by-hop, dan membuang `content-encoding`/`content-length` respons agar tidak bentrok dengan dekompresi Node.
- `install.ps1` mendeteksi `edutren-image.tar` di sebelahnya: bila ada, `podman load` + `up -d`; bila tidak, `up -d --build`.
- Port default: API 8080, web 3000, Postgres 5434 (menghindari Postgres 5432 yang sering sudah terpakai).
- Modul mobile disaring dari `/auth/me`; bila gagal, semua menu ditampilkan agar pengguna tidak terkunci.

### Alternatif yang Ditolak
- Memakai `PUBLIC_API_BASE_URL` absolut di browser: ditolak karena mengikat satu port dan memaksa CORS.
- Menaruh zip pemasang di `static/` web: ditolak karena menambah ~250 MB ke image web dan tidak perlu saat runtime.
- Memangkas `node_modules` web di image runtime: ditunda; butuh verifikasi terpisah untuk `varlock` dan workspace symlink.
- Dynamic Feature Delivery di Expo managed: tidak tersedia (lihat bagian 5).

### Dampak Implementasi
Operator cukup memasang Podman Desktop dan menjalankan satu skrip. Pemutakhiran dilakukan dengan mengganti `edutren-image.tar` lalu menjalankan skrip yang sama. `.dockerignore` wajib dipertahankan agar konteks build tetap kecil.

## 5. Progress

### Sudah Selesai
- Compose provider `docker-compose` v5.8.1 dipasang; bundel penuh `db`+`api`+`web` berjalan dan sehat.
- `infra/Dockerfile.web`, layanan `web` (port 3000, healthcheck `/login`), dan proksi `/api/v1` ditambahkan.
- Base URL klien menjadi relatif; SSR memakai `PUBLIC_API_BASE_URL_INTERNAL`.
- `infra/install.ps1` + `infra/scripts/make-installer.ps1`; bundel offline 160,1 MB diuji dari keadaan bersih.
- Modul lepas-pasang diverifikasi lewat HTTP: pasang, lepas (tabel tetap), pasang ulang, dan 409 saat dependensi masih aktif.
- `/auth/me` mengembalikan `enabled_modules` (mis. `["library"]`) sehingga menu mobile mengikuti modul terpasang.
- Mobile: menu per modul, R8/shrink, bundel 2,51 MB.
- Image web dirampingkan: tahap build memasang ulang dependensi produksi saja, 659 MB -> 398 MB; bundel offline ikut turun 247,5 MB -> 160,1 MB.

### Belum Selesai
- **Build EAS dan submit toko:** butuh `EXPO_TOKEN`, akun Expo, `EAS_PROJECT_ID`, dan kredensial Google Play/App Store.
- **Registrasi DOI:** butuh prefix dan kredensial Crossref milik penerbit.
- **Dynamic Feature Delivery (Play Feature Delivery):** tidak didukung Expo managed workflow. Bundel JS hanya 2,51 MB, sehingga pemecahan per modul tidak sepadan; bila operator tetap menuntut unduhan per fitur, jalur yang benar adalah bare workflow + modul Gradle per fitur (biaya migrasi besar). Keputusan: tetap satu bundel kecil + menu per modul.

### Risiko dan Catatan
- `WEB_PORT`/`APP_PORT` boleh diubah di `.env`; UI memakai path relatif sehingga tetap benar. `ORIGIN` harus disesuaikan bila diakses lewat domain lain.
- Hapus volume `edutren-selfhosted_postgres_data` hanya bila data boleh hilang.
- Bundel offline memuat dua image (~540 MB tar) sehingga zip 160,1 MB; sediakan disk >= 6 GB.
- `edutren-db` (dev, port 5434) dan stack Compose memakai port Postgres berbeda; jangan tertukar.

## 6. Riwayat Pekerjaan

- 2026-12-09T05:27:46+07:00 - Task dibuat dan ditutup: provider Compose terpasang, bundel db+api+web berjalan (32 migrasi, `/health/ready` 200), web 3000 dengan proksi API, pemasang satu perintah + bundel offline 247,5 MB diuji dari keadaan bersih, smoke 449 PASS, lepas-pasang modul 15 PASS, bundel mobile 2,51 MB.
- 2026-12-09T06:07:49+07:00 - Image web dirampingkan (659 MB -> 398 MB) dengan memasang ulang dependensi produksi (`--ignore-scripts`) di tahap build; zip pemasang 247,5 MB -> 160,1 MB. Bundel dibangun ulang lalu diuji dari keadaan bersih (image + volume dihapus): `install.ps1` exit 0 tanpa build, `/health/ready` 200, 32 migrasi, web `/login` 200, proksi 401, UI 11/11 PASS, lepas-pasang modul 15/15 PASS, smoke akademik 449/449 PASS. Catatan: port-forward Podman Windows membuang ~0,3% koneksi (1/300), jadi skrip smoke mengulang sekali saat kode 0.
