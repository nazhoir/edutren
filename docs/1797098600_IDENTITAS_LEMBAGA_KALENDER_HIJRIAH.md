# Identitas Lembaga & Kalender Hijriah

Tanggal: 2026-12-12
Lingkup: UI demo (`frontend/apps/web/src/lib/demo`)

## Tujuan

1. NPSN tidak lagi diwajibkan untuk semua lembaga. Identitas statistik mengikuti jenis lembaga:
   NPSN (sekolah formal), NSM (madrasah formal), NSPP (pesantren), NSMD (madrasah diniyah).
2. Pondok dan madrasah diniyah dapat memakai kalender Hijriah untuk tampilan bulan dan tahun.

## Perubahan

| Berkas | Perubahan |
|---|---|
| `data/units.ts` | `UnitInfo.npsn` menjadi opsional; tambah `nsm`, `nspp`, `nsmd`, dan `calendar: "MASEHI" \| "HIJRI"`. Helper `unitIdentifiers()` merangkai identitas yang terisi. |
| `data/schema.extra.ts` | Kolom target `core_units.nsm`, `nspp`, `nsmd`, `calendar`; label enum `MASEHI`/`HIJRI`. |
| `data/seed.ts` | Baris `core_units` mengisi identitas dan kalender per lembaga. |
| `state/demo.svelte.ts` | Getter `demo.calendar` mengikuti lembaga aktif (yayasan = Masehi). |
| `core/format.ts` | Helper `hijriDateId()`, `hijriDayId()`, `hijriMonthId()` (zona Asia/Jakarta). |
| `views/academic/Calendar.svelte` | Judul bulan menampilkan bulan/tahun Hijriah dan sel menampilkan tanggal Hijriah bila lembaga berkalender Hijriah. |
| `views/letters/Editor.svelte` | Kop memakai identitas lembaga; tanggal Hijriah didahulukan untuk lembaga Hijriah. |
| `views/panels/LetterPreview.svelte` | Kop dan tanggal mengikuti lembaga surat, bukan SMA hardcoded. |
| `pages/admin/Workspace.svelte` | Form tambah lembaga: pilihan kalender + empat kolom identitas opsional; kartu lembaga menampilkan identitas yang terisi. |
| `pages/admin/Settings.svelte` | Identitas statistik, alamat, kalender, dan tahun ajaran mengikuti lembaga aktif. |

## Data contoh

| Lembaga | Identitas | Kalender |
|---|---|---|
| SMA Al-Hikmah | NPSN 20212345 | Masehi |
| SMP Al-Hikmah | NPSN 20212346 | Masehi |
| Pondok Pesantren Al-Hikmah | NSPP 510032730011 | Hijriah |
| Madrasah Diniyah Takmiliyah Al-Hikmah | NSMD 510032730012 | Hijriah |
| STAI Al-Hikmah | NPSN 213045 | Masehi |
| LKP Al-Hikmah Komputer | NPSN K9988776 | Masehi |

NSM didukung di form dan helper, tetapi belum ada lembaga madrasah formal di data contoh.

## Kebutuhan backend

- Migrasi `core_units`: kolom `nsm`, `nspp`, `nsmd` (TEXT, nullable) dan `calendar` (VARCHAR/ENUM `MASEHI`/`HIJRI`, default `MASEHI`).
- Validasi endpoint lembaga: identitas opsional, format huruf besar/angka 6–20 karakter; kategori menentukan identitas yang lazim (tidak wajib).
- Endpoint lembaga mengembalikan `calendar`; kalender akademik dan persuratan memakainya untuk tampilan Hijriah.
- Bila kelak perlu konversi tanggal Hijriah penuh (bukan hanya tampilan), gunakan tabel/hisab yang disepakati lembaga; `Intl` cukup untuk demo.

## Gate

| Gate | Hasil |
|---|---|
| `bun run check-types` | 5/5 paket, 0 galat 0 peringatan |
| `bun run build` | 2/2, exit 0 |
| Uji peramban | Kalender madin/pondok menampilkan bulan/tahun Hijriah + tanggal Hijriah per sel; SMA tetap Masehi. Ruang kerja menampilkan NPSN/NSPP/NSMD sesuai lembaga; form tambah lembaga menerima NSM dan mengisi kalender Hijriah otomatis untuk pesantren/diniyah; validasi identitas menolak nilai tidak sah. Pengaturan, kop editor surat, dan pratinjau surat mengikuti identitas + kalender lembaga. |
| Deploy | Image `:demo` `f95bc9cc58c7` (rollback `:demo-prev` `697260d6`); container `edutren-selfhosted-web-1` healthy; ruang kerja, pengaturan pondok, kalender madin, editor surat pondok → 200 via Tailscale |

## Catatan

- Tanggal Masehi lain (presensi, tagihan, jurnal) tidak diubah; hanya tampilan bulan/tahun kalender akademik dan tanggal surat yang mengikuti preferensi lembaga.
- `core_units.npsn` tetap ada untuk kompatibilitas; lembaga non-sekolah cukup mengosongkannya.
