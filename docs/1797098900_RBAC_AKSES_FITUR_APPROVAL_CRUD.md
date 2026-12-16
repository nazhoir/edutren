# Akses fitur per peran & persetujuan CRUD berjenjang di UI demo

## Informasi Task
- ID: 1797098900
- WP: — (permintaan pemilik; lanjutan task 1796977994 UI demo revisi A–Z)
- Tugas terkait: T-110 (halaman peran & izin), WP-2.1 (outbox approval), `mod_approval_categories`/`mod_approval_steps`
- Status: DONE
- Dibuat: 2026-12-12T21:10:00+07:00
- Agent/Pengembang: DeepSeek V4 (AI agent)

## Deskripsi Permasalahan
Permintaan pemilik (2026-12-12): semua peran — bawaan maupun kustom — harus dapat diatur bebas per
fitur (lihat, tambah, ubah, hapus), bukan hanya lewat izin modul. Selain itu, CRUD record perlu
mekanisme persetujuan: penyetuju dapat dikonfigurasi, boleh lebih dari satu orang dan berjenjang.
Sebelumnya matriks izin hanya baca-saja, dan approval hanya ada untuk pendaftaran peserta didik baru
(`NEW_STUDENT`).

## Solusi & Rencana
- `core/customRoles.svelte.ts` menyimpan tiga hal di `localStorage`: peran kustom, **override akses**
  (`RoleAccess`: `grants` + `features` per `modul/tampilan`), dan **kebijakan persetujuan**
  (`ApprovalPolicy`: fitur, aksi, daftar peran penyetuju berurutan). Contoh awal: kebijakan dasar
  `*` untuk create/edit/delete dengan penyetuju `PRINCIPAL`, dan `students/siswa` dua langkah
  (`PRINCIPAL` → `FOUNDATION_ADMIN`).
- `core/permissions.ts`: `roleByCode`/`allRoles` memakai override `grants`; `featureKey(view)`
  menjadi kunci stabil `modul/tampilan`; `featureActions` mengembalikan override pengelola atau
  turunan izin (`read`/`write`/`readonly`/`create`). `demo.canFeature(view, action)` menjadi gerbang
  tunggal.
- `modules/types.ts` + `modules/registry.ts`: `ViewConfig.module` diisi kode modul sehingga setiap
  layar punya kunci fitur.
- Gate dipakai di `EntityList`, `EntityForm`, `EntityDetail`, `ModuleHome`, `shell/nav.ts`, dan
  `data/api.ts` (`createRow`/`updateRow`/`deleteRow`/`archiveRow`/`importRows`).
- Persetujuan CRUD: `api.ts` `queueChange` menahan create/edit/delete sebagai
  `mod_approval_requests` (`feature_key`, `action`, `payload`, `title`, `current_step`) bila
  kebijakan fitur mewajibkannya dan pengguna tidak memegang `APPROVE`. Notifikasi dikirim ke
  penyetuju langkah pertama. `workflows.ts` memakai `approvalStepRoles` (kebijakan fitur atau langkah
  kategori), menaikkan langkah satu per satu, memberi notifikasi ke penyetuju berikutnya, dan baru
  menerapkan perubahan (`applyCrudEffect`) setelah langkah terakhir disetujui. Penolakan
  mengembalikan notifikasi ke pemohon tanpa menyentuh data.
- Hanya penyetuju giliran sekarang yang boleh memutuskan: `canDecide` membandingkan peran aktif
  dengan `approvalStepRoles[step-1]`; tombol Setujui/Tolak/Minta revisi disembunyikan untuk peran
  lain, panel menampilkan "Menunggu keputusan langkah N: PERAN", dan "Setujui terpilih" hanya
  memasukkan baris yang menjadi giliran pengguna. Panel detail memakai salinan baris agar langsung
  ikut berubah setelah langkah naik.
- `pages/admin/Roles.svelte`: dua tab baru — **Akses fitur** (pilih peran, cari fitur, centang
  lihat/tambah/ubah/hapus, kembalikan ke bawaan) dan **Persetujuan CRUD** (daftar kebijakan,
  tambah/ubah/hapus, pilih aksi, susun penyetuju berurutan). `views/approvals/Inbox.svelte`
  menampilkan langkah kebijakan dan ringkasan perubahan CRUD.

## Wujud di /demo
| Bagian | Perilaku |
|---|---|
| Peran & izin → Akses fitur | Semua peran (bawaan + kustom) dipilih; setiap fitur punya 4 centang; tersimpan per peramban |
| Peran & izin → Persetujuan CRUD | Kebijakan per fitur atau `*`; aksi create/edit/delete; penyetuju berurutan (tambah/hapus langkah) |
| Tambah/ubah/hapus oleh peran tanpa `APPROVE` | Toast "Menunggu persetujuan" + pesan jumlah langkah; data belum berubah |
| Kotak persetujuan | Hanya penyetuju langkah berjalan melihat Setujui/Tolak/Minta revisi; peran lain melihat "Menunggu keputusan langkah N: PERAN" |
| Setujui langkah 1 | Baris naik ke langkah 2 dan panel langsung berubah; penyetuju langkah 2 menerima notifikasi |
| Setujui langkah terakhir | Status `APPROVED`; perubahan baru diterapkan ke tabel asal (mis. alamat peserta didik) |
| Tolak | Data tidak berubah; pemohon menerima notifikasi alasan |
| Impor CSV | Baris yang masuk antrean dihitung terpisah (`queued`) pada laporan |

## Kebutuhan Backend (target, belum ada)
1. Tabel `core_custom_roles` + `core_custom_role_permissions` (sudah dicatat di task 1797064394).
2. Tabel/kolom override akses fitur: `core_role_feature_grants` (`role_code`, `module_code`,
   `feature_key`, `can_view`, `can_create`, `can_edit`, `can_delete`) — atau `permissions jsonb`
   pada peran kustom; endpoint `GET/PUT /api/v1/roles/{code}/features` (izin `MANAGE`).
3. Kolom `mod_approval_categories.module_code`, `feature_key`, `action` (atau tabel kebijakan
   `mod_approval_policies`) agar kebijakan CRUD tidak menumpang kategori lama; endpoint
   `GET/POST/PATCH/DELETE /api/v1/approval-policies` (izin `MANAGE`).
4. Kolom `mod_approval_requests.feature_key`, `action`, `payload jsonb`, `title`; validasi bahwa
   pemohon berhak atas aksi fitur dan tidak memegang `APPROVE`.
5. Handler outbox generik: terapkan `payload` ke tabel target hanya setelah seluruh langkah
   `APPROVED`; idempoten dan dalam transaksi tenant; notifikasi ke penyetuju langkah berikutnya.
6. Guard server wajib mengulang pemeriksaan `featureActions` (bukan hanya izin modul) agar UI dan API
   tidak berbeda.

## Verifikasi
| Perintah | Hasil |
|---|---|
| `bun run check-types` (dari `frontend/`) | 5/5 paket, svelte-check 0 galat 0 peringatan |
| `bun run build` (dari `frontend/`) | 2/2 tugas, exit 0 |
| Uji SSR (`node build`, port 3097) | `/demo/admin/peran`, `/demo/admin/modules/students/siswa`, `/demo/admin/modules/approvals/kotak-masuk`, `/demo/admin/modules/students/siswa/baru`, `/demo/admin/modules/invoicing/tagihan` → 200; HTML peran memuat tab "Akses fitur" & "Persetujuan CRUD" |
| Uji klien: STAFF ubah alamat Ahmad Setiawan | Toast menunggu persetujuan; alamat belum berubah; permintaan muncul di kotak masuk langkah 1 |
| Uji klien: PRINCIPAL menyetujui langkah 1 | Baris naik ke langkah 2; tombol keputusan hilang dan panel menampilkan "Menunggu keputusan langkah 2: FOUNDATION_ADMIN" |
| Uji klien: FOUNDATION_ADMIN menyetujui langkah 2 | Status selesai; alamat baru "Jl. Uji Berjenjang 9" terlihat di detail peserta didik |
| Uji klien: PRINCIPAL membuka permintaan langkah 2 (klaim biaya) | Tidak ada tombol keputusan; pesan menunggu `INSTITUTION_ADMIN`; setelah peran diganti `INSTITUTION_ADMIN`, tombol muncul |
| Deploy demo (Tailscale) | Image `:demo` `9ad84841947a` (rollback `:demo-prev` `70ae19c41901`); container `edutren-selfhosted-web-1` healthy; `/demo`, `/demo/admin/peran`, `/demo/admin/modules/approvals/kotak-masuk` → 200; HTML peran di Tailscale memuat tab baru |

## Catatan
- Data akses & kebijakan hanya di peramban demo; "Reset data" mengembalikan contoh awal.
- Kebijakan `*` sengaja aktif agar alur persetujuan langsung terlihat saat berganti ke peran staf.
- `cargo test`/gate backend tidak dijalankan: tidak ada perubahan backend.
- Diketahui (belum diubah): tanggal acuan demo tetap `2026-12-11` sementara baris baru memakai waktu
  nyata, jadi permintaan yang baru dibuat tampil "dalam 2 hari"; pemohon tercatat atas akun admin
  (Siti Rahmawati) walau peran aktif berganti. Keduanya perilaku demo yang sudah ada sebelumnya.
