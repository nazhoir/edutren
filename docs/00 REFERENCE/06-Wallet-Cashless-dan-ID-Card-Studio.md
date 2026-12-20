# Wallet Cashless dan ID Card Studio

Dokumen ini adalah rujukan kebutuhan pemilik untuk dua modul: `wallet` (`mod-wallet`) dan `id_cards`
(`mod-id-cards`). Setiap bagian menyatakan:
- **Kondisi kode [AKTUAL]**: tabel, rute, dan perilaku yang ada di kode dan migrasi (diverifikasi 2026-12-19).
- **Celah [TARGET]**: yang belum ada, dengan tugas F-ID yang menutupnya.

Kedua modul masuk tugas F4.07 (keuangan, untuk wallet) dan F4.04 (layanan siswa, untuk ID card).

---

## 1. Modul Wallet

### 1.1 Struktur data [AKTUAL]
- **Dompet** di `mod_wallets`: lingkup (`scope_type`, `scope_id`), orang (`person_id`, `person_type`), `card_uid`,
  `fingerprint_hash`, dan batas harian `daily_limit_minor`. Satu dompet per orang per lingkup (`ON CONFLICT`).
- **Transaksi dompet** di `mod_wallet_transactions`.
- **Tabungan** di `mod_savings`, dengan penarikan di `mod_savings_withdrawals`.
- **Mandat auto-debit** di `mod_wallet_mandates`.
- **Akun kas dan jurnal** di `mod_accounts` dan `mod_journal_lines` (modul `accounting`).

### 1.2 Rute [AKTUAL]
- `/` (daftar dan buat dompet), `/export`.
- `/{id}/topup`, `/{id}/debit`, `/{id}/internal-transfer` (pindah saldo antara dompet dan tabungan).
- `/{id}/limit` (batas harian; `DAILY_LIMIT_EXCEEDED` menolak debit yang melampaui batas kumulatif).
- `/{id}/pin` (PIN di-hash dengan Argon2 di `hash_pin`).
- `/{id}/savings`, `/{id}/savings/{savings_id}/save`, `/{id}/savings/withdrawals`.
- `/{id}/auto-debit`, `/{id}/mandates`, `/{id}/mandates/{mandate_id}/revoke`.

### 1.3 Kantong saldo
Kode tidak memakai nama `SPENDING_WALLET` atau `SAVINGS_ACCOUNT`. Model aktual: **satu dompet** (saldo belanja dengan
batas harian) dan **tabungan terpisah** (`mod_savings`). Pemisahan ini sudah ada; tabungan dapat diisi dan ditarik
terpisah dari dompet.

### 1.4 Celah
- **Tabungan terkunci dari belanja kantin harian**: belum diverifikasi bahwa `POS` tidak dapat mendebit tabungan.
  Target F4.07.
- **Pengecualian kategori merchant pada batas harian** (mis. koperasi buku atau kesehatan): belum ada. Target F4.07.
- **Tabungan ber-target** (qurban, study tour, wisuda) dengan buku mutasi digital: tabungan ada; target dan buku mutasi
  belum diverifikasi. Target F4.07.
- **Penarikan tunai memerlukan persetujuan bendahara dan konfirmasi wali**: penarikan ada; persetujuan berjenjang
  belum diverifikasi. Target F4.07 dan F4.08 (`approvals`).
- **Pelunasan tagihan (SPP, UKT, daftar ulang) dan denda perpustakaan dari dompet**: rute debit ada; keterkaitan
  otomatis ke `invoicing` dan `library` belum diverifikasi. Target F4.07.
- **Dispensasi untuk wali yang menerima beasiswa atau cicilan**: belum ada. Target F4.07.
- **Jurnal dana titipan sebagai liabilitas**: `mod-accounting`, `mod-wallet`, dan `mod-pos` memuat rujukan ke
  liabilitas/titipan. Jurnal top-up dan pelunasan belum diverifikasi ujung-ke-ujung. Target F4.07.
- **Penyelesaian (settlement) ke merchant mitra dengan potongan bagi hasil**: belum ada. Target F4.07.

---

## 2. Otorisasi Transaksi

### 2.1 Kondisi kode [AKTUAL]
- **Kartu**: `card_uid` di `mod_wallets` dan `mod_id_cards`. Kode menerima UID yang sudah dinormalisasi pemanggil.
- **Sidik jari**: kolom `fingerprint_hash` di `mod_wallets`. Nilai yang disimpan adalah SHA-256 dari ID pendaftaran
  yang dikirim pembaca (`HardwareBridge::fingerprint_reference_hash`, K-68). Template dan gambar sidik jari tidak
  pernah diterima atau disimpan.
- **PIN** di-hash dengan Argon2.
- **Idempotensi** dan kunci baris (`FOR UPDATE`) dipakai di jalur debit (lihat F4.07 dan F1.03).
- **Hardware bridge**: `services/pos-hardware-bridge` ada di repositori. Tidak ditemukan referensi WebSocket atau port
  `9450` di kode sumber.

### 2.2 Celah
- **Template sidik jari dienkripsi AES-256-GCM dengan format ISO 19794-2**: tidak dibangun, dan diputuskan tidak
  akan dibangun (K-68). Pencocokan dilakukan di perangkat; server hanya menerima ID pendaftaran (`fingerprint_id`)
  dan menyimpan hash-nya. Template atau gambar yang dikirim ditolak `FINGERPRINT_TEMPLATE_NOT_ACCEPTED`.
- **Komunikasi WebSocket lokal antara browser dan pemindai USB**: belum ada. Target F4.07 atau keputusan pemilik
  tentang perangkat keras.
- **Transaksi dengan kartu yang hilang melalui sidik jari**: alur tidak terverifikasi ujung-ke-ujung. Target F4.07.
- **PIN 6 digit di atas ambang nominal**: PIN ada; ambang nominal belum diverifikasi. Target F4.07.
- **Aplikasi kasir mobile dengan biometrik perangkat**: mobile belum menyediakan alur kasir. Target F5.04.

---

## 3. Modul ID Card Studio

### 3.1 Kondisi kode [AKTUAL]
- **Kartu** di `mod_id_cards`, **templat** di `mod_id_card_templates`.
- **Rute**: `/templates` (templat kartu) dan `/{id}/revoke` (cabut kartu).
- **Pencabutan** kartu melepas `card_uid`. Pencetakan ulang yang memblokir QR dan RFID versi lama (`REVOKED`) dan
  verifikasi publik tanpa NIK, KK, atau alamat (`BR-CARD-01`, `BR-CARD-02`) diatur di kode. Penelusuran lebih lanjut
  dilakukan di F4.04.

### 3.2 Celah
- **Editor visual dua sisi** (CR80 85,6 × 53,98 mm, kustom, teks variabel `{{nama}}`, `{{nisn}}`, `{{rombel}}`,
  `{{masa_berlaku}}`, bingkai foto, QR, barcode, TTD dari `sign`): belum diverifikasi sebagai editor. Templat ada.
  Target F4.04.
- **Cetak massal per rombel dengan imposisi PDF (A4, A3, PVC)**: belum diverifikasi. Target F4.04.
- **Penautan UID massal lewat tap di desktop admin**: belum diverifikasi. Target F4.04.
- **Kartu digital (E-Card) di web dan mobile**: belum diverifikasi. Target F5.03 dan F5.04.
- **Satu kartu untuk banyak fungsi** (siswa, wallet, presensi, perpustakaan, asrama): kartu tunggal dengan `card_uid`
  dan `mod_id_cards` ada; integrasi ke tiap modul belum diverifikasi. Target F4.04.
- **Kartu khusus per fungsi** (kartu peserta CBT dengan nomor meja, kartu tamu berbatas waktu): templat umum ada;
  varian khusus belum diverifikasi. Target F4.04.

---

## 4. Tugas Penutup

| Celah | Tugas |
|---|---|
| Batas harian, tabungan terkunci, dispensasi, settlement, jurnal titipan | F4.07 |
| Persetujuan penarikan tunai | F4.07, F4.08 |
| Template sidik jari dan data biometrik | F1.06 (dan keputusan pemilik) |
| Hardware bridge dan alur kasir biometrik | F4.07 (dan keputusan pemilik) |
| Kasir mobile | F5.04 |
| Editor kartu, cetak massal, E-Card, integrasi fungsi | F4.04, F5.03, F5.04 |
