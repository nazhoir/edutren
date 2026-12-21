# 08 — Blueprint Platform Modul Edutren

Dokumen ini menjelaskan bagaimana modul dipasang, dicopot, dan dijalankan di bawah satu gerbang (`edutren-server`),
berdasarkan kode per 2026-12-19 dan keputusan K-67. Dokumen ini menggantikan blueprint 2026-12-09 yang memuat
federasi, entitlement berbayar, dan rujukan tugas lama; bagian itu sudah dicabut.

Dokumen pendamping:
- [09-module-manifest-spec.md](./09-module-manifest-spec.md) dan [specs/](./specs/) — format manifes.
- [10-database-modularity-plan.md](./10-database-modularity-plan.md) — pemisahan database per modul.
- [11-module-runtime-analysis.md](./11-module-runtime-analysis.md) — analisis runner dan sidecar.
- Tugas: [PROGRESS.md](../implementation-plan/PROGRESS.md) dan [TASKS.md](../implementation-plan/TASKS.md).

Penanda: **[AKTUAL]** terverifikasi di kode; **[TARGET]** belum ada, dijadwalkan pada tugas F-ID yang disebut;
**[KEPUTUSAN]** perlu keputusan pemilik.

Model produk yang mengikat (K-67): satu instalasi adalah satu ruang kerja (satu Yayasan dengan lembaga `MANAGED`, atau
satu lembaga `STANDALONE`). Semua modul gratis. Modul dapat dipasang dan dicopot selama belum punya data; modul yang
sudah berdata hanya dapat dinonaktifkan. Tidak ada federasi antar-instalasi, tidak ada tautan yayasan–lembaga yang
disimpan sebagai tabel, dan tidak ada entitlement berbayar.

---

## 1. Kondisi Saat Ini

| Kebutuhan | Kondisi | Rujukan kode |
|---|---|---|
| Pasang dan copot modul per ruang kerja | **Ada**: `install_module` dan `disable_module`; modul berdata tidak dapat dicopot, hanya dinonaktifkan. Pratinjau dampak, arsip, dan purge belum ada | `edutren-core/src/registry.rs` [AKTUAL] |
| Katalog modul | 63 kode modul (`ModuleCode`) dalam 38 crate `mod-*`, 67 entri manifest di `module_manifests.json` (termasuk 4 `platform`) | `edutren-shared/src/modules.rs`, `module_manifests.json` [AKTUAL 2026-12-21] |
| Penempatan runtime | Empat driver `EMBEDDED`, `PROCESS`, `CONTAINER`, `REMOTE` dari `core_module_placements` | `module_placement.rs` [AKTUAL] |
| Pasang biner dan paket | Paket `.pmod` bertanda tangan Ed25519 dipasang superadmin tanpa restart; checksum SHA-256 | `module_artifacts.rs`, `module_trust.rs` [AKTUAL]; tanda tangan wajib, F3.08 |
| Dependensi antar modul | Dependensi keras statis (`depends_on`), resolusi transitif, copot diblokir bila ada dependent | `ModuleCode::depends_on` [AKTUAL]; koreksi di §4.3 |
| Penjagaan request | `module_guard` memeriksa peran staf dan modul aktif pada ruang kerja (`MODULE_NOT_ENABLED`). Tidak memasang modul saat request | `middleware.rs:622` [AKTUAL] |
| Domain | `core_domain_bindings` dengan target `WORKSPACE`, `GROUP`, `MODULE`; resolver Host; `HOST_CONTEXT_MISMATCH`; verifikasi TXT/CNAME; on-demand TLS | `domains.rs` [AKTUAL]; uji ujung-ke-ujung F2.06 |
| SSO | IdP OIDC minimal di inti; klien IdP eksternal (Google, Microsoft); akun layanan `pk_`; MFA TOTP | `edutren-core/src/sso.rs`, `mfa.rs` [AKTUAL]; K-35, K-36 |
| Database per modul | 51 skema `m_<modul>` (+ `public` = 52 entri di `MODULE_SCHEMAS`), 240 tabel modul (`module_facts.json`); migrasi per modul lewat `core_module_migrations` | `db.rs`, `migrate/` [AKTUAL 2026-12-21]; 85 FK lintas modul (F3.01) |
| Sidecar | `module-host` menjalankan proses dengan `env_clear()`; jalur TCP loopback masih ada | `runner.rs:378`, `module_host.rs:306` [AKTUAL]; F3.05 |
| Mobile | Aplikasi resmi gratis tanpa gerbang langganan; white-label wajib cocok `brand_slug` | `middleware.rs::load_brand_slug` [AKTUAL]; K-67, F2.10 |
| Antarmuka web | Seluruh 63 modul terdaftar di UI web generik (`docs/modules/README.md`, 63/63) | [AKTUAL 2026-12-21] |

Kesimpulan: fondasi sudah sesuai K-67 (registri, dependensi keras, empat penempatan, domain per target, tanda tangan
paket). Pekerjaan lanjutan: memindahkan konstanta modul ke manifes data, memisahkan ketergantungan antar-skema, dan
menutup celah keamanan runtime (lihat [05-gap-and-recommendations.md](./05-gap-and-recommendations.md)).

---

## 2. Arsitektur

### 2.1 Gerbang dan tiga kelas komponen

```
Browser / Expo ─► edutren-server (gerbang)
                  AuthContext → module_guard → handler modul (embedded)
                                              ─► proksi ke sidecar (PROCESS / CONTAINER / REMOTE)
                  Registri & siklus hidup │ Domain │ Outbox │ Scheduler │ Notifikasi │ Audit │ Idempotensi
                                   │
                       PostgreSQL 17: skema core_* di `public` + skema m_<modul> per modul
```

| Kelas | Contoh | Dapat dicopot? |
|---|---|---|
| Inti (`edutren-core`) | identitas, ruang kerja, registri, domain, izin, audit, outbox, idempotensi, arsip | Tidak |
| Modul resmi | 63 kode modul (`mod-*`, 38 crate) | Ya, bila belum berdata |
| Konektor dan layanan | `services/` (pos-hardware-bridge, cbt-lan-node, face-recognition, neofeeder-bridge) berisi logika library, belum binary | Bukan modul; status K-11 |

### 2.2 Model eksekusi

| Driver | Cara kerja | Dipakai untuk |
|---|---|---|
| `EMBEDDED` | modul dikompilasi ke biner gerbang; "pasang" = aktifkan | modul inti pada instalasi kecil |
| `PROCESS` | sidecar: biner bertanda tangan dijalankan sebagai unit systemd dan dikendalikan `edutren-agent` (soket Unix, 7 operasi tetap) | modul resmi yang dipasang saat runtime |
| `CONTAINER` | image OCI lewat agen (Podman rootless) | pihak ketiga, dependensi native [TARGET] F3.07 |
| `REMOTE` | alamat modul di server lain, didaftarkan dari UI superadmin | node terpisah [TARGET] F3.07 |

Prinsip: gerbang menjadi control plane (registri, siklus hidup, perutean, kesehatan), bukan orkestrator umum. Mengganti
driver tidak mengubah API atau data modul (K-31). Setiap penempatan diatur oleh data, bukan kode modul.

Target penerapan: Linux Ubuntu/Debian (systemd). Windows di luar cakupan.

### 2.3 Dua tingkat "pasang"

| Tingkat | Pelaku | Arti | Contoh efek |
|---|---|---|---|
| Instalasi (sediakan) | superadmin | paket tersedia di instalasi: biner atau paket diunduh, migrasi skema diterapkan, rute terdaftar | unduh `mod-cbt` versi tertentu; jalankan migrasi `m_cbt` |
| Ruang kerja (aktifkan) | admin Yayasan atau lembaga | modul dipakai di ruang kerja ini | baris `core_workspace_modules`, menu, domain, data awal |

Kedua tingkat sudah dibedakan di kode (`core_module_placements` dan `core_workspace_modules`). Semua tabel modul tetap
dibuat saat migrasi; modul yang tidak aktif tidak menjalankan rute. Penghematan sampai tingkat skema bergantung pada F3.01 dan F3.09.

---

## 3. Kecocokan Modul dengan Jenis Lembaga

### 3.1 Kategori

Kategori lembaga: `FORMAL`, `PESANTREN`, `NON_FORMAL`, `HIGHER_ED` (`core_institutions.category`) [AKTUAL]. Aturan
ketersediaan modul per kategori dinyatakan di `module_manifests.json` (nilai `required`/`optional`), bukan di kode
[AKTUAL].

Kolom `sub_type` masih bebas (40 karakter). Kosakata jenis terkontrol belum ada [TARGET], dan pemetaan dari jenis ke
kategori perlu keputusan pemilik: [KEPUTUSAN] daftar jenis lembaga (PAUD sampai Akademi) untuk setiap kategori.

### 3.2 Kapabilitas lembaga

Penanda seperti `boarding` (asrama) dan `vocational` (PKL/DU-DI) dinyatakan terpisah dari jenis. Modul yang
membutuhkan kapabilitas hanya dapat dipasang bila kapabilitas aktif. [TARGET] (kapabilitas belum ada di skema).

### 3.3 Matriks usulan

`✔` cocok untuk semua jenis dalam kategori, `◐` opsional atau bergantung kapabilitas, `✖` tidak berlaku. F = Formal,
P = Pesantren, N = Non-formal, H = Perguruan tinggi.

| Modul | F | P | N | H | Catatan |
|---|:-:|:-:|:-:|:-:|---|
| invoicing, accounting, expenses, wallet, pos, inventory, assets | ✔ | ✔ | ✔ | ✔ | Keuangan dan operasional umum |
| employees, recruitment, time_off, payroll, appraisals | ✔ | ✔ | ✔ | ✔ | SDM umum |
| approvals, sign, letters, id_cards | ✔ | ✔ | ✔ | ✔ | Tata kelola |
| website, blog | ✔ | ✔ | ✔ | ✔ | Publik |
| students, attendance | ✔ | ✔ | ✔ | ✔ | Istilah mengikuti jenis |
| academic | ✔ | ✔ | ✔ | ✔ | Mode per rumpun |
| elearning, cbt, library | ✔ | ✔ | ✔ | ✔ | |
| teaching_modules | ✔ | ✔ | ◐ | ✖ | Kerangka kurikulum; PT memakai RPS |
| counseling | ✔ | ✔ | ◐ | ◐ | PT: bimbingan akademik |
| student_affairs | ✔ | ✔ | ✖ | ✔ | |
| industry | ◐ `vocational` | ◐ | ◐ | ◐ | |
| boarding | ◐ `boarding` | ✔ | ✖ | ◐ `boarding` | |
| pddikti_connector, repository, journal, quality_assurance, lppm_activities | ✖ | ✖ | ✖ | ✔ | Khusus PT |

Matriks ini adalah usulan yang disetujui pemilik untuk urutan kerja; ia belum ditegakkan di kode sebagai aturan
terpisah.

---

## 4. Dependensi

### 4.1 Jenis dependensi

| Jenis | Perilaku pasang | Perilaku copot | Status |
|---|---|---|---|
| `requires` (keras) | prasyarat dipasang lebih dulu | diblokir bila ada dependent aktif | [AKTUAL] (`depends_on`) |
| `recommends` (lunak) | ditawarkan, tidak otomatis | tidak memblokir; fitur terkait dinonaktifkan | [TARGET] |
| `requires_capability` | cukup satu penyedia | blokir bila penyedia terakhir dicopot | [TARGET] (F3.04) |
| `conflicts` | pasang ditolak | — | [TARGET] |
| versi (semver) | pasang menolak versi tidak kompatibel | — | [TARGET] (F3.04) |

Aturan: siklus dependensi ditolak. Prasyarat yang berada pada Yayasan induk dipenuhi hanya bila modul menyatakannya
`inheritable` [TARGET].

### 4.2 Kapabilitas platform

Kapabilitas yang direncanakan: `identity.sso`, `payments.gateway`, `notifications.send`, `files.storage`,
`documents.sign`, `workflow.approval`, `ledger.post`, `people.directory`. Modul domain menyatakan kapabilitas yang
dibutuhkan, bukan implementasi tertentu. [TARGET] F3.04.

### 4.3 Koreksi dependensi yang sudah dicatat

Hasil pembacaan `ModuleCode::depends_on` dan pembacaan SQL. Koreksi dijalankan di F3.01–F3.04.

| Temuan | Kode | Koreksi yang diusulkan |
|---|---|---|
| `accounting` → `invoicing` keras, tanpa FK atau pembacaan tabel tagihan | `depends_on` | ubah menjadi lunak (jurnal otomatis bila `invoicing` ada) |
| `pos` → `invoicing` dan `inventory` keras | `depends_on` | `invoicing` dan `inventory` menjadi lunak; POS dapat tanpa inventaris (BR-OPS-01) |
| `wallet` → `id_cards` keras; `wallet` membaca `mod_id_cards` langsung | `depends_on` + SQL | kapabilitas `cards.registry`, atau lunak dengan degradasi |
| `lppm_activities` → `employees` saja, tetapi FK ke tabel `quality_assurance` | FK | nyatakan `quality_assurance` atau lepas FK |
| `repository` membaca `mod_students` dan tabel PT langsung | SQL | nyatakan prasyarat atau lewat port |
| Banyak modul membaca `mod_students` dan `mod_employees` langsung | SQL | jadikan entitas inti (F2.05) |

---

## 5. Grup Modul [TARGET]

Grup dimodelkan dengan `kind`:

| `kind` | Tujuan | Contoh |
|---|---|---|
| `bundle` | pasang atau copot bersama; rekomendasi per jenis lembaga | "Paket Pesantren": students, academic, boarding, wallet, pos, invoicing |
| `suite` | modul yang tampil bersama dalam satu bagian menu dan dapat memakai satu domain bersama | "Keuangan" (invoicing, accounting, expenses, wallet, pos) |

Perilaku: pasang grup dilakukan dalam satu operasi (rollback bersama bila gagal). Copot grup menampilkan pratinjau dan
melewati anggota yang masih dibutuhkan. Dependensi tetap dievaluasi per modul; grup hanya kemudahan.

---

## 6. Domain

### 6.1 Model [AKTUAL]

`core_domain_bindings` menyimpan target `WORKSPACE`, `GROUP`, dan `MODULE`, dengan hostname dan jalur. Prioritas
penentuan: modul, lalu grup, lalu ruang kerja. Modul tanpa alamat sendiri mengikuti grupnya.

- Domain bersama: satu hostname untuk semua modul, dibedakan oleh jalur.
- Subdomain per target: `keuangan.sekolah.id`, `cbt.sekolah.id`, atau domain kustom lembaga.

### 6.2 Verifikasi dan TLS [AKTUAL]

1. Pengguna menambah hostname; sistem memberi token verifikasi (TXT `_edutren-verify` atau CNAME).
2. Hostname hanya dilayani setelah `VERIFIED`.
3. Sertifikat diterbitkan lewat on-demand TLS di reverse proxy rujukan (Caddy) dengan endpoint `ask` yang hanya
   mengonfirmasi hostname terdaftar.

### 6.3 Validasi Host [AKTUAL]

Token dari domain asing menghasilkan `HOST_CONTEXT_MISMATCH`. API tetap di `/api/v1/…`. Uji ujung-ke-ujung: F2.06.

### 6.4 Cookie

Cookie sesi berlaku pada subdomain satu basis (`.sekolah.id`). Domain basis berbeda tidak berbagi sesi; itu diselesaikan
oleh OIDC (§7), bukan cookie.

---

## 7. SSO dan Identitas

Keputusan K-35: IdP OIDC minimal di inti (`sso.rs`) dengan Authorization Code + PKCE, dan klien ke IdP eksternal
(Google, Microsoft). Keputusan K-36: akun layanan dengan kunci `pk_` dan MFA TOTP. Rahasia provider hanya di env
`EDUTREN_SSO_*`.

Alternatif yang dipertimbangkan dan tidak dipilih: IdP terpisah (Keycloak, Zitadel, Rauthy). Alasan: satu akun banyak
konteks (yayasan, lembaga, wali, siswa), dan biaya memori IdP terpisah tidak sesuai target instalasi kecil.

Verifikasi: F1.07 (kebijakan sandi, lockout, MFA, sesi). Tinjauan keamanan SSO termasuk F1.10. Federasi lintas instalasi tidak masuk cakupan (K-67).

### 7.1 Kapabilitas modul platform lain [TARGET]

| Modul | Kapabilitas | Tugas |
|---|---|---|
| `notifications` | `notifications.send` (in-app, email, push) | F4.12 |
| `payments` | `payments.gateway` (VA, QRIS) | F4.07 |
| `files` | `files.storage` (lokal; objek S3/MinIO) | F1.06 (NFR-SEC-04) |
| `reports` | `reports.render` | belum ditugaskan |

---

## 8. Impor Arsip, Bukan Berbagi Lintas Instalasi

Tautan yayasan–lembaga dan berbagi data lintas instalasi dicabut (K-67). Lembaga yang sudah berdiri sendiri dan ingin
bergabung ke Yayasan dilakukan lewat impor arsip ke instalasi Yayasan (F2.11), dengan ekspor dari instalasi mandiri
(F2.03). Lembaga yang keluar dari Yayasan memakai ekspor arsip ke instalasi mandiri baru.

Keputusan terbuka untuk F2.11: aturan kode lembaga, nama unik, dan modul yang belum tersedia di instalasi tujuan.

---

## 9. Standar Format Modul, API, dan UI

- Format paket: `.pmod` bertanda tangan Ed25519 dengan manifes (F3.08 untuk rotasi dan pencabutan kunci). Ketentuan
  rinci di [09-module-manifest-spec.md](./09-module-manifest-spec.md).
- Konvensi API: header dan kode galat diverifikasi di [api-design.md](../04-architecture/api-design.md). Setiap endpoint
  tulis memakai guard, audit, dan konteks tenant (F1.02 untuk scope token).
- Kontrak UI web: `@edutren/ui` dan `DESIGN.md`. Menu modul dibentuk dari manifes [TARGET], belum ditugaskan.

---

## 10. Siklus Hidup

| Operasi | Perilaku | Status |
|---|---|---|
| Pasang | Ruang kerja: `core_workspace_modules`, izin, menu, data awal | [AKTUAL] |
| Migrasi modul | `core_module_migrations`; uji siklus pasang, copot, upgrade (F3.09) | [AKTUAL] sebagian |
| Upgrade | Dengan riwayat migrasi modul | [TARGET] F3.09 |
| Nonaktifkan | Modul berdata hanya dapat dinonaktifkan | [AKTUAL] |
| Copot | Hanya modul tanpa data (F2.01); arsip lembaga untuk pemindahan (F2.03) | [AKTUAL] sebagian; uji F2.01 |

---

## 11. Aplikasi Mobile

Aplikasi resmi gratis tanpa gerbang langganan (K-67). Aplikasi white-label wajib cocok dengan `core_mobile_brand_configs.brand_slug`
(`BRAND_TENANT_MISMATCH`). Verifikasi ujung-ke-ujung: F2.10. Rilis di toko aplikasi: F5.04.

---

## 12. Kesenjangan Ringkas

| Area | Kesenjangan | Tugas |
|---|---|---|
| Keterkaitan lintas modul | 85 FK dan 15 impor crate antar-modul | F3.01, F3.03 |
| Dependensi | Koreksi §4.3 belum diterapkan | F3.04 |
| Runtime | Isolasi sidecar, supervisor, `REMOTE` | F3.05–F3.07 |
| Penandatanganan | Rotasi dan pencabutan kunci | F3.08 |
| Migrasi | Uji siklus pasang, copot, upgrade | F3.09 |
| Kategori | Kosakata jenis dan kapabilitas | [KEPUTUSAN] §3.1 |
| UI | Modul tanpa UI web | F5.03 |

---

## 13. Keputusan dan Pertanyaan Terbuka

| No | Pertanyaan | Memblokir |
|---|---|---|
| K-11 | Apakah sidecar `services/` akan dilanjutkan sebagai binary? | status sidecar |
| K-14 | Apakah profil `lite`/`scale` dipertahankan? Kode tidak punya profil runtime | F6.06 |
| K-06 | Apakah `ModuleCode::Academic` mencakup sekolah dan PT sekaligus? | F4.02 |
| — | Daftar jenis lembaga per kategori (§3.1) | §3 |
| — | Kode lembaga, nama unik, dan modul belum tersedia pada impor arsip | F2.11 |

---

## 14. Urutan Pelaksanaan

Mengikuti fase dan dependensi di [PROGRESS.md](../implementation-plan/PROGRESS.md): F0 (dokumen dan gerbang), F1
(keamanan dan isolasi), F2 (organisasi dan domain), F3 (runtime dan pemisahan modul), F4 (modul inti), F5 (antarmuka),
F6 (operasi), F7 (kualitas). Fase aktif saat ini: F0.
