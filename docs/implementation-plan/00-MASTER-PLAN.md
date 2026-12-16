# 00 — Rencana Induk Perbaikan dan Penyesuaian Kode

Rencana ini mengubah hasil audit (`docs/system-analysis/`) menjadi **urutan kerja yang dapat dieksekusi** oleh pengembang atau AI agent lintas sesi. Satu-satunya sumber rincian per tugas adalah [`docs/system-analysis/TASKS.md`](../system-analysis/TASKS.md) (129 tugas `T-xxx`); dokumen ini menetapkan **urutan, pengelompokan, gerbang keluar, dan aturan main**.

- Dibuat: 2026-12-09. Status awal semua paket kerja: `TODO` (lihat [PROGRESS.md](./PROGRESS.md)).
- Target penerapan: **Linux Ubuntu/Debian** (keputusan D-11, [DECISIONS.md](./DECISIONS.md)).
- Belum ada kode yang diubah oleh audit maupun rencana ini.

---

## 1. Tujuan

1. **Menutup temuan Critical dan High** (C-01…C-06, H-01…H-19) sebelum fitur baru: otorisasi per aksi, isolasi tenant yang efektif, persetujuan yang menghasilkan akibat, integritas pembayaran dan ujian, rahasia, sesi.
2. **Menyesuaikan kode dengan rancangan platform modul**: manifest, registri dinamis, siklus pasang/copot, database yang dapat dilepas-pasang, runtime systemd, distribusi `.deb`, domain/SSO, berbagi data lewat yayasan, UI dan mobile berbasis manifest.
3. **Menjaga sistem tetap berjalan di setiap langkah**: tidak ada "big bang rewrite"; setiap paket kerja berakhir dengan build hijau, test lulus, dan perilaku yang tidak mundur.

## 2. Prinsip Eksekusi

1. **Keamanan dulu, fitur kemudian.** M1 dan M2 menutup risiko yang dapat merugikan data dan uang; fitur platform (M3+) dibangun di atasnya.
2. **Perubahan terkecil yang lengkap** (GUIDELINE §2): satu paket kerja = satu perubahan koheren yang dapat ditinjau, diuji, dan dibatalkan.
3. **Expand → migrate → contract** untuk setiap perubahan skema/API; migrasi lama **tidak pernah diedit** (GUIDELINE §6).
4. **Bukti, bukan klaim**: setiap paket kerja mencatat perintah dan hasilnya di task file (GUIDELINE §13–§14; [03-AGENT-WORKFLOW](03-AGENT-WORKFLOW.md)).
5. **Ukur dengan alat yang sama dengan audit**: `tools/analysis/` menghasilkan ulang inventaris endpoint dan pemindaian FK; gerbang keluar memakai angka dari alat itu.
6. **Dokumen dan kode tidak boleh berbeda**: bila implementasi menyimpang dari rancangan, perbarui dokumen rancangan (dan [DECISIONS.md](./DECISIONS.md)) pada paket kerja yang sama.

## 3. Peta Milestone dan Jalur Kritis

```
M0 Fondasi kerja ─► M1 Keamanan & isolasi ─► M2 Integritas bisnis ─┬─► M10 Kelengkapan fitur (paralel)
        │                                                          │
        └─(standar/dokumen boleh paralel)─► M3 Fondasi platform ───┼─► M4 Runtime Linux & distribusi
                                                                   ├─► M5 Database re-platform
                                                                   └─► M6 Domain & SSO ─► M7 Yayasan & berbagi ─► M8 UI ─► M9 Mobile
                                                                                                              └─► M11 Pihak ketiga (terakhir)
```

| Milestone | Tema | Gerbang keluar (terukur) | Menutup |
|---|---|---|---|
| **M0** | Fondasi kerja | git aktif; tidak ada rahasia di repo; baseline build/test tercatat; CI menjalankan gate + validator manifest + alat analisis; daftar hutang FK dibekukan | C-02, P-01…P-03, M-01, M-05, M-10 |
| **M1** | Keamanan & isolasi | inventaris: **179/179** endpoint tulis ber-guard (atau pengecualian terdokumentasi); uji matriks otorisasi dan uji lintas tenant hijau; `edutren_app` `rolsuper=f, rolbypassrls=f`, FORCE RLS aktif; sidecar tanpa rahasia gateway; sesi `HttpOnly`; rate limit aktif | C-01, C-04, H-01, H-04, H-08, H-12, H-14, H-15, H-18 |
| **M2** | Integritas bisnis | outbox diproses; approval tuntas ke modul sumber; tidak ada self-approval; pembayaran atomik + riwayat; CBT dinilai server, kunci jawaban tertutup; E-Vote terikat identitas; BK terbatas; audit pada semua endpoint tulis | C-03, C-05, C-06, H-09, H-10, M-04, M-14, M-15, M-16 |
| **M3** | Fondasi platform modul | 34 manifest valid dari kode; registri membaca manifest (konstanta sebagai fallback); resolver keras/lunak/kapabilitas; matriks jenis lembaga sebagai data; lifecycle dengan pratinjau; scheduler + notifikasi | H-02, H-03, A-01, M-03 |
| **M4** | Runtime Linux & distribusi | modul berjalan sebagai unit systemd lewat `edutren-agent`; pasang/upgrade/copot **tanpa restart gateway**; paket `.deb` bertanda tangan + repositori apt; benchmark tercatat | H-16, H-17, H-19, M-09 |
| **M5** | Database re-platform | 0 FK lintas modul di luar daftar yang dideklarasikan (33 → `person_id`); migrasi per modul; skema `m_<modul>`; arsip/purge per ruang kerja teruji | DM-01, DM-02, DM-03 |
| **M6** | Domain & SSO | `core_domain_bindings` + resolver Host; SSO OIDC lintas domain; login mobile PKCE | H-01 (struktural) |
| **M7** | Yayasan sebagai jembatan | kebijakan berbagi dua sisi + Sharing Gateway + log; gabung/lepas yayasan tanpa kehilangan data | BR-ORG-04/05 |
| **M8** | UI standar | renderer berbasis skema menggantikan konfigurasi hardcode; tidak ada input UUID manual; UI untuk modul prioritas | U-01…U-07 |
| **M9** | Mobile dinamis | bootstrap + layar server-driven + kebijakan fitur superadmin + OTA terkontrol | — |
| **M10** | Kelengkapan fitur bisnis | payroll terposting dan dihitung; gateway VA/QRIS; harga POS dari master; jurnal otomatis | H-05, H-11, H-13 |
| **M11** | Ekosistem pihak ketiga | runner container + tingkat kepercayaan ditegakkan; syarat program pihak ketiga terpenuhi | D-01 |

## 4. Paket Kerja (Work Package)

Format kolom **Tugas** harus tetap `T-xxx` dipisah koma: `tools/analysis/check_plan.py` memeriksa bahwa setiap tugas di TASKS.md muncul **tepat sekali** dan bahwa dependensi tidak menunjuk ke milestone yang lebih akhir.

| WP | Milestone | Tugas | Sasaran | Lokasi utama |
|---|---|---|---|---|
| WP-0.1 | M0 | T-001, T-002 | git init, `.gitignore`, rotasi rahasia, buang artefak root, putuskan `frontend/edutren/` | root, `backend/.gitignore`, `infra/.env` |
| WP-0.2 | M0 | T-000, T-123 | baseline build/test/migrasi tercatat; CI: secret scan, `cargo audit`, validator manifest, alat analisis | `.github/workflows/ci.yml`, `tools/analysis/` |
| WP-0.3 | M0 | T-003 | Swagger hanya non-produksi, batas body, timeout, header keamanan | `bins/edutren-server/src/main.rs` |
| WP-0.4 | M0 | T-104, T-124, T-200 | sinkronkan GUIDELINE/GLOSARIUM/BRD; finalkan skema manifest v1 | root `*.md`, `docs/system-analysis/specs/` |
| WP-0.5 | M0 | T-220, T-226 | bekukan daftar hutang FK/SQL lintas modul; lint DB di CI | `tools/analysis/fkscan.py`, CI |
| WP-1.1 | M1 | T-010, T-011, T-015 | `Permission` + `require_permission`; blokir konteks portal di endpoint staf; harness uji matriks | `edutren-core/src/middleware.rs`, `backend/tests/` |
| WP-1.2 | M1 | T-012, T-013, T-014 | pasang guard di semua endpoint tulis per domain (keuangan → SDM → akademik/PT/publik) | `crates/modules/mod-*/src/lib.rs` |
| WP-1.3 | M1 | T-016 | pengikatan user ↔ orang; identitas swalayan dari token | `edutren-core`, `core_guardianships` |
| WP-1.4 | M1 | T-022, T-023 | predikat scope pada semua query berbasis ID; uji lintas tenant | `mod-assets`, `mod-wallet`, `mod-inventory`, `mod-expenses`, dst. |
| WP-1.5 | M1 | T-020, T-021 | role DB non-owner + FORCE RLS; konteks tenant per request | migrasi baru, `db.rs`, compose, `installer.rs` |
| WP-1.6 | M1 | T-290, T-296, T-122 | sidecar: `env_clear`, soket Unix + UID peer, tanpa `JWT_*`; pengerasan unit systemd gateway; `module_guard` tanpa efek tulis | `module_host.rs`, `module-host/src/lib.rs`, `installer.rs`, `middleware.rs` |
| WP-1.7 | M1 | T-060, T-061, T-062, T-063 | sesi `HttpOnly`, revokasi, rate limit/lockout, IP proxy tepercaya | `apps/web/src/lib/stores/session.svelte.ts`, `auth/mod.rs`, `middleware.rs` |
| WP-2.1 | M2 | T-030, T-031, T-032, T-034, T-035 | worker outbox; penyelesaian approval per modul; kategori wajib; larangan self-approval; cuti dikunci | `edutren-core/src/outbox.rs` (baru), `mod-approvals`, `mod-employees`, `mod-time-off` |
| WP-2.2 | M2 | T-033, T-040, T-041, T-042, T-043 | status klaim + reimburse; pembayaran atomik + `mod_invoice_payments`; mandat auto-debit; credit note | `mod-expenses`, `mod-payroll`, `mod-invoicing`, `mod-wallet` |
| WP-2.3 | M2 | T-050, T-051, T-052 | CBT dinilai server; E-Vote terikat identitas; BK terbatas | `mod-cbt`, `mod-student-affairs`, `mod-counseling` |
| WP-2.4 | M2 | T-070, T-100, T-103, T-105 | audit pada semua endpoint tulis; denda tanpa `f64`; paginasi keyset; hash nota | semua `mod-*`, `mod-library`, `mod-expenses` |
| WP-3.1 | M3 | T-215, T-201, T-202, T-203, T-204, T-205 | manifest 34 modul dari kode; format paket; konvensi API/event/DB; konformansi CI | `crates/modules/*/module.json`, `edutren-module-sdk` (baru) |
| WP-3.2 | M3 | T-210, T-212, T-245, T-121, T-120 | registri dari manifest; resolver dependensi + kapabilitas; invalidasi cache; keputusan `Academic` | `registry.rs`, `edutren-shared/src/modules.rs` |
| WP-3.3 | M3 | T-280, T-211, T-281, T-282 | taksonomi jenis + kapabilitas; mesin kecocokan; Apps Manager menyaring; paket per jenis | `apps/mod.rs`, migrasi baru, `apps/web/src/routes/apps` |
| WP-3.4 | M3 | T-213, T-216 | lifecycle manager dengan pratinjau dan log operasi; grup modul | `edutren-core/src/lifecycle/` (baru) |
| WP-3.5 | M3 | T-080, T-081, T-082 | scheduler berkunci DB; notification service; job inti | `edutren-core/src/scheduler/`, `notifications/` (baru) |
| WP-4.1 | M4 | T-294 | benchmark embedded vs unit systemd vs gabungan vs container | `infra/loadtest/`, laporan di task file |
| WP-4.2 | M4 | T-304, T-291, T-292, T-293 | `edutren-agent` (root, API tetap); template unit `edutren-module@`; `Runner`; unit runtime multi-modul | `bins/edutren-agent/` (baru), `packaging/systemd/` (baru) |
| WP-4.3 | M4 | T-298, T-303, T-299, T-125 | satu skema tanda tangan; paket `.deb` + repositori apt; installer berbasis `.deb`; matriks distro | `packaging/debian/` (baru), CI rilis |
| WP-4.4 | M4 | T-217 | pasang modul tanpa rebuild dan tanpa restart gateway | `module_host.rs`, `module_artifacts.rs`, `module_routes.rs` |
| WP-4.5 | M4 | T-126 | runbook backup/restore/peralihan role DB | `docs/07-deployment/` |
| WP-5.1 | M5 | T-102, T-223, T-101 | `person_id` wajib; `core_person_roles`; port `people.*`; kelas siswa sebagai relasi | migrasi baru, `edutren-core` |
| WP-5.2 | M5 | T-221, T-224 | runner migrasi per modul; templat RLS/FORCE dari manifest | `bins/edutren-server/src/main.rs:72`, `edutren-core/src/migrate/` (baru) |
| WP-5.3 | M5 | T-222, T-290 | 33 FK kernel → `person_id`; 3 FK lunak; 21 pembacaan SQL → port/event; pindah skema `m_<modul>`; role DB per skema (bagian B T-290) | semua `mod-*`, migrasi |
| WP-5.4 | M5 | T-225, T-214, T-227 | ekspor/arsip/impor/purge; kebijakan copot; backup per modul | `edutren-core/src/lifecycle/`, agen |
| WP-6.1 | M6 | T-230, T-231, T-232 | binding domain; resolver Host; verifikasi DNS + TLS terdaftar | `domains.rs`, migrasi |
| WP-6.2 | M6 | T-247, T-240, T-241, T-243, T-242, T-244, T-246 | spike → modul `sso`; klien per domain; mobile PKCE; IdP eksternal; API key; MFA | `crates/modules/mod-sso/` (baru), `apps/mobile/app/login.tsx` |
| WP-7.1 | M7 | T-250, T-251, T-252 | katalog dataset; kebijakan dua sisi; Sharing Gateway + log | `edutren-core/src/sharing/` (baru) |
| WP-7.2 | M7 | T-255, T-254 | gabung/lepas yayasan + rekonsiliasi identitas; desain modul tingkat yayasan | `org/mod.rs` |
| WP-7.3 | M7 | T-253 | federasi lintas instance | `crates/modules/mod-federation/` (baru) |
| WP-8.1 | M8 | T-260, T-261, T-110, T-264 | sistem desain; renderer skema; picker + halaman detail; uji konformansi UI | `frontend/packages/ui`, `apps/web/src/routes/modules` |
| WP-8.2 | M8 | T-262, T-263, T-233, T-234 | slot ekstensi; terminologi per jenis; shell menu dari manifest; merek per domain | `apps/web`, `packages/i18n-terms` |
| WP-8.3 | M8 | T-111 | UI modul prioritas (academic → elearning → cbt → library → counseling → student_affairs → boarding) | `crates/modules/*/ui/`, `apps/web` |
| WP-8.4 | M8 | T-112, T-113 | portal wali/siswa; pusat notifikasi | `apps/web` |
| WP-9.1 | M9 | T-270, T-272, T-273 | bootstrap + kebijakan fitur; OTA terkontrol; negosiasi kapabilitas | `edutren-core/src/mobile/` (baru), `apps/mobile` |
| WP-9.2 | M9 | T-271, T-274, T-275 | renderer SDUI; migrasi layar; cache offline + tinjauan | `apps/mobile` |
| WP-10.1 | M10 | T-090, T-091 | payroll POSTED + perhitungan BPJS/PPh21/jam mengajar | `mod-payroll` |
| WP-10.2 | M10 | T-045, T-046, T-092, T-044 | gateway VA/QRIS; harga POS dari master; jurnal otomatis; single invoice | `mod-invoicing`, `mod-pos`, `mod-accounting`, `edutren-shared` |
| WP-10.3 | M10 | T-053 | sinkron CBT/LMS → remedial → rapor | `mod-academic`, `mod-cbt`, `mod-elearning` |
| WP-11.1 | M11 | T-295, T-297 | runner container (Ubuntu 24.04+/Debian 13); tingkat kepercayaan di preflight | agen, `registry` |
| WP-11.2 | M11 | T-301, T-302 | spike WASM; gerbang program pihak ketiga | dokumen + prototipe |

### 4.1 Pengecualian urutan yang disengaja

| Tugas | Catatan |
|---|---|
| T-290 | Dikerjakan **dua bagian**. Bagian A (M1, WP-1.6): `env_clear`, soket Unix + UID peer, pernyataan identitas gateway, tanpa `JWT_*`. Bagian B (M5, WP-5.3): role DB per skema modul dengan autentikasi peer, setelah T-221/T-222. Dependensi T-221 di TASKS.md berlaku untuk bagian B saja. |

### 4.2 Paralelisme yang aman

- WP-0.4 dan WP-3.1 (bagian dokumen/standar) boleh berjalan sejak M0.
- M10 boleh dimulai setelah M2 selesai, paralel dengan M3–M5, **kecuali** menyentuh berkas yang sedang direstrukturisasi di M5 (koordinasikan per modul).
- Dalam M1, WP-1.2 dikerjakan per domain modul agar perubahan dapat ditinjau kecil-kecil.

## 5. Gerbang Keluar Milestone (Definition of Done)

Sebuah milestone `DONE` hanya bila:
1. Semua WP-nya `DONE` di [PROGRESS.md](./PROGRESS.md) dengan tautan bukti (task file).
2. Gate wajib lulus pada commit terakhir (lihat [03-AGENT-WORKFLOW.md](./03-AGENT-WORKFLOW.md) §4).
3. Kriteria terukur di tabel §3 dibuktikan dengan alat (`tools/analysis/*`, uji integrasi, `systemd-analyze security`, dsb.).
4. Dokumen terkait diperbarui: TASKS.md (kolom Status), dokumen rancangan yang berubah, `DECISIONS.md`, GUIDELINE/GLOSARIUM bila standar/istilah berubah.
5. Tidak ada regresi fungsi: smoke test (setup → login → pasang modul → transaksi inti) lulus.

## 6. Risiko Pelaksanaan

| Risiko | Mitigasi |
|---|---|
| Baseline build/test ternyata merah (belum pernah dijalankan dalam audit) | WP-0.2 adalah gerbang pertama; perbaiki merah sebelum WP lain |
| Guard baru mematahkan klien web/mobile yang ada | harness matriks (T-015) dan pemetaan peran bawaan per persona sebelum pemasangan massal; aktifkan per domain |
| FORCE RLS membuat query yang lupa konteks tenant mengembalikan 0 baris | T-021 sebelum mengaktifkan FORCE di produksi; jalankan uji penuh dengan role non-owner |
| Restrukturisasi DB (M5) bentrok dengan fitur (M10) | kunci per modul; expand/contract; daftar hutang hanya boleh turun |
| Sesi agent terputus di tengah WP | PROGRESS.md + task file append-only + catatan serah terima wajib (03 §6) |
| Keputusan pemilik produk tertunda (D-03, D-07, D-08, D-09, D-10, K-23) | WP yang bergantung ditandai `BLOCKED` dengan nomor keputusan; kerjakan WP lain |

## 7. Mulai dari Sini

Sesi pertama pelaksanaan: **WP-0.1** lalu **WP-0.2**. Jangan menyentuh kode fitur sebelum baseline (T-000) tercatat.
