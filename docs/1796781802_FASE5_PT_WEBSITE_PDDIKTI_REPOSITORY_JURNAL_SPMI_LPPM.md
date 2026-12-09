# FASE 5 - WEBSITE/BLOG, PDDIKTI, REPOSITORY, JURNAL, SPMI, LPPM, DAN SIAKAD PT

## 1. Informasi Task

- Task ID: 1796781802
- Nama Task: Fase 5 - Web Publik & Blog, Konektor PDDIKTI/EMIS, Repository OAI-PMH, Portal Jurnal, Penjaminan Mutu SPMI/SPME, LPPM & BKD, serta Mode SIAKAD Perguruan Tinggi
- Tanggal Dibuat: 2026-12-09T02:03:21+07:00
- Terakhir Dikerjakan: 2026-12-09T02:03:21+07:00
- Status: COMPLETED
- Prioritas: HIGH

## 2. Deskripsi Permasalahan

### Kondisi Saat Ini
Seluruh modul Fase 4 (akademik, LMS, CBT, BK, kesiswaan, industri, perpustakaan, boarding) sudah berjalan, tetapi rumpun Perguruan Tinggi dan kanal publik belum punya backend. `Website`, `Blog`, `PddiktiConnector`, `Repository`, `Journal`, `QualityAssurance`, dan `LppmActivities` masih hanya nama di katalog modul; SIAKAD PT belum punya tabel fakultas/prodi/KRS/tugas akhir.

### Permasalahan
Lembaga tidak bisa menerbitkan situs publik dan berita, menyinkronkan data ke Neo Feeder/EMIS Pendis, memanen karya ilmiah lewat OAI-PMH, menjalankan jurnal dengan telaah samar ganda, mengelola mutu (SPMI/AMI/akreditasi/LKPS), mencatat hibah dan BKD, atau menjalankan siklus PT (KRS, BAP, MBKM, TA, yudisium, KKN).

### Penyebab
Fase 4 menutup rumpun sekolah/pesantren lebih dulu; Fase 5 baru mengerjakan kanal publik dan ekstensi PT sesuai `docs/02-product/roadmap.md`.

### Dampak
Tanpa Fase 5, produk belum memenuhi janji katalog 34 modul dan tidak bisa dipakai kampus, sehingga rilis produksi belum layak.

### Hasil Analisis
- `docs/01 Task.md` - Fase 5 mencakup FR-PT-01..FR-PT-07 dan FR-WEB-01/02.
- `docs/04-architecture/database-design.md` - §3.7 menetapkan tabel `pddikti_*`, `repo_*`, `jrn_*`, `qa_*`, `lppm_*`, dan `cms_*`.
- `docs/00 REFERENCE/04-Perguruan-Tinggi-SIAKAD-SPMI-Repository.md` - alur SIAKAD PT, SPMI auto-populasi LKPS, dan OAI-PMH.
- Endpoint publik harus berada di luar `module_guard` agar bisa diakses tanpa login, tetapi tetap menyaring status `LIVE`/`PUBLISHED`.

## 3. Fitur atau Target Pekerjaan

### Tujuan
Melengkapi seluruh modul Fase 5 beserta kanal publiknya, dengan bukti migrasi, RLS, uji unit, dan smoke test HTTP end-to-end.

### Fitur yang Akan Dibuat atau Diperbaiki
- Migrasi `20261209000120_fase5_website_blog.sql`: `cms_websites`, `cms_pages`, `cms_page_blocks`, `cms_blog_categories`, `cms_blog_posts`, RLS; unique domain per website.
- Migrasi `20261209000130_fase5_pddikti.sql`: `pddikti_sync_configs`, `pddikti_entity_mappings`, `pddikti_sync_jobs`, RLS.
- Migrasi `20261209000140_fase5_repository.sql`: `repo_items`, `repo_item_files`, RLS; partial unique `uq_repo_thesis` mencegah satu tugas akhir masuk dua kali.
- Migrasi `20261209000150_fase5_journal.sql`: `jrn_journals`, `jrn_issues`, `jrn_submissions`, `jrn_peer_reviews`, RLS.
- Migrasi `20261209000160_fase5_quality_assurance.sql`: `qa_spmi_standards`, `qa_ami_cycles`, `qa_ami_findings`, `qa_ptk_actions`, `qa_rtm_minutes`, `qa_spme_accreditations`, `qa_lkps_snapshots`, RLS.
- Migrasi `20261209000170_fase5_lppm.sql`: `lppm_grants`, `lppm_outputs_hki`, `lppm_bkd_summaries`, `lppm_campus_activities`, RLS.
- Migrasi `20261209000180_fase4_siakad_pt.sql`: 11 tabel `pt_*` (fakultas, prodi, peminatan, KRS, BAP, konversi MBKM/RPL, tugas akhir, yudisium, batch/posko/log KKN), RLS.
- Crate `mod-website` (router + `blog_router()` + `public_router()`), `mod-pddikti`, `mod-repository` (+ `public_router()`), `mod-journal`, `mod-qa` (`spmi_router()` + `lppm_router()`), `mod-higher-ed`, dan sidecar `services/neofeeder-bridge`.
- Registrasi nest `/website`, `/blog`, `/pddikti`, `/repository`, `/journal`, `/qa`, `/lppm`, `/higher_ed` dengan `module_guard`, plus `/public` tanpa guard.

### Perilaku yang Diharapkan
- Website hanya bisa `LIVE` bila punya minimal satu halaman `PUBLISHED`; slug dan domain divalidasi; blok halaman mendapat posisi urut otomatis; endpoint publik menyajikan halaman + blok + berita terbit tanpa autentikasi.
- PDDIKTI menolak endpoint non-HTTPS, menyimpan token bridge terenkripsi AES-256-GCM (tidak pernah dikembalikan), memetakan UUID lokal ke UUID feeder secara unik, dan menjalankan pre-flight baris sebelum job (`FAILED` bila ada baris tanpa pemetaan); CSV didukung sebagai fallback.
- Repository membangun metadata Dublin Core, menegakkan embargo berkas (tanggal wajib), menolak ingest ganda dari tugas akhir yang sama, dan menyajikan OAI-PMH `Identify`/`ListRecords` publik.
- Jurnal menolak terbit tanpa issue, menolak reviewer ganda, menyelesaikan review hanya sekali, dan `review-package` menyembunyikan identitas penulis (double-blind).
- SPMI: dokumen unik per tipe+judul+versi, siklus AMI berstatus, temuan KTS/OB dengan PTK yang diverifikasi sekali, RTM, akreditasi dengan simulasi LKPS yang menghitung baris modul sumber dan menyimpan jejak `source_modules`.
- LPPM: hibah berstatus sampai `CLOSED`, luaran HKI terhubung hibah, BKD unik per pegawai+periode, kegiatan kampus bisa menautkan bukti SPMI.
- SIAKAD PT: KRS unik per mahasiswa+periode dengan validasi semester/SKS, BAP unik per jadwal+tanggal, konversi MBKM wajib bukti sebelum `APPROVED`, yudisium mensyaratkan tugas akhir `GRADUATED`, KKN menolak koordinat di luar batas.

### Scope Pekerjaan
Termasuk: tujuh migrasi, enam crate modul, satu sidecar, unit test, dan perluasan smoke test HTTP.
Tidak termasuk: transport HTTP feeder, DOI registration, dan UI (dicatat di bagian 5).

### Acceptance Criteria
- [x] Tujuh migrasi diterapkan dan tercatat `success = t` di `_sqlx_migrations`.
- [x] Seluruh tabel baru ber-RLS (`relrowsecurity = t`, 36/36).
- [x] Enam crate + sidecar terdaftar; `cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace` exit 0.
- [x] Rute publik berjalan tanpa token dan tetap menyaring status terbit.
- [x] Smoke test HTTP lulus seluruh assertion (401 total gabungan Fase 4-5).

## 4. Solusi

### Pendekatan
Modul baru mengikuti pola yang sama dengan Fase 4: router tipis, DTO snake_case, `active_module_scope()`, filter scope eksplisit, dan `module_guard` di `main.rs`. Dua router publik digabung ke `/api/v1/public` agar tidak melewati guard sekaligus tidak membocorkan data draf.

### Keputusan Teknis
- Token bridge dienkripsi dengan AES-256-GCM, kunci = SHA-256 `jwt_access_secret`, nonce dari byte UUIDv7, disimpan hex; DTO response tidak memuat ciphertext.
- `mod-qa` menampung dua router (SPMI dan LPPM) karena keduanya berbagi domain mutu dan `qa_lkps_snapshots` menautkan keduanya; crate terpisah hanya akan menduplikasi helper validasi.
- LKPS dihasilkan dari hitungan baris modul sumber (bukan salinan data), dan `source_modules` disimpan agar asal angka bisa diaudit.
- `mod-higher-ed` memakai `ModuleCode::Academic` karena SIAKAD PT adalah mode lanjutan akademik, bukan modul katalog baru.
- Tabel `pt_*` diberi prefix sendiri agar tidak bertabrakan dengan tabel `edu_*` rumpun sekolah.

### Alternatif yang Ditolak
- Menaruh SIAKAD PT di dalam `mod-academic`: ditolak karena akan menambah beban compile dan permukaan route modul sekolah.
- Menyajikan OAI-PMH lewat router ber-guard dengan token: ditolak karena harvester eksternal tidak punya akun.
- Menyimpan token feeder sebagai plaintext: ditolak karena kredensial tidak boleh tersimpan terbaca.

### Dampak Implementasi
`postren-server` bertambah enam dependency crate; waktu build naik. Dataset dev mendapat 36 tabel baru, semuanya ber-RLS.

## 5. Progress

### Sudah Selesai
- Tujuh migrasi (`20261209000120`-`20261209000180`) diterapkan.
- RLS terverifikasi pada 36 tabel baru.
- Enam crate dan `neofeeder-bridge` lulus `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, dan `cargo test --workspace`.
- Smoke test mencakup website/blog/publik, PDDIKTI (config, enkripsi, mapping, job, CSV), repository + OAI-PMH, jurnal double-blind, SPMI/LKPS, LPPM/BKD, dan SIAKAD PT; hasil 401 assertion PASS.

### Belum Selesai
- Worker sinkronisasi feeder: transport HTTP + retry + kredensial sudah tersedia lewat `POST /pddikti/jobs/{id}/dispatch` dan kolom `transport_status`/`transport_attempts`/`last_error` (lihat `docs/1796787209_FASE5_6_TRANSPORT_FEEDER_GERBANG_RILIS.md`). Antrean otomatis latar belakang belum ada; pengiriman dipicu eksplisit agar hasilnya deterministik dan dapat diaudit.
- Registrasi DOI dan rendering galley jurnal: **DIBATALKAN** dari lingkup Fase 5 (butuh prefix dan kredensial Crossref milik penerbit; lihat catatan keputusan di dokumen yang sama).
- Web publik SSR SvelteKit: **SELESAI** di `frontend/apps/web` (`/situs/{slug}` dan `/situs/{slug}/{post}` dengan `adapter-node`). Bukti build dan HTTP ada di `docs/1796787589_FASE5_6_SSR_PUBLIK_DAN_UI_OPERASIONAL.md`.

### Risiko dan Catatan
- Kunci enkripsi turunan `jwt_access_secret`: rotasi secret membuat token lama tidak bisa didekripsi (perlu input ulang).
- OAI-PMH menyajikan `earliestDatestamp` statis; belum menghitung dari data.
- `uq_repo_thesis` adalah index parsial; hapus item lalu ingest ulang tetap diperbolehkan.

## 6. Riwayat Pekerjaan

- 2026-12-09T02:03:21+07:00 - Task dibuat dan ditutup: tujuh migrasi, enam crate, sidecar feeder, dan smoke test hijau.
- 2026-12-09T03:39:49+07:00 - SSR situs publik selesai (`/situs/{slug}`, `/situs/{slug}/{post}`, adapter-node); layar operasional web/mobile menutup gap UI cutoff payroll, jurnal balik, dan dispatch feeder. Detail: `docs/1796787589_FASE5_6_SSR_PUBLIK_DAN_UI_OPERASIONAL.md`.