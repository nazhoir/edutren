# Shift kasir lengkap dan izin nilai di server

## Informasi Task
- ID: 1798042479
- Tugas: permintaan pemilik
- Keputusan terkait: K-82, K-81, K-80
- Status: DONE
- Dibuat: 2026-12-23T23:14:39+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
- Shift kasir dapat dibuka tetapi tidak dapat ditutup, tidak terhubung ke penjualan, dan satu kasir dapat membuka dua shift.
- Layar nilai hilang dari menu tata usaha, tetapi masih terbuka lewat alamatnya karena server mengizinkan.

## Fitur/Target
- [x] Satu shift terbuka per kasir; penjualan barang toko masuk ke shift itu.
- [x] Tutup shift dengan hitungan laci, sebab selisih, dan setoran; diverifikasi orang lain.
- [x] Selisih kas masuk jurnal setelah diverifikasi.
- [x] Izin `TEACHING_READ`/`TEACHING_WRITE` di server untuk nilai, soal, dan jawaban ujian.
- [x] Alamat layar yang bukan untuk peran itu menampilkan penjelasan dan tombol kembali.

## Solusi & Rencana
- Backend: `mod-pos/src/shifts.rs`, `mod-pos/src/lib.rs`, `edutren-core/src/permissions.rs`, endpoint nilai di `mod-academic`, `mod-cbt`, `mod-elearning`, `mod-higher-ed`, `mod-boarding`.
- Migrasi: `20261223000143_shop_shift_close.sql`, `20261223000144_teaching_permission.sql`.
- Web: `lib/app/screens/PosCashier.svelte`, `lib/app/screens/shop/`, `lib/app/ViewGate.svelte`, `lib/app/writeAccess.ts`, `lib/app/liveNav.ts`, `routes/store`.
- Uji: `portal_and_shop.rs`, `staff_records.rs`, `writeAccess.test.ts`, `moduleNav.test.ts`, `shopShift.test.ts`.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
- Diperbaiki saat uji klik:
  - Bendahara melihat kode mentah, bukan nama outlet, di daftar shift.
  - Kepala, bendahara, dan tata usaha ditawari menu yang pasti ditolak server.
  - Layar khusus ikut memuat daftar umum di belakangnya.

### Belum Dikerjakan
- Log remedial hanya terbaca admin karena belum punya endpoint modul; tidak ditawarkan ke guru.
- Struk kasir belum ada (G-02 di `docs/modules/pos.md`).
