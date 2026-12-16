# Referensi Domain: Modul Wallet (Cashless Kartu & Sidik Jari, Tabungan, Bayar Tagihan) & Modul ID Card Studio

Dokumen ini merinci spesifikasi operasional dan teknis untuk dua modul independen Edutren: **`wallet` (`mod-wallet`)** dan **`id_cards` (`mod-id-cards`)**.

---

## 1. Modul Wallet: Dompet Cashless, Tabungan, & Pembayaran Tagihan (`mod-wallet`)

Modul ini dapat dipasang oleh semua rumpun lembaga (Pondok Pesantren, Sekolah Formal, Perguruan Tinggi, maupun Kursus) untuk melayani peserta didik sekaligus pegawai/GTK.

### 1.1 Arsitektur Multi-Kantong Saldo (*Multi-Pocket Architecture*)
Setiap individu (`person_id`) dapat memiliki beberapa kantong saldo terisolasi dalam satu ruang kerja:
1. **Dompet Belanja Cashless (`SPENDING_WALLET`):**
   - Dipakai untuk transaksi harian di `POS` (Kantin, Koperasi, Laundry, Toko Kitab/Seragam).
   - Dilengkapi **Batas Belanja Harian (*Daily Spend Limit*)** yang dapat diatur oleh Wali atau Pengurus, serta opsi pengecualian untuk kategori merchant tertentu (misal koperasi buku/kesehatan).
2. **Rekening Tabungan / Simpanan (`SAVINGS_ACCOUNT`):**
   - **Terkunci dari belanja kantin harian** (tidak akan pernah terpotong oleh transaksi jajan di `POS`).
   - Mendukung **Tabungan Umum** maupun **Tabungan Ber-Target (*Savings Goals*)** seperti Tabungan Qurban, Study Tour, Ujian Akhir, atau Wisuda, lengkap dengan buku mutasi tabungan digital.
   - Penarikan tunai memerlukan persetujuan Bendahara dan/atau konfirmasi Wali.
3. **Transfer Antar-Kantong & Pembayaran Tagihan (`Invoicing` & `Library`):**
   - Wali (atau pengguna dewasa/mahasiswa) dapat memindahkan saldo secara instan dari Tabungan ke Dompet Belanja maupun sebaliknya.
   - Kedua kantong dapat dipilih langsung untuk **melunasi tagihan `Invoicing`** (SPP, Syahriah, UKT, Daftar Ulang) maupun denda `e-Perpus`, termasuk fitur **Auto-Debit Bulanan** otomatis pada tanggal jatuh tempo berdasarkan mandat persetujuan Wali.

### 1.2 Otorisasi Transaksi Cashless: Kartu & Biometrik Sidik Jari

```mermaid
flowchart LR
    subgraph Devices["Perangkat Kasir / Loket"]
        USB_FP["Scanner Sidik Jari USB\n(DigitalPersona / ZKTeco / SecuGen)"]
        USB_RFID["USB RFID / NFC Reader"]
        PRN["Printer Struk Termal ESC/POS"]
    end

    subgraph Cashier["Aplikasi Kasir"]
        Bridge["services/pos-hardware-bridge\n(Binary Rust Lokal via WebSocket localhost)"]
        WebPOS["SvelteKit Web POS"]
        MobPOS["Expo Mobile POS\n(Biometrik & NFC Bawaan Perangkat)"]
    end

    API["Edutren API (mod-wallet & mod-pos)\nPenguncian Baris SELECT ... FOR UPDATE"]

    USB_FP & USB_RFID & PRN <--> Bridge
    Bridge <-->|"ws://127.0.0.1:9450"| WebPOS
    WebPOS -->|"HTTPS + Idempotency-Key"| API
    MobPOS -->|"HTTPS + Idempotency-Key"| API
```

- **Mode 1 - Kartu Fisik (`id_cards`):** Tap kartu RFID/NFC atau pindai QR Code kartu (opsional PIN 6 digit untuk nominal di atas ambang keamanan).
- **Mode 2 - Biometrik Sidik Jari (*Cardless*):** Cukup tempelkan jari pada scanner USB di kasir/loket (terhubung lewat **`services/pos-hardware-bridge`** agar browser web SvelteKit dapat berkomunikasi langsung dengan perangkat USB) atau sensor biometrik pada aplikasi kasir Mobile. Transaksi tetap berjalan mulus meski kartu hilang atau tertinggal.
- **Keamanan Biometrik:** Sistem tidak pernah menyimpan gambar sidik jari mentah, melainkan hanya **template minutiae standar ISO 19794-2 yang dienkripsi AES-256-GCM** pada tabel terisolasi `wal_biometric_templates`.

### 1.3 Integrasi Akuntansi Dana Titipan (`Accounting`) & *Settlement* Merchant
- Setiap *Top-Up* Dompet atau Setoran Tabungan dicatat otomatis sebagai **Liabilitas (Utang Dana Titipan Peserta Didik)** di `Accounting`, bukan pendapatan lembaga.
- Ketika saldo dibelanjakan di kantin internal atau dipakai melunasi tagihan SPP `Invoicing`, jurnal otomatis mendebit Liabilitas Dana Titipan dan mengakui Pendapatan / Pelunasan Piutang.
- Untuk kantin/koperasi mitra pihak luar, proses pencairan (*settlement*) mendukung perhitungan otomatis potongan bagi hasil/biaya administrasi merchant.

---

## 2. Modul ID Card Studio (`mod-id-cards`)

Modul independen untuk merancang, menerbitkan, mencetak, dan mengendalikan siklus hidup seluruh kartu identitas organisasi.

### 2.1 Kartu Multi-Fungsi + Kartu Khusus Per Fungsi
1. **Satu Kartu Multi-Fungsi (*All-in-One Smart Card*):** Satu kartu fisik (RFID/NFC + QR) milik siswa/santri/mahasiswa/pegawai dapat diikat sekaligus ke banyak modul aktif (`students`/`employees`, `wallet` Cashless, `attendance` Presensi, `library` e-Perpus, dan gerbang asrama `boarding`).
2. **Kartu Khusus Per Fungsi:** Mendukung templat terpisah untuk kebutuhan temporer atau spesifik, seperti **Kartu Peserta Ujian `CBT`** (memuat nomor meja & jadwal ujian), **Kartu Pegawai/GTK**, atau **Kartu Tamu/Wali** berbatas waktu.

### 2.2 Editor Visual 2 Sisi, Cetak Massal, *E-Card*, & Siklus Hidup
- **Editor Kanvas Drag-and-Drop 2 Sisi (Depan & Belakang):** Ukuran standar CR80 (`85.6 × 53.98 mm` portrait/landscape) atau ukuran kustom, teks variabel dinamis (`{{nama}}`, `{{nisn}}`, `{{rombel}}`, `{{peminatan}}`, `{{masa_berlaku}}`), bingkai foto *auto-crop*, QR/Barcode dinamis, serta penyematan TTD digital pimpinan dari `Sign`.
- **Cetak Massal & *E-Card*:** Ekspor PDF *imposition* siap potong (A4/A3/PVC CR80) per rombel/unit, penautan massal UID RFID via tap cepat di desktop admin, serta tampilan **Kartu Digital (*E-Card*)** di Portal Web & Mobile App.
- **Keamanan Kartu Hilang & Verifikasi Publik:** Cetak ulang kartu otomatis memblokir (`REVOKED`) QR & RFID versi lama (`BR-CARD-01`), sedangkan halaman verifikasi QR publik hanya menampilkan status keaktifan anggota tanpa membocorkan NIK, KK, atau alamat rumah (`BR-CARD-02`).
