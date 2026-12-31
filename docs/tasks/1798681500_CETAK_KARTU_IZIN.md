# Cetak Kartu Izin dan Slip Gaji

## Informasi Task
- ID: 1798681500
- Tugas: laporan pemilik (2026-12-31): cetak kartu izin tidak berfungsi dengan benar
- Status: DONE
- Dibuat: 2026-12-31T08:45:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Penyebab
`PrintSheet.svelte` memasang gaya global yang menyembunyikan semua isi halaman selain lembar cetak. Gaya itu tetap termuat di halaman yang tidak punya lembar cetak, sehingga hasil cetaknya kertas kosong. Kartu izin memanggil `window.print()` tanpa lembar cetak.

## Perubahan
- [x] Aturan sembunyi hanya berlaku bila lembar cetak ada (`body:has(> .edutren-print-root)`), dijaga `print.test.ts`
- [x] Kartu izin punya lembar cetak sendiri: nama lembaga, QR, nama, jenis, keperluan, waktu, batas kembali
- [x] Kertas dan margin mengikuti "Cetakan lain" di menu Kop & cetak
- [x] Slip gaji tercetak di lembar berkop, dari layar Penggajian dan dari portal pegawai; periode yang belum diposting bertanda "DRAF"

## Gerbang dan Hasil
| Pemeriksaan | Hasil |
|---|---|
| `bun run check-types` / `bun run test` / `bun run build` | 0 error / 497 lulus, 0 gagal / OK |
| Browser (Chromium, keluaran PDF): kartu izin, tema terang dan gelap | sebelum: kosong; sesudah: satu kartu di A4 |
| QR pada PDF kartu | terbaca, membuka izin yang sama |
| Browser: slip gaji berkop sebagai Keuangan (draf) dan guru (diposting) | satu halaman, jumlah cocok |
| Browser: periode gaji, daftar izin | tidak lagi kosong |

## Batasan
- Tombol "Cetak" di ringkasan modul dan periode gaji masih mencetak tampilan halaman beserta tombolnya, belum lembar resmi berkop.
- Belum dicoba di Firefox, Safari, atau printer fisik.
