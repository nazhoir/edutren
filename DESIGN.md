# Edutren design direction

Arah visual untuk shell web Edutren. Dokumen ini jadi rujukan keputusan UI, bukan daftar larangan.

## Identitas

Edutren adalah alat kerja harian yayasan dan lembaga pendidikan. Antarmukanya harus terasa seperti alat administrasi yang rapi dan tenang, bukan like produk konsumen yang riuh. Pengguna membuka layar ini untuk menyelesaikan tugas, bukan untuk dikagumi.

Dial: **ENERGY 1 / RHYTHM 1 / MOTION 1**. Alasan: layar operasional dibaca berulang kali setiap hari, jadi hirarki yang stabil lebih penting dari kejutan visual.

## Warna

Identitas sama dengan edutren-website (logo "Gerbang Ilmu"): hijau `#0B6B4E`, emas `#E9A23B`, malam `#08241B`. Alasan: pengguna berpindah dari situs ke aplikasi tanpa merasa membuka produk lain.

- Netral: abu kehijauan (`#13241D` teks, `#F6F5EF` latar, `#FFFFFF` panel, `#E4E5DC` garis). Alasan: kontras teks tetap tinggi, dan latar hangat tidak melelahkan saat dipakai seharian.
- Aksen utama: hijau untuk aksi utama dan fokus (`#0B6B4E`, latar lembut `#E3F0E8`). Emas hanya penanda (menu aktif, aksen ikon modul), bukan warna tombol. Alasan: satu warna aksi, satu warna penanda.
- Tema terang dan gelap. Pilihan disimpan di peramban (`edutren-theme`, sama dengan edutren-website) dan diterapkan sebelum halaman tampil. Tanpa pilihan, mengikuti pengaturan sistem. Cetakan selalu memakai tema terang.
- Token ada di `frontend/packages/ui/src/tokens.css` (nilai terang di `:root`, nilai gelap di `--dark-*`). Palet Tailwind (`slate`, `teal`, `rose`, `amber`, `emerald`, `sky`, `red`, `white`) dipetakan ke palet ini lewat `light-dark()` di `app.css`, jadi kelas yang sudah ada otomatis ikut tema.
- Status memakai teks, bukan warna saja. Alasan: pembaca butuh makna saat warna tidak tersedia.

Tidak ada gradien atau glow di layar kerja. Alasan: tidak ada hierarki yang perlu dinyatakan dengan efek itu.

## Tipografi

Plus Jakarta Sans untuk isi dan Sora untuk judul (`h1`, `h2`, `.font-title`), dipasang lokal lewat `@fontsource-variable` (tanpa CDN, lolos CSP). Alasan: sama dengan edutren-website, dan tetap terbaca di layar padat.

Ukuran mengikuti skala kecil: 14px untuk isi formulir dan kartu, 20px untuk judul halaman, 30px untuk judul beranda di layar lebar. Alasan: kepadatan ini cocok untuk daftar modul dan tabel yang panjang.

## Komposisi

- Shell: header tetap, konten di dalam `main`, satu keputusan utama per layar. Alasan: pengguna tahu di mana navigasi dan di mana pekerjaan.
- Header sidebar, header halaman, blok pengguna di sidebar, dan footer (`AppFooter.svelte`) sama-sama 64px. Alasan: garisnya bersambung dari sidebar ke halaman.
- Kartu modul memakai satu bentuk yang konsisten. Alasan: RHYTHM 1 berarti keseragaman memang disengaja, bukan hasil templat yang tidak dipikirkan.
- Ruang kerja, peran, dan modul aktif ditampilkan sebagai pasangan label dan nilai. Alasan: itu fakta yang perlu dibaca cepat, bukan metrik yang perlu dipamerkan.
- Navigasi hanya menuju halaman yang benar-benar ada. Alasan: tautan mati merusak kepercayaan.

## Interaksi

- Semua kontrol memakai elemen semantik (`button`, `a`, `label`, `input`, `select`), memiliki nama yang dapat diakses, dan dapat dipakai dengan keyboard.
- Fokus terlihat sebagai garis luar hijau aksen 2px dengan offset 2px.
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

- Logo: `frontend/apps/web/src/lib/shared/ui/Logo.svelte` (horizontal dan simbol dari `logo.json`, sama dengan edutren-website). Warna bagian logo mengikuti `--logo-g`, `--logo-a`, `--logo-t`, jadi ikut tema. Halaman di luar kerangka memakai `BrandedPage.svelte`; halaman publik lembaga memakai logo lembaga.
- Favicon, ikon aplikasi, dan manifest web ada di `frontend/apps/web/static/`; PNG logo untuk kop dan pratinjau di `static/brand/`.
- Ikon umum: `lib/shared/ui/icons.ts`, garis 2px. Bentuk ikon yang juga ada di edutren-website disamakan dengan `icon-paths.ts` di sana.
- Ikon modul: 64 ikon garis hijau dengan satu aksen emas, sumbernya `frontend/packages/ui/assets/module-icons/`, dibangkitkan ke `moduleIcons.generated.ts` oleh `tools/analysis/gen_module_icons.py`. Pakai `<Icon name="mod:<kode>" />`; registri modul mengisinya otomatis.
