# Berkas pribadi & approval berjenjang di UI demo

## Informasi Task
- ID: 1797071216
- WP: — (permintaan pemilik; lanjutan task 1796977994 UI demo revisi A–Z)
- Tugas terkait: T-110 (halaman peran & izin), WP-2.1 (outbox approval), `core_persons`/`mod_students`
- Status: DONE
- Dibuat: 2026-12-12T17:26:56+07:00
- Agent/Pengembang: DeepSeek V4 (AI agent)

## Deskripsi Permasalahan
Permintaan pemilik (2026-12-12): UI demo belum punya (1) pengaturan foto pengguna, (2) unggah KTP,
(3) unggah Kartu Keluarga, (4) unggah Akta Kelahiran, (5) unggah Ijazah, dan (6) alur approval
berjenjang — contoh: TU menambah peserta didik, lalu Kepala Sekolah menerima notifikasi "ada siswa
baru" dan memverifikasi; bukan Kepala Sekolah yang menambah. Backend belum punya kolom/tabel untuk
berkas pribadi maupun penerima notifikasi per peran.

## Solusi & Rencana
- Berkas pribadi dimodelkan per **orang (NIK)**, bukan per akun: tabel target
  `core_person_documents` (`person_id`, `kind` ∈ PHOTO/KTP/KK/AKTA_LAHIR/IJAZAH, `file_key`,
  `file_name`, `status` PENDING/VERIFIED/REJECTED, `verified_by`, `verified_at`, `note`). Satu berkas
  aktif per jenis.
- Widget `widgets/PersonDocuments.svelte`: unggah/ganti/hapus, pratinjau, verifikasi/tolak (izin
  `APPROVE`), audit tiap aksi, penanda `target`. Foto disimpan sebagai data URL agar avatar langsung
  tampil; berkas lain hanya nama (pratinjau penuh menunggu endpoint berkas).
- `FileInput.svelte` mendukung `readAsDataUrl`; `Avatar.svelte` menerima `src` sehingga foto pengguna
  tampil di profil.
- Widget dipasang di `pages/admin/UserDetail.svelte` (profil pengguna + avatar) dan
  `views/panels/StudentSummary.svelte` (profil 360° peserta didik + status verifikasi pendaftaran).
- Approval berjenjang: `workflows.ts` menambah `APPROVAL_ENTITY` (termasuk `students`), `notifyRole`,
  `enqueueApproval`, dan efek `students` (isi `enrollment_verified_at/by`, notifikasi balik ke
  pemohon). `api.ts` `createRow` mengajukan approval saat menambah `mod_students` oleh pengguna tanpa
  izin `APPROVE`. `Inbox.svelte`/`ApprovalSteps.svelte` memakai `APPROVAL_ENTITY`; judul request
  memakai nama kategori.
- Notifikasi per peran: kolom target `core_notifications.role_code`; `shell/nav.ts` dan
  `pages/shared/Notifications.svelte` menyaring notifikasi sesuai peran admin aktif.
- Seed: akun staf TU (`STAFF`), dokumen contoh untuk Siti Rahmawati & Rizky (akta PENDING), kategori
  `NEW_STUDENT` 1 langkah (`PRINCIPAL`), contoh request + notifikasi ke Kepala Sekolah.

## Wujud di /demo
| Bagian | Perilaku |
|---|---|
| Profil pengguna (`/demo/admin/pengguna/{id}`) | Kartu "Berkas pribadi": foto (avatar), KTP, KK, akta, ijazah; unggah/ganti/hapus; verifikasi/tolak; audit |
| Profil 360° peserta didik | Status "Pendaftaran diverifikasi" / "menunggu verifikasi Kepala Sekolah" + berkas pribadi |
| Tambah peserta didik sebagai STAFF | Toast "pengajuan verifikasi dikirim ke Kepala Sekolah"; siswa tersimpan dengan status menunggu |
| Notifikasi Kepala Sekolah | "Peserta didik baru: {nama}" hanya tampil untuk peran `PRINCIPAL` |
| Kotak persetujuan | Request "Pendaftaran peserta didik baru" dengan pemohon staf; Setujui/Tolak/Minta revisi |
| Setelah disetujui | `enrollment_verified_at/by` terisi; detail siswa menampilkan "Pendaftaran diverifikasi"; pemohon menerima notifikasi |

## Kebutuhan Backend (target, belum ada)
1. Tabel `core_person_documents` (person-level, RLS per tenant pemilik orang): `id`, `person_id`
   → `core_persons`, `kind` (CHECK 5 nilai), `file_key`, `file_name`, `mime`, `size_bytes`,
   `status` (CHECK PENDING/VERIFIED/REJECTED), `verified_by`, `verified_at`, `note`, timestamps;
   indeks unik `(person_id, kind)` untuk satu berkas aktif per jenis.
2. Endpoint berkas: `POST/GET /api/v1/persons/{id}/documents`, `PATCH /api/v1/persons/{id}/documents/{docId}`
   (verifikasi/tolak), `DELETE`. Unggah multipart dengan batas ukuran/tipe (foto ≤2 MiB, dokumen ≤5 MiB),
   pemindaian virus, simpan di object storage (bukan kolom DB), URL unduh bertanda tangan.
3. Izin: unggah/ganti/hapus = `ACADEMIC_WRITE` atau `MANAGE`; verifikasi/tolak = `APPROVE`; baca =
   pemilik orang, wali, atau staf berizin.
4. Kolom `core_notifications.role_code` (atau tabel `core_notification_recipients`) agar notifikasi
   ditujukan ke peran tertentu, bukan semua admin.
5. Kolom `mod_students.enrollment_verified_at` + `enrollment_verified_by`.
6. Alur approval: `POST /api/v1/students` oleh staf tanpa `APPROVE` membuat `mod_approval_requests`
   (kategori `NEW_STUDENT`, langkah 1 `PRINCIPAL`) + notifikasi; handler keputusan `students` di
   outbox (WP-2.1) mengisi `enrollment_verified_*` dan mengirim notifikasi balik ke pemohon.
7. Foto profil: berkas `PHOTO` dipakai sebagai avatar (endpoint unduh / signed URL), bukan data URL.

## Verifikasi
| Perintah | Hasil |
|---|---|
| `bun run check-types` (dari `frontend/`) | 5/5 paket, svelte-check 0 galat 0 peringatan |
| `bun run build` (dari `frontend/`) | 2/2 tugas, exit 0 |
| Uji peramban: approval berjenjang (satu muat halaman, navigasi klien) | STAFF tambah "Uji Verifikasi Berjenjang" → toast "pengajuan verifikasi dikirim ke Kepala Sekolah"; ganti peran ke PRINCIPAL → notifikasi "Peserta didik baru: Uji Verifikasi Berjenjang"; kotak persetujuan menampilkan request (pemohon Nur Hidayah, S.A.P.) → Setujui → "efek diterapkan ke modul asal"; detail siswa "Pendaftaran diverifikasi" |
| Uji peramban: berkas pribadi | Unggah foto/KK/akta (data URL) → "Menunggu"; Verifikasi → "Terverifikasi" tanpa muat ulang; Tolak → "Ditolak" + catatan; Ganti & Hapus bekerja; 5 jenis berkas tampil |
| Deploy | Image `:demo` `964e590cfcd3` (rollback `:demo-prev` `035eadce4d30`); container `edutren-selfhosted-web-1` healthy; `/login`, `/demo`, `/demo/admin/pengguna`, `/demo/admin/modules/students/siswa`, `/demo/admin/modules/approvals/kotak-masuk` → 200 |

## Catatan
- Dua cacat ditemukan & diperbaiki saat uji: (a) `docOf` mengembalikan referensi baris yang sama
  sehingga verifikasi/tolak tidak memicu render ulang — kini mengembalikan salinan; (b) baris tanggal
  pada berkas ditolak tertulis "Diverifikasi" — kini "Ditolak".
- Data demo hanya di memori peramban; muat ulang halaman mengembalikan data seed (bukan bug).
- `cargo test`/gate backend tidak dijalankan: tidak ada perubahan backend.
