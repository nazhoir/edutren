# 08 — Blueprint Platform Modul Edutren

Dokumen ini menjawab kebutuhan: **modul dapat dipasang dan dicopot dengan mudah di bawah satu biner utama (gerbang)**, untuk segala jenis lembaga (formal, non-formal, akademi, kursus, pesantren, perguruan tinggi) maupun yayasan, dengan dependensi, grup modul, domain/subdomain, SSO, berbagi data lewat yayasan, standar format modul dan UI, serta fitur mobile yang dapat diunduh sesuai pengaturan superadmin.

Dokumen pendamping:
- [09-module-manifest-spec.md](./09-module-manifest-spec.md) dan [specs/](./specs/) — format standar modul (manifest) dan contoh.
- [10-database-modularity-plan.md](./10-database-modularity-plan.md) — rencana database agar modul benar-benar dapat dilepas.
- Tugas: Epic 13–21 di [TASKS.md](./TASKS.md). Diagram: halaman 11–15 di [SYSTEM_WORKFLOW.drawio](./SYSTEM_WORKFLOW.drawio).

Penanda: **[AKTUAL]** = terverifikasi di kode, **[RANCANGAN]** = usulan, **[KEPUTUSAN]** = perlu keputusan pemilik produk, **[DIPUTUSKAN]** = sudah diputuskan pemilik produk.

**Keputusan pemilik produk (2026-12-09)**
1. Modul pihak ketiga **diizinkan nanti**, setelah seluruh modul resmi berjalan; **standarisasi berlaku sejak awal** (manifest, tanda tangan, tingkat kepercayaan, isolasi) → dokumen 11 §7.
2. Modul dijalankan sebagai **sidecar**; bentuk proses/container ditentukan lewat `Runner` → dokumen 11.
3. SSO: rekomendasi di §7.1 (IdP OIDC minimal bawaan + klien ke IdP eksternal, diverifikasi spike T-247).
4. Lembaga **dapat berdiri sendiri** tanpa yayasan dan **boleh terhubung ke yayasan kapan saja** kemudian → §8.6.
5. Entitas inti orang: rekomendasi Opsi B (dokumen 10 §4).
6. Matriks kecocokan jenis lembaga (§3.3) **disetujui**.

Prasyarat: Epic 1–4 di TASKS.md (otorisasi, isolasi tenant, penyelesaian approval) harus lebih dulu, karena platform modul mewarisi masalah tenancy dan otorisasi yang ada. Lihat bagian 14.

---

## 1. Kondisi Saat Ini terhadap Kebutuhan

| Kebutuhan | Kondisi aktual (terverifikasi) | Celah |
|---|---|---|
| Pasang/copot modul per ruang kerja | **Ada**: `core_workspace_modules`, `install_module`, `disable_module`; copot tidak menghapus data [AKTUAL: `registry.rs`] | Hanya "aktif/nonaktif"; tidak ada pratinjau dampak, log operasi, arsip, atau purge |
| Biner utama + modul terpisah | **Sebagian**: mode `embedded` (modul terkompilasi masuk biner utama) dan `sidecar` (`module-host` menjalankan `edutren-mod-*`), unduh biner dengan checksum oleh superadmin, tabel `core_module_placements` [AKTUAL] | Katalog modul adalah **konstanta compile-time** (`ModuleCode`, `MODULE_ROUTES`, `MODULE_SERVICES`); modul baru berarti membangun ulang biner utama |
| Modul khusus jenis lembaga | **Hanya satu aturan hardcode**: kategori `HigherEducation` hanya untuk lembaga `HIGHER_ED` (`apps/mod.rs:110`); `audience` Unit/Both [AKTUAL] | Tidak ada matriks per jenis (formal/pesantren/non-formal/PT), tidak ada sub-jenis (akademi, kursus), tidak ada flag kapabilitas (asrama, vokasi) |
| Dependensi antar modul | **Hanya dependensi keras** statis (`depends_on`), resolusi transitif, blok copot bila ada dependent [AKTUAL] | Tidak ada dependensi lunak (opsional), konflik, versi, atau abstraksi kapabilitas. Beberapa dependensi tidak sesuai kenyataan (lihat bagian 4.3) |
| Grup modul | **Tidak ada** (hanya `ModuleCategory` untuk tampilan) | Perlu grup/paket yang dapat dipasang bersama dan punya domain sendiri |
| Domain/subdomain | **Ada tabelnya**: `core_workspace_domains` (domain utama, atau subdomain per modul), cookie lintas subdomain [AKTUAL] | Tidak ada pengikatan untuk grup, tidak ada perutean berbasis `Host` di gateway (hanya dipakai untuk menentukan domain cookie), tidak ada verifikasi DNS/TLS, tidak ada SSO lintas domain berbeda |
| SSO | **Tidak ada** (login lokal email/telepon + JWT; cookie sesi) | Modul SSO belum ada |
| Berbagi data lembaga ↔ yayasan | **Skema ada**: `core_foundation_institution_links.sharing_policy` (JSON) dapat diubah [AKTUAL: `org/mod.rs:928`] | **Tidak ditegakkan di mana pun**; tidak ada katalog dataset, persetujuan dua sisi per dataset, atau audit baca lintas lembaga |
| Database matang untuk modul lepas-pasang | **Belum**: satu folder migrasi global dijalankan untuk **semua** modul saat start (`sqlx::migrate!`); 45 FK lintas modul dan 21 tabel modul lain dibaca langsung lewat SQL | Lihat dokumen 10 |
| Standar format modul dan UI | Ada panduan visual (`DESIGN.md`) dan `@edutren/ui` (5 komponen); halaman modul web adalah satu file dengan konfigurasi hardcode untuk 18 modul | Tidak ada manifest modul, kontrak UI, slot ekstensi, atau konvensi API/event yang baku |
| Mobile mengunduh view/fungsi tambahan | `expo-updates` terpasang (OTA via channel EAS), pabrik white-label, 9 layar statis, entitlement `mobile_app_enabled` [AKTUAL] | Tidak ada endpoint bootstrap fitur, kebijakan fitur oleh superadmin, atau layar berbasis data |

Kesimpulan: **fondasi konsepnya sudah benar** (registry, dependensi keras, sidecar, domain per modul, entitlement mobile). Pekerjaan utamanya adalah menjadikan semua itu **berbasis data (manifest) dan standar**, bukan konstanta kode, serta merapikan database.

---

## 2. Arsitektur Target

### 2.1 Gerbang utama dan modul

```
                       ┌─────────────────────────────── GERBANG UTAMA (biner `edutren`) ───────────────────────────────┐
 Browser / Expo ──►    │  Host Resolver ─► Auth/SSO ─► Permission Engine ─► Module Router ─► (embedded | sidecar proxy) │
 (domain/subdomain)    │  Registry & Lifecycle Manager │ Sharing Gateway │ Event Bus (outbox) │ Scheduler │ Notifikasi │
                       │  File Service │ Audit │ Domain Manager │ Mobile Bootstrap │ Katalog & Penyaji Paket Modul     │
                       └───────────────┬───────────────────────────────┬───────────────────────────────┬───────────────┘
                                       │                               │                               │
                            Modul domain (mod-*)            Modul platform (sso, payments, …)   Konektor (pddikti, gateway)
                                       │                               │                               │
                                       └──────────────► PostgreSQL: skema `core` + skema per modul ◄───┘
```

Tiga kelas komponen:

| Kelas | Contoh | Dapat dicopot? | Catatan |
|---|---|---|---|
| **Inti (core)** | identitas dasar, tenancy/org, registry modul, perutean domain, izin, audit, outbox/event, file, penjadwal, bootstrap mobile | Tidak | Satu-satunya bagian yang tidak punya manifest modul; dimiliki gerbang |
| **Modul platform** | `sso`, `notifications`, `payments`, `webhooks`, `federation`, `ai` | Ya (kecuali yang dipilih operator sebagai wajib) | Menyediakan **kapabilitas** (bagian 4.2) yang dikonsumsi modul lain |
| **Modul domain** | `invoicing`, `academic`, `cbt`, `boarding`, `pddikti_connector`, dst. | Ya | 34 modul saat ini; berbagi kontrak yang sama |

### 2.2 Model eksekusi modul [DIPUTUSKAN: sidecar]

Analisis lengkap biner vs container vs orkestrator: [11-module-runtime-analysis.md](./11-module-runtime-analysis.md). **Target penerapan: Linux Ubuntu/Debian saja (D-11)**; Windows di luar cakupan. Ringkasnya:

| Runner | Cara kerja | Dipakai untuk |
|---|---|---|
| `Embedded` | modul terkompilasi di biner gerbang; "pasang" = aktifkan | modul resmi inti pada instalasi lite (gateway tertanam hanya ±27 MB [AKTUAL]) |
| `Process` | **sidecar**: biner bertanda tangan yang dijalankan sebagai **unit systemd** (pengguna OS terpisah, cgroup, sandbox, soket Unix, kredensial per unit, DB peer) dan dikendalikan lewat `edutren-agent` | bawaan untuk modul resmi yang dipasang saat runtime; self-hosted Ubuntu/Debian |
| `Container` | image OCI (Podman rootless) lewat agen khusus, bukan soket daemon | pihak ketiga, dependensi native, SaaS |
| `Remote` | hanya mendaftarkan alamat modul di node lain atau di orkestrator | SaaS/multi-node |

Prinsip: **gerbang adalah control plane** (registri, siklus hidup, perutean, kesehatan, supervisor tipis), **bukan orkestrator umum**. Mengganti runner tidak mengubah modul, API, atau data. Satu unit runtime dapat memuat beberapa modul (suite) untuk menekan jumlah proses.

### 2.3 Dua tingkat "pasang"

Karena skema database dipakai bersama banyak ruang kerja (multi-tenant, baris dibatasi `scope_id`), ada dua tingkat yang harus dibedakan:

| Tingkat | Pelaku | Arti | Contoh efek |
|---|---|---|---|
| **Instance** ("sediakan") | superadmin | paket modul tersedia di instalasi ini: biner/embedded tersedia, skema dan migrasi modul diterapkan, izin dan rute terdaftar | unduh `mod-cbt` v1.2, jalankan migrasi skema `m_cbt` |
| **Ruang kerja** ("aktifkan") | admin yayasan/lembaga | modul dipakai oleh satu yayasan/lembaga | baris `core_workspace_modules`, pengaturan awal, menu, domain, data awal |

Saat ini keduanya tidak dipisah: semua tabel semua modul selalu ada, dan hanya ruang kerja yang punya flag [AKTUAL]. Pemisahan ini yang memungkinkan "modul yang tidak dipasang tidak membebani" (prinsip Zero-Overhead dalam GLOSARIUM) hingga tingkat database.

---

## 3. Kecocokan Modul dengan Jenis Lembaga

### 3.1 Taksonomi

Kategori sekarang (CHECK pada `core_institutions.category`) [AKTUAL]: `FORMAL`, `PESANTREN`, `NON_FORMAL`, `HIGHER_ED`; kolom `sub_type` bebas (40 karakter) sudah ada tetapi tidak terkontrol.

Usulan [RANCANGAN]:
1. **Kategori** tetap empat (rumpun) agar kompatibel.
2. **Jenis (`institution_types`)**: kosakata terkontrol yang memetakan ke kategori, misalnya:

| Kategori | Jenis (kode) |
|---|---|
| `FORMAL` | `PAUD`, `TK`, `SD`, `SMP`, `SMA`, `SMK`, `MI`, `MTS`, `MA` |
| `PESANTREN` | `PONDOK_SALAF`, `PONDOK_MODERN`, `DINIYAH` |
| `NON_FORMAL` | `LKP_KURSUS`, `PKBM`, `BIMBEL`, `PELATIHAN` |
| `HIGHER_ED` | `UNIVERSITAS`, `INSTITUT`, `SEKOLAH_TINGGI`, `POLITEKNIK`, `AKADEMI`, `MAHAD_ALY` |

3. **Kapabilitas lembaga (`institution_capabilities`)**: penanda fitur operasional yang tidak identik dengan jenis, misalnya `boarding` (ada asrama), `vocational` (PKL/DU-DI), `siakad_pt` (KRS/KHS/yudisium), `online_course` (kursus daring), `hybrid_admission`. Contoh: SMA berasrama punya `boarding`; pesantren dengan SMK punya `vocational`.

### 3.2 Aturan penerapan (di manifest)

Setiap modul menyatakan `applies_to` (lihat dokumen 09):
- `scopes`: `foundation`, `institution`, atau keduanya (menggantikan `audience` Unit/Both).
- `categories`: `["*"]` atau daftar.
- `institution_types`: `include` / `exclude`.
- `requires_capabilities` dan `suggested_capabilities`.
- Tingkat kecocokan per kategori: `required`, `recommended`, `optional`, `hidden` (untuk tampilan katalog), sehingga Apps Manager dapat memfilter dan menyarankan.

Evaluasi: modul **tidak dapat dipasang** bila aturan keras tidak terpenuhi (`MODULE_NOT_APPLICABLE`), dan **disembunyikan atau diberi label** bila hanya tidak disarankan.

### 3.3 Matriks usulan (perlu persetujuan pemilik produk)

`✔` cocok untuk semua jenis dalam kategori, `◐` opsional/tergantung kapabilitas, `✖` tidak berlaku. F = Formal, P = Pesantren, N = Non-formal (kursus/PKBM), H = Perguruan tinggi/akademi.

| Modul | F | P | N | H | Catatan |
|---|:-:|:-:|:-:|:-:|---|
| invoicing, accounting, expenses, wallet, pos, inventory, assets | ✔ | ✔ | ✔ | ✔ | Keuangan dan operasional umum |
| employees, recruitment, time_off, payroll, appraisals | ✔ | ✔ | ✔ | ✔ | SDM umum |
| approvals, sign, letters, id_cards | ✔ | ✔ | ✔ | ✔ | Tata kelola umum |
| website, blog | ✔ | ✔ | ✔ | ✔ | Publik |
| students, attendance | ✔ | ✔ | ✔ | ✔ | Istilah mengikuti jenis (siswa, santri, peserta, mahasiswa) |
| academic | ✔ | ✔ | ✔ | ✔ | Mode adaptif per rumpun; mode SIAKAD PT memerlukan `siakad_pt` |
| elearning, cbt, library | ✔ | ✔ | ✔ | ✔ | |
| teaching_modules (CP/ATP/RPP) | ✔ | ✔ | ◐ | ✖ | Terikat kerangka kurikulum; PT memakai RPS |
| counseling (BK) | ✔ | ✔ | ◐ | ◐ | PT: bimbingan akademik |
| student_affairs (poin, SP, OSIS/BEM, E-Vote) | ✔ | ✔ | ✖ | ✔ | |
| industry (PKL, DU/DI, BKK) | ◐ `vocational` | ◐ | ◐ | ◐ | Bergantung kapabilitas `vocational` |
| boarding | ◐ `boarding` | ✔ | ✖ | ◐ `boarding` | Asrama/ma'had |
| pddikti_connector, repository, journal, quality_assurance, lppm_activities | ✖ | ✖ | ✖ | ✔ | Khusus PT; `quality_assurance` untuk sekolah perlu modul SPMI sekolah terpisah bila dibutuhkan [KEPUTUSAN] |
| **sso**, notifications, payments, webhooks | ✔ | ✔ | ✔ | ✔ | Modul platform |

Aturan yang ada di kode (`HigherEducation` hanya untuk `HIGHER_ED`) menjadi satu baris data pada matriks ini.

---

## 4. Dependensi

### 4.1 Jenis dependensi

| Jenis | Arti | Perilaku pasang | Perilaku copot | Contoh |
|---|---|---|---|---|
| `requires` (keras) | modul tidak berfungsi tanpa modul lain | modul prasyarat dipasang lebih dulu (otomatis dengan konfirmasi) | **diblokir** bila ada dependent aktif | `payroll` → `employees` |
| `recommends` (lunak) | fitur tambahan bila modul lain ada | tidak dipasang otomatis; ditawarkan | tidak memblokir; fitur terkait nonaktif otomatis dan pengguna diberi tahu | `pos` ↔ `inventory` |
| `provides` / `requires_capability` | abstraksi: modul membutuhkan **kapabilitas**, bukan modul tertentu | cukup salah satu penyedia terpasang | blokir hanya bila penyedia terakhir dicopot | `payments.gateway` dapat dipenuhi `payments_midtrans` atau `payments_xendit` |
| `conflicts` | tidak boleh bersama | pasang ditolak | — | dua modul yang menyediakan `identity.sso` yang saling menggantikan |
| versi | rentang semver | pasang menolak versi tidak kompatibel | — | `students ^1.2` |

Aturan tambahan:
- **Lingkup**: prasyarat dipenuhi bila terpasang pada ruang kerja yang sama **atau** pada yayasan induk dan modul prasyarat menyatakan `inheritable` (mis. `approvals`, `sign` pada yayasan melayani lembaga `MANAGED`).
- **Siklus** terlarang; resolver mendeteksi dan menolak.
- **Siklus hidup**: modul prasyarat tidak boleh dicopot atau di-downgrade melewati batas versi dependent.

### 4.2 Kapabilitas platform

Contoh kapabilitas standar: `identity.sso`, `payments.gateway`, `notifications.send`, `files.storage`, `documents.sign`, `workflow.approval`, `ledger.post`, `people.directory`. Modul domain menyatakan kapabilitas yang dibutuhkan; modul platform menyatakan yang disediakan. Ini menghindari modul domain terikat ke implementasi tertentu (mis. gateway pembayaran).

### 4.3 Koreksi dependensi saat ini [AKTUAL]

Hasil pemindaian kode dan skema terhadap `ModuleCode::depends_on`:

| Temuan | Tindakan |
|---|---|
| `accounting` → `invoicing` dinyatakan **keras**, tetapi tidak ada FK atau pembacaan SQL ke tabel tagihan | ubah menjadi `recommends` (jurnal otomatis bila invoicing ada) |
| `pos` → `invoicing` **keras**, tidak dipakai kode; `pos` → `inventory` **keras**, padahal BR-OPS-01 dan kode mengizinkan POS tanpa Inventory (`item_id` nullable) | `pos` tidak memerlukan keduanya: `recommends: inventory`, `wallet`, `invoicing` |
| `wallet` → `id_cards` **keras**; `wallet` membaca `mod_id_cards` langsung (cek kartu dicabut) tanpa FK | pilih: `requires_capability: cards.registry` atau `recommends` dengan degradasi (tanpa pengecekan kartu) |
| `lppm_activities` hanya `requires employees`, tetapi tabel `lppm_campus_activities` punya FK ke `qa_spmi_standards` | nyatakan `requires quality_assurance` atau hapus FK (ubah menjadi referensi lunak) |
| `repository` membaca `mod_students` dan `pt_theses` langsung | nyatakan `requires` yang benar atau lewat kontrak (port) |
| `time_off` membaca `mod_attendance` langsung (`requires attendance` sudah dinyatakan) | sudah benar, ganti pembacaan SQL dengan kontrak |
| Banyak modul membaca `mod_students` dan `mod_employees` langsung | jadikan entitas inti (lihat dokumen 10 §4) |

---

## 5. Grup Modul

Grup menjawab dua kebutuhan berbeda; keduanya dimodelkan dalam satu konsep dengan `kind`:

| `kind` | Tujuan | Contoh |
|---|---|---|
| `bundle` (paket) | pasang/copot bersama dengan satu klik; rekomendasi per jenis lembaga; paket langganan | "Paket Pesantren" = students, academic, boarding, wallet, pos, invoicing; "Paket Kursus" = students, elearning, invoicing, website |
| `suite` (kelompok runtime) | modul yang tampil bersama di satu **menu section**, boleh punya **domain/subdomain bersama**, branding, dan bisa berbagi satu proses sidecar | "Keuangan" (invoicing, accounting, expenses, wallet, pos) di `keuangan.sekolah.id` |

Perilaku:
- Pasang grup = pasang semua anggota `required` + tawarkan anggota `optional`; seluruhnya dalam **satu operasi** (rollback bersama bila gagal).
- Copot grup = pratinjau: anggota yang tidak dibutuhkan modul lain dapat dicopot; anggota yang masih dibutuhkan dilewati dan dilaporkan.
- Modul dapat menjadi anggota lebih dari satu `bundle`, tetapi hanya satu `suite`.
- Grup dapat dibuat oleh publisher (resmi) maupun superadmin (kustom per instalasi).
- Dependensi tetap dievaluasi per modul; grup hanya kemudahan.

---

## 6. Domain, Subdomain, dan Domain Bersama

### 6.1 Model

Unit yang dapat punya alamat: **ruang kerja**, **grup (suite)**, dan **modul**. Dua mode:
- **Domain bersama (single)**: satu hostname untuk semua; modul dibedakan oleh **path** (`sekolah.id/keuangan`, `sekolah.id/akademik`) atau dibuka dari satu shell.
- **Subdomain/host per target**: `keuangan.sekolah.id` untuk grup, `cbt.sekolah.id` untuk modul, `www.sekolah.id` untuk website publik, dan domain kustom lain (`ujian.sekolahku.com`).
- Campuran diperbolehkan.

Prioritas penentuan (dari spesifik ke umum): **modul > grup > ruang kerja**. Modul yang tidak punya alamat sendiri mengikuti grupnya; grup tanpa alamat mengikuti ruang kerja.

### 6.2 Pengikatan domain [RANCANGAN]

Menggantikan/memperluas `core_workspace_domains` [AKTUAL: kolom `scope_type`, `scope_id`, `module_code` NULL = utama, `subdomain`, `hostname`, unik per hostname]:

`core_domain_bindings(id, scope_type, scope_id, target_type, target_code, hostname, path_prefix, kind, is_primary, verification_status, verification_token, tls_status, sso_mode, created_at, …)`

- `target_type`: `WORKSPACE` | `GROUP` | `MODULE`; `kind`: `PLATFORM_SUBDOMAIN` (di bawah domain basis operator) | `CUSTOM` (domain milik lembaga).
- Unik: `hostname` (+ `path_prefix`), dan satu `is_primary` per target.
- Migrasi dari tabel lama: `module_code` NULL → `WORKSPACE`, lainnya → `MODULE`.

### 6.3 Perutean berbasis Host [RANCANGAN]

Hari ini, pencarian `Host` hanya dipakai `public_cookie_domain` [AKTUAL]. Target:

```
Request ─► Host + Path ─► core_domain_bindings (cache, invalidasi saat berubah)
        ─► (scope, target)  ─► konteks ruang kerja + modul/ grup awal
        ─► Auth (SSO) ─► Module Router (cek modul aktif, izin)
Host tak dikenal ─► halaman 404 netral / pendaftaran domain (bila diizinkan)
```

- Satu shell web menyajikan menu dari manifest modul yang terpasang (bagian 9); pada subdomain modul, shell menampilkan hanya modul/grup tersebut.
- API tetap di `/api/v1/...`; konteks ruang kerja diambil dari token **dan** divalidasi terhadap `Host` (mencegah token lembaga A dipakai di domain lembaga B).

### 6.4 Domain kustom dan TLS

1. Pengguna menambah hostname → sistem memberi token verifikasi (TXT `_edutren-verify` atau CNAME).
2. Status `PENDING → VERIFIED` setelah cek DNS; hanya hostname `VERIFIED` yang dilayani.
3. TLS: terminasi di reverse proxy (dokumen menyebut Caddy). Usulan: endpoint internal `ask` yang mengonfirmasi bahwa hostname terdaftar sebelum sertifikat diterbitkan (mekanisme *on-demand TLS* pada Caddy), agar hanya domain terdaftar yang mendapat sertifikat. Verifikasi dukungan fitur pada versi yang dipakai.
4. Domain dasar operator (`*.edutren.id` atau domain self-hosted) memakai wildcard.

### 6.5 Cookie dan sesi lintas domain

Cookie lintas **subdomain** (`.sekolah.id`) sudah ada [AKTUAL: `cookieDomain`]. Domain yang **berbeda basis** (`sekolahku.com` vs `sekolah.id`) tidak dapat berbagi cookie, sehingga memerlukan SSO (bagian 7).

---

## 7. SSO dan Modul Platform

### 7.0 Rekomendasi arsitektur SSO [REKOMENDASI]

**Rekomendasi: IdP OIDC minimal bawaan (modul `sso`) + klien ke IdP eksternal (upstream).** Bukan Keycloak/Zitadel yang dipasang terpisah, dan bukan hanya klien.

| Opsi | Kelebihan | Kekurangan | Penilaian |
|---|---|---|---|
| **A. IdP minimal bawaan + upstream eksternal** | satu sumber identitas (membership, yayasan/lembaga, peran) tanpa sinkronisasi; ringan; berfungsi offline/self-hosted; cocok white-label dan mobile PKCE; dapat memakai Google/Microsoft sebagai upstream | kode sensitif keamanan harus dibangun dan dirawat; cakupan harus dijaga sempit (tanpa SAML/LDAP) | **Direkomendasikan** |
| B. IdP Rust ringan pihak lain (mis. Rauthy, Kanidm) sebagai modul | tidak menulis protokol sendiri; biner tunggal dengan basis data tertanam atau PostgreSQL [SUMBER: README proyek] | model pengguna terpisah dari `core_users` dan memerlukan sinkronisasi/pemetaan konteks Edutren; kematangan dan angka memori harus diukur | Alternatif; dinilai di spike T-247 |
| C. Keycloak / Zitadel | lengkap (SAML, LDAP, admin console) | berat: laporan idle ±512 MB (Keycloak) dan >700 MB hingga 2–4 GB direkomendasikan (Zitadel) [SUMBER: perbandingan 2026] terhadap anggaran seluruh gateway 350 MB; model pengguna terpisah; operasi rumit bagi sekolah | Hanya sebagai IdP **eksternal** bagi lembaga besar yang sudah memilikinya |
| D. Hanya klien ke IdP eksternal | tidak membangun IdP | instalasi offline atau tanpa Google/Microsoft tidak punya SSO; domain kustom tetap memerlukan penyedia | Tidak cukup |

Alasan utama: identitas Edutren bersifat khusus (satu akun, banyak konteks yayasan/lembaga/wali/siswa; peran per konteks), sehingga IdP terpisah selalu memerlukan lapisan pemetaan; dan anggaran RAM profil lite tidak menyisakan ruang untuk IdP JVM/Go terpisah. Risiko A (kode keamanan sendiri) dikendalikan dengan cakupan minimal (Authorization Code + PKCE, refresh, JWKS, logout), pustaka protokol yang terawat, uji kesesuaian OIDC, dan tinjauan keamanan; **spike T-247 memverifikasi** sebelum membangun. Sumber perbandingan di dokumen 11 §10.

### 7.1 Modul `sso` [RANCANGAN]

Tujuan: satu login untuk semua modul, domain, subdomain, aplikasi mobile, dan (opsional) aplikasi pihak ketiga.

| Fungsi | Rancangan |
|---|---|
| Penyedia identitas (IdP) | OpenID Connect: Authorization Code + PKCE; endpoint discovery, JWKS, token, userinfo, logout |
| Domain login terpusat | `login.<domain-basis>` atau domain khusus per ruang kerja; sesi (cookie `HttpOnly; Secure`) **hanya** di domain login |
| Aplikasi/modul sebagai klien | tiap domain modul/grup/kustom terdaftar sebagai klien OIDC; mengganti kode otorisasi menjadi token; token memiliki `aud` per modul |
| Lintas domain berbeda basis | pengalihan ke domain login lalu kembali (single sign-on) |
| Logout | front-channel dan back-channel; cabut refresh token |
| IdP eksternal (upstream) | Google Workspace, Microsoft Entra, SSO yayasan; pemetaan klaim → pengguna lokal |
| Mobile | OIDC + PKCE lewat browser sistem (bukan WebView); token di `expo-secure-store` [AKTUAL: sudah dipakai] |
| Akun layanan | API key/service account untuk integrasi, dengan izin terbatas |
| Federasi yayasan | penerbit token tepercaya antar instance (lihat bagian 8.4) |
| MFA | opsional per peran (admin, keuangan) |

Manfaat tambahan: menyelesaikan H-01 (cookie dapat dibaca JS) secara struktural dan menyatukan revokasi (T-061).

Catatan: autentikasi lokal tetap ada di **inti** sebagai penyedia identitas dasar (agar instalasi tanpa modul `sso` tetap berfungsi); modul `sso` memperluasnya (OIDC provider, federasi, MFA) dan dapat dipasang/dicopot. Karena modul lain bergantung pada **kapabilitas** `identity.sso`, bukan pada modul tertentu, ini tidak mengikat.

### 7.2 Modul platform lain

| Modul | Kapabilitas | Menyelesaikan |
|---|---|---|
| `notifications` | `notifications.send` (in-app, email, push) | H-02 |
| `payments_*` | `payments.gateway` (VA/QRIS) | H-05 |
| `webhooks` | `integration.webhooks` (keluar/masuk, tanda tangan) | integrasi pihak ketiga |
| `federation` | `org.federation` | lembaga dan yayasan di instance berbeda |
| `files` (pilihan: inti) | `files.storage` (lokal, S3/MinIO) | lampiran nota, materi, repository |
| `ai` | `ai.generate` | Generator Modul Ajar |
| `reports` | `reports.render` | cetak, ekspor terjadwal |

---

## 8. Yayasan sebagai Jembatan: Berbagi Data Terkontrol

### 8.1 Prinsip

1. **Default tertutup**: tidak ada data lembaga yang terlihat oleh yayasan atau lembaga lain kecuali ada kebijakan berbagi aktif.
2. **Per dataset, bukan per tabel**: modul mendeklarasikan dataset yang boleh dibagikan (`students.directory`, `finance.summary`, `academic.enrollment_stats`) beserta klasifikasi (publik, internal, pribadi, sensitif).
3. **Persetujuan dua sisi**: kebijakan berlaku setelah disetujui yayasan **dan** lembaga (konsisten dengan BR-ORG-03), dapat dicabut sepihak oleh pemilik data.
4. **Satu pintu**: seluruh akses lintas lembaga lewat **Sharing Gateway** di inti; **tidak ada** query lintas scope di modul.
5. **Minimisasi dan tujuan**: mode `AGGREGATE` (angka/statistik), `READ` dengan masker kolom/filter, atau `READ_WRITE` (jarang) untuk dataset tertentu; setiap kebijakan menyatakan tujuan.
6. **Audit**: setiap pembacaan lintas lembaga tercatat (siapa, dataset, jumlah baris, tujuan).
7. **Histori terjaga saat lepas** (BR-ORG-05): data yang sudah menjadi milik lembaga tidak berpindah.

### 8.2 Model data [RANCANGAN]

- Manifest modul: `sharing.datasets[]` (id, klasifikasi, skema read-model, mode yang didukung, default).
- `core_sharing_policies(link_id, dataset, direction, mode, field_mask, row_filter, purpose, status, approved_by_foundation, approved_by_institution, effective_from, expires_at)`.
- `core_sharing_access_log(...)` append-only.
- Menggantikan `sharing_policy` JSON longgar yang ada [AKTUAL: tersimpan, tidak ditegakkan].

### 8.3 Pola komunikasi

```
Lembaga A ──(publikasi read-model / event)──► Sharing Gateway ──(policy: A→Yayasan: AGGREGATE)──► Yayasan
Lembaga A ◄──(policy: Yayasan→A: READ, mask NIK)◄── Sharing Gateway ◄──(direktori GTK yayasan)── Yayasan
Lembaga A ◄──────(A↔B hanya lewat yayasan; kebijakan dua rantai)──────► Lembaga B
```

Antar-lembaga tidak pernah langsung: selalu **melalui yayasan** sebagai jembatan, dengan dua kebijakan (A→yayasan dan yayasan→B) yang kedua-duanya aktif.

### 8.4 Dua topologi

| Topologi | Kondisi | Mekanisme |
|---|---|---|
| **Satu instance** | yayasan dan lembaga di instalasi yang sama | tautan `core_foundation_institution_links` + Sharing Gateway di dalam proses |
| **Lintas instance** | lembaga mandiri yang bergabung ke yayasan di instalasi lain | modul `federation`: token integrasi yayasan [AKTUAL: `integration_secret_hash`, `verify_integration`, `linked_foundation_url`] dikembangkan menjadi kepercayaan dua arah (JWT bertanda tangan/mTLS, rotasi kunci), dan kebijakan yang sama ditegakkan di sisi pemilik data |

### 8.5 Modul tingkat yayasan

Beberapa modul bernilai karena lintas lembaga (BR di BRD): `approvals`, `sign`, `employees` (direktori GTK), `accounting` konsolidasi, PPDB tersentral, Single Invoice (BR-FIN-02). Manifest menyatakan `scopes: ["foundation","institution"]` dan perilaku per scope.

### 8.6 Lembaga mandiri yang terhubung ke yayasan kemudian [DIPUTUSKAN]

Lembaga **berdiri sendiri** (`STANDALONE`, tanpa yayasan) adalah keadaan normal, bukan pengecualian: seluruh modul dengan `scopes` yang mencakup `institution` harus berfungsi penuh tanpa yayasan [AKTUAL: `chk_standalone_no_foundation`, BR-ORG-01]. Lembaga **boleh terhubung ke yayasan kapan saja**, bahkan yayasan yang berjalan di instance lain, dan **boleh lepas** (T-255):

| Tahap | Perilaku |
|---|---|
| **Sebelum** | semua data milik lembaga; modul tingkat yayasan tidak relevan; dependensi `inheritable` dipenuhi dari pemasangan lokal |
| **Preflight bergabung** | periksa mode (`MANAGED`/`AFFILIATED`), modul tingkat yayasan vs lembaga, konflik dependensi, domain dan merek; tampilkan dampak sebelum persetujuan dua arah (invite/respond [AKTUAL]) |
| **Rekonsiliasi identitas** | cocokkan NIK antara direktori lembaga dan yayasan; buat **tautan** `core_person_links` (kepemilikan data tidak berpindah); laporkan anomali (NIK ganda/kosong) |
| **Sesudah bergabung** | kebijakan berbagi **default OFF**; yayasan melihat data hanya setelah kebijakan per dataset disetujui kedua sisi (§8.1) |
| **Lepas** | data tetap milik lembaga (BR-ORG-05); kebijakan dicabut; akses yayasan berakhir; salinan agregat tunduk retensi; lembaga lanjut sebagai mandiri |
| **Yayasan di instance lain** | alur sama lewat federasi (§8.4); identitas lintas instance memakai UUID dan kode yayasan yang sudah global |

Konsekuensi desain: tidak ada modul yang boleh mengandaikan keberadaan yayasan; fitur yayasan bersifat tambahan.

Catatan hukum: data pribadi (termasuk anak di bawah umur) lintas lembaga menyangkut peraturan pelindungan data pribadi yang berlaku di Indonesia; rancangan persetujuan dan tujuan di atas perlu ditinjau bersama konsultan hukum [KEPUTUSAN].

---

## 9. Standarisasi Format Modul, API, Event, dan UI

### 9.1 Format paket modul (`.pmod`) [RANCANGAN]

```
<module-id>-<version>.pmod
├── module.json            manifest (dokumen 09; JSON Schema di specs/)
├── migrations/            up (+ down terbatas) per versi, tersendiri per modul
├── api/openapi.yaml       kontrak API modul
├── contracts/             skema event (JSON Schema), port, dataset berbagi
├── server/                biner sidecar per target (atau penanda: tertanam)
├── ui/web/                manifest menu/halaman/slot (+ bundel kustom opsional)
├── ui/mobile/             manifest layar (SDUI) + kebutuhan kapabilitas native
├── i18n/                  terminologi per bahasa dan per jenis lembaga
├── permissions.json       izin dan peran bawaan
├── seed/                  data awal (kategori approval default, akun standar)
└── signature              tanda tangan publisher + checksum
```

### 9.2 Konvensi API (seluruh modul)

- Prefix `/api/v1/<modul>/...`; amplop `ApiResponse`/`AppError` [AKTUAL]; kode galat `MODUL_ALASAN`.
- Daftar: paginasi **keyset** (`after`, `limit`), filter dan urutan memakai tata bahasa query yang sama; `Idempotency-Key` pada operasi tulis berisiko [AKTUAL].
- Setiap endpoint menyatakan izin (`permissions.json`) dan tampil di OpenAPI modul; gerbang menggabungkan OpenAPI semua modul yang terpasang.
- Versi mayor di jalur (`/api/v1`), perubahan tidak kompatibel = versi modul mayor baru.
- Setiap handler tulis wajib mencatat audit dan memakai konteks tenant (selaras T-021, T-070).

### 9.3 Konvensi event

- Nama: `<modul>.<entitas>.<kejadian>.v<n>` (mis. `invoicing.invoice.paid.v1`); skema JSON di `contracts/`.
- Diterbitkan lewat outbox transaksional; konsumen idempoten dan dapat menyatakan `consumes` di manifest (dependensi lunak).
- Katalog event dihasilkan dari manifest, dipakai untuk dokumentasi dan uji kontrak.

### 9.4 Kontrak UI web

1. **Shell + sistem desain** (`@edutren/ui`, token pada `DESIGN.md`): komponen baku (DataTable, FilterBar, EntityPicker, FormField, StatusBadge teks+warna, ApprovalPanel, Timeline audit, FileUploader, ConfirmDialog, state kosong/memuat/gagal) dan aturan aksesibilitas.
2. **Halaman berbasis skema** untuk jenis baku: `list`, `detail`, `form`, `dashboard`, `report`. Manifest mendeskripsikan entitas, kolom, filter, aksi, field form (tipe, validasi, sumber pilihan, relasi), sehingga satu renderer menyajikannya. Ini mengganti konfigurasi hardcode di `/modules/[code]` [AKTUAL: 705 baris, 18 modul] dan menyelesaikan U-01 (picker relasi) secara umum.
3. **Slot ekstensi**: titik yang dapat diisi modul lain, mis. `student.detail.tabs`, `person.profile.sections`, `dashboard.widgets`, `invoice.row.actions`. Modul B menambah tab "BK" ke detail siswa milik modul A hanya bila kedua modul terpasang; inilah wujud dependensi lunak di UI.
4. **Halaman kustom** (jalur keluar): komponen web (custom element/ESM) dengan kontrak props `{ctx, api, i18n, theme, permissions}`; hanya untuk kasus yang tidak dapat dinyatakan sebagai skema.
5. **Menu**: shell menyusun menu dari manifest modul terpasang, disaring izin, kategori lembaga, dan grup; subdomain modul menampilkan subset.
6. **Tema dan merek** per ruang kerja (warna, logo) [AKTUAL sebagian: `core_mobile_brand_configs`]; **terminologi** per jenis lembaga (siswa/santri/mahasiswa/peserta) [AKTUAL: `terminology_overrides`, `@edutren/i18n-terms`] dijadikan bundel i18n modul.
7. **Lulus-uji konformansi**: daftar periksa otomatis (aksesibilitas, state, izin) untuk setiap modul sebelum diterbitkan.

---

## 10. Siklus Hidup Pasang, Upgrade, dan Copot

### 10.1 Status

`AVAILABLE → INSTALLING → INSTALLED_INACTIVE → ACTIVE → DEACTIVATING → INACTIVE → ARCHIVING → ARCHIVED → PURGING → PURGED`, ditambah `UPGRADING` dan `FAILED`. Setiap perubahan = **operasi** tercatat (`core_module_operations`: langkah, hasil, pelaku, dapat dilanjutkan/di-rollback).

### 10.2 Pasang (ruang kerja)

1. **Preflight**: kecocokan (jenis, kapabilitas, lingkup), paket/lisensi, platform (web/mobile), versi inti, dependensi keras/konflik/kapabilitas, sumber daya.
2. **Rencana**: urutan topologis, termasuk grup; pratinjau yang ditampilkan ke admin (apa yang akan terpasang, domain, menu, izin).
3. **Penyediaan di instance** (jika belum): unduh paket, verifikasi tanda tangan dan checksum, terapkan migrasi modul, daftarkan biner/rute.
4. **Registrasi ruang kerja**: baris `core_workspace_modules` (versi), izin dan peran bawaan, menu, job terjadwal, langganan event, data awal (seed), pengikatan domain.
5. **Aktivasi**: pemeriksaan kesehatan; modul mulai melayani.
6. **Hook pasca-pasang** dan notifikasi; seluruh langkah idempoten dan dapat dilanjutkan; kegagalan memicu kompensasi hanya pada modul yang sedang dipasang.

### 10.3 Upgrade

Pemeriksaan kompatibilitas versi dependensi → pratinjau migrasi → jendela pemeliharaan opsional → migrasi **expand/contract** (aditif dahulu) → verifikasi → `ACTIVE`; rollback tersedia selama belum ada migrasi destruktif.

### 10.4 Copot (uninstall)

Tiga tingkat kebijakan data; pemilihan oleh admin, dengan pratinjau dampak:

| Kebijakan | Efek | Dapat dipasang ulang dengan data? |
|---|---|---|
| **Nonaktifkan** (default) | modul berhenti, menu/route hilang, domain ditahan; data utuh | Ya |
| **Arsipkan** | data ruang kerja diekspor ke bundel (NDJSON + versi skema) di penyimpanan file lalu ditandai arsip | Ya (impor dari arsip) |
| **Hapus permanen** | setelah retensi dan persetujuan (dan cadangan terverifikasi) baris milik ruang kerja dihapus; skema modul dijatuhkan **hanya bila tidak ada ruang kerja lain** yang memakainya | Tidak |

Pemeriksaan sebelum copot: dependent keras aktif → **blok**; dependent lunak → peringatan dan degradasi; kartu/dokumen/transaksi yang tidak boleh hilang (mis. jurnal posted, dokumen tersegel) → hapus permanen ditolak sesuai kebijakan retensi (BR-FIN-01, BR-GOV-02).

Pencopotan di **instance** (superadmin) hanya diizinkan bila tidak ada ruang kerja aktif yang memakainya.

---

## 11. Fitur Mobile (Expo) yang Dapat Diunduh Sesuai Pengaturan Superadmin

### 11.1 Batasan teknis

- Aplikasi Expo/React Native dibangun dengan **kumpulan modul native yang tetap** (kamera, NFC, dsb.); modul native baru **tidak** dapat diunduh setelah terpasang, hanya lewat rilis toko aplikasi.
- Kode JavaScript dapat diperbarui lewat OTA (`expo-updates`) dalam satu `runtimeVersion` [AKTUAL: terpasang, channel `production`/`whitelabel`/`brand-<slug>` di pabrik white-label]. Bundel OTA bersifat satu paket per channel, bukan potongan per modul.
- Kebijakan toko aplikasi membatasi pengunduhan kode yang mengubah tujuan utama aplikasi; verifikasi kebijakan Apple/Google yang berlaku sebelum implementasi [KEPUTUSAN].

Karena itu, "unduh view/fungsi tambahan" dirancang **tiga tingkat**:

| Tingkat | Apa yang diunduh | Dikendalikan superadmin lewat | Perlu rilis toko? |
|---|---|---|---|
| **A. Layar berbasis server (SDUI)** | **manifest layar** (JSON): daftar, detail, form, dashboard, persetujuan, pindai, beserta aksi dan validasi, dirender oleh renderer tetap di aplikasi | kebijakan fitur per modul/peran/ruang kerja/merek | **Tidak** |
| **B. Pembaruan JS (OTA)** | kode JS baru/diubah (layar kustom, perbaikan) | channel, persentase rollout, rollback, penandatanganan kode | Tidak (selama `runtimeVersion` sama) |
| **C. Kapabilitas native** | tidak diunduh; **dideklarasikan** (NFC/RFID, sidik jari, kamera pindai, wajah) dan dibangun oleh pabrik white-label | daftar kapabilitas per merek | Ya |

### 11.2 Alur bootstrap [RANCANGAN]

```
App ── login/OIDC ──► GET /api/v1/mobile/bootstrap
                      body: { app_version, runtime_version, capabilities[], brand, locale }
Gerbang ◄── entitlement (mobile_app_enabled) [AKTUAL] + modul aktif + izin pengguna
        ◄── kebijakan fitur superadmin (modul, fitur, peran, min_app, persentase, channel)
        ◄── manifest layar modul (ui/mobile) yang kompatibel dengan capabilities app
App ◄── { features[], screens[] (bertanda tangan), theme, terminology, update_policy, min_app_version }
App: simpan di penyimpanan lokal (versi + ETag), render menu & layar; sembunyikan fitur yang
     butuh kapabilitas yang tidak dimiliki app; paksa update bila di bawah min_app_version.
```

### 11.3 Model data dan kontrol [RANCANGAN]

- `core_mobile_feature_policies(scope_type, scope_id | brand_slug, module_id, feature_key, enabled, roles[], min_app_version, rollout_percent, channel, updated_by)`.
- Antarmuka superadmin: daftar fitur per modul, aktif/nonaktif per ruang kerja/merek/peran, rollout bertahap, tombol tarik kembali (rollback), lihat versi aplikasi yang aktif.
- Manifest layar mobile (di paket modul) menyatakan `requires_native` dan `min_app`; negosiasi kapabilitas mencegah menu yang tidak dapat dijalankan.

### 11.4 Keamanan

- Manifest layar **bertanda tangan** (JWS) dan diverifikasi aplikasi; versi renderer dinegosiasikan.
- Aksi layar hanya boleh memanggil endpoint dalam **daftar putih** manifest dan tetap lolos otorisasi server; SDUI tidak membawa kode.
- Cache offline dengan TTL; pencabutan fitur berlaku saat sinkron berikutnya.
- OTA memakai penandatanganan kode dan channel terpisah per merek [AKTUAL: channel per merek ada].

### 11.5 Dampak pada aplikasi yang ada

Sembilan layar saat ini (`absen`, `approvals`, `ecard`, `expenses`, `index`, `login`, `operasional`, `sign`, `wallet`) statis (`expo-router`). Layar berbentuk daftar/form/persetujuan (approvals, expenses, wallet, operasional) adalah kandidat pertama untuk SDUI; layar yang memerlukan perangkat keras (absen GPS/selfie, kartu NFC) tetap kode terkompilasi dengan deklarasi kapabilitas.

---

## 12. Kesenjangan terhadap Target (ringkas)

| Area | Aktual | Target | Epic |
|---|---|---|---|
| Katalog modul | konstanta Rust | data manifest + registri dinamis | 13, 14 |
| Kecocokan jenis | 1 aturan hardcode | matriks jenis + kapabilitas | 21 |
| Dependensi | keras, statis, sebagian keliru | keras/lunak/kapabilitas/konflik/versi | 14 |
| Grup | tidak ada | bundle dan suite | 14 |
| Domain | tabel + cookie | binding modul/grup/ruang kerja, resolver Host, verifikasi, TLS | 16 |
| SSO | tidak ada | modul OIDC + federasi | 17 |
| Berbagi data | JSON tak ditegakkan | dataset + kebijakan dua sisi + gateway + audit | 18 |
| Database | satu migrasi global, 45 FK lintas modul | skema per modul, migrasi per modul, kernel inti, tanpa FK lintas | 15 |
| UI | hardcode 18 modul | halaman berbasis skema + slot + standar | 19 |
| Mobile | 9 layar statis | bootstrap, SDUI, kebijakan fitur, OTA terkontrol | 20 |
| Siklus hidup | aktif/nonaktif | operasi, pratinjau, arsip, purge, upgrade | 14, 15 |

---

## 13. Keputusan dan Pertanyaan Terbuka

| No | Keputusan | Status |
|---|---|---|
| D-01 | Modul pihak ketiga | **DIPUTUSKAN**: diizinkan nanti setelah seluruh modul resmi berjalan; standarisasi sejak awal (tingkat kepercayaan 0/1/2, tanda tangan, isolasi). Syarat pembukaan: T-302 |
| D-02 | Model eksekusi | **DIPUTUSKAN**: sidecar. Bentuk (proses/container/remote) lewat `Runner`; analisis di dokumen 11 |
| D-03 | Siapa memasang di tingkat instance | **REKOMENDASI**: superadmin instance (self-hosted: pemilik instalasi; SaaS: operator). Admin yayasan/lembaga hanya **mengaktifkan** di ruang kerja dari katalog yang sudah disediakan. Alasan: pemasangan instance menjalankan kode dan migrasi yang memengaruhi semua tenant |
| D-04 | Matriks kecocokan jenis lembaga | **DISETUJUI** (§3.3) |
| D-05 | SSO | **REKOMENDASI** (§7.0): IdP OIDC minimal bawaan + klien upstream; diverifikasi spike T-247 |
| D-06 | Lembaga mandiri dan terhubung ke yayasan kemudian | **DIPUTUSKAN** (§8.6); federasi lintas instance dirancang sejak awal, dibangun menyusul (T-253) |
| D-07 | Retensi data dan hak penghapusan | terbuka; perlu masukan hukum |
| D-08 | Model lisensi mobile dan kepatuhan kebijakan toko | terbuka |
| D-09 | Satu database untuk semua tenant atau opsi database khusus | **REKOMENDASI**: satu database multi-tenant; opsi khusus lewat penempatan (dokumen 10 DB-A1) |
| D-10 | Format paket | **REKOMENDASI direvisi**: tingkat 0/1 sebagai paket `.deb` bertanda tangan via repositori apt Edutren (memakai penandatanganan, versi, dan verifikasi dpkg/apt; offline lewat repositori lokal); tingkat 2 sebagai image OCI bertanda tangan; satu manifest otoritatif (`.pmod` menjadi struktur logis isi paket) |
| D-11 | Platform penerapan | **DIPUTUSKAN**: Linux Ubuntu dan Debian saja |
| K-23 | Entitas inti orang | **REKOMENDASI**: Opsi B (dokumen 10 §4) |

## 14. Urutan Pelaksanaan

Platform modul bertumpu pada kebenaran tenancy dan otorisasi, sehingga urutannya:

1. **Prasyarat (TASKS Epic 1–4)**: otorisasi per aksi, isolasi tenant efektif (role DB non-owner + FORCE RLS), penyelesaian approval/outbox. Tanpa ini, modul yang dapat dilepas-pasang justru memperluas permukaan risiko.
2. **Fondasi standar (Epic 13)**: skema manifest, format paket, konvensi API/event/UI/DB, lint CI. Dapat dimulai paralel dengan prasyarat karena berupa dokumen dan alat.
3. **Registri dinamis dan siklus hidup (Epic 14)**: katalog dari manifest, mesin kecocokan dan dependensi, operasi pasang/copot/upgrade, grup. Menghasilkan manifest untuk 34 modul yang ada **dari kode saat ini** agar migrasi bertahap tanpa mengubah perilaku.
4. **Database (Epic 15)**: inventaris FK, runner migrasi per modul, kernel inti, skema per modul secara bertahap (expand/contract), ekspor/arsip/purge.
5. **Domain dan SSO (Epic 16, 17)**: binding dan resolver Host lebih dahulu, SSO sesudahnya (SSO memerlukan konsep domain/klien).
6. **Berbagi data (Epic 18)** dan **UI standar (Epic 19)**.
7. **Mobile dinamis (Epic 20)** setelah manifest layar dan SSO/OIDC ada.
8. **Jenis lembaga (Epic 21)**: taksonomi dan matriks dapat dikerjakan lebih awal karena berupa data (dan dibutuhkan Apps Manager).

Setiap tahap bersifat bertahap dan menjaga kompatibilitas: modul yang ada tetap berjalan sebagai embedded sementara manifest dan registri dinamis dibangun di sampingnya.
