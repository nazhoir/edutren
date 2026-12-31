# Bayar Tagihan dari Dompet dan Satu Editor per Berkas

## Informasi Task
- ID: 1798732800
- Tugas: permintaan pemilik (2026-12-31)
- Status: DONE (dengan catatan di bawah)
- Dibuat: 2026-12-31T23:00:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Penyebab
1. Pilihan "Dompet siswa" di "Catat pembayaran" tidak menampilkan saldo dan selalu ditolak server; dompet hanya bisa dipakai lewat auto-debit di modul lain.
2. Templat kartu identitas bisa diubah di tiga tempat (formulir "Templat kartu", Desainer kartu, dan tab kartu di Kop & cetak). Isi templat surat bisa diubah di dua tempat.
3. Ditemukan saat memeriksa ulang:
   - Batas bulanan mandat wali tidak pernah terhitung: server mencari referensi `INVOICE:` padahal yang tersimpan berawalan `MANDATE:INVOICE:`.
   - PIN dompet yang salah dibalas 401, sehingga web mengirimnya dua kali dan dompet beku setelah tiga kali salah, bukan lima.
   - Kop surat tidak bisa dilepas dari surat atau templat, karena `null` dianggap "tidak dikirim".
   - Header dan footer templat lama terbawa saat berganti ke templat yang tidak memilikinya.
   - Loket dompet, kasir toko, koperasi, angsuran, dan ziswaf baru memberi tahu saldo kurang setelah dikirim, sebagian dalam satuan sen.

## Perubahan
- Server `mod-invoicing`: `POST /invoicing/{id}/pay` menerima `WALLET`, `TRANSFER`, `wallet_minor`, dan `pin`; `GET /invoicing/{id}/wallet` memberi saldo, status, dan sisa mandat.
- Server `edutren-core/src/ports.rs`, `mod-wallet`: port dompet untuk tagihan, hitungan batas mandat, pesan saldo dalam rupiah, galat PIN 403.
- Server `mod-letters`: `letterhead_id: null` melepas kop.
- Migrasi `20261231000165_invoice_payment_by_transfer.sql`: kanal `TRANSFER`.
- Data contoh: sebagian besar dompet contoh punya mandat wali, sehingga pembayaran dari dompet bisa langsung dicoba.
- Web: dialog `PayBill`; batas nominal (`limit`) di formulir dan aksi; loket dompet dan kasir menampilkan saldo dan mengunci tombol bila kurang.
- Web: formulir templat kartu dan tab kartu di Kop & cetak dihapus, tautan lama membuka Desainer kartu; kertas, arah, dan margin kartu dipilih di layar cetak dan diingat per perangkat; Studio Surat menyimpan perubahan ke templat yang dibuka.
- Web: nama menu yang mirip dibedakan (Daftar nilai, Riwayat mutasi, Papan pelamar dan Daftar pelamar, Daftar naskah, Riwayat sinkronisasi, Data asrama).
- Keputusan: K-115.

## Belum dikerjakan
- Mahasiswa belum memilih kelas sendiri di portalnya (pekerjaan berikutnya).
- Wali belum bisa membayar tagihan dari dompet anak di portal; pembayaran dari dompet masih dicatat petugas.

## Gerbang
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`: lulus.
- `cargo test` tanpa suite tenant: 598 lulus.
- Suite tenant: 308 lulus dengan superuser dan 308 lulus dengan peran produksi (`edutren_app`/`edutren_migrator`). Uji `scheduled_items_issue_themselves` sempat gagal karena item tagihan dari suite lain menghabiskan batas 400 penerbitan per putaran; ujinya kini mengulang putaran sampai antrean lembaganya habis.
- Web: `bun test` 561 lulus, `check-types` 0 galat, build lulus.
- `make check`: lulus.
- Browser (Pondok Contoh, data contoh): bayar dengan saldo kurang (terkunci), gabungan dompet + tunai dengan mandat dan dengan PIN, PIN salah hanya terkirim sekali, tampilan 390 px; batas nominal di debit dompet, loket, dan kasir; tautan lama templat kartu; kertas kartu diingat; buat, buka, dan simpan ulang templat surat.
- Belum dicoba di browser: batas nominal di koperasi, angsuran, dan ziswaf (hanya uji otomatis).
