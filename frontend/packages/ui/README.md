# `@edutren/ui` — komponen dan token baku

Paket ini memuat token desain dan komponen status yang dipakai bersama aplikasi web
(admin dan portal). Arah visual, alasan, dan aturan aksesibilitas ada di
[`DESIGN.md`](../../../DESIGN.md); berkas ini hanya mencatat **cara memakai** dan apa
yang dijaga uji.

## Token

```css
/* apps/web/src/app.css */
@import "tailwindcss";
@import "@edutren/ui/tokens.css";
```

| Kelompok | Token | Nilai | Alasan |
|---|---|---|---|
| Teks | `--color-text`, `--color-text-muted` | `#0F172A`, `#475569` | Kontras 4,5:1 di latar terang maupun permukaan |
| Latar | `--color-bg`, `--color-surface` | `#F8FAFC`, `#FFFFFF` | Netral slate sesuai DESIGN.md |
| Aksen | `--color-accent`, `--color-accent-hover`, `--color-accent-soft` | `#0F766E`, `#115E59`, `#F0FDFA` | Satu aksen untuk aksi utama dan fokus |
| Status | `--color-danger`, `--color-danger-soft`, `--color-warning`, `--color-border` | `#BE123C`, `#FFF1F2`, `#B45309`, `#E2E8F0` | Status selalu disertai teks, bukan warna saja |
| Tipografi | `--font-sans`, `--text-body`, `--text-title`, `--text-display` | sistem, 14/20/30px | Aplikasi kerja, bukan produk yang menjual karakter huruf |
| Bentuk | `--radius-control`, `--radius-card` | 6px, 12px | Konsisten antar layar |
| Fokus & sentuh | `--focus-ring-width`, `--focus-ring-offset`, `--size-touch-target` | 2px, 2px, 44px | Fokus terlihat jelas; target sentuh minimum |

Token tidak boleh ditulis ulang sebagai nilai mentah di komponen: uji konformansi gagal
bila `app.css` mengembalikan warna fokus literal.

## Komponen

| Komponen | Kegunaan | Kontrak |
|---|---|---|
| `EmptyState` | Tidak ada data, modul tidak ditemukan, layar belum tersambung | Wajib `title` + `description` yang menyebut alasan; aksi opsional lewat `actionLabel`/`onAction` |
| `LoadingState` | Memuat data | Wajib `label`; elemen `role="status"` agar pembaca layar mengumumkan |
| `ErrorState` | Gagal memuat | Wajib `message`; sediakan `onRetry` agar pengguna punya tindakan lanjut |
| `ContextSwitcher` | Pindah ruang kerja | Memakai `select` berlabel; tanpa label visual gunakan `aria-label` |

### Aturan untuk komponen baru

1. Kontrol interaktif memakai elemen semantik (`button`, `a`, `input`, `select`, `label`),
   bukan `div` dengan `onclick`.
2. Tombol berikon saja **wajib** punya `aria-label` (atau `aria-labelledby`).
3. Setiap tampilan data menyediakan tiga state: kosong, memuat, gagal.
4. Fokus memakai `:focus-visible` dengan token `--focus-ring-*`; jangan mematikan outline.
5. Warna tidak boleh menjadi satu-satunya penyampai makna; status ditulis sebagai teks.

## Uji

```bash
# dari frontend/
bun run test          # turbo run test → bun test di apps/web
```

`apps/web/src/lib/app/ui-conformance.test.ts` menjaga aturan di atas beserta
konformansi setiap modul (T-264): kelengkapan identitas dan tabel tampilan, izin baca/tulis
yang dikenal, larangan input UUID manual (T-110), keberadaan tiga state, nama tombol yang
dapat diakses, dan kontras token WCAG AA.

**Belum:** uji render berbasis DOM (axe-core + `@testing-library/svelte`) belum ada karena
menuntut dependensi uji baru; pemeriksaan saat ini bersifat statis terhadap sumber dan
konfigurasi.
