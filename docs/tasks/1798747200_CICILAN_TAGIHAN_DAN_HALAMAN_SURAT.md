# Cicilan Mengikuti Tagihan, Nomor Halaman Surat, dan Pemeriksaan Cetakan yang Tersisa

## Informasi Task
- ID: 1798747200
- Tugas: permintaan pemilik (2027-01-01), "Kerjakan yang belum dikerjakan" (tiga butir di [1798743600](1798743600_CETAK_KARTU_SAMA_DENGAN_DESAINER.md))
- Status: DONE
- Dibuat: 2027-01-01T03:00:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Perubahan
### Cicilan dan tagihan
- Membayar angsuran mencatat pembayaran tagihannya: kuitansi, jurnal, dan sisa tagihan (`BillPort::pay_bill`). Kanal dan nomor referensi dicatat.
- Migrasi `20261231000167_installments_follow_bill.sql`: kolom `channel` dan `reference` pada `ins_schedules`, serta trigger yang meneruskan perubahan tagihan ke jadwal (pembayaran lain, koreksi, pembatalan).
- Satu tagihan satu rencana aktif (`PLAN_EXISTS`); tagihan lunas atau batal tidak bisa dicicil (`INVOICE_NOT_PAYABLE`).
- Angsuran rupiah bulat; sebelumnya Rp 350.000 dibagi tiga menjadi Rp 116.666,66.
- Pencocokan tagihan malam hari (`invoicing_reconcile`) kini menghitung koreksi; sebelumnya koreksi sebagian dibatalkan lagi setiap malam.
- Web: aksi "Buat rencana cicilan" pada tagihan (tersembunyi bila modul Cicilan tidak aktif), kanal dan referensi pada "Catat bayar angsuran", jadwal di rincian rencana berurutan dan bisa langsung dibayar.
- Web umum: aksi pada baris tab rincian memakai alamat tabelnya sendiri (sebelumnya 404); kanal, tagihan, dan item tagihan tampil sebagai nama; jatuh tempo tagihan tidak lagi tampil dua kali.

### Surat dan cetakan
- `PrintSheet` membagi isi per halaman (`paged`), dipakai surat dan rapor. Teks atas, teks bawah, dan "Halaman X dari Y" ada di setiap lembar, di pratinjau dan di kertas. Isian seperti `{nomor_surat}` di teks atas/bawah diganti seperti di PDF server.
- Jumlah halaman di editor dihitung dari lembarnya, bukan perkiraan dari jumlah huruf.
- PDF/DOCX server menulis tanggal surat "31 Desember 2026", sama dengan di layar (sebelumnya "31-12-2026").
- Rapor: tabel nilai pecah karena kelas `grid` bentrok dengan Tailwind; kini selebar kertas, kolom mata pelajaran cukup lebar, dan judul bagian tidak terpisah dari isinya. Isian mentah berbahasa Inggris di rincian rapor disembunyikan.
- Keputusan: K-120.

## Gerbang
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`: lulus.
- `cargo test` tanpa suite tenant: 598 lulus.
- Suite tenant: 315 lulus dengan superuser dan 315 lulus dengan peran produksi.
- Web: `bun test` 593 lulus, `check-types` 0 galat, build lulus.
- `make check`: lulus.
- Browser: letak setiap kata di pratinjau dibandingkan dengan file PDF-nya untuk surat 4 halaman, rapor 1 dan 3 halaman, slip gaji, surat pindah, struk kasir 58/80 mm, ringkasan periode gaji, jadwal, kuitansi A4/A5, dan struk pembayaran 58/80 mm: selisih paling besar 0,54 mm. Satu baris "Lampiran : -" di surat tidak bisa dibandingkan otomatis karena pembaca PDF menggabungkan tanda bacanya. Alur tagihan → rencana cicilan → bayar angsuran → bayar tagihan dijalankan sampai jadwalnya menyesuaikan.
- Tidak diperiksa: Firefox dan Safari; hanya Chromium.
