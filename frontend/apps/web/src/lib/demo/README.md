# UI demo Edutren (`/demo`)

UI lengkap semua modul dan persona, berjalan di peramban dengan **data contoh di memori** — tidak ada
panggilan ke server. Nama tabel, kolom, dan nilai status sama dengan database Edutren sehingga layar
ini dapat dihubungkan ke API tanpa mengubah tampilan. Spesifikasi yang diwujudkan: `docs/modules/`.

## Yayasan, lembaga, dan persona

Data contoh: **Yayasan Pendidikan Al-Hikmah** dengan lima lembaga, masing-masing berisi data sendiri
(`scope_id`; tabel anak mengikuti FK induknya, lihat `data/scope.ts`).

| Lembaga | Jenis | Istilah | Alias URL |
|---|---|---|---|
| SMA Al-Hikmah | sekolah formal | siswa, guru, rombel, NIS | `sma` |
| SMP Al-Hikmah | sekolah formal | siswa, guru, rombel, NIS | `smp` |
| Pondok Pesantren Al-Hikmah | pesantren | santri, ustadz, kelas diniyah, nomor induk santri | `pondok` |
| STAI Al-Hikmah (afiliasi) | perguruan tinggi | mahasiswa, dosen, kelas kuliah, NIM | `stai` |
| LKP Al-Hikmah Komputer | kursus | peserta, instruktur, angkatan, nomor peserta | `lkp` |

- **Switch lembaga** di topbar admin dan ruang guru (hanya lembaga tempat akun ditugaskan, dari
  `core_context_memberships`); Admin Yayasan juga punya tampilan **seluruh yayasan** (`yayasan`).
  Menu modul/layar, label, kolom, dan beranda menyesuaikan jenis lembaga aktif; layar yang tidak
  berlaku menampilkan penjelasan + tombol pindah lembaga.
- **Batas tulis**: tampilan seluruh yayasan hanya untuk melihat dan menyetujui. Tambah/ubah/arsip/hapus
  data lembaga harus setelah memilih satu lembaga (`writeBlockedReason` di `data/scope.ts`; tambah
  sudah dijaga `scopeForNew`). Aksi alur kerja lintas lembaga (persetujuan, mutasi) tetap berjalan.
- **Persona**: Ahmad Fauzi (satu akun, bertugas di kelima lembaga), Rizky Ramadhan (siswa SMA X-1
  sekaligus santri mukim — satu orang, satu NIY, dua nomor induk), Fajar Wijaya (SMP VIII-A),
  Muhammad Zaki (mahasiswa PAI), Dina Marlina (peserta kursus), Hendra Wijaya (wali Rizky, Nadia,
  dan Fajar; pilihan anak di portal wali per pendaftaran: anak + lembaga).
- **Tautan langsung**: `?lembaga=sma|smp|pondok|stai|lkp|yayasan` (admin, guru, siswa, wali) dan
  `?persona=rizky|fajar|zaki|dina` (portal siswa). Layout akar menyimpan pilihan lalu membersihkan URL.

## Nomor induk

- **NIY** (nomor induk yayasan) di `core_persons.foundation_number`, format `YPAH-{TAHUN}-{SEQ:5}`;
  tetap saat pindah lembaga.
- **Nomor induk lembaga** di `core_context_memberships.member_number` (NIS, NIM, nomor santri,
  nomor peserta, nomor pegawai `{KODE}.{TAHUN}.{SEQ:3}`); pindah lembaga menerbitkan nomor baru.
- Format diatur di `/demo/admin/penomoran` (`core_number_formats`, token `{SEQ:n}`, `{TAHUN}`,
  `{TAHUN_MASUK}`, `{YY}`, `{TAHUN_HIJRIAH}`, `{BULAN_ROMAWI}`, `{KLASIFIKASI}`, `{KODE_PRODI}`,
  `{PROGRAM}`) dengan pratinjau dan penerbitan massal untuk yang masih kosong.

## Area dan rute

| Area | Rute | Catatan |
|---|---|---|
| Pilih persona | `/demo` | — |
| Panel admin | `/demo/admin`, `/ruang-kerja`, `/pengguna`, `/peran`, `/penomoran`, `/modul`, `/domain`, `/server`, `/audit`, `/notifikasi`, `/pengaturan`, `/profil` | beranda menampilkan tugas peran, antrean kerja, angka lembaga aktif, dan ringkasan per lembaga (tampilan yayasan) |
| Semua modul | `/demo/admin/modules/<kode>` → `/<layar>` → `/baru`, `/<id>`, `/<id>/ubah` | sesuai peran dan jenis lembaga |
| Ruang guru | `/demo/guru/*` | menu per penugasan: sekolah (presensi, nilai Kurikulum Merdeka, rapor, usulan kenaikan), pondok (jadwal ngaji, nilai diniyah, kitab, halaqah tahfidz), STAI (kelas kuliah, BAP, nilai mutu, perwalian KRS), LKP (angkatan, jurnal sesi, penilaian unit kompetensi) |
| Portal siswa | `/demo/siswa/*` | per persona & lembaga: sekolah (ujian, nilai, presensi, e-vote, BK, PKL), pondok (tahfidz, ibadah, asrama & izin), STAI (KRS, KHS, transkrip), LKP (kompetensi & sertifikat); semua: dompet, tagihan, ajuan surat, kartu |
| Portal wali | `/demo/wali/*` | anak di sekolah: tagihan, kehadiran, nilai, dompet, izin, BK, kesiswaan; anak di pondok: tahfidz, ibadah, syahriah, uang saku, izin pulang, sambang (kuota & QR), asrama; semua: ajuan surat, pengumuman lembaga |
| Publik | `/demo/publik/*` (beranda situs, berita, ppdb, verifikasi, repository, jurnal, lowongan) | pengunjung |
| Akun | `/demo/masuk`, `/demo/aktivasi`, `/demo/setup` | `/demo/masuk` memverifikasi kata sandi contoh `rahasia123`; akun belum aktif/terkunci/PPDB ditolak dengan penjelasan |
| Galeri | `/demo/kondisi` — semua kondisi, semua status, semua komponen | — |

Area staf (`/demo/admin`, `/demo/guru`) dan portal (`/demo/siswa`, `/demo/wali`) hanya terbuka
setelah masuk; halaman publik, `masuk`, `aktivasi`, `setup`, dan `kondisi` tetap terbuka. Gate ada di
`routes/demo/+layout.svelte` (mengalihkan ke `/demo/masuk?next=…`), sesi disimpan di
`localStorage` oleh `lib/demo/state/auth.svelte.ts`, dan tombol **Keluar** ada di panel Demo.

## Peran admin

Peran dapat diganti di panel **Demo**. Setiap peran punya deskripsi, **tugas**, **batasan**, dan
daftar modul (`core/permissions.ts`); modul di luar daftar ditolak dengan penjelasan
(`pages/UnitGate.svelte`). Peran: Admin Yayasan, Admin Lembaga, Kepala/Pimpinan, Keuangan,
Bendahara, Kasir Toko, Pengelola Toko, SDM, Guru BK, Humas, Staf Tata Usaha, Operator Data,
Pustakawan, Sarpras, Musyrif, Petugas UKS/Poskestren. Kasir Toko hanya memegang `STORE_SELL`
(tidak membuka tagihan/jurnal/data siswa); setoran shift diverifikasi Bendahara.

**Peran kustom (RBAC)**: tab *Peran kustom* di `/demo/admin/peran` membuat peran sendiri —
nama, kode, deskripsi, lembaga (satu lembaga atau seluruh yayasan), dan centang izin per kelompok
(`core/customRoles.svelte.ts`, disimpan di localStorage). Peran kustom langsung muncul di matriks
izin, pilihan peran *Pengguna & penugasan*, penugasan lembaga, dan panel Demo. Peran yang masih
dipegang akun tidak dapat dihapus. Backend belum punya tabel/endpoint peran kustom.

**Akses fitur**: tab *Akses fitur* mengatur setiap peran (bawaan maupun kustom) per layar —
lihat, tambah, ubah, hapus. Bawaannya diturunkan dari izin baca/tulis; centang pengelola
menggantikannya. Kunci fitur berbentuk `modul/tampilan` (`core/permissions.ts`).

**Persetujuan CRUD**: tab *Persetujuan CRUD* menentukan fitur yang tambah/ubah/hapusnya wajib
disetujui, aksinya, dan penyetuju berurutan (boleh lebih dari satu). Peran tanpa izin `APPROVE`
yang melakukan aksi tersebut mendapat pesan "Menunggu persetujuan"; data baru berubah setelah
langkah terakhir disetujui, dan penolakan mengirim notifikasi ke pemohon. Setiap langkah hanya dapat
diputuskan peran yang ditunjuk pada langkah itu — peran lain melihat pesan "Menunggu keputusan
langkah N". Kebijakan contoh: semua fitur satu langkah `PRINCIPAL`, khusus `students/siswa` dua
langkah (`PRINCIPAL` → `FOUNDATION_ADMIN`). Backend belum punya tabel kebijakan/override akses
fitur.

## Kondisi

Setiap halaman menerima `?kondisi=memuat|kosong|galat|terlarang|offline|nonaktif|lambat`
(juga lewat tombol **Demo** di pojok kanan bawah). Kondisi lain muncul alami: validasi form,
tombol nonaktif beralasan, transisi status tidak sah, hasil massal sebagian gagal, impor dry-run
bergalat, modul dinonaktifkan di katalog, peran tanpa izin, layar yang tidak berlaku di lembaga aktif,
sesi habis (`/demo/masuk?sesi=habis`), token kedaluwarsa (`/demo/aktivasi?token=kedaluwarsa`),
aturan ruang kerja (`/demo/setup?ada=yayasan`).

## Struktur

```
core/        tipe, label & nada status, format (Rupiah dari *_minor, tanggal WIB), izin & peran (+ akses fitur), PRNG
data/        schema.generated.ts (dibangkitkan), schema.extra.ts + schema.targets.ts (tabel/kolom TARGET),
             units.ts (yayasan & lembaga), scope.ts (lembaga pemilik baris, dompet per orang),
             seed.ts + seed/ (generator per lembaga: SMP, Pondok, STAI, LKP, data tingkat yayasan),
             domain.ts (penomoran, NIY, pindah lembaga, kenaikan, mutasi pegawai, stok toko),
             db.svelte.ts (penyimpanan + persona dinamis), api.ts (titik ganti ke API),
             workflows.ts (alur status + aksi + izin + efek lintas modul), titles.ts (judul baris)
modules/     konfigurasi tampilan 34 modul (menu, kolom, filter, form, anak, layar khusus, jenis lembaga)
state/       demo.svelte.ts (peran, lembaga aktif per area, persona, modul aktif, toast), query.svelte.ts
ui/          komponen dasar (tabel, form, dialog, state kosong/galat/memuat, grafik, kartu, QR, kanban)
pages/       halaman generik (daftar/detail/form/beranda modul) + halaman admin, guru, siswa, wali, publik
views/       layar khusus modul (kasir & stok toko, buku nilai, kenaikan, pindah lembaga, editor surat, BK, …)
widgets/     potongan lintas area (jadwal, buku nilai Merdeka, transkrip, matriks kompetensi, rapor, dompet, bayar)
shell/       kerangka staf (sidebar + switch lembaga) dan portal (navigasi bawah), panel demo, pencarian Ctrl+K
```

## Skema dan kolom target

`python tools/analysis/gen_demo_schema.py` membangkitkan `data/schema.generated.ts` dari
`tools/analysis/out/module_facts.json` (hasil baca migrasi). Jalankan ulang setelah migrasi berubah.
Kolom/tabel yang dibutuhkan UI tetapi belum ada di database didefinisikan di `data/schema.extra.ts`
dan `data/schema.targets.ts` dengan `target: true`; aktifkan **Tandai kolom target** di panel demo
untuk melihatnya di form/detail. Daftar lengkap tabel, izin, dan peran target ada di task file
`docs/1796977994_UI_DEMO_REVISI_A_Z.md`.

## Menghubungkan ke API nyata

1. Ganti isi fungsi di `data/api.ts` (`listRows`, `getRow`, `createRow`, `updateRow`, `deleteRow`,
   `archiveRow`, `runAction`, `bulkAction`, `importRows`) dengan panggilan `EdutrenClient` ke
   `/api/v1/...`; bentuk masukan/keluaran sudah mengikuti endpoint target di `docs/modules/<kode>.md`.
2. `createQuery` menerima fetcher yang mengembalikan nilai atau `Promise`, jadi halaman tidak perlu diubah.
3. Validasi di `api.validate` sengaja sama dengan aturan server (pesan + kode galat); pertahankan
   sebagai validasi klien, server tetap sumber kebenaran. Lembaga aktif dan scope di server diambil
   dari token/penugasan, bukan dari parameter `?lembaga=` (itu hanya untuk demo).
4. Hapus `?kondisi=`, `?lembaga=`/`?persona=`, dan panel demo dari build produksi bila tidak diperlukan.

## Verifikasi

- `bun run check-types` (frontend) — 0 galat.
- Uji SSR: jalankan `node build` lalu jelajahi semua tautan `/demo` per konteks lembaga/persona
  (`?lembaga=`/`?persona=` diteruskan ke tautan di area yang sama; maks. 2 contoh per pola rute);
  setiap halaman harus 200 tanpa state galat kecuali sengaja (galeri, `?kondisi=`).
- Uji ponsel: lebar 390 px, halaman tidak boleh bergeser horizontal (tabel lebar memakai gulir di
  wadahnya sendiri).
- Tab detail dapat ditautkan langsung (`?tab=panel`, `?tab=riwayat`, `?tab=child:<tabel>:<fk>`) sehingga
  panel dan tab anak ikut teruji SSR.
