# Tema, logo, dan ikon modul seragam dengan edutren-website

## Informasi Task
- ID: 1797814092
- Tugas: permintaan pemilik (2026-12-21): "Pastikan temanya seragam dengan tema edutren-website. Pastikan logo dan icon custom sudah masuk dan sesuai dengan tempatnya." Aturan tetap: UI mobile friendly dengan tema terang/gelap.
- Keputusan terkait: logo "Gerbang Ilmu" (arah C), ikon modul 63 buah (channel edutren)
- Status: DONE
- Dibuat: 2026-12-21T07:48:12+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `feat/tema-edutren`)

## Deskripsi Permasalahan
Aplikasi utama memakai slate/teal dan font sistem, tanpa tema gelap, dengan teks "Edutren" sebagai penanda sementara (DESIGN.md: "Belum ada logo resmi"). Ikon modul memakai ikon garis umum.

## Fitur/Target
- [x] Token `tokens.css` v2: hijau #0B6B4E, emas #E9A23B, netral kehijauan, nilai gelap di `--dark-*`; uji kontras WCAG AA untuk kedua tema
- [x] Palet Tailwind (`slate`, `teal`, `rose`, `amber`, `emerald`, `sky`, `red`, `white`) dipetakan lewat `light-dark()`, sehingga semua layar ikut tema tanpa mengubah kelas
- [x] Font Plus Jakarta Sans (isi) dan Sora (judul) lokal lewat `@fontsource-variable`
- [x] Tombol tema terang/gelap di shell admin, portal, situs publik, login, aktivasi, dan penyiapan; pilihan disimpan dengan kunci yang sama dengan edutren-website dan diterapkan sebelum halaman tampil (skrip ber-nonce, lolos CSP)
- [x] Logo SVG (horizontal) menggantikan teks "Edutren"; favicon, ikon aplikasi, apple-touch-icon, dan manifest web
- [x] 63 ikon modul (garis hijau + aksen emas) lewat `<Icon name="mod:<kode>" />`, dibangkitkan `tools/analysis/gen_module_icons.py` dan diperiksa di CI
- [x] Penanda menu aktif emas seperti dashboard edutren-website; diagram donat memakai token
- [ ] Sidebar gelap ala dashboard edutren-website (belum; sidebar tetap panel terang/gelap mengikuti tema)

## Solusi & Rencana
- Tanpa migrasi dan tanpa perubahan API.
- Cetakan memakai tema terang (`@media print`).

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
### Belum Dikerjakan
- Sidebar gelap; tangkapan layar visual belum bisa diambil di sesi ini (peramban uji tidak tersedia).

## Gate
| Perintah | Hasil |
|---|---|
| `bun run check-types` | 0 galat |
| `bun test` (apps/web) | 177/0 |
| `bun run build` | OK; CSS hasil build memuat dua tema (`data-theme` dan `prefers-color-scheme`) |
| `python tools/analysis/gen_module_icons.py --check`, `lang_gate.py` | OK |
