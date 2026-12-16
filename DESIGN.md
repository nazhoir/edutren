# Postren design direction

Arah visual untuk shell web Postren. Dokumen ini jadi rujukan keputusan UI, bukan daftar larangan.

## Identitas

Postren adalah alat kerja harian yayasan dan lembaga pendidikan. Antarmukanya harus terasa seperti alat administrasi yang rapi dan tenang, bukan like produk konsumen yang riuh. Pengguna membuka layar ini untuk menyelesaikan tugas, bukan untuk dikagumi.

Dial: **ENERGY 1 / RHYTHM 1 / MOTION 1**. Alasan: layar operasional dibaca berulang kali setiap hari, jadi hirarki yang stabil lebih penting dari kejutan visual.

## Warna

- Netral utama: slate (`#0F172A` untuk teks, `#F8FAFC` untuk latar, `#E2E8F0` untuk garis). Alasan: kontras teks tinggi dan latar tidak melelahkan saat dipakai seharian.
- Aksen tunggal: teal (`#0F766E` untuk aksi utama dan fokus, `#F0FDFA` untuk konfirmasi). Alasan: teal membedakan aksi dari teks tanpa menjadi dekorasi, dan warnanya sudah dipakai skema identitas merek di `core_mobile_brand_configs`.
- Status memakai teks, bukan warna saja. Alasan: pembaca butuh makna saat warna tidak tersedia.

Tidak ada gradien, glow, atau latar berpola. Alasan: tidak ada hierarki yang perlu dinyatakan dengan efek itu pada layar ini.

## Tipografi

Font sistem UI (`system-ui, -apple-system, "Segoe UI", sans-serif`). Alasan: Postren adalah aplikasi kerja, bukan produk yang menjual karakter tipografi; font sistem mengikuti pengaturan pembaca dan menghindari font yang dipilih karena tren.

Ukuran mengikuti skala kecil: 14px untuk isi formulir dan kartu, 20px untuk judul halaman, 30px untuk judul beranda di layar lebar. Alasan: kepadatan ini cocok untuk daftar modul dan tabel yang panjang.

## Komposisi

- Shell: header tetap, konten di dalam `main`, satu keputusan utama per layar. Alasan: pengguna tahu di mana navigasi dan di mana pekerjaan.
- Kartu modul memakai satu bentuk yang konsisten. Alasan: RHYTHM 1 berarti keseragaman memang disengaja, bukan hasil templat yang tidak dipikirkan.
- Ruang kerja, peran, dan modul aktif ditampilkan sebagai pasangan label dan nilai. Alasan: itu fakta yang perlu dibaca cepat, bukan metrik yang perlu dipamerkan.
- Navigasi hanya menuju halaman yang benar-benar ada. Alasan: tautan mati merusak kepercayaan.

## Interaksi

- Semua kontrol memakai elemen semantik (`button`, `a`, `label`, `input`, `select`), memiliki nama yang dapat diakses, dan dapat dipakai dengan keyboard.
- Fokus terlihat sebagai garis luar teal 2px dengan offset 2px.
- Target sentuh minimal 44px, termasuk di layar sempit.
- Tampilan data punya state kosong, memuat, dan gagal, masing-masing menyebut alasan dan tindakan lanjutan.

## Sistem Desain v1

Token dan komponen baku tinggal di `frontend/packages/ui` (`src/tokens.css` + `src/*.svelte`),
bukan di setiap layar. Alasan: satu nilai warna atau ukuran fokus yang ditulis ulang di
banyak berkas akan menyimpang tanpa ada yang menyadarinya.

| Lapisan | Isi | Dijaga oleh |
|---|---|---|
| Token | Warna, tipografi, radius, fokus, target sentuh sebagai CSS custom property | Uji kontras WCAG AA di `apps/web/src/lib/app/ui-conformance.test.ts` |
| Komponen status | `EmptyState`, `LoadingState`, `ErrorState`, `ContextSwitcher` | Uji nama yang dapat diakses + elemen semantik |
| Tampilan data | `DynamicModuleView` (daftar, form bertipe, detail, aksi) | Uji tiga state + larangan input UUID manual |

Konformansi per modul (T-264) diperiksa `bun run test`: kelengkapan identitas dan tabel
tampilan, izin baca/tulis yang dikenal, larangan input UUID manual, tiga state tampilan data,
dan nama tombol. Modul yang tidak lulus tidak dapat diterbitkan.

Pemakaian dan kontrak komponen: [`frontend/packages/ui/README.md`](./frontend/packages/ui/README.md).

## Aset

Belum ada logo resmi. Wordmark "Postren" berupa teks dipakai sebagai penanda sementara dan tidak disamarkan sebagai logo final. Favicon yang ada dipakai apa adanya sampai ada aset resmi.

---

# Arsitektur Sistem

Dokumen ini juga menjadi catatan arsitektur dan keputusan teknis tingkat root. Detail panjang tetap di `docs/04-architecture/*` agar tidak duplikatif.

## Bentuk Sistem

Postren adalah **modular monolith**:

- `backend/` - Cargo workspace Rust (Axum + sqlx + utoipa). `postren-core` menyimpan auth, konteks tenant, registry modul, middleware, dan DTO bersama; `postren-shared` menyimpan engine lintas modul (penomoran dokumen, PDF/QR, streaming tabular, bridge approval, audit). Modul opsional berupa 33 crate `mod-*` yang dapat dimatikan tanpa memutus modul lain; dua modul katalog berbagi crate agar tidak menduplikasi domain (`Blog` di `mod-website`, `LPPM` di `mod-qa`).
- `frontend/` — Bun workspace + Turborepo: `apps/web` (SvelteKit, gratis), `apps/fumadocs` (SPA dokumentasi, TanStack Start + Fumadocs), `packages/*` (api-client, schemas, i18n-terms, ui, config). `apps/mobile` (Expo) berada di folder yang sama tetapi **dipasang terpisah** dengan `bun.lock` sendiri.
- `infra/` - PostgreSQL 17 + pgvector, Redis, MinIO untuk pengembangan lokal (Podman), plus bundel rilis: `Dockerfile.backend`, `Dockerfile.web`, `docker-compose.selfhosted.yml` (profil lite satu node: `db` + `api` + `web`), dan `docker-compose.saas.yml` (profil scale, dua instance API di belakang LB eksternal). `install.ps1` dan `scripts/make-installer.ps1` membentuk jalur pemasangan satu perintah/offline untuk operator non-IT.

## Alur & Batas Kepercayaan

1. Klien (web/mobile) → `/api/v1` dengan token JWT + konteks tenant aktif.
2. Middleware: autentikasi (ekstraktor `AuthContext`) → idempotensi untuk operasi tulis berisiko (hanya 5 router transaksi) → `module_guard` (cek entitlement modul + kunci branding mobile) → handler.
3. Handler di crate `mod-*` hanya mengakses tabel domainnya; interaksi lintas modul lewat trait/hook `postren-core` atau shared engine.
4. Isolasi data per tenant ditegakkan RLS PostgreSQL, bukan hanya filter di kode.
5. Aksi yang mengubah status lintas modul (approval, sign, payroll, wallet) tercatat di audit/outbox.
6. Router publik yang sengaja terbuka (`/api/v1/setup`, `/api/v1/auth/ppdb-register`, `/api/v1/public/foundation-integration/verify`, `/api/v1/public/websites/*`, `/api/v1/public/repository/oai`, `/api/v1/public/mobile-brand/*`) digabung di luar `module_guard` dan wajib menyaring status terbit sendiri.
7. Browser tidak memanggil API lintas origin: web SvelteKit memproksikan `/api/v1/*` ke `api` internal (`PUBLIC_API_BASE_URL_INTERNAL`), sehingga satu URL melayani UI dan API tanpa CORS.

## Integrasi Eksternal

Payment gateway (VA/QRIS), FCM/APNs untuk push mobile, Neo Feeder/PDDIKTI dan EMIS Pendis (sinkronisasi), object storage untuk aset/berkas, serta `pos-hardware-bridge` untuk perangkat RFID/fingerprint lokal. Kredensial selalu lewat env, bukan kode.

## Baseline Teknologi (terverifikasi 2026-12-09)

| Lapisan | Versi terpasang | Catatan keputusan |
|---|---|---|
| Rust toolchain | 1.100.1 | Workspace + clippy `-D warnings` sebagai gate |
| PostgreSQL | 17 (pgvector) | UUIDv7 + keyset pagination |
| Bun | 1.4.5 | Package manager & task runner; `packageManager` di root |
| Turborepo | 2.11.14 | Task `build`/`check-types`/`dev`, output `.output/**` disertakan |
| Node.js | 26.7.0 lokal (syarat `>=22.17` dari SvelteKit) | Mengikuti syarat SvelteKit 3.5 |
| Svelte / SvelteKit | 5.60.2 / 3.5.2 | Web gratis |
| Vite | 8.4.2 | Dipakai web dan fumadocs |
| Tailwind CSS | 4.3.5 | |
| TypeScript | 6.0.3 (web/ui/packages), 7.0.2 (fumadocs) | Kit 3.5.2 hanya menerima `^6.0.0 \|\| ^7.1.0` |
| Fumadocs | core/base-ui 16.20.1, mdx 16.0.1 | Output build nitro di `.output/` |
| TanStack Start | 1.170.1 | Dasar SPA dokumentasi |
| Biome | 2.6.10 | Formatter + linter; `bun run check` menulis |
| Expo SDK | 58.1.1 (React Native 0.88.1, React 19.3.0) | Mobile standalone; versi dikunci SDK |
| Babel | `@babel/core` 7.29.17 | Babel 8 belum didukung `babel-preset-expo@58` |

## Riwayat Perubahan Desain

- **2026-12-07** — Penutupan gap backend: middleware idempotensi diaktifkan selektif (attendance/invoicing/wallet/pos/expenses) dan bukan global agar endpoint publik tidak terblokir; alur `REVISE` diganti `REVISION_REQUESTED` + reset langkah approval ke awal dengan route `resubmit` khusus pemohon; endpoint branding mobile dipublikasikan (`GET /api/v1/public/mobile-brand/{slug}`, `PUT /api/v1/settings/mobile-branding`) agar kolom versi di `core_mobile_brand_configs` punya jalur API. Detail: `docs/1796751847_PERBAIKAN_GAP_BACKEND.md`.
- **2026-12-09** — Upgrade dependency frontend ke versi terbaru yang kompatibel. Keputusan penting: TypeScript tetap 6.0.3 untuk sisi SvelteKit, mobile tetap pada versi yang dikunci Expo 58, `@babel/core` tetap 7.x, `apps/mobile` dipertahankan standalone (satu lockfile Bun), output nitro ditambahkan ke cache turbo, dan import relatif di `vite.config.ts` fumadocs diberi ekstensi `.ts` (Vite 8.4). Detail: `docs/1796751846_UPGRADE_DEPENDENSI_FRONTEND.md`.
- **2026-12-09** — Fase 4 dimulai: `mod-academic` menyediakan periode akademik, tingkat, peminatan, rombel (homeroom + moving class), dan keanggotaan siswa. Invarian "satu rombel induk per siswa per periode" ditegakkan partial unique index `uq_edu_study_group_primary` (kolom `primary_period_id`), bukan hanya kode; kuota rombel dikunci `SELECT ... FOR UPDATE`; semua tabel baru memakai RLS. Sisa modul Fase 4 dicatat sebagai pekerjaan berikutnya. Detail: `docs/1796752404_FASE4_STRUKTUR_INTI_MOD_ACADEMIC.md`.
- **2026-12-09** — Mesin kurikulum: `cur_curricula` menyimpan `framework_type` (8 nilai: MERDEKA/PAUD/K13/PESANTREN_KMI/PESANTREN_SALAF/SKKNI_COURSE/OBE_HIGHER_ED/CUSTOM), nama unik per workspace, dan `grading_scale_config` JSONB (harus objek). Rombel menautkan `curriculum_id` (`ON DELETE SET NULL`) sehingga satu lembaga bisa menjalankan beberapa kurikulum sekaligus. Pohon kompetensi, modul ajar, dan penilaian tetap pekerjaan berikutnya. Detail: `docs/1796753592_FASE4_MESIN_KURIKULUM.md`.
- **2026-12-09** — Operasi akademik harian sampai ujian: `edu_schedules` menyimpan jam sebagai menit (`SMALLINT`) dan mencegah bentrok guru/rombel lewat `EXCLUDE USING gist (int4range(starts_minute, ends_minute))` sehingga jam bersinggungan pun ditolak database, bukan hanya kode; nilai disimpan per komponen+siswa dengan `grd_remedial_logs` otomatis saat nilai berubah; rapor memakai 6 format resmi dan dispensasi unik per rapor. Tiga crate baru (`mod-elearning`, `mod-teaching-modules`, `mod-cbt`) memisahkan ruang kelas, modul ajar, dan CBT agar `mod-academic` tetap tipis; publikasi modul ajar menyalin isi ke `lms_lessons` dalam satu transaksi tenant, dan CBT memakai status sesi (`SCHEDULED`/`OPEN`/`CLOSED`) sebagai gerbang percobaan siswa. Detail: `docs/1796779819_FASE4_JADWAL_NILAI_LMS_CBT.md`.
- **2026-12-09** - Modul non-akademik Fase 4 ditutup: `mod-counseling`, `mod-student-affairs` (poin, SP, ekskul/OSIS, E-Vote satu suara per pemilih), `mod-industry` (PKL + jurnal tervalidasi, BKK), `mod-library` (stok dari eksemplar, denda dihitung saat kembali, e-book PDF/EPUB), dan `mod-boarding` (kapasitas asrama dikunci `FOR UPDATE`, penempatan aktif unik, tahfidz/izin/kesehatan). Dua sidecar (CBT LAN, face recognition) dibuat sebagai crate murni tanpa transport agar bisa diuji tanpa jaringan. Detail: `docs/1796781801_FASE4_BK_KESISWAAN_INDUSTRI_PERPUSTAKAAN_ASRAMA.md`.
- **2026-12-09** - Fase 5 + SIAKAD PT: kanal publik (website/blog, OAI-PMH repository) dipisah ke `/api/v1/public` tanpa `module_guard`; konektor PDDIKTI menyimpan token bridge AES-256-GCM (kunci turunan `JWT_ACCESS_SECRET`, nonce UUIDv7) dan menjalankan pre-flight sebelum job; jurnal menerapkan telaah samar ganda; SPMI menyimpan snapshot LKPS hasil hitung modul sumber (`source_modules`) alih-alih salinan data; SIAKAD PT masuk crate sendiri (`mod-higher-ed`, guard `Academic`) dengan tabel `pt_*` agar tidak membebani `mod-academic`. Detail: `docs/1796781802_FASE5_PT_WEBSITE_PDDIKTI_REPOSITORY_JURNAL_SPMI_LPPM.md`.
- **2026-12-09** - Fase 6 rilis: konfigurasi Expo dinamis `app.config.ts` membaca `BRAND_*` sehingga satu basis kode menghasilkan banyak aplikasi white-label tanpa cabang; workflow `whitelabel-mobile-factory.yml` membangun Android+iOS dari input merek; bundel Docker dipisah self-hosted (lite) vs SaaS (scale, dua instance API di belakang LB); gate RAM 350 MB dan skrip k6 disediakan, bukan sekadar klaim. Detail: `docs/1796781803_FASE6_RILIS_PRODUKSI.md`.
- **2026-12-09** - Penutupan gap Fase 1-3: profil orang tunggal lewat fungsi `postren_ensure_person` dipakai employees/students/applicants; cuti `APPROVED` menulis presensi `LEAVE` per hari; payroll run menyimpan `cutoff_date` dan memfilter klaim biaya; ID card mencabut versi aktif lama saat cetak ulang dan membawa `qr_token` 64 heksadesimal + `valid_until`; koreksi jurnal memakai `POST /accounting/journals/{id}/reverse` yang menukar debit/kredit tanpa melanggar trigger append-only; middleware idempotensi membaca `OriginalUri` agar aturan path tetap berlaku di router `nest`. Detail: `docs/1796782893_PENUTUPAN_GAP_FASE1_3.md`.
- **2026-12-09** - Transport feeder PDDIKTI: job menyimpan `payload` dan hasil kirim terpisah (`transport_status`/`transport_attempts`/`last_error`); `POST /pddikti/jobs/{id}/dispatch` mengirim dengan Bearer token bridge terdekripsi dan retry 3x. Fase 6 kini punya bukti eksekusi: image backend 169 MB lolos `health/ready` dan menerapkan 32 migrasi pada database kosong, k6 penuh 171.008 checks dengan p95 62,95 ms. Butir yang butuh kredensial pihak ketiga (EAS, DOI) ditutup sebagai waiver tertulis. Detail: `docs/1796787209_FASE5_6_TRANSPORT_FEEDER_GERBANG_RILIS.md`.
- **2026-12-09** - SSR web publik dan layar operasional: `frontend/apps/web` memakai `@sveltejs/adapter-node` dan merender `/situs/{slug}` serta `/situs/{slug}/{post}` dari `/api/v1/public/*` di sisi server (blok HTML dibersihkan jadi teks, slug tak dikenal 404). Gap UI ditutup dengan `/operasional` di web dan `app/operasional.tsx` di mobile untuk cutoff payroll, jurnal balik, dan dispatch feeder. Bukti: web `check-types` 0, `build` menghasilkan `build/index.js`, HTML 200 berisi konten, mobile `tsc` 0. Sisa blocker hanya EAS dan DOI (kredensial pihak ketiga). Detail: `docs/1796787589_FASE5_6_SSR_PUBLIK_DAN_UI_OPERASIONAL.md`.
- **2026-12-09** - Splash merek dan OTA per merek: `expo-splash-screen` memakai warna primer + `assets/splash.png` (`BRAND_SPLASH_PATH` untuk aset merek), `expo-updates` memakai `runtimeVersion` policy `appVersion` dan `updates.url` dari `EAS_PROJECT_ID`; workflow menulis channel `brand-<slug>` ke `eas.json` dan bisa menerbitkan `eas update` ke channel yang sama. Splash dan OTA tidak lagi waiver; sisa blocker hanya build/submit EAS (kredensial) dan DOI. Detail: `docs/1796787836_FASE6_SPLASH_MEREK_DAN_OTA.md`.
- **2026-12-09** - Image web dirampingkan 659 MB -> 398 MB dengan memasang ulang dependensi produksi (`bun install --production --ignore-scripts`) di tahap build; zip pemasang turun 247,5 MB -> 160,1 MB dan diuji ulang dari keadaan bersih (install exit 0 tanpa build, 32 migrasi, UI 11/11, modul 15/15, smoke 449/449). Detail: `docs/1796794066_FASE6_PEMASANG_OFFLINE_WEB_DAN_MODUL.md`.
- **2026-12-09** - Pemasang offline dan web satu origin: provider Compose terpasang dan bundel `db`+`api`+`web` dijalankan penuh (32 migrasi, `/health/ready` 200). Web masuk bundel lewat `infra/Dockerfile.web` dan memproksikan `/api/v1/*`, jadi browser memakai path relatif dan port/domain bebas. `infra/install.ps1` + `infra/scripts/make-installer.ps1` menghasilkan `dist/postren-installer.zip` (247,5 MB) yang diuji dari keadaan bersih tanpa build; smoke 449 assertion lulus. Modul lepas-pasang dibuktikan lewat HTTP (pasang/lepas/pasang ulang, tabel tetap, 409 bila dependensi aktif). Bundel JS mobile 2,51 MB dengan menu disaring `enabled_modules`; Play Feature Delivery tidak tersedia di Expo managed. Detail: `docs/1796794066_FASE6_PEMASANG_OFFLINE_WEB_DAN_MODUL.md`.
- **2026-12-09** - Sesi web tidak lagi putus setelah 15 menit: `PostrenClient` kini menerima hook `refresh` dan mengulang sekali request yang kena 401, sementara `SessionStore` menyimpan refresh token 30 hari di localStorage dan menukarnya lewat `/auth/refresh` dengan dedupe satu permintaan (rotasi token tidak saling membatalkan). Form onboarding mengalihkan ke `/login` saat sesi benar-benar habis, bukan menampilkan pesan mentah `MISSING_AUTH_HEADER`. Akses internal lewat Tailscale didokumentasikan di `docs/07-deployment/deployment-guide.md` §1.4: `tailscale serve` (443/80, hanya hostname) plus `infra/scripts/tailnet-proxy.mjs` untuk akses lewat IP mentah karena Podman Windows hanya bind `127.0.0.1`. Bukti: `svelte-check` 0, refresh via HTTP 200 dengan token berotasi, dan di browser token kedaluwarsa pulih otomatis lalu ruang kerja baru berhasil dibuat sampai `/apps`.

- **2026-12-09** - Halaman ruang kerja baru kini dijaga: layout `+layout.svelte` menandai `/apps`, `/onboarding`, `/operasional`, `/modules` sebagai rute wajib sesi dan mengalihkan ke `/login` setelah hidrasi gagal, jadi tidak ada lagi form yang bisa diisi tanpa login. Peta prasyarat modul dilengkapi mengikuti foreign key nyata (mis. `mod_invoices.student_id → mod_students`, `counseling/student-affairs → employees`, `wallet → id-cards`, `letters → sign`), sehingga memasang `invoicing` otomatis memasang `students`; menonaktifkan prasyarat ditolak `MODULE_HAS_ACTIVE_DEPENDENTS` (BR-MOD-02), dan ruang kerja lama yang kehilangan prasyarat dipulihkan otomatis saat modulnya dipakai, jadi tidak ada endpoint yang berhenti dengan error database. Bukti: `cargo test -p postren-shared` 16 lulus, pemasangan `invoicing` mengembalikan `installed_modules: [students, invoicing]`, penonaktifan `students` 409, dan modul lama tanpa prasyarat berhasil 200 setelah pemulihan otomatis; `svelte-check` 0.

- **2026-12-09** - Akun open-source tanpa pendaftaran publik: instalasi kosong menampilkan /setup yang membuat satu admin global (core_users.is_superadmin, dijaga advisory lock + INSTANCE_ALREADY_SETUP), staf diundang admin lewat /pengguna dan mengaktifkan akun di /activate dengan token sekali pakai 7 hari (core_activation_tokens, hanya hash yang disimpan), dan pendaftaran mandiri hanya dibuka modul students lewat /auth/ppdb-register dengan peran tetap PPDB_APPLICANT yang ditolak middleware (MODULE_ACCESS_RESTRICTED) sampai admin menaikkan perannya. Klaim is_superadmin ikut ditandatangani di access/refresh token dan menghindari admin global kehilangan akses saat belum punya konteks. Rute /register dihapus; /setup, /activate, /pengguna ditambahkan. Bukti: cargo check -p postren-server dan cargo fmt --check bersih, cargo test -p postren-shared 16 lulus, svelte-check 0.

- **2026-12-09** - Token workspace pada onboarding: pembuatan Yayasan mewajibkan token dari Postren (disimpan mentah di core_foundations.postren_license_token, verifikasi keaslian menyusul), sedangkan lembaga mandiri wajib salah satu dari token Postren atau token integrasi Yayasan. Token integrasi berformat pyr_<alamat-yayasan>|<rahasia>, dibuat admin Yayasan lewat POST /foundations/{id}/integration-token (hanya hash rahasia disimpan, rotasi membatalkan token lama) dan diverifikasi online oleh instance lembaga ke POST /api/v1/public/foundation-integration/verify tanpa module_guard; hasilnya menyimpan kode/nama/alamat/waktu verifikasi di core_institutions.linked_foundation_*. Lembaga yang dibuat dari konteks Yayasan aktif tidak perlu token. reqwest (sudah dipakai mod-pddikti) dipakai dengan timeout 8 detik dan redirect dimatikan; URL yayasan berasal dari admin sehingga SSRF internal dicatat sebagai shortcut. Bukti: cargo check -p postren-server dan cargo fmt --check bersih, svelte-check 0.

- **2026-12-09** - Langkah pemilihan modul setelah onboarding: `/onboarding` mengalihkan ke `/apps?setup=1` dan halaman katalog menampilkan banner "pilih modul" dengan tautan selesai ke beranda. `ModuleManifest` mendapat penanda `ModuleAudience` (`both`/`unit`); `GET /api/v1/apps` memfilter katalog menurut konteks aktif: Yayasan hanya melihat modul `both` (Academic, Teaching Modules, Counseling, Student Affairs, Industry, Boarding, E-Learning, CBT, e-Perpus, serta modul perguruan tinggi bertanda `unit` disembunyikan), sedangkan lembaga melihat semua modul kecuali kategori `higher_education` bila `core_institutions.category` bukan `HIGHER_ED`. Modul yang sudah terpasang selalu tampil agar bisa dinonaktifkan. Prasyarat modul Yayasan diuji agar tidak menarik modul unit. Bukti: cargo check -p postren-server dan cargo fmt --check bersih, cargo test -p postren-shared 17 lulus, svelte-check 0.

- **2026-12-09** - Prasyarat modul jadi gerbang di katalog: kartu modul yang prasyaratnya belum aktif tidak bisa dipasang dan menampilkan "X memerlukan Y aktif lebih dahulu"; tombolnya berubah menjadi "Menunggu Prasyarat" sampai prasyarat dipasang (auto-install backend tetap ada untuk pemanggilan API langsung). Setelah pemilihan modul, onboarding berlanjut ke `/domain?setup=1`: `PUT/GET /api/v1/domains` menyimpan pola domain ruang kerja di `core_workspace_domains` (module_code NULL = domain utama, unique hostname + unique scope/module). Mode SINGLE memakai satu host; SUBDOMAIN memakai domain dasar + label per modul menjadi host `label.dasar`, dengan validasi label/hostname, penolakan domain dipakai ruang kerja lain (`DOMAIN_ALREADY_USED`), dan panduan DNS/TLS berbeda untuk tiap mode. Hanya Admin ruang kerja/Superadmin yang boleh mengubahnya. Halaman `/domain` juga bisa dibuka dari navigasi Domain. Bukti: cargo check -p postren-server dan cargo fmt --check bersih, cargo test -p postren-core 5 lulus, svelte-check 0.

- **2026-12-09** - Penempatan modul dipindahkan ke dashboard admin global: tabel `core_module_placements` (layanan → `base_url`, hanya berisi layanan non-lokal) dengan `GET`/`PUT /api/v1/system/placements` di halaman `/server`; `PUT` hanya superadmin, hanya mode sidecar, menolak `http://` untuk node non-loopback, dan menandai `restart_required` karena `ModuleTargets` dibaca sekali saat start. `POSTREN_MODULE_NODES` tetap ada sebagai cadangan bootstrap. `GET /system/modules` kini melaporkan `remote` per layanan dan tidak mengklaim modul node lain sebagai tidak terpasang; unduhan binary oleh inti dilewati untuk layanan non-lokal. Guard `require_superadmin` dipindah ke `AuthContext` agar dipakai bersama. Bukti: cargo fmt bersih, cargo check `postren-server` (default dan `--no-default-features`) bersih, test `postren-core` 8 lulus, svelte-check 0.

- **2026-12-09** - Persiapan modul lintas server (bridge): penempatan modul dipusatkan di `ModuleTargets` (`postren-core/src/module_host.rs`) yang memetakan layanan → basis URL; proxy ber-guard dan proxy publik membaca peta itu, bukan port lokal secara langsung, dan `start_sidecars` hanya menjalankan layanan yang memang lokal. Peta diisi dari port lokal plus `POSTREN_MODULE_NODES` (`layanan=base_url`), sehingga modul sudah bisa dilayani dari server lain tanpa perubahan kode; modul bridge nanti hanya perlu mengisi peta yang sama dari registry node dan menyiapkan node via SSH key, sementara unduhan binary oleh inti dilewati untuk layanan non-lokal. Bukti: cargo fmt --check bersih, cargo check `postren-server` dengan/tanpa default features bersih, test `postren-core` 6 lulus (termasuk parser `POSTREN_MODULE_NODES`).

- **2026-12-09** - Pemasang Linux dan modul sebagai binary terpisah: `postren-server install` (subcommand binary inti) menyiapkan PostgreSQL apt, pengguna sistem, `/etc/postren/postren.env` berahasia acak, dan unit systemd `postren`/`postren-web`; inti untuk produksi dibangun `--no-default-features` sehingga tidak lagi menautkan 33 crate modul. `POSTREN_MODULES=sidecar` menjalankan tiap modul sebagai proses `postren-mod-*` di `127.0.0.1:8100+` dan inti mem-proxy rute berdasarkan satu tabel bersama `MODULE_ROUTES` (prefix, layanan, guard, idempotensi) yang juga dipakai binary modul, sehingga tidak ada prefix yang bisa berbeda antar sisi. Artefak diunduh dari `POSTREN_MODULE_ARTIFACT_BASE` dengan verifikasi SHA-256 ke `/var/lib/postren/modules`, dan aktivasi berlaku setelah `systemctl restart postren` sesuai keputusan "restart setelah setup/perubahan"; banner `/apps` memberi tombol restart (`POST /api/v1/system/restart`, superadmin, systemd saja) plus pesan unduhan gagal tanpa membatalkan aktivasi. Mode `embedded` (Compose lama) tetap ada. Bukti: cargo fmt bersih, cargo check `postren-server` dengan dan tanpa default features bersih, `postren-module-host --bins` 33 binary bersih, cargo test postren-shared 21 + postren-core 5 lulus, svelte-check 0.

- **2026-12-09** - Sesi dibagi lintas subdomain tanpa SSO redirect: token akses/refresh kini disimpan sebagai cookie `Path=/; SameSite=Lax; Secure (HTTPS)` dengan `Domain=.domain-dasar` saat ruang kerja memakai mode subdomain, menggantikan localStorage (nilai lama tetap dibaca sekali lalu dimigrasikan). `GET /api/v1/public/domain-cookie?host=...` (tanpa auth) menjawab cakupan cookie hanya bila host termasuk domain dasar/modul pada ruang kerja bermode subdomain; browser tetap menolak Domain yang bukan sufiks host. Store sesi menyelesaikan domain cookie sekali per host sebelum hidrasi, menulis ulang token ke domain induk, dan menghapus varian host-only agar tidak ada token ganda. Logout membersihkan cookie host-only maupun domain induk. Token tetap dikirim sebagai Bearer manual, jadi tidak ada CSRF tambahan. Bukti: cargo check -p postren-server dan cargo fmt --check bersih, svelte-check 0.
