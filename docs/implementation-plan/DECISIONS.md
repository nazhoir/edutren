# DECISIONS — Catatan Keputusan Arsitektur (ADR ringkas)

Status: `DIPUTUSKAN` (mengikat) · `REKOMENDASI` (asumsi kerja; konfirmasi sebelum WP terkait ditutup) · `TERBUKA` (WP terkait `BLOCKED`) · `DIGANTIKAN`.

Aturan: keputusan tidak dihapus; bila berubah, tambahkan entri baru dengan `Menggantikan: <ID>` dan tandai entri lama `DIGANTIKAN`. Pada 2026-12-09 pemilik **mendelegasikan** semua keputusan yang tersisa ke rekomendasi terbaik dan teraman; entri bertanda "(delegasi)" diputuskan atas dasar itu dan dapat diganti pemilik kapan pun lewat entri baru.

Prinsip pemilihan: (1) keamanan dan kepatuhan hukum lebih dulu, (2) paling sedikit komponen yang harus dioperasikan, (3) dapat dibalik tanpa kehilangan data, (4) konsisten dengan keputusan sebelumnya (D-06 lembaga bebas bergabung/keluar yayasan; D-11 Linux saja).

## Ringkasan

| ID | Topik | Status | Memengaruhi |
|---|---|---|---|
| D-01 | Modul pihak ketiga nanti; standar sejak awal | DIPUTUSKAN | WP-3.1, WP-11.2 |
| D-02 | Runtime modul sidecar | DIPUTUSKAN | WP-4.2 |
| D-03 | Pemasangan modul hanya superadmin; aktivasi oleh admin yayasan/lembaga | DIPUTUSKAN (delegasi) | WP-3.4, WP-4.4 |
| D-04 | Matriks jenis lembaga | DIPUTUSKAN | WP-3.3 |
| D-05 | SSO: IdP OIDC minimal bawaan, wajib lulus uji konformitas; plus klien IdP eksternal | DIPUTUSKAN (delegasi, bersyarat spike) | WP-6.2 |
| D-06 | Lembaga mandiri, bebas terhubung ke yayasan | DIPUTUSKAN | WP-7.2, WP-7.3 |
| D-07 | Kebijakan retensi per kategori + anonimisasi | DIPUTUSKAN (delegasi) | WP-5.4 |
| D-08 | Lisensi mobile per fitur, SDUI deklaratif, tanpa pembelian di aplikasi | DIPUTUSKAN (delegasi) | WP-9.1, WP-9.2 |
| D-09 | Satu database per instance; isolasi kuat = instance terpisah | DIPUTUSKAN (delegasi) | WP-5.3 |
| D-10 | Distribusi `.deb` bertanda tangan + repo apt; OCI untuk tingkat 2 | DIPUTUSKAN (delegasi) | WP-4.3 |
| D-11 | Target produksi Linux Ubuntu/Debian | DIPUTUSKAN | WP-4.x |
| D-12 | Hapus `frontend/edutren/` (setelah arsip) | DIPUTUSKAN (delegasi) | WP-0.1 |
| K-01 | Rahasia dianggap bocor → rotasi | DIPUTUSKAN (delegasi) | WP-0.1 |
| K-06 | Satu modul Academic adaptif per rumpun | DIPUTUSKAN (delegasi) | WP-3.2 |
| K-10 | Adaptor gateway pembayaran netral penyedia | DIPUTUSKAN (delegasi); penyedia pertama dipilih di WP-10.2 | WP-10.2 |
| K-19 | Akses kasus BK: konselor penanggung jawab + koordinator BK | DIPUTUSKAN (delegasi) | WP-2.3 |
| K-20 | Denda sebagai `BIGINT *_minor` | DIPUTUSKAN (delegasi) | WP-2.4 |
| K-21 | Tarif BPJS/PPh21 sebagai data berlaku-tanggal, bukan konstanta | DONE (WP-10.1); nilai tarif resmi tetap diisi admin, verifikasi sumber primer belum | WP-10.1 |
| K-43 | Tingkat kepercayaan manifest ditegakkan di preflight dan runtime | DIPUTUSKAN | WP-11.1 |
| K-44 | WASM hanya logika ekstensi read-only; gerbang pihak ketiga tertutup sampai 8 syarat | DIPUTUSKAN | WP-11.2 |
| K-22 | Profil orang dimiliki lembaga; yayasan lewat tautan | DIPUTUSKAN (delegasi) | WP-5.1 |
| K-23 | Opsi B: person kernel + peran + tautan identitas | DIPUTUSKAN (delegasi) | WP-5.1, WP-5.3 |
| K-25 | Dependensi manifest memakai target dokumen 09 §9 | REKOMENDASI (delegasi) | WP-3.1, WP-3.2 |
| K-26 | Tanda tangan paket/index modul bersifat opt-in sampai kunci disebar | REKOMENDASI (delegasi) | WP-3.1, WP-4.x |
| K-27 | Kapabilitas platform opsional menyembunyikan fitur; cache registri TTL 5 dtk | DIPUTUSKAN (delegasi) | WP-3.2, WP-10.2 |
| K-28 | Matriks kecocokan modul–jenis lembaga memakai usulan dokumen 08 §3.3 sebagai default | REKOMENDASI (delegasi) | WP-3.3 |
| K-29 | Grup modul = data (`core_module_groups`); operasi lifecycle = catatan (`core_module_operations`) | DIPUTUSKAN (delegasi) | WP-3.4, WP-4.x |
| K-42 | Nilai akhir akademik dihitung dari kebijakan remedial; sumber CBT/LMS lewat port academic | DIPUTUSKAN (implementasi WP-10.3) | WP-10.3 |

---

## D-01 — Modul pihak ketiga
- **Status**: DIPUTUSKAN (pemilik)
- **Isi**: diizinkan setelah seluruh modul resmi berjalan. Manifest, tanda tangan, tingkat kepercayaan 0/1/2, dan isolasi berlaku sejak awal; modul resmi diperlakukan seolah pihak ketiga (hanya port/event, tidak menyentuh tabel modul lain).
- **Rujukan**: 08-modular-platform-blueprint, 09-module-manifest-spec.

## D-02 — Runtime modul sidecar
- **Status**: DIPUTUSKAN (pemilik)
- **Isi**: modul sebagai proses terpisah lewat abstraksi `Runner`. Produksi: unit systemd `edutren-module@<id>` untuk tingkat 0/1, container untuk tingkat 2.
- **Rujukan**: 11-module-runtime-analysis.

## D-03 — Wewenang pemasangan modul
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**:
  1. **Pasang/upgrade/copot biner modul** (tingkat instance) hanya **superadmin instance**, karena operasi ini menjalankan kode baru di server, mengubah skema database, dan memerlukan `edutren-agent` (root).
  2. **Aktivasi/nonaktivasi modul** yang sudah terpasang dilakukan **admin yayasan** (untuk lembaga di bawahnya) atau **admin lembaga** (lembaga mandiri), dibatasi matriks jenis lembaga (D-04) dan lisensi.
  3. Pada SaaS, admin yayasan dapat **meminta** pemasangan dari katalog resmi; permintaan dieksekusi operator platform (superadmin), bukan langsung.
- **Alasan**: memisahkan "menjalankan kode baru" (risiko seluruh instance) dari "memakai fitur" (risiko satu tenant). Satu tenant tidak boleh memengaruhi tenant lain.

## D-04 — Matriks jenis lembaga
- **Status**: DIPUTUSKAN (pemilik). **Rujukan**: 08 §3.3.

## D-05 — SSO
- **Status**: DIPUTUSKAN (delegasi), bersyarat hasil spike T-247
- **Isi**: modul `mod-sso` = IdP OpenID Connect **minimal**: hanya *authorization code + PKCE*, tanpa *implicit*/*password grant*, tanpa registrasi klien dinamis; klien hanya didaftarkan admin; token ID ditandatangani kunci asimetris (EdDSA/ES256) dengan rotasi dan endpoint JWKS; `redirect_uri` dicocokkan persis; sesi IdP di cookie `HttpOnly; Secure; SameSite=Lax`. Ditambah klien OIDC ke IdP eksternal (Google Workspace, Microsoft Entra, Keycloak) untuk lembaga yang sudah punya.
- **Syarat keamanan**: implementasi memakai pustaka OIDC/JOSE yang teruji (bukan kriptografi buatan sendiri) dan **lulus OpenID Connect Conformance Suite** (profil Basic OP) sebelum rilis. Bila spike menunjukkan biaya konformitas tidak sepadan, alternatif yang disetujui: menyertakan IdP sumber terbuka matang (mis. Keycloak/Authentik) sebagai komponen opsional — catat sebagai entri baru.
- **Alasan**: satu domain/subdomain bersama butuh SSO tanpa menambah server Java berat di instalasi kecil; risiko IdP buatan sendiri dikendalikan dengan cakupan sempit + uji konformitas.

## D-06 — Lembaga dan yayasan
- **Status**: DIPUTUSKAN (pemilik)
- **Isi**: lembaga dapat berdiri sendiri; terhubung/lepas dari yayasan kapan pun tanpa kehilangan histori; yayasan dapat di instance lain (federasi dirancang sejak awal, dibangun di WP-7.3).

## D-07 — Retensi dan hak penghapusan data
- **Status**: DIPUTUSKAN (delegasi); angka retensi dapat diubah per instance lewat konfigurasi, bukan kode.
- **Dasar hukum yang diacu**: UU 27/2022 (Pelindungan Data Pribadi), UU 8/1997 (Dokumen Perusahaan: dokumen keuangan 10 tahun), UU KUP (pembukuan pajak 10 tahun), aturan kearsipan pendidikan untuk buku induk/ijazah.
- **Isi**:
  1. Tabel kebijakan retensi per **kategori data** (bukan per tabel), default:

     | Kategori | Default | Akhir masa |
     |---|---|---|
     | Buku induk, nilai/rapor, ijazah, kelulusan | permanen (arsip) | tidak dihapus; akses dibatasi setelah lulus |
     | Keuangan, payroll, pajak, jurnal | 10 tahun | anonimisasi identitas, angka tetap |
     | Log audit | 10 tahun untuk audit keuangan; 5 tahun lainnya | hapus |
     | Kasus BK, kesehatan, disabilitas (data spesifik) | 5 tahun setelah siswa keluar | hapus |
     | Biometrik (sidik jari, wajah) | selama aktif + 30 hari | hapus template |
     | Pelamar tidak diterima, pendaftar PPDB tidak diterima | 1 tahun | hapus |
     | Log aplikasi/akses teknis | 90 hari | hapus |
  2. **Permintaan penghapusan** subjek data: dicatat, diverifikasi, dieksekusi sebagai **anonimisasi** bila ada kewajiban simpan hukum, **hapus fisik** bila tidak. Status dan alasan dilaporkan ke peminta.
  3. Data spesifik (biometrik, kesehatan, BK, anak) memerlukan **persetujuan eksplisit** yang dicatat, dan dienkripsi di tingkat kolom atau disimpan terpisah.
  4. Penghapusan dijalankan scheduler (WP-3.5) dengan jejak audit; cadangan (backup) mengikuti masa paling lama 35 hari agar penghapusan efektif.

## D-08 — Lisensi dan fitur mobile
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**:
  1. Lisensi **per fitur** (entitlement), diperiksa **di server** pada setiap request; klien hanya menyembunyikan menu.
  2. Fitur tambahan dikirim sebagai **SDUI deklaratif**: JSON yang hanya merangkai komponen yang sudah ada di biner (daftar, form, detail, persetujuan, grafik). **Tidak mengunduh kode eksekusi** baru.
  3. OTA `expo-updates` hanya untuk perbaikan dalam lingkup fitur yang sudah ditinjau toko; perubahan fungsi besar lewat rilis toko.
  4. **Tidak ada pembelian di dalam aplikasi**; lisensi dijual ke lembaga di luar aplikasi (kontrak/web), sesuai pengecualian layanan untuk organisasi pada kebijakan App Store dan aturan Google Play untuk aplikasi B2B. Aplikasi tidak menampilkan harga atau tautan pembelian.
- **Alasan**: memenuhi permintaan "superadmin mengatur fitur tambahan" tanpa melanggar larangan mengunduh kode yang mengubah fungsi aplikasi.
- **Terlaksana (WP-9.2)**: manifest SDUI deklaratif JSON di inti ditandatangani JWS EdDSA dan diverifikasi klien terhadap JWKS; aksi dibatasi allowlist manifest dan tetap diotorisasi server; cache bootstrap berversi + ETag/TTL + fallback offline; tinjauan keamanan/kebijakan toko di `docs/07-deployment/mobile-security-review.md`.

## D-09 — Model database tenant
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: satu database PostgreSQL per instance; skema per modul (`m_<modul>`), RLS per tenant dengan role non-owner dan `FORCE`. Pelanggan yang butuh isolasi fisik (yayasan besar, persyaratan regulasi) diberi **instance sendiri** (self-host atau instance khusus di SaaS), bukan banyak database dalam satu instance. Federasi (D-06) menghubungkan instance.
- **Alasan**: satu jalur kode, satu runner migrasi, pengoperasian sederhana; isolasi fisik tetap tersedia tanpa kompleksitas routing multi-database.
- **Terlaksana (WP-1.5)**: role `edutren_app` (DML, `NOBYPASSRLS`) untuk `DATABASE_URL`; `edutren_migrator` (pemilik skema) untuk `MIGRATION_DATABASE_URL`; `FORCE ROW LEVEL SECURITY` pada semua tabel ber-RLS. Konteks tenant diisi per checkout koneksi dari klaim JWT (`tenant_scope` → `app.current_*`), rute publik memakai `public_scope` (baca lintas tenant yang disengaja), dan migrasi berjalan di scope bypass karena migrator tetap tunduk `FORCE`.

## D-10 — Distribusi modul
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: tingkat 0/1 sebagai paket `.deb` di repositori apt Edutren yang ditandatangani (kunci dipasang via `signed-by`); tingkat 2 sebagai image OCI bertanda tangan. Manifest modul tetap otoritatif dan diverifikasi gateway sebelum aktivasi. Kunci penandatanganan disimpan offline/HSM; kunci subkey untuk CI dengan masa berlaku terbatas.
- **Rujukan**: 11 §6.4.

## D-11 — Platform target
- **Status**: DIPUTUSKAN (pemilik). Produksi hanya Ubuntu LTS dan Debian stabil (systemd). Windows hanya pengembangan/demo.

## D-12 — `frontend/edutren/`
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: dihapus di WP-0.1 setelah diarsipkan (`.tar.zst` di luar repo). Terverifikasi 2026-12-09: bukan anggota workspace (`frontend/package.json` hanya `apps/web`, `apps/fumadocs`, `packages/*`) dan tidak dirujuk berkas apa pun di `apps/`/`packages/`.

## K-01 — Rahasia `.env`
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: karena tidak dapat dipastikan tidak pernah dibagikan, **anggap bocor**: rotasi `JWT_ACCESS_SECRET`, `JWT_REFRESH_SECRET`, dan kata sandi DB di WP-0.1. Dampak: semua pengguna login ulang di lingkungan dev — dapat diterima.

## K-06 — Cakupan `ModuleCode::Academic`
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: tetap **satu modul** `academic` dengan **profil per rumpun** (formal, pesantren/diniyah, non-formal, PT) yang ditentukan jenis lembaga. Fitur khusus PT yang punya integrasi eksternal atau siklus rilis sendiri tetap modul terpisah (sudah: `pddikti_connector`, `repository`, `journal`, `quality_assurance`, `lppm`).
- **Alasan**: konsep inti (rombel/kelas, mata pelajaran/kuliah, nilai) sama; memecah menjadi dua modul menggandakan kode dan data.
- **Penegasan WP-3.2 (2026-12-15)**: keputusan berlaku; tidak ada `ModuleCode::HigherEd`, tidak ada migrasi data. Rute `/higher_ed` tetap digerbang `ModuleCode::Academic`, dan perbedaan rumpun dilayani `RuntimeProfile`/kategori lembaga. T-120 ditutup oleh catatan ini.

## K-27 — Kapabilitas platform dan batas keterlambatan registri modul
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: kebutuhan antar modul yang tidak berupa dependensi kode dinyatakan sebagai kapabilitas (`provides`/`requires`) di manifest; penyedianya modul `kind: platform` (`files`, `notifications`, `payments_gateway`, `webhooks`) yang tidak punya rute/tabel sendiri. Kapabilitas `optional` yang belum punya penyedia **menyembunyikan fitur**, bukan menggagalkan pemasangan. Status modul per ruang kerja disiarkan lewat `pg_notify` + cache TTL 5 detik: perubahan di instance lain wajib terlihat ≤ 5 detik.
- **Alasan**: memisahkan "butuh modul X" (dependensi, memblokir) dari "butuh kemampuan Y" (kapabilitas, dapat diganti penyedia); TTL 5 detik menjadi jaring bila NOTIFY terlewat saat koneksi listener putus.

## K-28 — Matriks kecocokan modul dengan jenis lembaga
- **Status**: REKOMENDASI (delegasi); perlu persetujuan pemilik produk sebagaimana dokumen 08 §3.3
- **Isi**: `applies_to` tiap modul mengikuti matriks dokumen 08 §3.3: lima modul PT (`journal`, `lppm_activities`, `pddikti_connector`, `quality_assurance`, `repository`) hanya `HIGHER_ED`; `teaching_modules` tidak untuk PT; `student_affairs` untuk formal dan PT; `boarding` menuntut kapabilitas `boarding`; `industry` menuntut `vocational`. Label `fit` per kategori (`required` untuk modul inti, `recommended` untuk modul lazim, `optional`, `hidden`) dipakai untuk urutan katalog, bukan untuk memblokir.
- **Alasan**: aturan keras (lingkup, kategori, jenis, kapabilitas) mencegah modul PT terpasang di sekolah formal dan sebaliknya; label memberi rekomendasi tanpa memaksa. Perubahan matriks cukup di `tools/analysis/gen_module_manifests.py` (regenerasi manifest), tanpa menyentuh kode Rust.

## K-29 — Grup modul dan operasi siklus hidup
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: komposisi grup (`core_module_groups` + anggota wajib/opsional, `kind` `BUNDLE`/`SUITE`) adalah **data** yang dapat diubah tanpa kompilasi ulang dan disaring mesin kecocokan (K-28) saat dipasang; setiap perubahan status modul menulis satu baris `core_module_operations` (langkah, hasil, pelaku, galat) dan satu audit domain. Pemasangan grup bersifat all-or-nothing dalam satu transaksi; pencopotan grup melewati anggota yang masih dibutuhkan dan melaporkannya. Operasi modul per ruang kerja diserialkan dengan advisory lock sesi database. Endpoint `/apps/bundle/install` (T-282) tetap "sebisanya" karena bersifat saran, bukan operasi grup.
- **Alasan**: memisahkan data (komposisi grup) dari kode membuat publisher dan superadmin dapat menyesuaikan paket per instalasi; mencatat setiap operasi memenuhi T-070 tanpa bergantung pada `module_guard` yang tidak menjangkau rute inti; transaksi tunggal mencegah status setengah jadi.

## K-30 — Scheduler ber-kunci DB dan kanal notifikasi
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: job berkala disimpan di `core_scheduled_jobs`; klaim memakai `FOR UPDATE SKIP LOCKED` + lease `locked_until`, jadi dua instance tidak menjalankan job yang sama dan instance yang mati kehilangan kuncinya setelah lease habis. Definisi job berasal dari `JobRegistry` di proses (inti + registrasi gateway/modul); `sync_definitions` tidak menimpa `cron`/`enabled` yang diubah operator. Cron ditulis 5 kolom gaya Unix dan dievaluasi **UTC** (zona lembaga hanya untuk aritmetika tanggal). Setiap job menerima `now` eksplisit agar dapat diuji dengan jam tetap; kegagalan dicatat di `core_job_runs` dan diulang dengan backoff eksponensial 1 menit–1 jam. Notifikasi memakai satu tabel in-app dengan `dedupe_key`, preferensi per pengguna per ruang kerja, dan pengiriman email/push lewat `core_integration_outbox` target `notifications` (retry/dead-letter T-030). Kanal yang belum dikonfigurasi dilewati tanpa galat.
- **Alasan**: kunci di database membuat profil SaaS (banyak instance) aman tanpa koordinator tambahan; cron UTC menghindari ambiguitas DST/`TZ=` yang tidak didukung crate; menaruh notifikasi di outbox menyatukan kebijakan percobaan ulang dengan integrasi lain, bukan menulis worker kedua.

## K-31 — Driver runtime modul dari penempatan, bukan kode modul
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: setiap layanan modul punya `runner` di `core_module_placements`: `EMBEDDED` (ikut proses inti), `PROCESS` (anak proses gateway yang diawasi), `CONTAINER` (Podman rootless lewat `edutren-agent`, T-295), atau `REMOTE` (node lain lewat `base_url`). Tanpa baris berarti `PROCESS` di mode sidecar dan `EMBEDDED` di mode embedded; `EMBEDDED` tidak boleh dipilih lewat API penempatan karena ditentukan `EDUTREN_MODULES`. Baris `REMOTE` wajib punya `base_url`; runner lokal wajib tanpa `base_url` (dijaga CHECK di database dan validasi API). Anak proses dihidupkan ulang dengan backoff 1 dtk–60 dtk (maks 5 percobaan) lalu ditandai `FAILED` dengan alasan; status pengawasan disimpan di memori proses (`AppState.runners`) dan hanya driver `REMOTE`/`CONTAINER` yang statusnya persisten di tabel. Driver `CONTAINER` menolak dengan `MODULE_RUNNER_UNSUPPORTED` sampai T-295.
- **Alasan**: kriteria T-292 menuntut modul yang sama bisa pindah `Process` → `Remote` hanya dengan mengubah data penempatan; memisahkan pilihan driver dari kode modul menjaga rute, guard, dan manifest tetap satu sumber. Supervisi di gateway adalah jembatan sampai unit systemd (T-304) menggantikannya, sehingga kegagalan modul tidak lagi diam-diam mati.

## K-32 — Registry migrasi modul dan pemetaan `legacy`
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: migrasi inti tetap di `backend/migrations/` dan dijalankan `sqlx::migrate!` saat start; migrasi modul dibaca dari `<EDUTREN_MODULES_DIR>/migrations/<module_id>/*.sql` saat start, satu transaksi per berkas, di bawah `pg_advisory_lock` per modul, dan dicatat di `core_module_migrations (module_id, version, name, checksum, legacy, applied_at, execution_ms)`. Nama berkas wajib `NNNN_nama.sql` (angka > 0); checksum SHA-256 yang berbeda untuk versi yang sudah tercatat ditolak `409 MODULE_MIGRATION_CHECKSUM` — perubahan skema harus versi baru. Migrasi inti yang sudah berjalan dicatat `legacy = TRUE` dan dipetakan ke modul pemilik tabelnya menurut manifest `data.tables` (seri → id modul terkecil, tanpa tabel dikenal → `core`).
- **Alasan**: kriteria T-221 menuntut checksum dan kunci per modul tanpa memindahkan 59 migrasi lama secara fisik (P6/P7 dokumen 10 belum dijalankan); memetakan lewat manifest menjaga satu sumber kepemilikan tabel. Tabel `core_module_migrations` menyimpan metadata platform tanpa kolom scope, jadi tidak ber-RLS.
- **Rujukan**: 10-database-modularity-plan §7/§9 (P1, P7), `docs/1797362624_WP52_MIGRASI_MODUL_TEMPLATE_RLS.md`.

## K-33 — Format arsip modul dan kebijakan hapus permanen
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: arsip data modul memakai NDJSON berversi `edutren-archive/1`: baris pertama manifest (`format`, `module`, `scope_type`, `scope_id`, `exported_at`, daftar `{name, rows, sha256}`), baris berikutnya `{"table", "rows"}`; checksum SHA-256 seluruh isi disimpan bersama arsip. Impor memverifikasi format, checksum tiap tabel, dan ruang kerja setiap baris lebih dulu, lalu menulis `ON CONFLICT DO NOTHING` (idempoten). Hapus permanen hanya boleh setelah ada arsip modul pada ruang kerja itu, dijalankan dari konteks yayasan/superadmin, dan tidak menyentuh tabel di luar `uninstall.protected_tables`/daftar tabel modul. Isi arsip disimpan di `core_tenant_archives` (RLS + FORCE) sampai file service tersedia.
- **Alasan**: dokumen 09 §7 sudah menetapkan NDJSON berversi dan hook `export`/`purge`; checksum per tabel membuat impor dapat menolak arsip rusak tanpa membandingkan seluruh basis data, dan menyimpan arsip di DB menghindari ketergantungan file service yang belum ada (T-046). Menolak purge dari token lembaga menjaga BR-ORG-01 (yayasan pemilik kebijakan penghapusan).
- **Rujukan**: 09-module-manifest-spec §7/§8 butir 8–9, `docs/1797365554_WP54_ARSIP_PURGE_IMPOR.md`.

## K-34 — Pengikatan domain ber-target dan validasi Host
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: `core_domain_bindings` menjadi sumber perutean berbasis Host (target `WORKSPACE`/`GROUP`/`MODULE`, `hostname`+`path_prefix` unik global, satu `is_primary` per target); `core_workspace_domains` hanya arsip historis dan di-backfill saat migrasi. Prioritas resolusi: `path_prefix` terpanjang lalu MODULE > GROUP > WORKSPACE. Hanya binding `VERIFIED` yang dilayani. Token hanya sah pada Host milik ruang kerjanya (`403 HOST_CONTEXT_MISMATCH`); konteks yayasan induk boleh membuka domain lembaganya, superadmin dikecualikan, host tak dikenal tidak mengikat. Cache resolver TTL 5 detik. Verifikasi domain kustom lewat TXT `_edutren-verify.<host>` atau CNAME `<token>.<tujuan>`, diperiksa via DNS-over-HTTPS; reverse proxy wajib memanggil `/api/v1/internal/domain-ask` sebelum menerbitkan sertifikat.
- **Alasan**: blueprint §6.2–6.4 menetapkan prioritas modul > grup > ruang kerja dan validasi token terhadap Host untuk mencegah token lembaga A dipakai di domain lembaga B (NFR-SEC-02). Menyimpan binding di DB (bukan hanya config) membuat perubahan efektif ≤ 5 detik lewat TTL, tanpa deploy ulang. DoH dipilih karena runtime container sering tidak punya resolver lokal.
- **Rujukan**: `08-modular-platform-blueprint.md` §6.2–6.4, `docs/1797366476_WP61_DOMAIN_BINDING_DAN_RESOLVER_HOST.md`.

## K-10 — Gateway pembayaran VA/QRIS
- **Status**: DIPUTUSKAN (delegasi) untuk arsitektur; implementasi WP-10.2 (2026-12-16): port netral `PaymentGateway` di `mod-invoicing` + adapter `HmacSandboxGateway` (HMAC-SHA256 atas body mentah, env `EDUTREN_PAYMENT_GATEWAY_PROVIDER`/`EDUTREN_PAYMENT_GATEWAY_SECRET`, tanpa secret callback ditolak), tabel `mod_invoice_payment_charges` (idempoten per `(scope_id, idempotency_key)` dan `(provider, provider_ref)`), `POST /invoicing/{id}/gateway-charge` wajib kapabilitas `payments.gateway`, webhook publik `POST /api/v1/public/payments/webhook` mencatat pembayaran + audit domain, job harian `invoicing.gateway_reconcile`. Pemilihan penyedia PJP berizin BI + E2E sandbox penyedia nyata BELUM (keputusan bisnis/akun penyedia); adapter sandbox + simulasi webhook lokal sudah diuji.
- **Isi**: port `PaymentGateway` netral penyedia di modul `invoicing` (buat tagihan VA/QRIS, verifikasi callback bertanda tangan, rekonsiliasi). Callback idempoten berdasarkan ID transaksi penyedia, diverifikasi tanda tangan/IP, dicatat ke outbox. Penyedia yang memenuhi syarat: berizin Bank Indonesia sebagai PJP dan mendukung VA + QRIS (mis. Midtrans, Xendit, DOKU). Kredensial per yayasan/lembaga disimpan terenkripsi.

## K-19 — Akses kasus BK
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**:
  1. Detail kasus hanya dapat dibaca **konselor penanggung jawab** dan **koordinator BK** lembaga.
  2. **Wali kelas** (relasi aktual: `homeroom_employee_id` di rombel `PRIMARY_HOMEROOM`, dibaca lewat port modul academic) hanya melihat **status rujukan dan ringkasan tindak lanjut**, kecuali konselor memberi akses per kasus.
  3. Kepala sekolah/yayasan hanya **statistik agregat** tanpa identitas.
  4. Wali/orang tua sesuai `share_with_guardian` (sudah ada).
  5. Tambahan skema (migrasi baru): `counselor_user_id` pada `bk_cases` dan tabel `bk_case_access (case_id, user_id, granted_by, granted_at, expires_at)`. Setiap baca detail dicatat audit.
- **Asumsi pelaksanaan (WP-2.3, 2026-12-10)**: "koordinator BK" = admin lembaga (izin `Manage`) atau peran ber-izin `CounselingRead` yang kodenya memuat `KOORDINATOR`/`COORDINATOR` (mis. `KOORDINATOR_BK`), sampai ada peran granular (WP-5.x). Wali kelas membaca daftar siswa rombel induk lewat port `mod_academic::homeroom_student_ids`, bukan SQL ke tabel `edu_*`.

## K-20 — Representasi denda
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: `BIGINT fine_amount_minor` (konsisten dengan seluruh uang di sistem). Expand–migrate–contract: tambah kolom baru, isi dari `NUMERIC(12,2)` × 100, alihkan kode, hapus kolom lama di tugas CONTRACT. DTO `f64` diganti `i64`.

## K-21 - Tarif BPJS dan PPh 21
- **Status**: DIPUTUSKAN (delegasi); implementasi WP-10.1 selesai (2026-12-16). Verifikasi nilai tarif resmi ke sumber primer BELUM dilakukan karena jaringan terbatas; tarif diisi admin per ruang kerja beserta `source`, berlaku-tanggal, dan disalin ke `mod_payslips.rate_snapshot`.
- **Isi**: tarif disimpan sebagai **data berlaku-tanggal** (`effective_from`, `effective_to`, sumber regulasi) yang dapat diperbarui admin tanpa rilis kode: PPh 21 skema TER (PP 58/2023, PMK 168/2023) dan BPJS Kesehatan/Ketenagakerjaan (JHT, JP, JKK per kelas risiko, JKM) beserta batas atas upah yang berubah berkala. Perhitungan menyimpan **salinan tarif yang dipakai** di setiap slip agar histori tidak berubah. Test memakai contoh perhitungan resmi DJP/BPJS; tanpa konstanta tarif keras di kode.

## K-22 — Pemilik profil orang pada lembaga `MANAGED`
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: profil `core_persons` **dimiliki lembaga** tempat orang itu terdaftar (pengendali data). Yayasan mendapat akses lewat `core_person_links` dan Sharing Gateway sesuai perjanjian berbagi data. Bila lembaga keluar dari yayasan, tautan dicabut dan data tetap utuh di lembaga.
- **Alasan**: konsisten dengan D-06 (keluar tanpa kehilangan data) dan prinsip minimisasi UU PDP; tidak perlu memindah kepemilikan saat bergabung/keluar.

## K-23 — Entitas orang
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: Opsi B — `core_persons` di inti + `person_roles` (siswa, pegawai, wali, alumni) + `core_person_links` untuk menautkan identitas yang sama antarlembaga saat bergabung yayasan (pencocokan NIK + konfirmasi manual, tanpa penggabungan otomatis).
- **Rujukan**: 10-database-modularity-plan §4.

## K-24 — NIK sebagai kunci orang lintas modul
- **Status**: DIPUTUSKAN (permintaan pemilik, 2026-12-11)
- **Isi**: setiap akun (`core_users.nik`, unik, 16 digit) wajib ber-NIK mulai dari setup, undangan, dan pendaftaran PPDB. NIK menautkan akun ke `core_persons`; modul yang butuh identitas orang boleh mengirim `full_name` kosong lalu nama diisi dari akun pemilik NIK (`edutren_person_name`), dan menolak dengan `NAME_REQUIRED` bila keduanya kosong. NIK tidak dapat diubah dari UI.
- **Alasan**: satu orang satu identitas; modul tidak menanyakan ulang nama/NIK dan admin dapat mencari pengguna lewat NIK. Akun lama dibiarkan `NULL` sampai dilengkapi admin (tidak memblokir login).

## K-25 — Dependensi manifest memakai target dokumen 09 §9
- **Status**: REKOMENDASI (delegasi)
- **Isi**: `dependencies.requires/recommends` pada manifest hasil T-215 mengikuti tabel target dokumen 09 §9, bukan `ModuleCode::depends_on` di kode. Selisih 8 modul (`accounting`, `letters`, `payroll`, `pos`, `student_affairs`, `teaching_modules`, `time_off`, `wallet`) dicetak generator. Perilaku runtime belum berubah karena registri masih konstanta sampai WP-3.2/T-210; saat itu `depends_on` diselaraskan ke manifest.
- **Alasan**: dokumen 09 sudah menetapkan prasyarat sebenarnya (mis. `expenses` butuh `approvals`, `time_off` cukup `employees`); menyimpang tanpa catatan akan membuat manifest dan kode saling bertentangan.
- **Rujukan**: 09-module-manifest-spec §9, `docs/1797340069_WP31_MANIFEST_PAKET_KONFORMANSI.md`.

## K-26 — Tanda tangan paket/index modul wajib (T-125)
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: paket `.pmod` dan `index.json` selalu dapat ditandatangani (Ed25519) dan diverifikasi offline oleh `edutren_pack.py`. Gateway **wajib** punya `EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY`: tanpa kunci, pemasangan modul ditolak `409 MODULE_ARTIFACT_PUBLIC_KEY_MISSING`, dan `index.json.sig` yang tidak ada/tidak cocok ditolak `MODULE_INDEX_SIGNATURE_MISSING`/`MODULE_INDEX_SIGNATURE_INVALID`. Jalur checksum `.sha256` dari origin yang sama dihapus (checksum tidak membuktikan apa pun bila origin disusupi). Agen juga menolak artefak yang tidak tercantum di katalog bertanda tangan.
- **Alasan**: kriteria T-125 adalah "artefak dengan checksum benar tetapi tanpa tanda tangan sah ditolak"; membiarkan fallback membuat kriteria itu tidak pernah terpenuhi. Instalasi baru wajib mengisi kunci publisher lewat `edutren-server install` (variabel sudah ditulis ke berkas env, tinggal diisi).
- **Rujukan**: 09-module-manifest-spec §5, `docs/1797340069_WP31_MANIFEST_PAKET_KONFORMANSI.md`, `docs/1797354571_WP42_AGENT_DAN_UNIT_SYSTEMD.md`.

## K-35 — SSO: IdP OIDC minimal di inti + klien IdP eksternal (T-247/T-240–T-243)
- **Status**: DIPUTUSKAN (delegasi, hasil spike T-247)
- **Isi**: penyedia OIDC hidup di inti (edutren-core/src/sso.rs), bukan modul yang dapat dicopot; modul sso nanti hanya UI pengelolaan. Cakupan sempit: Authorization Code + PKCE, discovery, JWKS EdDSA dengan kid, token, userinfo, logout. Klien hasil auto-daftar domain tidak punya secret ⇒ **publik** ⇒ wajib PKCE S256 (native redirect edutren:///edutren-<slug>://); plain hanya untuk klien rahasia. IdP eksternal (Google/Microsoft) memakai kebijakan per ruang kerja di DB, rahasia provider hanya di env, state HS256 10 menit, tiket login sekali pakai 120 dtk di core_sso_login_tickets, dan EDUTREN_SSO_UPSTREAM_BASE_URL untuk mengarahkan endpoint ke IdP uji (CI offline).
- **Alasan**: identitas Edutren kontekstual; IdP terpisah memerlukan lapisan pemetaan kedua yang harus diaudit. Tidak ada ketergantungan kripto baru (jsonwebtoken EdDSA, 
ing, sha2, ase64 sudah dipakai).
- **Rujukan**: docs/1797367000_WP62_SSO_SPIKE_DAN_PENYEDIA_OIDC.md §1, §3.

## K-36 — Kredensial integrasi: API key dan MFA (T-244/T-246)
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: (1) Akun layanan selalu terikat satu ruang kerja, kunci berbentuk pk_<24 byte heksadesimal> yang **hanya hash SHA-256** disimpan, nilai mentah tampil sekali saat dibuat/dirotasi; rotasi mencabut kunci lama dalam transaksi yang sama; peran ber-izin manage (admin) ditolak sehingga integrasi tidak pernah mendapat hak admin. (2) MFA bersifat opsional: TOTP RFC 6238 (6 digit, 30 dtk, toleransi ±1 langkah) + 8 kode pemulihan sekali pakai; kebijakan wajib per peran disimpan per ruang kerja (core_mfa_role_policies, RLS). Login yang butuh MFA mengembalikan mfa_challenge (JWT 5 menit, purpose=mfa) alih-alih sesi; tantangan yang sama menjadi bukti pendaftaran pertama agar tidak ada jalan buntu.
- **Alasan**: integrasi tidak boleh menjadi akun admin bayangan, dan pengguna yang diwajibkan MFA harus tetap bisa masuk. Kerahasiaan TOTP disimpan di server karena tidak ada KMS di profil lite; kode pemulihan di-hash agar kebocoran tabel tidak langsung memberi akses.
- **Celah yang diterima**: kebijakan MFA hanya diperiksa saat login (sesi aktif tidak diputus), dan klien mobile belum punya layar MFA.

## K-37 — Berbagi data: katalog dari manifest, kebijakan dua sisi, gateway pemilik (T-250–T-252)
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: (1) `sharing.datasets` dideklarasikan di `tools/analysis/gen_module_manifests.py` (manifest dibangkitkan) dan dibaca `module_catalog::sharing_datasets()`; read model tetap di kode gateway. (2) Kebijakan `core_sharing_policies` ber-RLS+FORCE, berlaku hanya setelah **kedua sisi** menyetujui, dapat dicabut sepihak dan berlaku seketika; pasangan kebijakan hanya dari relasi yayasan–lembaga `ACTIVE` (bukan body). (3) `GET /api/v1/shared/{dataset}` membaca baris pemilik dalam satu transaksi `begin_system_tx` dengan predikat scope eksplisit, menerapkan masker/agregasi, dan menulis `core_sharing_access_log` append-only; tanpa kebijakan aktif → 404 `SHARING_POLICY_NOT_FOUND` tanpa menyebut pemilik. (4) Akses antar-lembaga hanya lewat yayasan (dua rantai: pemilik→yayasan→penerima) dengan mode tersempit dan masker gabungan. (5) JSON lama `core_foundation_institution_links.sharing_policy` dimigrasikan sebagai kebijakan READ yang kedua persetujuannya sudah terisi.
- **Alasan**: data milik ruang kerja asalnya (D-06/BR-ORG-05) sehingga otorisasi harus di sisi pemilik, bukan di query pemanggil; penolakan 404 mencegah enumerasi dataset/pemilik.
- **Celah yang diterima**: gateway tanpa paginasi (`LIMIT 500`), filter baris hanya di mode READ, read model baru empat dataset prioritas, log akses belum punya retensi.
- **Rujukan**: docs/1797368000_WP71_KATALOG_DATASET_KEBIJAKAN_DUA_SISI_GATEWAY.md.

## K-38 — Gabung/lepas yayasan: preflight, tautan identitas, pencabutan kebijakan (T-255)
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: (1) Preflight `GET /organization-links/{id}/preflight` boleh dipanggil sejak `PENDING_INSTITUTION` dan melaporkan modul kedua lingkup, prasyarat yang diwarisi (`inheritable`) vs konflik, domain, serta ringkasan identitas; kebijakan berbagi dinyatakan mulai `OFF`. (2) Rekonsiliasi identitas membuat `core_person_links` ber-RLS tanpa memindahkan `core_persons.owner_*`: NIK+tanggal lahir sama → `CONFIRMED`, tanggal lahir berbeda → `PROPOSED`, nama berbeda → anomali; NIK dimasker di laporan; idempoten. (3) `detach` mencabut semua `core_sharing_policies` pasangan lembaga–yayasan di kedua arah dalam transaksi yang sama; data tetap milik lembaga (BR-ORG-05).
- **Alasan**: lembaga harus dapat memeriksa dampak sebelum menyetujui, dan kepemilikan data tidak boleh berubah hanya karena relasi organisasi berubah.
- **Celah yang diterima**: belum ada endpoint konfirmasi/tolak tautan `PROPOSED`; preflight belum memeriksa benturan merek; UI preflight/rekonsiliasi belum dibuat.
- **Rujukan**: docs/1797369000_WP72_PREFLIGHT_REKONSILIASI_DAN_DESAIN_MODUL_YAYASAN.md.

## K-39 — Federasi lintas instance: registry peer, hibah per ruang kerja, baca dari sisi pemilik (T-253)
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: (1) Modul ederation menyimpan registry peer di ed_peers (tanpa kolom tenant, hanya hash SHA-256 kunci) dan hibah di ed_dataset_grants ber-RLS+FORCE dengan pemilik owner_scope_type/owner_scope_id diambil dari token, bukan badan permintaan. (2) Peer masuk lewat POST /api/v1/public/federation/{dataset} dengan header peer+kunci (bukan JWT pengguna), membaca lewat transaksi sistem dengan predikat pemilik eksplisit dari hibah, lalu menulis ed_access_log. (3) Mode mengikuti peringkat AGGREGATE < READ; masker selalu disaring ke dataset maskable; 
ow_filter tidak diterima dari peer. (4) Kunci keluar instance hanya dari env EDUTREN_FEDERATION_PEER_ID/EDUTREN_FEDERATION_KEY. (5) Pencabutan peer/hibah berlaku pada permintaan berikutnya tanpa sinkronisasi.
- **Alasan**: kepemilikan data tidak boleh berpindah karena federasi (BR-ORG-05), dan nilai yang disusun menjadi SQL (
ow_filter) tidak boleh berasal dari instance lain.
- **Celah yang diterima**: belum ada uji dua host sungguhan (menunggu T-290 B), hasil pull belum diletakkan di tabel lokal, belum ada pembatasan laju per peer, dan formulir daftar/rotasi peer belum ada di UI.
- **Rujukan**: docs/1797370000_WP73_FEDERASI_LINTAS_INSTANCE.md.

## K-40 — Komponen baku tetap di kit yang sudah dipakai, token di `@edutren/ui` (T-260/T-264)
- **Status**: DIPUTUSKAN (delegasi)
- **Isi**: (1) `frontend/packages/ui` menyimpan token desain (`src/tokens.css`, diekspor sebagai `@edutren/ui/tokens.css`) dan tiga state (kosong/memuat/gagal) + `ContextSwitcher`. (2) Komponen baku lain (DataTable, StatusBadge, Timeline, Dialog/ConfirmDialog, FieldInput, FileInput, EntityPicker, ActionDialog, pencarian+saringan renderer) tetap pada berkas kanoniknya di `apps/web/src/lib` (kit `lib/demo/ui` + `lib/app`) dan dipetakan satu nama satu berkas di `ui-conformance.test.ts`. (3) Uji konformansi UI memakai `bun test` statis (tanpa DOM); uji render/axe ditunda sampai ada keputusan menambah dependensi uji.
- **Alasan**: kit itu sudah dipakai seluruh rute nyata; memindahkannya ke paket berarti menggandakan ~30 komponen dan mengubah ratusan baris impor tanpa satu pun perilaku baru, sedangkan yang dijaga T-260/T-264 adalah satu sumber token, kontrak komponen, dan gerbang CI — bukan lokasi berkas.
- **Celah yang diterima**: komponen tidak tinggal di satu paket bersama; uji aksesibilitas bersifat statis, belum memakai axe-core/DOM; berkas uji dikecualikan dari `svelte-check` karena `bun-types` belum terpasang.
- **Rujukan**: docs/1797371000_WP81_SISTEM_DESAIN_DAN_RENDERER_SKEMA.md.

## K-41 - Keuangan M10: jurnal otomatis, Single Invoice, gateway sandbox, POS harga master (T-044/T-045/T-046/T-092)

- **Status**: DIPUTUSKAN (implementasi WP-10.2, 2026-12-16).
- **Isi**:
  1. **Jurnal (T-092)**: engine di `edutren-shared/src/journal.rs` (`post_journal_in_tx`, `reverse_source_journal_in_tx`), idempoten per `(scope_type, scope_id, source_type, source_id)` dengan `mod_journal_sources` + advisory lock; pemetaan kunci `CASH`, `WALLET_LIABILITY`, `REVENUE`, `EXPENSE`, `SALARY_EXPENSE`, `SALARY_PAYABLE`, `TAX_PAYABLE` di `mod_journal_account_mappings` (`GET/POST /accounting/mappings`, `FinanceRead`/`FinanceWrite`); pemetaan belum lengkap menghasilkan `Ok(None)` tanpa menggagalkan transaksi sumber. Hook: `invoice_payment`, `invoice_credit_note`, `wallet_topup`, `pos_sale` (balik saat void), `expense_claim`, `payroll_run` (debit `SALARY_EXPENSE` bruto, kredit `SALARY_PAYABLE` neto + `TAX_PAYABLE` potongan).
  2. **Single Invoice (T-044)**: tagihan induk `FOUNDATION` + anak `INSTITUTION` + `mod_invoice_allocations` (unik per induk+lembaga, total wajib sama); pembayaran induk idempoten dipecah ke anak (kunci `SPLIT:{payment_id}:{child_id}`) dan dijurnal per unit; identitas siswa divalidasi lewat port `people::student_person_in_foundation`; siswa/lembaga anak harus milik yayasan. Rincian desain di `docs/1797410000_WP102_JURNAL_TAGIHAN_INDUK_GATEWAY_POS.md`.
  3. **Gateway (T-045)**: lihat K-10 di atas; port netral + adapter sandbox HMAC; webhook publik idempoten per `(provider, provider_ref)` dan beraudit eksplisit karena tidak melewati `module_guard`.
  4. **POS & inventory (T-046)**: `mod_inventory_items.price_minor` + `PATCH /inventory/items/{id}/price` (`FinanceWrite`); saat `inventory` aktif POS wajib `item_id` dan memakai nama/harga master, override hanya `StoreManage`; tanpa inventory wajib `item_name` + `price_minor`; void lewat approval `pos/POS_VOID` (kategori `pos` bawaan) dengan handler outbox `"pos"` yang mengembalikan stok, refund dompet (`REVERSAL`), dan membalik jurnal dalam satu transaksi.
- **Celah yang diterima**: penyedia PJP nyata + E2E sandbox penyedia; piutang tagihan terbit, debit/auto-debit dompet, persediaan, penyusutan belum dijurnal; laporan konsolidasi `accounting` lewat gateway dan PPDB bersama (§4.8 butir 4-5) belum ada.
- **Rujukan**: `docs/1797410000_WP102_JURNAL_TAGIHAN_INDUK_GATEWAY_POS.md`, WP-7.2 `docs/1797369000_WP72_PREFLIGHT_REKONSILIASI_DAN_DESAIN_MODUL_YAYASAN.md` §4.6-§4.8.

## K-42 — Remedial akademik dan sinkron nilai CBT/LMS (T-053)
- **Status**: DIPUTUSKAN (implementasi WP-10.3, 2026-12-16).
- **Isi**:
  1. **Kebijakan remedial** pada `grd_components.remedial_policy` (kanonik `HIGHEST`/`CAPPED_KKM`/`AVERAGE`; alias `HIGHEST_SCORE`/`CAPPED_AT_KKM` dinormalkan saat komponen dibuat): `HIGHEST` = nilai tertinggi seluruh percobaan; `CAPPED_KKM` = bila nilai asli pertama `>= kktp` ambil tertinggi, selain itu `min(tertinggi, kktp)`; `AVERAGE` = rata-rata seluruh percobaan dibulatkan 2 desimal. Nilai akhir disimpan di `grd_scores.score` (dibaca rapor); nilai asli tiap percobaan di `grd_remedial_logs.raw_score` (migrasi `000078`).
  2. **Jejak dan idempotensi**: setiap percobaan manual/eksternal dicatat di `grd_remedial_logs` dengan `source_type` (`MANUAL`/`CBT`/`LMS`) dan `source_id`; indeks unik parsial `(score_id, source_type, source_id)` membuat penilaian ulang sumber yang sama memperbarui `raw_score` lalu menghitung ulang tanpa menggandakan percobaan. Upsert manual bernilai sama dengan percobaan terakhir diabaikan.
  3. **Sinkron lintas modul**: `mod-cbt::submit_attempt` (source `CBT`, id attempt) dan `mod-elearning::grade_submission` (nilai ternormalisasi `score/max_score*100`, source `LMS`, id submission) memanggil port `mod_academic::sync_external_score_tx` dalam transaksi pemanggil. Komponen dicocokkan berdasarkan scope + `study_group_id` + `subject` (tanpa peka huruf); bila belum ada, sinkron dilewati tanpa menggagalkan penilaian.
- **Celah yang diterima**: kuis LMS belum punya soal/pengerjaan (G-04 `elearning`) sehingga baru nilai tugas yang tersinkron; penugasan remedial otomatis ke siswa belum ada; skor akademik masih `f64` di API.
- **Rujukan**: `docs/1797410400_WP103_SINKRON_CBT_LMS_REMEDIAL_RAPOR.md`.

## K-43 - Tingkat kepercayaan manifest ditegakkan di preflight dan runtime (T-297)
- **Status**: DIPUTUSKAN (implementasi WP-11.1, 2026-12-16).
- **Isi**:
  1. **Manifest**: `trust_tier` (0/1/2) wajib; `runtime` boleh memuat `isolation`, `data_access`, `resources`, `network`, `image`. Aturan: tingkat 0 boleh `embedded` hanya dengan `isolation: none`; tingkat 1 sidecar wajib `isolation`/`data_access`/`resources`; tingkat 2 wajib `isolation: container`, `data_access: api_only`, `image.reference` bersematan `@sha256:<64 hex>`, `network.egress_mode` `none`/`allowlist`, tanpa `sharing`.
  2. **Penegakan**: `POST /system/modules/packages/install` menolak manifest yang melanggar (`module_trust::validate`); `PUT /system/placements` menolak runner yang tidak cocok (`MODULE_TRUST_TIER_RUNNER`); layanan ber-`isolation: container` tidak pernah dijalankan `ProcessRunner` meski belum ada baris penempatan; `sidecar_env` tidak menyuntikkan `DATABASE_URL`/`DATABASE_MAX_CONNECTIONS` untuk tingkat 2 atau `api_only`.
  3. **Driver container** (T-295) tetap ditunda sampai host Linux Ubuntu 24.04+/Debian 13 dengan Podman rootless tersedia; `ContainerRunner` sengaja menolak `MODULE_RUNNER_UNSUPPORTED`.
- **Alasan**: modul tidak tepercaya tidak boleh menyentuh database langsung atau berjalan sebagai proses gateway; aturan yang sama harus dipakai preflight, penempatan, dan runtime agar tidak ada jalur lolos.
- **Celah yang diterima**: driver container dan verifikasi image bertanda tangan (T-298) belum ada; tingkat 1 `db_role` masih memakai kredensial DB gateway sampai role per modul (T-290 B) tersedia.
- **Rujukan**: `docs/1797418936_WP111_TINGKAT_KEPERCAYAAN_DAN_DRIVER_CONTAINER.md`.

## K-44 - WASM hanya untuk logika ekstensi read-only; gerbang pihak ketiga tetap tertutup (T-301/T-302)
- **Status**: DIPUTUSKAN (delegasi, hasil spike T-301, 2026-12-16).
- **Isi**:
  1. **Ruang lingkup**: WASM hanya untuk validator aturan, templat laporan, dan aturan turunan read-only. WASM bukan runner modul domain; modul yang butuh tabel/migrasi/transaksi tetap memakai runner yang ada.
  2. **Runtime acuan**: Wasmtime + Component Model dengan impor host buatan sendiri (`log`, `read-input`, `emit-output`; tanpa SQL/HTTP/berkas); `StoreLimits` + fuel/epoch; fallback interpreter untuk host dengan `MemoryDenyWriteExecute=yes`. Belum ada dependensi yang ditambahkan sampai gerbang T-302 dibuka.
  3. **Gerbang T-302**: delapan syarat (runner resmi, tingkat 2 teruji, tanda tangan/pencabutan, lisensi/hukum, model bisnis katalog, tinjauan keamanan, SDK/API berversi, persetujuan tertulis pemilik produk) harus lengkap dan ditandatangani sebelum modul pihak ketiga pertama diterima.
- **Alasan**: WASM memberi sandbox untuk logika kecil tanpa memberi jalan pintas ke database; membuka katalog sebelum keamanan dan rantai pasok siap akan memindahkan risiko ke operator sekolah.
- **Celah yang diterima**: prototipe berjalan di Node (WebAssembly inti), bukan Wasmtime/Component Model; fuel/epoch/RSS belum diukur; `ExtensionHost` belum dibuat.
- **Rujukan**: `docs/1797419000_WP112_SPIKE_WASM_GERBANG_PIHAK_KETIGA.md`.
