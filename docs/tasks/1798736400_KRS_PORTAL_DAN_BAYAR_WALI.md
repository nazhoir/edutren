# KRS di Portal Mahasiswa dan Bayar dari Dompet di Portal Wali

## Informasi Task
- ID: 1798736400
- Tugas: permintaan pemilik (2026-12-31), "kerjakan yang belum"
- Status: DONE (dengan catatan di bawah)
- Dibuat: 2027-01-01T00:00:00+07:00
- Agent/Pengembang: Claude (AI agent)

## Penyebab
1. Mahasiswa hanya bisa melihat KRS di portal; kelasnya dipilihkan bagian akademik.
2. Wali harus datang ke loket untuk membayar tagihan dari dompet anaknya.
3. Batas nominal di koperasi, angsuran, dan ziswaf belum pernah dicoba di browser. Saat dicoba, terlihat kesalahan lain:
   - Beberapa kode dibaca dengan arti dari modul lain. Pembayaran lewat transfer tertulis "Mutasi", juga di kuitansi; setoran simpanan koperasi tertulis "Mutasi masuk"; aset yang dihapuskan tertulis "Didisposisi".
   - Judul dialog aksi menampilkan potongan ID bila barisnya tidak punya nama sendiri (pinjaman, angsuran, kunjungan tamu, dan 19 tabel lain).
   - Tanggal simpanan, pencairan, penerimaan, dan penyaluran harus diketik; ruang kuliah contoh tertulis "Ruang Ruang 101" dan jadwalnya dua kali.

## Perubahan
- Server `mod-higher-ed/src/own_krs.rs`: `GET /portal/higher_ed/krs/periods`, `POST /portal/higher_ed/krs`, `GET` dan `PUT /portal/higher_ed/krs/{id}/classes`, `POST /portal/higher_ed/krs/{id}/status`. Aturan kelas dipakai bersama rute staf di `krs.rs`.
- Server `mod-invoicing/src/portal_pay.rs`: `GET /portal/invoicing/{id}/wallet` dan `POST /portal/invoicing/{id}/pay`. Port dompet menerima dasar persetujuan `BillConsent::Guardian`.
- Server `edutren-core`: `periods.rs` (semester yang berlaku di ruang kerja) dan `people::student_enrollment`.
- Web: layar "KRS saya" (`MyStudyPlans.svelte`) dan dialog "Bayar dari dompet" (`PayFromWallet.svelte`) di tagihan wali.
- Web: arti kode per kolom (`COLUMN_VALUE_LABELS`), judul baris untuk 22 tabel, tanggal terisi hari ini, simpanan memakai "Setor" dan "Tarik", jadwal angsuran urut jatuh tempo.
- Data contoh: jadwal kelas kuliah tidak lagi ditulis dua kali.
- "Isi data contoh" kini melaporkan galat bila tidak satu modul pun terpasang; sebelumnya melapor berhasil dengan data kosong.
- Keputusan: K-116. Tidak ada migrasi baru.

## Belum dikerjakan
- Satu kelas kuliah hanya punya satu pertemuan per pekan.
- `approvals.entity_id` dan `ins_plans.invoice_ref` menunjuk banyak jenis data, sehingga tidak dijaga kunci asing.

## Gerbang
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`: lulus.
- `cargo test` tanpa suite tenant: 599 lulus.
- Suite tenant: 310 lulus dengan superuser dan 310 lulus dengan peran produksi (`edutren_app`/`edutren_migrator`), di database yang baru dibuat. Dua putaran awal gagal di `people_kernel` (sisa siswa dari suite lain yang berjalan bersamaan) dan sekali di data contoh `BIMBEL` (modul gagal terpasang saat suite lain berjalan; penyebab pastinya tidak sempat terekam). Keduanya lulus di putaran terakhir.
- Web: `bun test` 570 lulus, `check-types` 0 galat, build lulus.
- `make check`: lulus.
- Browser: mahasiswa membuat KRS, memilih dan melepas kelas, mengajukan, menarik kembali; wali membayar sebagian dari dompet anak lalu membuka kuitansinya, nominal di atas saldo dan di atas tagihan ditolak; keduanya juga di lebar 390 px. Koperasi (tarik simpanan, bayar pinjaman), angsuran, dan ziswaf (penyaluran): nominal di atas batas ditolak, nominal yang benar tersimpan.
