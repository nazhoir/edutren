# F5.02 — Uji ujung-ke-ujung browser (Playwright + axe), tahap awal

- **Status**: SEBAGIAN. Infrastruktur E2E dan pemindaian axe sudah ada dan hijau pada stack dev. Alur kritis lengkap (instal, lembaga, modul, tagihan, rapor, portal wali) belum ditulis. Kriteria "jalan di CI terhadap stack Docker" belum bisa dipenuhi: repo belum punya remote dan CI (F0.12 ditunda pemilik).
- **Waktu**: 2026-12-21T01:23:20+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F5.02. Kriteria selesai: suite E2E jalan di CI terhadap stack Docker dan hijau.

## Yang dikerjakan
1. **Paket baru** (devDependencies `frontend/apps/web`): `@playwright/test@^1.66.1`, `@axe-core/playwright@^4.14.1`. Dipasang lewat `oven/bun:1` di salinan build, lalu `package.json` dan `frontend/bun.lock` disalin balik. Skrip baru `test:e2e` = `playwright test`.
2. **Konfigurasi** `frontend/apps/web/playwright.config.ts`: `testMatch` `*.e2e.ts` (agar `bun test` tidak ikut memungkinkan memungut berkas ini), `baseURL` dari `E2E_BASE_URL` (default `http://127.0.0.1:3096`), Chromium opsional lewat `E2E_CHROMIUM`, locale `id-ID`, satu worker. Tidak ada `webServer`: suite menargetkan stack yang sudah berjalan.
3. **Spec** `frontend/apps/web/e2e/a11y-smoke.e2e.ts`:
   - Halaman masuk: heading "Masuk", `html lang="id"`, axe WCAG 2.0/2.1 A dan AA, tanpa pelanggaran kritis atau serius.
   - Kolom masuk punya label yang dapat diakses (`E-mail atau Nomor HP`, `Kata sandi`).
   - Masuk dengan akun uji lalu pindah dari `/login`, dilanjutkan pemindaian axe. **Dilewati** bila `E2E_IDENTIFIER` atau `E2E_PASSWORD` tidak diisi. Kredensial tidak disimpan di repo.
4. `.gitignore`: tambah `test-results/` (`playwright-report/` sudah ada).

## Perintah dan hasil
- `./node_modules/.bin/playwright install chromium` (di salinan build): Chromium 161 (`chromium-1260`) terpasang.
- `./node_modules/.bin/playwright test --reporter=list` di salinan build, terhadap `http://127.0.0.1:3096`: **2 lulus, 1 dilewati** (uji login, karena kredensial belum diisi). Waktu 1,5 dtk.
- `infra/dev-web.sh check`: `svelte-check found 0 errors and 0 warnings` (web dan `@edutren/ui`); **166 uji lulus, 0 gagal**.

## Belum dikerjakan (perlu keputusan atau prasyarat)
- **CI**: belum ada workflow. Menunggu F0.12 (remote dan CI). Stack Docker untuk CI memakai `infra/docker-compose.dev.yml`/`selfhosted.yml`; belum dicoba.
- **Uji login penuh**: butuh akun uji yang diisi lewat env `E2E_IDENTIFIER` dan `E2E_PASSWORD`. Sampai diisi, uji ini tidak berjalan.
- **Alur kritis lain**: instal awal dan token lisensi, membuat lembaga, pasang/nonaktif/copot modul, tambah GTK dan siswa, tagihan dan pembayaran, nilai dan rapor, pindah konteks, portal wali. Uji yang mengubah data perlu basis data uji (`edutren_test`) atau persetujuan pemilik; data dev tidak boleh diubah tanpa izin.
- **Pemindaian axe** baru pada dua halaman publik dan layar setelah login. Belum ada pemindaian halaman modul.
- Temuan manual F5.01 yang masih terbuka (WCAG 1.4.11, kontras di layar nyata, ukuran sentuh di ponsel) belum diuji oleh suite ini.

## Hasil setelah akun uji tersedia (2026-12-21)
- Akses dari `127.0.0.1:3096` ditolak (`Gagal masuk`): ORIGIN CSRF hanya cocok untuk origin publik. Uji sekarang memakai `E2E_BASE_URL=https://edutren.raporta.web.id`.
- Uji login: sandi valid, lalu halaman "Pilih ruang kerja" (akun multi-konteks). Spec memilih konteks pertama, lalu menunggu keluar dari `/login`.
- Pemindaian axe setelah masuk menemukan **2 pelanggaran**: `color-contrast` dan `label-content-name-mismatch`. Uji dibiarkan merah karena ini temuan aplikasi. Perbaikannya belum dikerjakan (di luar lingkup F5.02; perlu tugas tersendiri atau persetujuan).
- Hasil: 2 lulus (publik), 1 gagal (axe setelah masuk).
- Artefak `test-results/` berisi trace dan e-mail uji. Folder ini di-gitignore dan ada di salinan build, bukan di repo.

## Perbaikan dua pelanggaran axe (2026-12-21T01:40:00+07:00)
- Sumber, `frontend/apps/web/src/lib/app/LiveShell.svelte`:
  1. `color-contrast` pada `<kbd>Ctrl K</kbd>`: `text-slate-500` jadi `text-slate-600` di atas `bg-slate-100`.
  2. `label-content-name-mismatch` pada tautan profil: `aria-label="Profil …"` menggantikan teks terlihat (inisial avatar). Sekarang avatar `aria-hidden` dan nama ditulis sebagai teks `sr-only` "Profil {nama}".
- `LivePortalShell.svelte` tidak diubah: pelanggaran hanya muncul di shell live (di luar lingkup).
- Build dan restart web dev: `infra/dev-web.sh build` lalu `infra/dev-web.sh up` (unit `edutren-web.service` aktif, 200 di `:3096`).
- Suite `test:e2e` terhadap `https://edutren.raporta.web.id` dengan akun uji dari file rahasia: **3/3 lulus** (halaman masuk, label, masuk dan axe setelah masuk).
- `infra/dev-web.sh check`: svelte-check 0 galat, 166 uji lulus.
- Catatan: uji hanya memindai halaman beranda setelah masuk. Halaman modul lain belum dipindai.
