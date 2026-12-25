# Daftar Tugas — Edutren Menuju Siap Produksi

Format ID: `F<fase>.<nomor>` (mis. `F1.03`). Fase dan kriteria keluarnya di [00-MASTER-PLAN.md](00-MASTER-PLAN.md);
status hanya di [PROGRESS.md](PROGRESS.md). Ukuran: **S** ≤ 1 sesi, **M** 2–3 sesi, **L** 4–6 sesi, **XL** > 6 sesi
(pecah sebelum dikerjakan). Gerbang standar (GUIDELINE §13) berlaku untuk setiap tugas yang mengubah kode:
`cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace`, `bun run check-types`, `bun run test`,
`bun run build`, dan alat audit di `tools/analysis/` yang relevan.

## Ringkasan

| ID | Judul | Fase | Prioritas | Ukuran | Bergantung |
|---|---|---|---|---|---|
| F0.01 | Hapus berkas, kode, dan task lama yang bertentangan dengan K-67 | F0 | P0 | L | — |
| F0.02 | Rencana baru menuju siap produksi dan validator rencana | F0 | P0 | M | F0.01 |
| F0.03 | Konsolidasi DECISIONS dan dokumen akar (AGENTS, GUIDELINE, GLOSARIUM, DESIGN) | F0 | P0 | M | F0.02 |
| F0.04 | Tulis ulang dokumen bisnis dan produk (`docs/01-business`, `docs/02-product`) | F0 | P1 | M | F0.03 |
| F0.05 | Tulis ulang dokumen kebutuhan (`docs/03-requirements`) | F0 | P1 | M | F0.04 |
| F0.06 | Tulis ulang dokumen arsitektur dan analisis sistem (`docs/04-architecture`, `docs/system-analysis`) | F0 | P1 | L | F0.03 |
| F0.07 | Tulis ulang dokumen pengembangan dan pengujian (`docs/05-development`, `docs/06-testing`) | F0 | P1 | M | F0.03 |
| F0.08 | Tulis ulang dokumen deployment dan operasi (`docs/07-deployment`) | F0 | P1 | M | F0.03 |
| F0.09 | Tulis ulang rujukan kebutuhan pemilik (`docs/00 REFERENCE`) | F0 | P1 | M | F0.04 |
| F0.10 | Tulis ulang spesifikasi 36 modul (`docs/modules`) | F0 | P1 | XL | F0.06 |
| F0.11 | Gerbang uji andal: perbaiki uji usang dan uji rapuh paralel | F0 | P0 | S | F0.01 |
| F0.12 | Repositori remote dan CI berjalan di setiap push | F0 | P0 | S | F0.11 |
| F1.01 | Validasi konfigurasi produksi saat start | F1 | P0 | S | F0.11 |
| F1.02 | Scope dari token untuk empat endpoint ber-auth tanpa scope | F1 | P0 | S | F0.11 |
| F1.03 | Lunasi hutang scope (112 temuan → 0) | F1 | P0 | L | F1.02 |
| F1.04 | RLS untuk empat tabel inti ber-scope | F1 | P0 | M | F0.11 |
| F1.05 | Header keamanan HTTP dan kebijakan cookie | F1 | P0 | S | F0.11 |
| F1.06 | Perlindungan data pribadi: masking, akses, retensi | F1 | P0 | M | F1.03 |
| F1.07 | Autentikasi: kebijakan sandi, lockout, MFA admin, sesi | F1 | P1 | M | F1.01 |
| F1.08 | Invalidasi cache merek, izin, dan modul saat konfigurasi berubah | F1 | P1 | S | F0.11 |
| F1.09 | Audit dependensi, pemindaian rahasia, dan SBOM di CI | F1 | P1 | S | F0.12 |
| F1.10 | Tinjauan keamanan OWASP ASVS L2 dan uji penetrasi internal | F1 | P0 | L | F1.01, F1.02, F1.03, F1.04, F1.05, F1.06, F1.07 |
| F1.11 | Enkripsi template sidik jari (ISO 19794-2) atau keputusan hash saja | F1 | P2 | S | F1.06 |
| F2.01 | Copot modul hanya bila tanpa data; nonaktif tetap boleh | F2 | P0 | M | F0.11 |
| F2.02 | Lisensi gratis wajib tanpa batas modul | F2 | P1 | S | F0.11 |
| F2.03 | Ekspor arsip lembaga dari instalasi Yayasan | F2 | P0 | L | F2.01 |
| F2.04 | Impor arsip lembaga ke instalasi mandiri baru | F2 | P0 | L | F2.03 |
| F2.05 | Satu akun banyak peran: uji alur lintas konteks | F2 | P1 | S | F0.11 |
| F2.06 | Domain tunggal dan domain per modul teruji ujung-ke-ujung | F2 | P1 | M | F0.11 |
| F2.07 | Gerbang bahasa: URL dan kode Inggris, teks UI Indonesia | F2 | P1 | S | F0.11 |
| F2.08 | Hapus data contoh dan sisa demo di web | F2 | P1 | M | F0.11 |
| F2.09 | White-label berbayar ujung-ke-ujung | F2 | P2 | M | F1.08 |
| F2.10 | Verifikasi aplikasi mobile resmi gratis ujung-ke-ujung | F2 | P1 | S | F0.11 |
| F2.11 | Lembaga mandiri bergabung ke Yayasan lewat impor arsip | F2 | P1 | L | F2.04 |
| F3.01 | FK lintas modul (85) diganti referensi lunak atau port | F3 | P1 | XL | F1.03 |
| F3.02 | SQL lintas modul (`invoicing` → `wallet`) lewat port | F3 | P1 | S | F0.11 |
| F3.03 | Impor crate antar-modul (15) diganti port atau event | F3 | P1 | L | F3.02 |
| F3.04 | Selaraskan dependensi modul di Rust dan manifest | F3 | P1 | S | F0.11 |
| F3.05 | Isolasi sidecar: env bersih, kredensial dan role DB per modul, soket UID | F3 | P0 | M | F1.01 |
| F3.06 | Supervisor sidecar dan unit multi-modul | F3 | P1 | M | F3.05 |
| F3.07 | Node modul di server lain (`REMOTE`) dengan pemasang dan identitas | F3 | P0 | L | F3.06 |
| F3.08 | Penandatanganan paket `.pmod`: rotasi dan pencabutan kunci | F3 | P1 | M | F0.11 |
| F3.09 | Uji siklus migrasi modul: pasang, copot, upgrade, instalasi bersih | F3 | P0 | M | F2.01 |
| F3.10 | Driver container untuk modul (Podman/Docker) | F3 | P3 | L | F3.06 |
| F3.11 | Selaraskan nama crate dan kode modul di dokumen | F3 | P2 | S | F3.04 |
| F4.01 | Paginasi server untuk semua daftar (`LIMIT 200` × 71) | F4 | P0 | L | F1.03 |
| F4.02 | Audit dan lengkapi modul akademik inti | F4 | P0 | XL | F0.10, F4.01 |
| F4.03 | Audit dan lengkapi pembelajaran dan asesmen | F4 | P0 | L | F4.02 |
| F4.04 | Audit dan lengkapi kesiswaan dan layanan siswa | F4 | P1 | L | F4.02 |
| F4.05 | Audit dan lengkapi kursus/LKP | F4 | P2 | M | F4.01 |
| F4.06 | Audit dan lengkapi SDM | F4 | P0 | L | F0.10, F4.01 |
| F4.07 | Audit dan lengkapi keuangan | F4 | P0 | XL | F0.10, F4.01 |
| F4.08 | Audit dan lengkapi administrasi, persetujuan, dan publikasi | F4 | P1 | L | F0.10, F4.01 |
| F4.09 | Audit dan lengkapi perguruan tinggi | F4 | P2 | XL | F4.02 |
| F4.10 | Laporan dan dasbor Yayasan dan lembaga | F4 | P1 | M | F4.02, F4.06, F4.07 |
| F4.11 | Impor data massal dengan validasi dan pembatalan | F4 | P0 | M | F4.02, F4.06 |
| F4.12 | Kanal notifikasi produksi (email, push, WhatsApp) | F4 | P1 | M | F0.11 |
| F4.13 | Tarik data Neo Feeder dan Local Bridge untuk jaringan kampus | F4 | P2 | L | F4.09 |
| F4.14 | SISTER (BKD) dan DOI Crossref untuk jurnal | F4 | P2 | M | F4.09 |
| F4.15 | Kajian dan keputusan absensi wajah, CBT LAN luring, dan AI penyusun perangkat ajar | F4 | P3 | S | F4.02, F4.03 |
| F5.01 | Audit UX dan aksesibilitas WCAG 2.1 AA | F5 | P1 | L | F4.02 |
| F5.02 | Uji ujung-ke-ujung browser untuk alur kritis | F5 | P0 | L | F2.01, F4.11 |
| F5.03 | Portal wali, peserta didik, dan guru lengkap | F5 | P1 | M | F4.03 |
| F5.04 | Aplikasi mobile resmi terbit di toko aplikasi | F5 | P1 | L | F2.10, F5.03 |
| F5.05 | Kinerja web: ukuran bundel, cache, SSR halaman publik | F5 | P2 | M | F5.01 |
| F6.01 | Pemasang biner systemd: instal, upgrade, rollback, copot | F6 | P0 | L | F3.06 |
| F6.02 | Image Docker resmi lengkap dan Compose produksi | F6 | P0 | L | F3.06 |
| F6.03 | Paket `.deb` dan repositori apt bertanda tangan | F6 | P2 | L | F6.01, F3.08 |
| F6.04 | Backup terjadwal, uji restore otomatis, dan pemulihan bencana | F6 | P0 | M | F6.01, F6.02 |
| F6.05 | Observabilitas: log terstruktur, metrik, peringatan | F6 | P1 | M | F6.01 |
| F6.06 | Uji beban dan penyetelan kapasitas | F6 | P1 | M | F4.01, F6.05 |
| F6.07 | Upgrade antar-versi aman dengan mode pemeliharaan | F6 | P0 | M | F6.01, F6.02, F3.09 |
| F6.08 | Profil `scale`: Redis dan penyimpanan S3/MinIO (opsional) | F6 | P3 | L | F6.06 |
| F7.01 | CI penuh: gerbang, uji DB, web, mobile, artefak rilis | F7 | P0 | M | F0.12, F1.09 |
| F7.02 | Cakupan uji minimum per modul dan laporan cakupan | F7 | P1 | L | F4.02, F4.06, F4.07 |
| F7.03 | Versi, changelog, dan rilis bertanda tangan | F7 | P0 | M | F7.01, F3.08 |
| F7.04 | Dokumentasi pengguna di `edutren-docs` | F7 | P1 | L | F5.01 |
| F7.05 | Uji penerimaan dengan lembaga pilot | F7 | P0 | L | F5.02, F6.04, F6.07 |
| F7.06 | Checklist go-live dan rilis 1.0 | F7 | P0 | S | F1.10, F7.03, F7.04, F7.05 |

---

## F0 — Pembersihan dan fondasi

### F0.01 — Hapus berkas, kode, dan task lama yang bertentangan dengan K-67
**Tujuan.** Repo hanya berisi berkas dan kode yang sesuai keinginan pemilik (K-67).
**Lingkup.** Seluruh task file dan rencana lama; kunci langganan mobile dan tabel hak akses berbayar;
modul `federation`; mode lembaga `AFFILIATED` dan alur undang/terima/lepas/token integrasi Yayasan antar-instalasi;
profil runtime `lite/scale` (Redis/object storage fiktif); skrip/biner Windows; compose SaaS; spike WASM; stub demo
web; rute `/pegawai`; rujukan task lama di komentar kode.
**Kriteria selesai.** Cadangan penuh dibuat sebelum menghapus; migrasi baru (bukan mengedit migrasi lama)
menghapus struktur DB yang usang; artefak bangkitan diperbarui; `cargo clippy -D warnings` dan
`bun run check-types` hijau; uji yang gagal dicatat dengan penyebabnya.
**Berkas utama.** `backend/migrations/20261210000093_k67_cleanup.sql`, `edutren-core/src/{middleware,auth,org,sharing,state}.rs`,
`frontend/apps/web/src/routes/employees/`, `tools/analysis/`.

### F0.02 — Rencana baru menuju siap produksi dan validator rencana
**Tujuan.** Satu rencana tunggal yang menggantikan M0–M12.
**Lingkup.** `00-MASTER-PLAN.md`, `TASKS.md`, `PROGRESS.md`, `README.md` di `docs/implementation-plan/`;
`tools/analysis/check_plan.py` versi baru (format `F<n>.<nn>`).
**Kriteria selesai.** `python3 tools/analysis/check_plan.py` OK; setiap keinginan pemilik di master plan §1
terpetakan ke minimal satu tugas.

### F0.03 — Konsolidasi DECISIONS dan dokumen akar
**Tujuan.** Hanya keputusan yang berlaku yang tersisa, tanpa rujukan ke rencana lama.
**Lingkup.** `DECISIONS.md` ditulis ulang: entri yang digantikan dihapus, nomor K-xx/D-xx yang dirujuk kode
dipertahankan; `AGENTS.md`, `GUIDELINE.md` (termasuk §15 hutang terukur), `GLOSARIUM.md`, `DESIGN.md`,
`docs/implementation-plan/01-TARGET-STRUCTURE.md`, `02-ENGINEERING-STANDARDS.md`, `03-AGENT-WORKFLOW.md`,
`docs/README.md` diselaraskan dengan rencana F0–F7.
**Kriteria selesai.** Tidak ada rujukan `WP-`/`T-xxx`/`M<n>` lama di dokumen akar; setiap K-xx yang disebut di kode
(`grep -rhoE 'K-[0-9]{2}' backend frontend`) ada di DECISIONS; pemeriksa tautan dokumen 0 rusak.

### F0.04 — Tulis ulang dokumen bisnis dan produk
**Tujuan.** BRD, proses bisnis, aturan bisnis, PRD, persona, user story, dan peta jalan menggambarkan produk
sesuai K-67 dan kode saat ini secara rinci.
**Lingkup.** `docs/01-business/{brd,business-process,business-rules}.md`, `docs/02-product/{prd,user-personas,user-stories,roadmap}.md`.
Aturan bisnis memakai kode `BR-<DOMAIN>-<nn>` yang sama dengan kode (`grep -rhoE 'BR-[A-Z]+-[0-9]{2}'`).
**Kriteria selesai.** Setiap BR yang dirujuk kode terdefinisi; setiap user story menunjuk modul dan endpoint
yang ada; peta jalan = fase F0–F7.

### F0.05 — Tulis ulang dokumen kebutuhan
**Lingkup.** `docs/03-requirements/{functional-requirements,non-functional-requirements,srs}.md`: FR per modul dan
inti (kode `FR-<AREA>-<nn>` yang dirujuk kode), NFR terukur (keamanan, kinerja, ketersediaan, bahasa, aksesibilitas).
**Kriteria selesai.** Setiap FR/NFR yang dirujuk kode terdefinisi; setiap NFR punya cara ukur dan tugas
penegaknya di TASKS.md.

### F0.06 — Tulis ulang dokumen arsitektur dan analisis sistem
**Lingkup.** `docs/04-architecture/{system-architecture,api-design,database-design}.md`; narasi
`docs/system-analysis/` (katalog modul, alur bisnis, model data, peran-izin-API, celah, kesesuaian aturan,
blueprint modular, spesifikasi manifest, rencana modularitas DB, runtime modul). `07-endpoint-inventory.md`
tetap dibangkitkan `gen_inventory_md.py`.
**Kriteria selesai.** Angka diambil dari alat audit; diagram sesuai kode (gateway, sidecar, agen, node `REMOTE`,
skema `m_*`, RLS); tidak ada rujukan ke fitur yang sudah dihapus.

### F0.07 — Tulis ulang dokumen pengembangan dan pengujian
**Lingkup.** `docs/05-development/{setup-guide,coding-standards,git-workflow}.md`, `docs/06-testing/{test-plan,test-cases}.md`.
Kasus uji ditautkan ke berkas uji nyata (`backend/tests/*`, `*.test.ts`).
**Kriteria selesai.** Pengembang baru dapat menyiapkan lingkungan dari dokumen tanpa bantuan; setiap kasus uji
menyebut berkas uji atau berlabel "belum diotomasi" dengan tugas penutupnya.

### F0.08 — Tulis ulang dokumen deployment dan operasi
**Lingkup.** `docs/07-deployment/{deployment-guide,infrastructure,ci-cd-pipeline,backup-restore-runbook,mobile-ota-pipeline,mobile-security-review}.md`
sesuai kode installer, image, unit systemd, dan workflow CI saat ini; celah yang belum ada ditandai dengan ID tugas F6/F7.
**Kriteria selesai.** Semua variabel env yang dibaca `config.rs` terdokumentasi (nama saja, tanpa nilai rahasia).

### F0.09 — Tulis ulang rujukan kebutuhan pemilik
**Lingkup.** Enam berkas `docs/00 REFERENCE/` (alur tambah GTK, alur tambah siswa, kurikulum-penilaian-BK-rapor,
SIAKAD PT-SPMI-repository, katalog modul dan rekayasa kinerja, wallet cashless dan ID card) ditulis ulang agar
sesuai K-67 dan kode, dengan bagian "kondisi kode" dan "celah" per alur.
**Kriteria selesai.** Setiap celah tertaut ke tugas F4.

### F0.10 — Tulis ulang spesifikasi 36 modul
**Lingkup.** `docs/modules/<kode>.md` bagian 1–14 (identitas, tujuan, fitur, entitas, halaman, form, tombol,
operasi massal, matriks CRUD, alur status, aturan, hak akses, integrasi, celah) dari kode modul; Lampiran A
tetap dibangkitkan `gen_module_specs.py`; `00-standar-ui-crud.md`, `01-konvensi-api-event-db.md`, `README.md`.
Dapat dipecah per kelompok modul seperti F4.02–F4.09.
**Kriteria selesai.** `gen_module_specs.py --check` OK; setiap spesifikasi menyebut endpoint, tabel, dan layar
yang benar-benar ada; celah tertaut ke tugas F4.

### F0.11 — Gerbang uji andal
**Tujuan.** Gerbang bisa dipercaya: hijau berarti benar.
**Lingkup.** (1) `backend/tests/tenant/tests/crud_export.rs::ekspor_pegawai_memvaskan_nik` mengharapkan header lama
(`nik_masked,nama,pendidikan,jabatan,status`), padahal ekspor kini memuat kolom klasifikasi pegawai; selaraskan
ekspektasi dengan kontrak ekspor yang disepakati. (2) `module_scope.rs` (dua uji Yayasan) dan
`service_accounts.rs::kunci_api_berperan_terbatas_dan_rotasi_langsung_berlaku` gagal hanya saat paralel karena
mengubah katalog/kunci bersama; isolasi fixture atau serialkan uji yang mengubah keadaan global.
(3) `infra/dev-db-reset.sh` dipisah dari DB dev pemilik: uji memakai database uji sendiri.
**Kriteria selesai.** `cargo test --workspace` hijau tiga kali berturut-turut tanpa `--test-threads=1`;
uji tidak lagi mengotori DB dev.

### F0.12 — Repositori remote dan CI berjalan di setiap push
**Tujuan.** Repo saat ini hanya lokal; CI (`.github/workflows/ci.yml`) belum pernah berjalan.
**Lingkup.** Pemilik membuat remote (keputusan pemilik: GitHub privat atau lainnya); push riwayat; aktifkan workflow;
perbaiki job yang gagal.
**Kriteria selesai.** Workflow `ci.yml` hijau di remote untuk commit terbaru.

## F1 — Keamanan dan integritas data

### F1.01 — Validasi konfigurasi produksi saat start
**Masalah.** `config.rs` memakai rahasia JWT bawaan `dev_only_…` bila `JWT_ACCESS_SECRET`/`JWT_REFRESH_SECRET` kosong,
juga di `APP_ENV=production`.
**Lingkup.** Bila produksi: tolak start bila rahasia JWT kosong, bawaan, atau < 32 byte; bila
`EDUTREN_LICENSE_PUBLIC_KEY`/`EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY` kosong; bila `DATABASE_URL` memakai superuser;
bila `ORIGIN`/domain publik tidak diatur. Laporkan juga di `/health/ready` (`readiness.rs`).
**Kriteria selesai.** Uji unit per aturan; pesan galat berbahasa Indonesia menyebut nama variabel (tanpa nilai).

### F1.02 — Scope dari token untuk empat endpoint ber-auth tanpa scope
**Masalah.** `inventory.py` melaporkan endpoint ber-auth tanpa scope: `POST /invoicing/{id}/gateway-charge`,
`POST /invoicing/parent-invoices`, `POST /invoicing/parent-invoices/{id}/pay`, `POST /letters/`.
**Kriteria selesai.** Scope diambil dari token dan dipakai di transaksi tenant; uji lintas tenant menolak akses;
`inventory.py` melaporkan daftar kosong.

### F1.03 — Lunasi hutang scope
**Lingkup.** 112 kueri berbasis ID pada tabel ber-scope tanpa predikat `scope_type`/`scope_id`
(`tools/analysis/scope_debt.json`), dikerjakan per modul.
**Kriteria selesai.** `scope_lint.py` baseline 0 dan `scope_debt.json` kosong; uji tenant per modul yang disentuh.

### F1.04 — RLS untuk empat tabel inti ber-scope
**Lingkup.** `core_context_memberships`, `core_mobile_brand_configs`, `core_workspace_domains`,
`core_workspace_modules` belum ber-RLS. Tetapkan kebijakan (`edutren_scope_allowed` atau pengecualian beralasan
di DECISIONS), migrasi baru, uji akses lintas tenant. `core_workspace_domains` (arsip) dihapus bila tidak dipakai.
**Kriteria selesai.** `db_debt.json` `rls_missing` dan `rls_no_policy` kosong.

### F1.05 — Header keamanan HTTP dan kebijakan cookie
**Lingkup.** API dan web: `Strict-Transport-Security` (produksi), `Content-Security-Policy`, `X-Content-Type-Options`,
`frame-ancestors`/`X-Frame-Options`, `Referrer-Policy`, `Permissions-Policy`; cookie sesi `Secure`, `HttpOnly`,
`SameSite`; CORS hanya origin terdaftar.
**Kriteria selesai.** Uji integrasi memeriksa header; pemindaian (mis. OWASP ZAP baseline) tanpa temuan tinggi.

### F1.06 — Perlindungan data pribadi
**Lingkup.** NIK, nomor telepon, alamat, data kesehatan/BK: masking di daftar dan ekspor (sudah ada untuk ekspor
pegawai), larangan menulis data pribadi ke log, akses penuh hanya untuk izin tertentu dan tercatat di audit,
kebijakan retensi audit dan data terhapus (purge), sesuai UU PDP. Termasuk penyimpanan berkas privat (SK, ijazah, KK, nota `Expenses`, lampiran pelamar) di penyimpanan
terpisah dari aset publik `Website`/`Blog`, dengan tautan unduh sementara maksimal 10 menit (NFR-SEC-04).
**Kriteria selesai.** Uji per modul yang menyimpan data pribadi; uji tautan berkas privat kedaluwarsa setelah 10 menit
dan ditolak untuk pengguna tanpa izin; dokumen kebijakan data di `docs/07-deployment`.

### F1.07 — Autentikasi
**Lingkup.** Kebijakan panjang sandi + daftar sandi umum; lockout/penundaan setelah gagal berulang; MFA TOTP dapat
diwajibkan untuk peran admin; rotasi refresh token dan pencabutan sesi saat ganti sandi; tinjau rate limit login dan aktivasi.
**Kriteria selesai.** Uji per aturan; pengaturan dapat diubah admin dan teraudit.

### F1.08 — Invalidasi cache saat konfigurasi berubah
**Masalah.** `AppState.brand_slugs` (TTL 60 dtk), cache izin, dan cache runtime modul tidak dibersihkan saat
konfigurasi merek, peran, atau modul berubah; perubahan baru berlaku setelah TTL.
**Kriteria selesai.** Endpoint pengubah membersihkan cache terkait; uji membuktikan perubahan berlaku seketika.

### F1.09 — Audit dependensi, pemindaian rahasia, dan SBOM
**Lingkup.** `cargo audit`/`cargo deny` (lisensi + advisori), `bun audit`, gitleaks (sudah ada), SBOM CycloneDX untuk
biner dan image.
**Kriteria selesai.** Job CI gagal bila ada advisori tinggi; SBOM ikut artefak rilis.

### F1.10 — Tinjauan keamanan OWASP ASVS L2 dan uji penetrasi internal
**Lingkup.** Checklist ASVS L2 untuk autentikasi, sesi, kontrol akses, validasi, kriptografi, log, data, API, konfigurasi;
uji penetrasi internal pada instalasi uji (lintas tenant, IDOR, unggah berkas, SSRF pada domain/webhook).
**Kriteria selesai.** Laporan di task file; tidak ada temuan tinggi/kritis terbuka.

## F2 — Model produk K-67 tuntas

### F1.11 — Enkripsi template sidik jari (ISO 19794-2) atau keputusan hash saja
**Masalah.** `mod_wallets.fingerprint_hash` menyimpan hash satu arah dari template yang dikirim; pencocokan sidik jari tidak dapat dilakukan dari hash. Dokumen `06-Wallet` menyebut template terenkripsi AES-256-GCM yang tidak ada di kode.
**Lingkup.** Putuskan dan tulis di DECISIONS.md: template terenkripsi (AES-256-GCM, kunci dari env) atau hash saja. Bila template: kolom terenkripsi, migrasi baru, dan uji enkripsi/dekripsi.
**Kriteria selesai.** Keputusan tercatat di DECISIONS.md; bila template, uji enkripsi lulus dan tidak ada gambar mentah tersimpan.

### F2.01 — Copot modul hanya bila tanpa data
**Lingkup.** Endpoint copot (`DELETE /api/v1/apps/{code}` atau aksi `uninstall`) menghitung baris data modul di
skema `m_<modul>` untuk ruang kerja; ada data → `409 MODULE_HAS_DATA`; nonaktif (`POST /apps/{code}/disable`) selalu
boleh; modul tanpa data dapat dicopot termasuk modul bawaan; alur "arsip → hapus permanen → copot" dari
`archive.rs`. UI katalog menampilkan dua aksi terpisah dengan penjelasan.
**Kriteria selesai.** Uji tenant: tanpa data → copot sukses; ada data → 409; setelah purge → copot sukses;
prasyarat (`MODULE_DEPENDENT_ACTIVE`) tetap berlaku.

### F2.02 — Lisensi gratis wajib tanpa batas modul
**Lingkup.** `license.rs`: klaim `limits` tidak membatasi jumlah/jenis modul; halaman setup menautkan pendaftaran
token gratis di dashboard Edutren; alur aktivasi diuji `license_console_flow.rs` (kontrak `edutren-website/docs/LICENSE-API.md`).
**Kriteria selesai.** Uji: token sah tanpa `limits` modul dapat memasang semua modul; uji alur lisensi hijau.

### F2.03 — Ekspor arsip lembaga dari instalasi Yayasan
**Lingkup.** Satu berkas arsip bertanda tangan per lembaga: identitas lembaga, data semua modul ber-scope lembaga,
orang (profil yang ditautkan ke lembaga), berkas unggahan, penomoran, pengaturan; tanpa data lembaga lain dan
tanpa rahasia. Hanya admin Yayasan; teraudit; dapat dijadwalkan.
**Kriteria selesai.** Uji: arsip memuat seluruh tabel ber-scope lembaga (daftar dari katalog), tidak memuat
data lembaga lain; checksum dan tanda tangan diverifikasi.

### F2.04 — Impor arsip lembaga ke instalasi mandiri baru
**Lingkup.** Instalasi baru (mode lembaga mandiri, token lisensi sah) mengimpor arsip F2.03: lembaga menjadi
`STANDALONE`, modul dipasang sesuai isi arsip, ID dipertahankan, berkas dipulihkan; instalasi Yayasan dapat
menandai lembaga sebagai "telah keluar" lalu mengarsip/menghapusnya.
**Kriteria selesai.** Uji ujung-ke-ujung dua database: ekspor → impor → jumlah baris per tabel sama.

### F2.05 — Satu akun banyak peran
**Lingkup.** Uji alur: satu akun menjadi admin Yayasan, guru di lembaga A, wali murid di lembaga B, dan pegawai;
pindah konteks tanpa login ulang; portal guru/wali/siswa menampilkan konteks yang benar; peran kustom.
**Kriteria selesai.** Uji tenant + uji E2E (F5.02) untuk alur pindah konteks.

### F2.06 — Domain tunggal dan domain per modul
**Lingkup.** Satu domain untuk semua; subdomain modul (`cbt.domain.example`) lewat `core_domain_bindings`
target `MODULE`; sesi tunggal lintas subdomain; `HOST_CONTEXT_MISMATCH` untuk token di domain asing; TLS on-demand
lewat reverse proxy rujukan (Caddy).
**Kriteria selesai.** Uji ujung-ke-ujung di lingkungan dengan dua host nyata tercatat di task file.

### F2.07 — Gerbang bahasa
**Lingkup.** Uji/lint yang gagal bila: rute web, slug layar, atau path API memuat kata Indonesia (daftar kata
kunci + pengecualian istilah baku seperti `yudisium`); label, pesan galat, dan teks tombol berbahasa Inggris di UI;
kode galat API bukan `UPPER_SNAKE` Inggris.
**Kriteria selesai.** Gerbang jalan di CI; temuan awal diperbaiki.

### F2.08 — Hapus data contoh dan sisa demo di web
**Masalah.** `lib/shared/schema/units.ts` berisi Yayasan/lembaga contoh yang dipakai `permissions.ts` dan
`registry.ts`; `liveNav.ts` masih memakai "peta peran demo" sebagai cadangan.
**Kriteria selesai.** Web hanya memakai data server (`/me`, `/apps/ui`, izin efektif); tidak ada impor data contoh di
kode produksi; uji web hijau.

### F2.09 — White-label berbayar ujung-ke-ujung
**Lingkup.** Pemesanan layanan aplikasi mobile (UI kustom, publikasi Play Store) lewat situs dan dashboard Edutren (`edutren-website`); workflow `whitelabel-mobile-factory.yml` membangun aplikasi
bermerek; `core_mobile_brand_configs` + kunci merek (`BRAND_TENANT_MISMATCH`); aplikasi resmi tetap gratis.
**Kriteria selesai.** Satu build bermerek uji berhasil dibuat dan hanya membuka ruang kerja pemiliknya.

### F2.10 — Verifikasi aplikasi mobile resmi gratis ujung-ke-ujung
**Kondisi.** Kunci langganan sudah dicabut dari gateway (F0.01): login dan pindah konteks dari aplikasi mobile
resmi (tanpa header merek) tidak lagi diperiksa langganannya; header merek hanya dipakai aplikasi white-label.
Kode `frontend/apps/mobile` tidak memuat logika langganan.
**Lingkup.** Uji tenant untuk login mobile tanpa merek di ruang kerja tanpa `core_mobile_brand_configs`, login
dengan merek salah (`BRAND_TENANT_MISMATCH`), dan lembaga MANAGED yang mewarisi merek Yayasan; uji aplikasi mobile
(`bun test`/jest) dan login di instalasi uji.
**Kriteria selesai.** Uji di atas hijau dan tercatat.

### F2.11 — Lembaga mandiri bergabung ke Yayasan lewat impor arsip
**Tujuan.** Lembaga yang berjalan sebagai instalasi `STANDALONE` dapat dimasukkan ke instalasi Yayasan sebagai
lembaga `MANAGED`, kebalikan F2.03–F2.04, tanpa kehilangan data.
**Lingkup.** Admin Yayasan mengimpor arsip lembaga mandiri (format F2.03) ke instalasi Yayasan. Lembaga menjadi
`MANAGED` di bawah Yayasan; modul dipasang sesuai isi arsip; ID dipertahankan. Orang yang NIK-nya sudah ada di
Yayasan dipadankan ke profil induk (BR-IDN-01), bukan diduplikasi. Konflik (kode lembaga, nama unik, modul yang
belum tersedia di Yayasan) dilaporkan sebelum impor dan harus diselesaikan operator. Impor dibatalkan utuh bila
ada konflik yang belum diselesaikan.
**Kriteria selesai.** Uji ujung-ke-ujung dua database: lembaga mandiri → ekspor → impor ke Yayasan → jumlah baris
per tabel sama, NIK terpadankan tanpa duplikasi, dan impor yang berkonflik dibatalkan tanpa perubahan data.

## F3 — Modularitas dan runtime modul

### F3.01 — FK lintas modul diganti referensi lunak atau port
**Lingkup.** 85 FK lintas modul (`fkscan.py`), dikerjakan per pasangan modul dengan pola expand/contract
(GUIDELINE §6): kolom tetap, FK dilepas, integritas dijaga port/event dan uji.
**Kriteria selesai.** `fkscan.py` lintas modul = 0 (FK ke `core_*` diperbolehkan); `db_debt.json cross_fks` kosong.

### F3.02 — SQL lintas modul lewat port
**Lingkup.** `mod-invoicing` membaca/menulis `mod_wallets` dan `mod_wallet_transactions` langsung.
**Kriteria selesai.** `db_lint.py cross_sql` kosong; uji pembayaran dompet tetap hijau.

### F3.03 — Impor crate antar-modul diganti port atau event
**Lingkup.** 15 crate `mod-*` yang bergantung pada crate modul lain di `Cargo.toml`.
**Kriteria selesai.** Crate modul hanya bergantung pada `edutren-shared` (dan `edutren-core` bila perlu); modul dapat
dibangun dan dipasang sendiri.

### F3.04 — Selaraskan dependensi modul di Rust dan manifest
**Lingkup.** `ModuleCode::depends_on` vs `depends_on` manifest (`gen_module_manifests.py` mencatat selisih).
**Kriteria selesai.** Satu sumber kebenaran; generator tanpa catatan selisih.

### F3.05 — Isolasi sidecar
**Lingkup.** Proses modul: `env_clear` + daftar env minimum, kredensial dan role DB per modul (akses hanya skema
`m_<modul>` + port), soket Unix dengan pemeriksaan UID peer, tanpa rahasia JWT gateway.
**Kriteria selesai.** Uji: proses modul tidak dapat membaca skema modul lain; tidak mewarisi env gateway.

### F3.06 — Supervisor sidecar dan unit multi-modul
**Lingkup.** Restart dengan backoff, pemeriksaan kesehatan, rotasi log, status di panel modul; unit gabungan
(beberapa modul satu proses) untuk server kecil.
**Kriteria selesai.** Uji: proses modul dibunuh → hidup kembali, status tercermin; benchmark memori unit gabungan tercatat.

### F3.07 — Node modul di server lain
**Lingkup.** Pemasang node modul (biner + systemd, dan image Docker) yang mendaftar ke gateway dengan identitas
(kunci Ed25519 + mTLS atau token terikat), penempatan `REMOTE` dari UI superadmin (`core_module_placements`),
pemeriksaan kesehatan, jalur jaringan privat yang disarankan.
**Kriteria selesai.** Uji dua mesin: modul CBT di node lain, akses lewat gateway dan lewat subdomain modul.

### F3.08 — Penandatanganan paket `.pmod`
**Lingkup.** Satu skema tanda tangan Ed25519 untuk paket dan image; daftar kunci tepercaya dengan rotasi;
daftar pencabutan; kunci privat offline.
**Kriteria selesai.** Uji: paket bertanda tangan kunci dicabut ditolak; rotasi tanpa downtime.

### F3.09 — Uji siklus migrasi modul
**Lingkup.** Untuk setiap modul: pasang di DB bersih, isi data contoh, upgrade versi, nonaktif, arsip, purge, copot;
instalasi bersih dari nol sampai semua modul terpasang.
**Kriteria selesai.** Uji otomatis per modul di CI.

### F3.10 — Driver container untuk modul
**Lingkup.** Driver `CONTAINER` (Podman rootless, Docker) lewat `edutren-agent`, untuk modul pihak ketiga tingkat 2.
**Kriteria selesai.** Satu modul berjalan sebagai container dan lulus uji runtime yang sama dengan sidecar.

## F4 — Kelengkapan fungsional modul

Setiap tugas audit modul memakai prosedur yang sama: (1) bandingkan spesifikasi `docs/modules/<kode>.md` dengan
kode, (2) tutup celah P0/P1, (3) uji tenant + matriks izin (`backend/tests/authz`) per endpoint tulis,
(4) layar web memiliki state memuat/kosong/galat dan aksi sesuai izin, (5) perbarui spesifikasi.

### F3.11 — Selaraskan nama crate dan kode modul di dokumen
**Masalah.** Dokumen menyebut nama crate lama untuk LPPM, blog, dan SPMI yang tidak sesuai crate (`mod-qa`) atau tidak punya crate sendiri (`blog`, di bawah `website`).
**Lingkup.** Samakan semua rujukan crate dan kode modul di `docs/` dengan `module_manifests.json` dan `crates/modules/`; catat `blog` dan `lppm_activities` sebagai ada/tidak ada.
**Kriteria selesai.** `gen_module_specs.py --check` OK; tidak ada nama crate usang di `docs/` (`grep -rnw`).

### F4.01 — Paginasi server untuk semua daftar
**Masalah.** 71 kueri daftar memakai `LIMIT 200` tetap, sehingga data di atas 200 baris tidak terlihat.
**Lingkup.** Paginasi keyset (pola `KeysetQuery` di `edutren-shared`) + pencarian/filter server; komponen daftar web
memuat halaman berikutnya.
**Kriteria selesai.** `grep "LIMIT 200"` di handler daftar = 0; uji paginasi untuk tabel bervolume tinggi.

### F4.02 — Akademik inti
**Modul.** `academic` (tahun ajaran, semester, kurikulum, rombel, jadwal, nilai, rapor, kalender), `students`,
`teaching_modules`.
**Kriteria selesai.** Prosedur audit F4 lulus; alur siswa baru → rombel → jadwal → nilai → rapor PDF teruji ujung-ke-ujung.

### F4.03 — Pembelajaran dan asesmen
**Modul.** `elearning`, `cbt` (termasuk mode node terpisah dan subdomain), `attendance`.
**Kriteria selesai.** Prosedur audit F4 lulus; ujian CBT dinilai server, sinkron nilai ke rapor teruji.

### F4.04 — Kesiswaan dan layanan siswa
**Modul.** `counseling`, `student_affairs`, `boarding`, `evote`, `industry`, `library`, `id_cards`.
**Kriteria selesai.** Prosedur audit F4 lulus; akses data BK hanya konselor yang berwenang.

### F4.05 — Kursus/LKP
**Modul.** `courses`.
**Kriteria selesai.** Prosedur audit F4 lulus; sertifikat kompetensi tercetak dan terverifikasi.

### F4.06 — SDM
**Modul.** `employees` (GTK, SK, penugasan jabatan, unit organisasi), `appraisals`, `recruitment`, `time_off`, `payroll`.
**Kriteria selesai.** Prosedur audit F4 lulus; alur rekrut → pegawai → SK → cuti → penggajian (PPh 21, BPJS) teruji.

### F4.07 — Keuangan
**Modul.** `invoicing`, `accounting`, `expenses`, `wallet`, `pos`, `inventory`, `assets`.
**Kriteria selesai.** Prosedur audit F4 lulus; tagihan → pembayaran (gateway, dompet, POS) → jurnal otomatis →
laporan keuangan seimbang teruji; uang selalu `*_minor`.

### F4.08 — Administrasi, persetujuan, dan publikasi
**Modul.** `letters`, `sign`, `approvals`, `website` (situs dan blog).
**Kriteria selesai.** Prosedur audit F4 lulus; surat bertanda tangan dengan QR terverifikasi publik; persetujuan berjenjang teruji.

### F4.09 — Perguruan tinggi
**Modul.** fitur PT di `academic`/`mod-higher-ed`, `pddikti_connector`, `repository`, `journal`, `quality_assurance`,
`lppm_activities`.
**Kriteria selesai.** Prosedur audit F4 lulus; ekspor/sinkron PDDikti dengan pra-pemeriksaan teruji terhadap data contoh.

### F4.10 — Laporan dan dasbor
**Lingkup.** Dasbor Yayasan (agregat lintas lembaga lewat kebijakan berbagi) dan lembaga; laporan baku per domain;
ekspor CSV/XLSX/PDF dengan masking.
**Kriteria selesai.** Angka dasbor cocok dengan kueri rujukan dalam uji.

### F4.11 — Impor data massal
**Lingkup.** Impor siswa, GTK, wali, saldo awal keuangan dari XLSX/CSV: pratinjau, validasi per baris, transaksi
tunggal, laporan galat, pembatalan impor.
**Kriteria selesai.** Uji impor 10.000 baris di bawah batas waktu yang ditetapkan di NFR.

### F4.12 — Kanal notifikasi produksi
**Lingkup.** Email (SMTP), push (Expo), WhatsApp (penyedia yang diputuskan pemilik) lewat outbox dengan retry dan
dead-letter; preferensi pengguna.
**Kriteria selesai.** Uji kirim lewat penyedia uji; kegagalan masuk dead-letter dan terlihat di UI admin.

## F5 — Antarmuka web, portal, dan mobile

### F4.13 — Tarik data Neo Feeder dan Local Bridge untuk jaringan kampus
**Masalah.** Konektor PDDIKTI hanya mendorong data (`push_rows`). Tarik dua arah dan jembatan untuk Feeder di jaringan kampus belum ada.
**Lingkup.** Tarik tabel referensi (wilayah, agama, PT asal, prodi) dan entitas; pra-validasi lengkap sesuai aturan PDDIKTI; agen jembatan terenkripsi bila Feeder hanya di LAN/VPN.
**Kriteria selesai.** Uji tarik dan dorong lulus terhadap tiruan Feeder; daftar baris bermasalah tampil; token tidak tercetak.

### F4.14 — SISTER (BKD) dan DOI Crossref untuk jurnal
**Masalah.** Rekap BKD belum diekspor ke SISTER; modul `journal` menyimpan prefiks DOI tanpa XML deposit Crossref.
**Lingkup.** Ekspor draf BKD dalam format impor SISTER; generasi XML deposit DOI Crossref dari `jrn_submissions` terbit.
**Kriteria selesai.** Berkas BKD dan XML Crossref lolos validasi skema yang disediakan penyedia; diuji dengan contoh data.

### F4.15 — Kajian dan keputusan absensi wajah, CBT LAN luring, dan AI penyusun perangkat ajar
**Masalah.** Ketiga fitur ada di rencana produk tetapi tidak ada di kode (tidak ada ONNX, sinkronisasi LAN CBT, atau generator AI).
**Lingkup.** Kajian biaya, risiko, dan dependensi tiap fitur; keputusan lanjut, tunda, atau buang, dicatat di DECISIONS.md.
**Kriteria selesai.** Tiga keputusan tercatat di DECISIONS.md; setiap keputusan lanjut punya tugas baru.

### F5.01 — Audit UX dan aksesibilitas
**Lingkup.** Semua layar inti dan modul: kontras, fokus, label, navigasi papan ketik, ukuran sentuh, tata letak
ponsel; konsistensi komponen (`lib/shared/ui`, `@edutren/ui`).
**Kriteria selesai.** Pemeriksaan otomatis (axe) di uji E2E tanpa pelanggaran serius; temuan manual ditutup.

### F5.02 — Uji ujung-ke-ujung browser
**Lingkup.** Playwright: setup instalasi baru (token lisensi), login, buat lembaga, pasang/nonaktif/copot modul,
tambah GTK dan siswa, tagihan dan bayar, nilai dan rapor, pindah konteks, portal wali.
**Kriteria selesai.** Suite E2E jalan di CI terhadap stack Docker dan hijau.

### F5.03 — Portal wali, peserta didik, dan guru
**Lingkup.** Informasi nilai, jadwal, presensi, tagihan, pengumuman, izin; tugas guru (presensi, nilai, jurnal mengajar).
**Kriteria selesai.** Setiap portal hanya menampilkan data miliknya (uji lintas akun).

### F5.04 — Aplikasi mobile resmi terbit
**Lingkup.** Fitur portal di mobile, offline-first untuk presensi/nilai, OTA bertanda tangan
(`docs/07-deployment/mobile-ota-pipeline.md`), tinjauan keamanan mobile, rilis Play Store dan App Store.
**Kriteria selesai.** Aplikasi lolos peninjauan toko dan dapat dipasang publik.

### F5.05 — Kinerja web
**Lingkup.** Ukuran bundel per rute, pemecahan kode, cache aset, SSR untuk halaman publik (`/sites`, verifikasi QR).
**Kriteria selesai.** Target LCP/INP di NFR tercapai pada perangkat kelas menengah.

## F6 — Instalasi, operasi, dan kinerja

### F6.01 — Pemasang biner systemd
**Lingkup.** `edutren-server install|upgrade|rollback|uninstall`: pengguna sistem, direktori, unit gateway + agen +
modul (`infra/systemd/`), pengerasan systemd (sandbox, cgroup), PostgreSQL lokal atau eksternal, reverse proxy rujukan;
uji di Ubuntu 24.04 dan Debian 13.
**Kriteria selesai.** Instal bersih → setup → upgrade → rollback teruji di dua distro (VM bersih).

### F6.02 — Image Docker resmi lengkap
**Masalah.** `infra/Dockerfile.backend` hanya memuat `edutren-server` tanpa biner `module-host`; compose belum
meneruskan kunci lisensi/modul.
**Lingkup.** Image gateway (semua modul `embedded`, tanpa biner modul terpisah; K-96), image web, image node modul; `docker-compose` produksi
(db, api, web, proxy) dengan semua env wajib; healthcheck; volume data.
**Kriteria selesai.** `docker compose up` di mesin bersih menghasilkan instalasi yang lulus F5.02.

### F6.03 — Paket `.deb` dan repositori apt
**Lingkup.** Paket gateway, agen, dan modul; repositori apt bertanda tangan; upgrade lewat `apt`.
**Kriteria selesai.** `apt install edutren` di Ubuntu/Debian bersih berhasil dan dapat di-upgrade.

### F6.04 — Backup dan pemulihan
**Lingkup.** Backup terjadwal terenkripsi (pg_dump/basebackup + WAL), berkas unggahan, retensi; restore otomatis ke
lingkungan uji secara berkala; runbook DR dengan RPO/RTO.
**Kriteria selesai.** Uji restore otomatis lulus; RPO/RTO tercapai dalam latihan.

### F6.05 — Observabilitas
**Lingkup.** Log JSON terstruktur dengan `trace_id`, endpoint metrik Prometheus (latensi, galat, pool DB, antrean outbox,
job), peringatan dasar, dasbor rujukan.
**Kriteria selesai.** Metrik terbaca di Prometheus uji; peringatan memicu pada kondisi uji.

### F6.06 — Uji beban dan penyetelan kapasitas
**Lingkup.** Skenario k6 (`infra/loadtest/`): login massal, daftar besar, ujian CBT serentak, pembayaran; profil
kapasitas server kecil/menengah/besar.
**Kriteria selesai.** Target NFR kinerja tercapai; panduan ukuran server di dokumen deployment.

### F6.07 — Upgrade antar-versi aman
**Lingkup.** Mode pemeliharaan, migrasi berurutan inti + modul, pemeriksaan pra-upgrade, backup otomatis sebelum upgrade,
uji upgrade dari rilis sebelumnya.
**Kriteria selesai.** Uji otomatis upgrade N-1 → N untuk biner dan Docker.

## F7 — Kualitas, rilis, dan go-live

### F6.08 — Profil `scale`: Redis dan penyimpanan S3/MinIO (opsional)
**Masalah.** `05-Katalog` menjanjikan profil `scale` dengan Redis dan S3/MinIO. Redis dan MinIO tidak ada di kode maupun CI; penyimpanan berkas belum ada (F1.06).
**Lingkup.** Bila profil `scale` dipertahankan: driver cache Redis dan driver penyimpanan berkas S3-kompatibel di balik trait; bila tidak, hapus klaim dari dokumen.
**Kriteria selesai.** Keputusan tercatat; bila dipertahankan, uji driver lulus dan profil `lite` tetap jalan tanpa Redis.

### F7.01 — CI penuh
**Lingkup.** Semua gerbang (backend, web, mobile, audit), uji DB dengan PostgreSQL 17, E2E, build artefak rilis
(biner Linux x86_64/arm64, image, `.pmod`).
**Kriteria selesai.** CI hijau dan artefak dihasilkan untuk tag rilis.

### F7.02 — Cakupan uji minimum
**Lingkup.** Target cakupan per crate/modul (mis. ≥ 70% baris untuk logika domain), laporan cakupan di CI.
**Kriteria selesai.** Target tercapai untuk modul P0.

### F7.03 — Versi, changelog, dan rilis bertanda tangan
**Lingkup.** SemVer untuk platform dan modul, changelog otomatis, tanda tangan biner/image/paket, kebijakan dukungan versi.
**Kriteria selesai.** Rilis kandidat 1.0.0-rc.1 terbit dengan artefak bertanda tangan.

### F7.04 — Dokumentasi pengguna
**Lingkup.** Repo `edutren-docs`: instalasi (biner/Docker), panduan admin Yayasan/lembaga, panduan operator per modul,
portal, mobile, FAQ, pemecahan masalah.
**Kriteria selesai.** Setiap modul P0/P1 punya panduan operator.

### F7.05 — Uji penerimaan dengan lembaga pilot
**Lingkup.** Minimal satu Yayasan dengan beberapa lembaga dan satu lembaga mandiri; satu siklus administrasi
(penerimaan, tagihan, nilai/rapor) di instalasi produksi pilot.
**Kriteria selesai.** Umpan balik ditutup atau dijadwalkan; tidak ada insiden kritis selama masa pilot.

### F7.06 — Checklist go-live dan rilis 1.0
**Lingkup.** Keamanan (F1.10), backup teruji (F6.04), dokumentasi (F7.04), dukungan dan kanal pelaporan masalah,
rilis 1.0.0.
**Kriteria selesai.** Checklist ditandatangani pemilik; rilis 1.0.0 terbit.
