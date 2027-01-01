# Cetak Kartu Sama dengan Desainer dan Rujukan yang Tersisa

## Informasi Task
- ID: 1798743600
- Tugas: permintaan pemilik (2027-01-01), "perbaiki yang tersisa. kemudian cek saat print dan cetak kartu karena sekarang masih ukurannya dan designya tidak sama dengan yang ada di desiner"
- Status: DONE (dengan catatan di bawah)
- Dibuat: 2027-01-01T02:00:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Penyebab
1. Desainer menggambar tiap elemen sebagai tombol, cetakan sebagai blok biasa. Peramban menaruh isi tombol di tengah, sehingga teks di cetakan naik sampai 5,6 mm dibanding desainer.
2. "Printer kartu" selalu memakai kertas ukuran kartu ATM, sehingga kartu A7 atau ukuran sendiri terpotong.
3. Letak sisi belakang dihitung dari kartu terbesar, sehingga meleset di lembar berisi beberapa ukuran.
4. Tombol cetak di desainer dan di rincian kartu tidak membawa desain atau kartunya.
5. Penanda "Logo", "Tanda tangan", dan "Stempel" ikut tercetak bila gambarnya tidak ada; barcode tanpa data berisi teks "EDUTREN".
6. `POST /id_cards/sheet-pdf` menggambar desainnya sendiri di server.
7. Cetakan surat: lembar dari editor lebih tinggi dari satu halaman sehingga surat pendek keluar dua lembar; di mode "Editor saja" tombol Cetak mencetak layar aplikasi; QR di editor bergeser 0,8 mm; kaki halaman tercetak tepat di bawah isi, bukan di bawah halaman.
8. `people_kernel` gagal karena dua uji di `billing.rs` membuat siswa sebelum lembaganya. Siswa itu tidak punya profil sampai uji selesai, dan uji yang menghitung seluruh database melihatnya.

## Perubahan
- Web kartu: `CardFace`, `CardPrintSheet`, `CardDesigner`, `CardPreviewPanel`, `design.ts` (`sheetGrid`, `cardPlace`, `missingParts`, `barcodeValue`).
- Web cetak bersama: `PrintSheet` (gaya teks sendiri, warna latar tercetak, tinggi satu halaman). Surat: `LetterEditor`, `LetterDocument`, `LetterQrCode`.
- Server: `sheet-pdf` dan `card_pdf.rs` dihapus (aplikasi mobile tidak memakainya, sudah diperiksa di repo `edutren-mobile`); desain yang dipakai kartu tidak bisa dihapus (`TEMPLATE_IN_USE`).
- Server: `POST /approvals` memeriksa data yang diajukan; `POST /installments` memeriksa tagihannya, membatasi total ke sisa tagihan, dan mengisi pembayar dari siswa yang ditagih (lewat port `BillPort` milik modul tagihan); penulisan umum memeriksa `invoice_ref`.
- Uji: `billing.rs` membuat lembaga lebih dulu.
- Keputusan: K-119.

## Belum dikerjakan
Pembayaran angsuran yang tidak mengurangi tagihan, nomor halaman surat di setiap lembar, dan pemeriksaan cetakan slip gaji, rapor, surat pindah, serta struk kasir diselesaikan di [1798747200](1798747200_CICILAN_TAGIHAN_DAN_HALAMAN_SURAT.md).

## Gerbang
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`: lulus.
- `cargo test` tanpa suite tenant: 598 lulus.
- Suite tenant: 314 lulus dengan superuser dan 314 lulus dengan peran produksi.
- Web: `bun test` 589 lulus, `check-types` 0 galat, build lulus.
- `make check`: lulus.
- Browser: letak, ukuran, huruf, dan warna setiap elemen kartu dibandingkan antara desainer dan cetakan untuk 85,6 × 54, 54 × 85,6, 74 × 105, dan 54 × 60 mm: 0 perbedaan, dan ukuran halaman PDF sesuai. Lembar A4 berisi 11 kartu dalam tiga ukuran: sisi belakang tepat di balik sisi depan. Pratinjau dan cetakan juga dibandingkan untuk kop, surat, jadwal, kuitansi A4/A5, dan struk 58/80 mm: selisih paling besar 0,45 mm. Kartu izin satu lembar.
- Tidak dibuka di browser: slip gaji, rapor, surat pindah, dan struk kasir. Semuanya memakai `PrintSheet` yang sama, tetapi data contohnya tidak ada.
