# Cetak Kartu Izin, Slip Gaji, dan Ringkasan Modul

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
- [x] Tombol "Cetak" di ringkasan modul membuka lembar berkop (`ReportDialog.svelte`): saringan yang dipakai, jumlah data, dan tabel yang tampil; judul kolom berulang di tiap halaman
- [x] Periode gaji mencetak rekap per pegawai dengan jumlah dan tempat tanda tangan; panel penyusutan, modul ajar, templat surat, dan LKPS memakai lembar yang sama
- [x] 20 spesifikasi layar ringkasan menunjuk kolom yang tidak ada di tabelnya, sehingga kolom itu hilang diam-diam di layar dan cetakan. Diperbaiki dan dijaga `screenSpecs.test.ts`

## Gerbang dan Hasil
| Pemeriksaan | Hasil |
|---|---|
| `bun run check-types` / `bun run test` / `bun run build` | 0 error / 526 lulus, 0 gagal / OK |
| Browser (Chromium, keluaran PDF): kartu izin, tema terang dan gelap | sebelum: kosong; sesudah: satu kartu di A4 |
| QR pada PDF kartu | terbaca, membuka izin yang sama |
| Browser: slip gaji berkop sebagai Keuangan (draf) dan guru (diposting) | satu halaman, jumlah cocok |
| Browser: rekap gaji, presensi (100 baris), jurnal, kalender, stok, penyusutan, modul ajar | berkop; presensi 3 halaman dengan judul kolom di tiap halaman |

## Batasan
- Layar ringkasan memuat data bertahap; bila belum semuanya termuat, dialog cetak memberi tahu.
- Belum dicoba di Firefox, Safari, atau printer fisik.
