# Kebijakan Perlindungan Data Pribadi

Dokumen ini menjelaskan cara Edutren memperlakukan data pribadi sesuai UU No. 27 Tahun 2022 tentang Pelindungan
Data Pribadi (UU PDP). Isinya diturunkan dari kode (tugas F1.06). Bila bertentangan, kode yang benar dan dokumen ini
yang diperbaiki.

Pengelola instalasi (Yayasan atau lembaga mandiri) adalah pengendali data. Edutren adalah perangkat lunak yang
dipasang sendiri; tidak ada data yang dikirim ke pengembang selain status lisensi (lihat `deployment-guide.md`).
Data yang dikirim ke penyedia pilihan sekolah disebut di §1.

## 1. Data yang dilindungi

| Kategori | Contoh kolom | Tempat |
|---|---|---|
| Identitas | NIK, nomor KK, NISN, tempat dan tanggal lahir, nama orang tua | `core_persons`, `m_students.mod_students`, `m_employees.mod_employees`, `m_recruitment.mod_applicants` |
| Kontak | telepon, email, alamat | tabel yang sama |
| Dokumen | KTP, KK, akta kelahiran, ijazah, SK, nota pengeluaran, lampiran pelamar | berkas privat (§4) |
| Spesifik | catatan BK/konseling, kesehatan | `m_counseling.*` (akses per kasus, `bk_case_access`) |

Bila sekolah menghubungkan payment gateway (K-127), setiap pembayaran online mengirim nominal, judul dan nomor tagihan,
serta nama akun pembayar ke penyedia yang dipilih sekolah (Midtrans, Xendit, atau DOKU). DOKU juga menerima email dan id
akunnya. NIK, kelas, dan alamat tidak dikirim. Kunci penyedia disegel dan tidak ikut arsip modul.

## 2. Masker dan akses penuh

Aturan bersama (`edutren-shared/src/pii.rs`):

- **Daftar dan ekspor** menampilkan bentuk masker: NIK dan telepon `****1234`, email `b***@domain`, alamat dan teks
  sensitif `••••`. Ekspor CSV siswa tidak memuat NIK; ekspor pegawai memuat `nik_masked`.
- **Nilai penuh** hanya untuk pemegang izin tulis modul pemilik data:

  | Data | Baca (masker) | Penuh |
  |---|---|---|
  | Peserta didik | `ACADEMIC_READ` | `ACADEMIC_WRITE` |
  | Nilai, hasil belajar, dan jawaban ujian (tanpa masker) | `TEACHING_READ` | `TEACHING_READ`; mengisi `TEACHING_WRITE` |
  | Pegawai | `HR_READ` | `HR_WRITE` |
  | Pelamar | `HR_READ` | `HR_WRITE` |
  | Kasus BK | petugas yang ditugaskan ke kasus | idem |

- **Tampilan penuh satu rekaman** (detail siswa/pegawai oleh pemegang izin tulis) dicatat di `core_audit_logs`
  dengan aksi `PII_VIEWED` beserta daftar kolom yang dibuka. Log audit dibaca ADMIN lewat `GET /api/v1/audit-logs`.
- **Masuk sebagai pengguna lain** (K-122): admin dapat membuka akun pegawai, siswa, atau wali di ruang kerjanya, paling
  lama 60 menit dan dengan alasan. Pemilik akun diberi tahu, setiap perubahan dicatat dengan kedua nama, catatan
  konseling tidak bisa dibuka, dan transaksi dompet serta pengaturan keamanan akun hanya bisa dilakukan pemiliknya.

## 3. Log aplikasi

- Span HTTP hanya memuat metode dan path. Query string tidak pernah ditulis karena bisa membawa data pribadi
  (mis. `/persons/lookup?nik=`).
- Makro log (`tracing::*!`, `println!`) dilarang memuat field NIK, telepon, email, alamat, sandi, atau token kecuali
  dibungkus `pii::mask_*`. Gerbang: `python3 tools/check/pii_log_lint.py` (dijalankan di CI). Pengecualian
  beralasan ditandai `// pii-log: allow — <alasan>`.
- Galat konfigurasi hanya menyebut nama variabel, tidak pernah nilainya.

## 4. Berkas privat

- Disimpan di `EDUTREN_PRIVATE_STORAGE_DIR` (bawaan `/var/lib/edutren/private`), terpisah dari aset publik
  website/blog dan dari basis data. Direktori dibuat dengan mode `0700`; nama berkas di disk adalah
  `<scope_id>/<uuid>` tanpa nama asli. Metadata (tujuan, nama, jenis, ukuran, SHA-256) ada di `core_private_files`
  (ber-RLS per ruang kerja).
- Jenis yang diterima: PDF, JPEG, PNG, WebP; maksimal 5 MiB.
- Tujuan berkas menentukan izin:

  | Tujuan | Unggah | Tautan unduh |
  |---|---|---|
  | `PERSON_DOCUMENT` (KTP, KK, akta, ijazah) | `MANAGE`, `HR_WRITE`, `ACADEMIC_WRITE` | `MANAGE`, `HR_READ`, `ACADEMIC_READ`, `APPROVE` |
  | `EMPLOYEE_DOCUMENT` (SK, dokumen kepegawaian) | `MANAGE`, `HR_WRITE` | `MANAGE`, `HR_WRITE` |
  | `APPLICANT_ATTACHMENT` | `MANAGE`, `HR_WRITE` | `MANAGE`, `HR_WRITE` |
  | `EXPENSE_RECEIPT` | `MANAGE`, `FINANCE_WRITE`, `SELF_SERVICE` (pegawai pengaju klaim) | `MANAGE`, `FINANCE_READ`, `APPROVE` |

- Unduhan hanya lewat tautan bertanda tangan HMAC-SHA256 (`POST /api/v1/files/{id}/link`) yang berlaku **paling
  lama 10 menit** (NFR-SEC-04). Tautan kedaluwarsa, dirusak, atau berumur lebih dari 10 menit ditolak
  (`FILE_LINK_EXPIRED`, `FILE_LINK_INVALID`). Respons unduhan memakai `Cache-Control: no-store` dan
  `Content-Disposition: attachment`.
- Unggahan (`PRIVATE_FILE_UPLOADED`) dan setiap penerbitan tautan (`PRIVATE_FILE_LINK_ISSUED`) tercatat di audit.
- Dokumen identitas orang (`/persons/{id}/documents`) wajib merujuk berkas privat (`file:<uuid>`). Foto profil
  (`PUT`/`DELETE /persons/{id}/photo`) juga berkas privat; data URL lama tetap ditampilkan sampai fotonya diganti.
  Setiap ruang kerja menyimpan salinannya sendiri, dan foto atau dokumen yang diganti atau dihapus ikut hilang dari
  penyimpanan.
- Kolom kunci berkas modul (`receipt_key` klaim pengeluaran, `diploma_key`/`sd_diploma_key` pelamar) divalidasi
  `files::ensure_private_ref`: rujukan `file:<uuid>` wajib milik ruang kerja dan tujuan yang sama, isi mentah `data:`
  ditolak. Kunci teks lama (nomor/nama nota) masih diterima karena tidak memuat isi berkas.
- SK pegawai (`/employees/{id}/sk`): data URL dari formulir dipindah server ke berkas privat `EMPLOYEE_DOCUMENT`;
  `GET /employees/{id}/sk/{sk_id}/file` mengembalikan `download_url` (≤ 10 menit). SK lama yang isinya masih di
  basis data tetap dikembalikan sebagai `data_url` sampai diunggah ulang.
- Belum dipindahkan: PDF modul `Sign` (dokumen bertanda tangan, masih di basis data). Dicatat untuk audit modul F4.
- Cadangan: direktori berkas privat wajib ikut dicadangkan bersama basis data (lihat `backup-restore-runbook.md`) dan
  disimpan terenkripsi.

## 5. Retensi dan penghapusan

Diatur superadmin di halaman **Server → Kebijakan sandi, login & retensi data**
(`PUT /api/v1/system/security-settings`, teraudit `SECURITY_SETTINGS_UPDATED`). Job `core.data_retention` berjalan
setiap hari pukul 02.30:

| Data | Aturan | Bawaan |
|---|---|---|
| Log audit | dihapus setelah `audit_retention_days` (365–3650 hari) | 1825 hari (5 tahun) |
| Data orang yang dihapus (`core_persons.deleted_at`) | dianonimkan setelah `deleted_person_retention_days` (7–3650 hari): NIK diganti penanda acak, nama `(data dihapus)`, kontak/alamat/orang tua/foto dikosongkan, tanggal lahir `1900-01-01`, foto profil dan dokumen identitasnya dihapus beserta berkasnya. Baris tetap ada agar riwayat nilai dan transaksi tidak rusak | 30 hari |
| Refresh token kedaluwarsa/dicabut, token aktivasi terpakai/kedaluwarsa, hitungan gagal login | dihapus setelah 30 hari | tetap |

Log audit tetap append-only (NFR-INT-04): trigger menolak `UPDATE` dan `DELETE`, kecuali `DELETE` oleh job retensi
yang menyalakan `edutren.audit_purge` di transaksinya **dan** baris berumur lebih dari 365 hari. Batas bawah 365
hari tidak dapat diturunkan lewat setelan.

Penghapusan data modul seluruhnya (mis. lembaga keluar) memakai arsip dan purge modul (`/api/v1/apps/{code}/archive`
dan `/purge`, K-33).

## 6. Hak subjek data

| Permintaan | Cara |
|---|---|
| Akses/salinan | admin lembaga membuka detail (tercatat `PII_VIEWED`) atau memakai ekspor modul |
| Koreksi | diajukan ke admin; perubahan teraudit (`UPDATED`) |
| Penghapusan | admin menghapus/menonaktifkan rekaman; anonimisasi berjalan setelah masa tunggu §5. Data yang wajib disimpan karena kewajiban hukum (mis. transaksi keuangan) dipertahankan sesuai ketentuannya |

## 7. Pemeriksaan

```
python3 tools/check/pii_log_lint.py
infra/dev/test.sh cargo test -p edutren-tenant-tests --test personal_data
infra/dev/rust.sh cargo test -p edutren-shared pii
infra/dev/rust.sh cargo test -p edutren-core files::
```
