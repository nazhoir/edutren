# FASE 5-6 - SSR WEB PUBLIK DAN LAYAR OPERASIONAL

## 1. Informasi Task

- Task ID: 1796787589
- Nama Task: Fase 5-6 - SSR Web Publik SvelteKit dan Layar Operasional Web/Mobile
- Tanggal Dibuat: 2026-12-09T03:39:49+07:00
- Terakhir Dikerjakan: 2026-12-09T03:39:49+07:00
- Status: COMPLETED
- Prioritas: HIGH

## 2. Deskripsi Permasalahan

### Kondisi Saat Ini
Kanal `/api/v1/public/*` sudah stabil dan diuji, tetapi aplikasi `frontend/apps/web` hanya memakai `adapter-auto` tanpa adapter produksi, sehingga build tidak menghasilkan server SSR. Halaman publik masih berupa JSON. Fitur gap Fase 1-3 (cutoff payroll, jurnal balik, dispatch feeder) hanya punya kontrak API tanpa layar web/mobile.

### Permasalahan
- Tidak ada halaman publik yang bisa dibuka pengunjung; klaim "web publik" hanya sebatas API.
- `adapter-auto` gagal mendeteksi platform dan tidak menghasilkan artefak server, jadi tidak ada bukti SSR.
- Operator harus memanggil API manual untuk cutoff, pembalikan jurnal, dan pengiriman feeder.

### Penyebab
Fase 5 ditutup dengan waiver SSR, dan gap Fase 1-3 ditutup hanya pada lapisan backend.

### Dampak
Situs lembaga belum bisa dipublikasikan dan operator tidak punya jalur UI untuk fitur yang baru ditutup.

### Hasil Analisis
- API publik sudah mengembalikan `{name, slug, theme, pages}`, daftar artikel, dan detail artikel; semua data yang dibutuhkan halaman SSR tersedia.
- `@sveltejs/adapter-node` belum terpasang; SvelteKit 3 menerima adapter lewat konfigurasi inline di `vite.config.ts`.
- Halaman `modules/[code]` yang ada tidak memetakan path payroll/jurnal/feeder dengan benar, sehingga layar operasional dibuat sebagai route tersendiri yang memanggil path eksplisit.
- Aplikasi mobile sudah punya pola `list`/`post` di `lib/api.ts`; layar baru dapat memakai pola yang sama.

## 3. Fitur atau Target Pekerjaan

### Tujuan
Menyajikan situs publik sebagai HTML hasil render server dari data LIVE/PUBLISHED, dan memberi operator layar web serta mobile untuk cutoff payroll, jurnal balik, dan dispatch feeder.

### Fitur yang Akan Dibuat atau Diperbaiki
- Adapter produksi `@sveltejs/adapter-node` + skrip `start` pada `frontend/apps/web`.
- Route SSR `src/routes/situs/[slug]` (beranda situs: halaman, blok, daftar artikel).
- Route SSR `src/routes/situs/[slug]/[post]` (detail artikel).
- Helper server `src/lib/server/public-api.ts` + tipe/`blockText` di `src/lib/public.ts`.
- Route web `src/routes/operasional` (payroll run + cutoff, balik jurnal, antrean feeder).
- Layar mobile `app/operasional.tsx` dan tautan di portal.

### Perilaku yang Diharapkan
- `GET /situs/{slug}` mengembalikan HTML berisi nama situs, judul halaman, teks blok, dan tautan artikel; slug tidak dikenal menghasilkan 404.
- Blok CMS berjenis HTML ditampilkan sebagai teks (tag dibuang), bukan HTML mentah.
- `GET /situs/{slug}/{post}` merender judul, tanggal, dan isi artikel.
- Halaman operasional memuat run payroll dan job feeder, membuat run dengan `cutoff_date`, membalik jurnal POSTED, dan mengirim job PUSH; pesan galat API ditampilkan apa adanya.

### Scope Pekerjaan
Termasuk: adapter SSR, dua route publik, helper fetch, layar operasional web dan mobile, verifikasi build/typecheck, dokumentasi.
Tidak termasuk: build EAS/native dan submit toko (butuh kredensial Expo/toko), registrasi DOI (butuh prefix/kredensial Crossref).

### Acceptance Criteria
- [x] `bun run check-types` di `apps/web` = 0 error; `bun run build` = 0 dan menghasilkan `build/index.js` (adapter-node).
- [x] `bun run check-types` di `apps/mobile` = 0.
- [x] Server SSR `node build` melayani `/situs/smoke-web-747083` 200 dengan teks blok `Halo` di HTML mentah, tautan artikel, dan `<title>` terisi.
- [x] `/situs/smoke-web-747083/prestasi-siswa` 200 dengan judul dan isi artikel; slug tak dikenal 404.
- [x] Halaman `/operasional` (web) dan `app/operasional.tsx` (mobile) memakai endpoint payroll/jurnal/feeder yang sudah lulus smoke 449 assertion.
- [x] Build EAS dan DOI dicatat sebagai blocker eksternal dengan kredensial yang dibutuhkan.

## 4. Solusi

### Pendekatan
SSR memakai `load` server-side yang memanggil API publik dengan `fetch` milik SvelteKit, sehingga HTML pertama sudah berisi konten (bukan shell kosong). Layar operasional memakai klien API yang ada (`session.client.request` di web, `list`/`post` di mobile) dengan path eksplisit agar tidak bergantung pada konvensi `/[code]` yang tidak cocok untuk sub-route.

### Keputusan Teknis
- `@sveltejs/adapter-node@6.0.7` dipilih karena target deployment adalah container/VM sendiri, bukan Vercel/Netlify.
- Base URL API dibaca dari `process.env.PUBLIC_API_BASE_URL` dengan fallback `http://127.0.0.1:8080/api/v1`; tidak memakai `$env/static` agar build tidak gagal saat variabel belum diisi.
- Blok `html` dibersihkan dengan membuang tag, bukan `{@html}`; mencegah XSS tersimpan di situs publik tanpa menambah dependensi sanitizer.
- Tautan artikel dan tombol kembali memakai `params.slug` yang dikembalikan loader, bukan slug artikel.
- Status 404/502 dipetakan dari respons API agar halaman galat SvelteKit muncul benar.
- Route operasional sengaja satu layar: tiga aksi gap ditampilkan bersama agar operator tidak berpindah konteks.

### Alternatif yang Ditolak
- Menaruh SSR di paket backend Rust: ditolak, render halaman adalah tugas frontend dan API publik sudah stabil.
- `{@html}` untuk blok CMS: ditolak karena menambah jalur XSS tanpa kebutuhan.
- Menambah sanitizer HTML: ditolak, satu dependensi baru hanya untuk satu kasus; membuang tag sudah cukup untuk konten teks.
- Memperluas `modules/[code]` untuk payroll/jurnal/feeder: ditolak karena kontrak path-nya berbeda dan akan membuat halaman generik makin bercabang.

### Dampak Implementasi
Build web kini menghasilkan server Node (butuh `node build` + env API). Konten CMS berupa HTML kehilangan format (hanya teks) sampai ada sanitizer yang disetujui. Layar operasional menampilkan pesan galat API apa adanya.

## 5. Progress

### Sudah Selesai
- `adapter-node` terpasang; `vite.config.ts` memakai adapter tersebut; skrip `start` ditambahkan.
- Route SSR situs dan detail artikel selesai, termasuk 404 dan pemetaan blok teks.
- Helper `public-api.ts` dan tipe `public.ts` selesai.
- Layar web `/operasional` dan layar mobile `app/operasional.tsx` selesai; portal mobile menautkannya.
- Verifikasi: web check-types 0, web build 0 (`build/index.js`), mobile check-types 0.
- Bukti SSR: 200 + teks blok `Halo` + tautan artikel + `<title>`; detail artikel 200; slug tak dikenal 404.

### Belum Selesai (Blocker Eksternal)
- **Build EAS/native dan submit toko:** butuh `EXPO_TOKEN`, akun Expo, dan kredensial Google Play/App Store.
- **Registrasi DOI:** butuh prefix dan kredensial Crossref milik penerbit.

### Risiko dan Catatan
- Base URL API harus diisi saat menjalankan `node build`; tanpa itu server mencoba `127.0.0.1:8080`.
- Blok CMS HTML kehilangan format karena dirender sebagai teks.
- Layar operasional memakai ID UUID yang harus disalin operator; belum ada pemilih dari daftar jurnal.

## 6. Riwayat Pekerjaan

- 2026-12-09T03:39:49+07:00 - Task dibuat dan ditutup: SSR situs publik via adapter-node, layar operasional web/mobile, verifikasi build/typecheck/HTTP, blocker EAS dan DOI dicatat.
