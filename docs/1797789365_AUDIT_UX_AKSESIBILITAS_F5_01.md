# F5.01 — Audit UX dan aksesibilitas (WCAG 2.1 AA)

- **Status**: SEBAGIAN. Pemeriksaan statis dan temuan manual yang bisa diverifikasi di kode sudah ditutup. Kriteria "axe di uji E2E tanpa pelanggaran serius" belum bisa dipenuhi: repo tidak punya framework E2E dan axe.
- **Waktu**: 2026-12-21T00:56:05+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F5.01 — kontras, fokus, label, navigasi papan ketik, ukuran sentuh, tata letak ponsel, konsistensi komponen. Kriteria: axe di uji E2E tanpa pelanggaran serius; temuan manual ditutup.

## Yang diperiksa
- **Bahasa dokumen**: `app.html` `<html lang="id">` ✓.
- **Gambar**: 0 `<img` tanpa `alt`.
- **Tabindex positif**: 0 kejadian.
- **Elemen bisa diklik non-semantik** (`<div>`/`<span>` dengan `on:click`/`onclick`): 0 kejadian.
- **Fokus**: gaya global `:focus-visible` di `app.css` ✓. Dialog (`lib/shared/ui/Dialog.svelte`): `role="dialog"`, `aria-modal`, `aria-labelledby`, penjebakan fokus, dan Escape ✓.
- **Lewati ke konten**: tautan `#konten` di `LiveShell` dan `LivePortalShell` ✓.
- **Nama yang dapat diakses untuk input**: scan 160 tag `<input` (termasuk yang punya ekspresi `=>`). Hasil awal 4 tanpa nama, dan 0 setelah perbaikan.
- **Kontras token**: diuji otomatis oleh `ui-conformance.test.ts` (WCAG AA 4,5:1 untuk teks/latar token).
- **Tombol tanpa teks**: diuji oleh `ui-conformance.test.ts` (`aria-label` wajib).

## Temuan dan perbaikan (ditutup)
1. `lib/app/DynamicModuleView.svelte`, `lib/app/PortalList.svelte`: kotak cari hanya punya `placeholder`. Ditambahkan `aria-label` (teks yang sama dengan placeholder).
2. `routes/employees/new/+page.svelte`: input file "Scan ijazah" tidak terhubung ke teks labelnya. Ditambahkan `aria-label={`Scan ijazah baris ${index + 1}`}`.
- `lib/app/LiveCommandPalette.svelte` sudah punya `aria-label` ("Kata kunci pencarian"). Sempat saya tambahkan duplikat; galat `svelte-check` ("Attributes need to be unique") ditangkap dan dihapus sebelum commit.

## Temuan yang belum ditutup (perlu keputusan atau verifikasi manual)
- **Axe dan E2E belum ada.** Tidak ada Playwright/axe di `frontend/`. Kriteria F5.01 hanya bisa dipenuhi setelah ada infrastruktur E2E (termasuk F5.02).
- **Input dengan `focus:outline-none`** (`DynamicModuleView`, `PortalList`, `repository`, `verify`, `admission/register`, `MoneyInput`): fokus ditandai dengan perubahan warna border (`focus:border-teal-600`). Terlihat, tetapi tidak sekuat cincin fokus. Perlu verifikasi manual terhadap WCAG 1.4.11.
- **Kontras di layar nyata** belum diukur. Uji token hanya mencakup pasangan token yang terdaftar.
- **Tata letak ponsel dan ukuran sentuh**: `min-h-9` (36 px) dipakai di beberapa input. Itu di atas minimum WCAG 2.5.8 (24 px), tetapi di bawah 44 px yang direkomendasikan. Belum diuji di perangkat.
- **Navigasi papan ketik lengkap** (urutan tab, pintasan) perlu uji manual per layar.

## Verifikasi
- `infra/dev-web.sh check`: `svelte-check found 0 errors and 0 warnings`; 166 uji web lulus, 0 gagal (dijalankan di kontainer; host tanpa Bun).

## Belum
- Kriteria selesai F5.01 belum tercapai (axe di E2E). Setelah infrastruktur E2E ada, jalankan axe pada layar inti dan tutup pelanggaran serius.
