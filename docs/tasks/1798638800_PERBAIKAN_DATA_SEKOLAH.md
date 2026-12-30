# Perbaikan Data Pegawai, Siswa, Wali, Mutasi, dan Penilaian

## Informasi Task
- ID: 1798638800
- Tugas: permintaan pemilik (2026-12-30): 16 perbaikan form dan data, ditambah pemeriksaan bug serupa
- Keputusan terkait: K-101 s.d. K-105
- Status: DONE
- Dibuat: 2026-12-30T20:53:20+07:00
- Agent/Pengembang: Claude (AI agent)

## Fitur/Target
- [x] Pegawai: Jenis GTK satu-satunya isian, kategori dan pilihan peran mengikuti; penjelasan peran vs jabatan fungsional
- [x] Pegawai: "Pendidikan terakhir (ringkas)" dihapus dari form; tab riwayat pendidikan dengan tambah/ubah/hapus dan nama sekolah
- [x] Pegawai: satminkal otomatis kecuali eksternal; Yayasan bukan pilihan
- [x] Admin Yayasan melihat pegawai, siswa, wali, dan mutasi semua lembaga (hanya baca)
- [x] CRUD orang tua dan wali, juga lewat impor
- [x] Mutasi: asal otomatis, tujuan sejenjang, surat pindah dicetak sistem, unggah hanya mutasi masuk
- [x] Alumni hanya lulusan, tanpa tombol ubah status
- [x] TP, penilaian, dan nilai ditulis guru pengampu; admin hanya melihat; lembar isi nilai per kelas
- [x] Bobot dan KKTP per jenis penilaian diatur admin sekali
- [x] Catatan per semester terikat `period_id`; daftar punya pilihan semester

## Bug Serupa yang Ditemukan
- Pilihan yang dideklarasikan untuk kolom tanpa CHECK hilang saat skema web digabung, sehingga form meminta kode mentah (mis. `SUMATIF_LM`). Kena pada jenis penilaian, ketercapaian nilai, agama, jenis kepegawaian, predikat yudisium, jenis setoran, jenis izin, serta jenis dan bidang sesi konseling. Diperbaiki di sumbernya (`schema.ts`), dijaga `schema.test.ts`.
- Catatan bertanggal di libur antarsemester tersimpan tetapi tidak tampil di semester mana pun. Diperbaiki di `semester.ts`, dijaga `semester.test.ts`.
- "TP yang diukur" diketik bebas; kini dipilih dari TP mapel dan tingkat kelasnya.

## Migrasi
- `20261230000155_employee_education_source.sql`
- `20261230000156_guardians_transfers_assessment_rules.sql`

## Gerbang dan Hasil
Lingkungan: PostgreSQL 16 lokal sementara (produksi 17). Peran superuser dan peran produksi (`edutren_app`/`edutren_migrator`).

| Pemeriksaan | Hasil |
|---|---|
| `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` | OK |
| Suite tenant penuh, superuser | lulus, kecuali 1 uji `mfa_totp` yang terganggu suite paralel; lulus 6/6 saat diulang |
| `school_data_rules` (baru) | 8/8 di kedua mode |
| Suite tenant penuh, peran produksi | 4 uji gagal bawaan (lihat Batasan) dan 1 uji ujian di `portal_and_shop` yang terganggu suite paralel; lulus 5/5 saat diulang |
| `cargo test --workspace --exclude edutren-tenant-tests` | 585 lulus, 0 gagal |
| `bun run check-types` / `bun run test` / `bun run build` | 0 error / 492 lulus, 0 gagal / OK |
| `make check-security`, `check-modules`, `check-plan` | OK |
| Browser (Chromium, data contoh): 35 layar sebagai admin Yayasan, admin lembaga, dan guru | tanpa galat API atau skrip |
| Browser: mutasi + cetak surat, tambah TP, tambah penilaian, isi nilai, form pegawai s.d. langkah 4 | berfungsi |

Gangguan paralel: `personal_data` mengubah ambang login di `core_security_settings` yang dipakai bersama, dan `finish_overdue` melewati baris yang sedang dikunci suite lain.

Belum diuji di browser: menyimpan pegawai sampai langkah 5 (butuh unggah ijazah), formulir wali sampai tersimpan, dan mutasi masuk dengan unggahan. Jalur API tambah wali dan riwayat pendidikan diuji `school_data_rules`.

## Batasan
- Ekspor CSV dan ringkasan di ruang Yayasan belum memuat data lembaga.
- Jalur generik `/rows` tidak memeriksa scope FK pada UPDATE (sudah ada sebelumnya; dicatat, tidak diubah).
- TP sengaja tidak terikat semester (K-105 butir 2).
- Empat uji gagal hanya dengan peran produksi, sama persis pada commit `7fde728` sebelum perubahan ini: `classes_and_own_records`, `crud_export`, `portal_and_shop`, `password_reset`. Perlu tugas sendiri.
