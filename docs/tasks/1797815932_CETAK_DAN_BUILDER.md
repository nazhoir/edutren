# Kop & cetak, builder surat, builder kartu identitas, dan cetak rapor

## Informasi Task
- ID: 1797815932
- Tugas: permintaan pemilik (2026-12-21): "builder surat sudah sesuai tidak hanya input teks biasa lengkap dengan preview nya., builder id card sudah bisa digunakan lengkap dengan preview nya. Sudah bisa Kustom kop surat, bisa pilih ukuran surat, bisa pilih font. Bukan hanya di surat tapi di rapor juga dan semua yang berkaitan dengan cetak administrasi." Juga: teks panduan pada halaman, UI mobile friendly, dan tidak ada data atau UI yang diakses oleh yang tidak berhak.
- Status: DONE (lihat "Belum dikerjakan" untuk sisa)
- Dibuat: 2026-12-21T08:58:52+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `feat/cetak-builder`)

## Deskripsi Permasalahan
- Layar `letters/editor`, `id_cards/designer`, dan `id_cards/print` hanya jatuh ke daftar baca saja ("Buka ..."), karena layar kustomnya belum dibuat. Isi surat hanya textarea.
- Tidak ada pengaturan kop, ukuran kertas, margin, atau huruf. PDF surat bertanda tangan menulis seluruh isi surat pada satu baris.
- Rapor (`rpt_cards`) tidak bisa dicetak; panel `academic/report-card` belum ada.
- Templat kartu tidak bisa diubah (tidak ada `PATCH`), dan tidak ada data untuk mencetak kartu.
- 252 dari 254 layar modul tidak punya teks panduan selain kalimat umum.

## Fitur/Target
- [x] Profil cetak ruang kerja (`core_settings` kunci `print_profile`): kertas A4/F4/Letter/Legal/A5, arah, margin, huruf (Times New Roman, Arial, Bookman Old Style, Cambria, Plus Jakarta Sans, Sora), ukuran huruf, jarak baris, tempat penandatanganan, kop (maks. 6 baris, logo kiri/kanan PNG/JPG/WebP ≤ 256 KB, perataan, garis bawah), dan pengaturan khusus per jenis dokumen (surat, rapor, kartu, sertifikat, kuitansi, lainnya)
- [x] `GET /api/v1/print-profile` untuk semua anggota ruang kerja; simpan lewat `PUT /api/v1/settings/print_profile` (izin `MANAGE`), divalidasi `print_profile::validate` (SVG ditolak)
- [x] Halaman **Kop & cetak** (`/print-settings`) dengan pratinjau langsung per jenis dokumen; tautan di menu admin dan di Pengaturan
- [x] Komponen cetak bersama `PrintSheet`: pratinjau berskala, `@page` sesuai kertas dan margin, hanya dokumen yang tercetak, kertas selalu terang; huruf cadangan Tinos/Arimo/Caladea dibundel agar tampilan sama walau font Microsoft tidak terpasang
- [x] **Editor surat** (`/modules/letters/editor`): pilih templat, jenis surat (pola nomor), perihal, tujuan, kode klasifikasi, tanggal, lampiran, penanda tangan; toolbar (tebal, miring, garis bawah, perataan, daftar, tabel acara, subjudul); kolom gabung `{{nama}}`, `{{tanggal}}`, `{{nomor_surat}}`, dll.; pratinjau berkop; simpan draf, ubah draf, simpan sebagai templat, cetak; tab Tulis/Pratinjau di ponsel
- [x] Isi surat disanitasi daftar-izin (`sanitizeLetterHtml`) setiap kali ditampilkan; PDF bertanda tangan kini memecah isi menjadi baris teks (`body_text_lines`)
- [x] `GET/PATCH /api/v1/letters/{id}` (draf saja; status selain `DRAFT` atau sudah bertanda tangan ditolak `LETTER_NOT_EDITABLE`); `POST /letters` menerima `template_id` (dicek satu ruang kerja), `recipient`, `classification_code`, `letter_date`, dan izin `LETTER_PROCESS` selain `HR_WRITE`
- [x] Panel cetak di detail surat keluar (`letters/preview`)
- [x] **Desainer kartu** (`/modules/id_cards/desainer`): dua sisi, geser dan ubah ukuran elemen langsung di kartu, panah untuk menggeser presisi, elemen teks/data pemegang/QR/logo/foto/bidang warna, warna latar, ukuran CR80/A7, arah tegak/mendatar, data contoh; `PATCH /api/v1/id_cards/templates/{id}`
- [x] **Cetak massal kartu** (`/modules/id_cards/cetak-massal`): pilih kartu, desain, sisi belakang dicerminkan per baris untuk cetak bolak-balik, tanda potong, jarak antarkartu; `GET /api/v1/id_cards/print-data?ids=...` (maks. 200, tanpa NIK/alamat/kontak)
- [x] Pratinjau depan-belakang di detail kartu terbit (`id_cards/preview`)
- [x] **Cetak rapor** di detail rapor (`academic/report-card`): identitas, rombel, wali kelas, nilai berbobot per mapel dan ketuntasan terhadap KKTP, kokurikuler, ekstrakurikuler, ketidakhadiran dan catatan dari `payload`, tanda tangan; tanda DRAF bila belum dipublikasikan; `GET /api/v1/academic/report-cards/{id}/print`
- [x] Data orang lintas modul dibaca lewat port `edutren_core::people` (`student_report_identity`, `employee_name`, `card_holder_labels`, `extracurricular_names`), bukan SQL langsung ke tabel modul lain (lolos `db_lint`)
- [x] Teks panduan otomatis untuk layar tanpa deskripsi: menyebut hanya tombol yang memang tersedia bagi peran itu
- [ ] Unggah foto pemegang kartu ke kotak foto (kotak foto masih tempat tempel)
- [x] Cetak dari portal siswa/wali (rapor milik sendiri), lihat [1798299576](./1798299576_CETAK_RAPOR_PORTAL_DAN_KABAR_WALI.md)
- [ ] 35 layar kustom lain (mis. buku nilai, kasir POS, laporan akuntansi) masih memakai daftar baca saja; lihat rekap di laporan PR

## Solusi & Rencana
- Pencetakan dilakukan peramban (HTML + CSS `@page`), bukan PDF server, agar kop, ukuran kertas, dan huruf mengikuti pengaturan tanpa mesin PDF baru. PDF server tetap dipakai untuk dokumen bertanda tangan.
- Tanpa migrasi: profil cetak disimpan di `core_settings` (daftar putih baru), desain kartu di `front_json`/`back_json` yang sudah ada.
- Logo disimpan sebagai data URL raster kecil; SVG ditolak karena bisa membawa skrip.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].

### Belum dikerjakan
- Butir [ ] di atas.

## Pengujian
- `cargo test --workspace`: 635 lulus, 0 gagal; `cargo clippy --workspace --all-targets -D warnings` bersih
- Web: check-types 0 galat, `bun run test` 190 lulus, build OK
- `cargo test -p edutren-tenant-tests --test print_documents` (4 uji: profil cetak lintas peran dan ruang kerja, draf surat dan pembekuan, desain kartu dan data cetak lintas ruang kerja, nilai rapor berbobot)
- Unit: `print_profile` (4), `pdf_qr::body_text_lines`, `mod-id-cards::check_design`
- Web: `lib/print/print.test.ts` (profil, sanitasi), `lib/id-cards/design.test.ts`; `bun run check-types`, `bun run test`, `bun run build`
- Analisis: endpoint guards (baseline PATCH baru), db_lint, scope_lint, lang_gate, gen_module_specs, gen_module_openapi
- Tidak ada uji tangkapan layar: unduhan peramban Playwright diblokir di lingkungan ini.
