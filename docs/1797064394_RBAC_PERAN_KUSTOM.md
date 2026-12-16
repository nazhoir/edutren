# Peran kustom (RBAC) di UI demo

## Informasi Task
- ID: 1797064394
- WP: — (permintaan pemilik; lanjutan task 1796977994 UI demo revisi A–Z)
- Tugas terkait: T-110 (halaman peran & izin), ROLE_SPECS/ROLE_GRANTS backend
- Status: DONE
- Dibuat: 2026-12-12T14:33:30+07:00
- Agent/Pengembang: DeepSeek V4 (AI agent)

## Deskripsi Permasalahan
Tinjauan pemilik (2026-12-12): "menu RBAC untuk kustom role ternyata belum ada". Halaman
`/demo/admin/peran` hanya menampilkan 21 peran bawaan (16 admin + peran modul/portal) dengan
matriks izin **baca-saja**; tidak ada cara membuat peran sendiri atau menyusun izinnya. Padahal
yayasan/lembaga nyata butuh peran lokal seperti Wakil Kepala Kurikulum atau Bendahara Pondok yang
tidak sama dengan peran bawaan.

## Solusi & Rencana
- Sumber data peran kustom: `frontend/apps/web/src/lib/demo/core/customRoles.svelte.ts` (Svelte
  runes, disimpan di `localStorage` `postren-demo-custom-roles`, dua contoh awal: WAKA_KURIKULUM
  di SMA dan BENDAHARA_PONDOK di Pondok).
- `core/permissions.ts`: peran kustom diperlakukan seperti peran inti (`roleByCode`), muncul di
  `allRoles()`, dan `availableRoles(active, unit)` menyaring peran kustom yang bukan milik lembaga
  aktif. Artinya menu, tombol, matriks, dan panel Demo otomatis mengikuti `grants` peran kustom.
- Halaman `/demo/admin/peran`: tab ketiga **Peran kustom** (hanya pemegang `MANAGE`) — daftar kartu,
  dialog buat/ubah (nama, kode otomatis dari nama, deskripsi, lembaga, centang izin per kelompok),
  hapus berkonfirmasi (ditolak bila masih dipegang akun), dan tombol "Lihat sebagai".
- Titik pakai peran kustom: matriks izin, pilihan peran di *Pengguna & penugasan* (`Users.svelte`),
  ubah peran & penugasan lembaga (`UserDetail.svelte`), dan pemilih peran admin di panel Demo
  (`DemoToolbar.svelte`) — keempatnya meneruskan lembaga aktif agar peran lintas lembaga tidak
  salah tawar.

## Wujud di /demo
| Bagian | Perilaku |
|---|---|
| Tab Peran kustom | Kartu peran kustom: kode, lembaga, jumlah akun, chip izin (target ditandai kuning), badge target |
| Dialog Buat/Ubah | Nama → kode otomatis (`WAKA_KESISWAAN`), validasi kode unik + format, wajib ≥1 izin, pilihan lembaga/semua lembaga |
| Hapus | Dialog konfirmasi; tombol nonaktif beralasan bila peran masih dipegang akun; bila peran itu sedang aktif, tampilan kembali ke Admin Lembaga |
| Lihat sebagai | Mengganti peran admin aktif lalu toast; menu kiri hanya berisi modul yang izinnya dicentang |
| Matriks izin | Peran kustom ikut tampil sebagai baris (badge target) |
| Pengguna & penugasan | Peran kustom muncul di undangan, ubah peran, dan penugasan lembaga sesuai lembaganya |
| Panel Demo | Peran kustom muncul di pemilih "Peran admin" untuk lembaga terkait |

## Kebutuhan Backend (target, belum ada)
1. Tabel `core_custom_roles` (id, tenant/unit_id atau scope yayasan, code unik per tenant, label,
   description, is_active) dan `core_custom_role_permissions` (role_id, permission) — atau kolom
   `permissions text[]` dengan constraint.
2. Endpoint `GET/POST/PATCH/DELETE /api/v1/roles` (izin `MANAGE`), validasi kode unik & izin dikenal.
3. Resolusi izin: `role_grants()` membaca `core_users.role_code` → peran bawaan atau peran kustom
   tenant (cache per tenant); izin peran kustom disertakan ke token/`AuthContext`.
4. Penjagaan hapus: tolak `DELETE` bila masih ada `core_users`/`core_context_memberships` memakai kode
   itu (`ROLE_IN_USE`).
5. Dua izin baru tidak diperlukan; peran kustom memakai katalog `Permission` yang sudah ada.

## Verifikasi
| Perintah | Hasil |
|---|---|
| `bun run check-types` (dari `frontend/`) | 5/5 paket, svelte-check 0 galat 0 peringatan |
| `bun run build` (dari `frontend/`) | 2/2 tugas, `apps/web/build` dihasilkan (exit 0) |
| Uji peramban (container `:demo` di `127.0.0.1:3096`) | Tab "Peran kustom 2"; nama "Wakil Kepala Kesiswaan" → kode otomatis `WAKIL_KEPALA_KESISWAAN`; centang 2 izin akademik; simpan → kartu muncul, localStorage tersimpan, tab jadi 3; muat ulang → tetap 3; peran muncul di dropdown *Undang pengguna* (23 opsi); "Lihat sebagai" → halaman jadi "Peran saya" dengan menu terbatas izin; hapus → tab kembali 2 dan localStorage bersih |
| Deploy | Image `:demo` `fc8400d226a7` (rollback `:demo-prev` `689905770e9c`); container `postren-selfhosted-web-1` healthy; `/demo/admin/peran`, `/demo/guru`, `/demo/siswa`, `/login` → 200 lewat `https://desktop-8ipfilb.tailc45f49.ts.net`; HTML berisi tab "Peran kustom" |

## Catatan
- Data peran kustom hanya di peramban; tidak ada panggilan server (sama seperti seluruh `/demo`).
- Kode tidak dapat diubah setelah dibuat agar `core_users.role_code`/penugasan tidak menggantung.
- `cargo test`/gate backend tidak dijalankan: tidak ada perubahan backend.
