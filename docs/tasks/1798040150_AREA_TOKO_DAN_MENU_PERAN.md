# Area toko terpisah dan menu menurut pekerjaan

## Informasi Task
- ID: 1798040150
- Tugas: permintaan pemilik
- Keputusan terkait: K-81, K-80, K-79
- Status: DONE
- Dibuat: 2026-12-23T22:35:50+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
- Kasir dan pengelola toko memakai tampilan yang sama dengan pegawai sekolah, termasuk "Ruang pengajar".
- Pegawai yang bukan guru melihat menu mengajar, dan cuti atau slip gaji mereka hanya ada di `/teacher/...`.
- Pengelola toko ditolak (403) saat menambah produk, kategori, atau outlet, dan kasir ditolak saat membuka shift.

## Fitur/Target
- [x] Area `/store` dengan beranda dan menu sendiri untuk pekerja toko.
- [x] `/teacher` hanya untuk pengajar; layanan kepegawaian pegawai lain di `/staff`.
- [x] Menu mengajar, periode rapor, dan pengaturan lembaga hanya tampil bagi yang mengerjakannya.
- [x] Beranda, beranda modul, breadcrumb, dan halaman galat tidak menawarkan layar di luar menu.
- [x] Pengelola toko mengurus outlet, kategori, dan produk tanpa admin; kasir membuka shift.

## Solusi & Rencana
- Web: `lib/app/{routes,liveNav,sessionNav,portalRoutes,portalTables,shopDay}.ts`, `routes/store`, `routes/staff`.
- Backend: `mod-pos/src/store.rs` (outlet, kategori, produk, shift), tautan notifikasi surat di `mod-letters/src/requests.rs`.
- Uji: `routes.test.ts`, `moduleNav.test.ts`, `shopDay.test.ts`, `writeAccess.test.ts`, `backend/tests/tenant/tests/portal_and_shop.rs`.
- Tidak ada migrasi baru.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
- Diperbaiki saat uji klik:
  - Layar Stok & opname gagal tampil bila dua kelompok berlabel sama; layar ringkasan modul lain memakai komponen yang sama.
  - Kas awal shift tidak terlihat di daftar.
  - "Gerai" dan "Outlet" dipakai bergantian; kini "Outlet".
  - Kasir ditawari "Kelola produk" yang tidak dapat ia simpan.

### Belum Dikerjakan
- Tidak ada. Shift kasir dan izin nilai di server diselesaikan di [1798042479](./1798042479_SHIFT_KASIR_DAN_IZIN_NILAI.md).
