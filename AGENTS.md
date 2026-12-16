# AGENTS.md — Pintu Masuk Sesi Kerja

Baca berkas ini lebih dulu di setiap sesi. Isinya ringkas; rincian ada di berkas yang dirujuk.

## 1. Apa Ini

**Postren**: platform ERP modular untuk yayasan dan lembaga pendidikan (formal, pesantren/diniyah, non-formal/kursus, perguruan tinggi). Lembaga dapat berdiri sendiri atau di bawah yayasan. Modul dapat dipasang/dicopot dan diaktifkan per lembaga.

| Bagian | Teknologi | Lokasi |
|---|---|---|
| Backend | Rust (edition 2024), Axum 0.8, sqlx 0.8 (query runtime, tanpa makro `query!`), PostgreSQL 17 | `backend/` — gateway `bins/postren-server`, inti `crates/postren-core`, bersama `crates/postren-shared`, 35 crate `crates/modules/mod-*`, sidecar `crates/module-host`, 4 `services/` |
| Web | SvelteKit 5, Bun, Turborepo | `frontend/apps/web`, paket `frontend/packages/*` |
| Docs | Fumadocs | `frontend/apps/fumadocs` |
| Mobile | Expo (standalone, bukan workspace Bun) | `frontend/apps/mobile` |
| Target produksi | **Linux Ubuntu/Debian saja** (systemd) | — |

## 2. Status Saat Ini (2026-12-16)

Audit menyeluruh selesai. **M0–M3 selesai**; **M4 selesai kecuali WP-4.1 (BLOCKED, butuh host Linux)**; **M5 hampir selesai**: WP-5.1/WP-5.3/WP-5.4 SEBAGIAN, WP-5.2 DONE. **M6 selesai**: WP-6.1 (domain ber-target, resolver Host, verifikasi DNS, status TLS dari proxy) dan WP-6.2 (IdP OIDC minimal di inti + klien per domain, login mobile PKCE, IdP eksternal Google/Microsoft, akun layanan/API key, MFA TOTP).
- 211 endpoint tulis modul + 3 jalur generik `/rows` ber-guard dan teraudit (audit gateway di `module_guard`; `check_endpoint_guards.py` menolak tulis tanpa guard/audit). `GET /api/v1/audit-logs` untuk ADMIN.
- RLS aktif (WP-1.5): `postren_app` non-owner + `FORCE`; konteks tenant per koneksi dari token; 121 pembacaan ulang tanpa predikat dibekukan di `scope_debt.json`; `core_audit_logs` belum ber-RLS.
- Outbox approval punya worker (WP-2.1); pembayaran tagihan atomik + idempoten (WP-2.2); CBT dinilai server, E-Vote & BK terikat identitas lewat rute `/portal/*` (WP-2.3).
- Scheduler ber-kunci DB (WP-3.5): `core_scheduled_jobs` + `core_job_runs`, cron 5 kolom **UTC**, klaim `FOR UPDATE SKIP LOCKED` + lease, backoff; notifikasi bertemplate (in-app/email SMTP/push FCM) lewat outbox; 5 job inti dengan jam eksplisit untuk uji.
- Runtime modul (WP-4.2, berjalan; WP-4.4 DONE): driver `EMBEDDED`/`PROCESS`/`CONTAINER`/`REMOTE` dipilih dari `core_module_placements` (migrasi `000055`); anak proses dihidupkan ulang dengan backoff 1–60 dtk lalu `FAILED` beralasan. Rute, guard, idempotensi, layanan, dan port dibaca dari manifest `runtime.*` + `core_module_ports` (migrasi `000072`) dengan fallback proksi dinamis di gateway; paket `.pmod` bertanda tangan Ed25519 dapat dipasang/dicopot superadmin lewat `POST /api/v1/system/modules/packages/install` dan `.../{id}/uninstall` tanpa rebuild/restart. `postren-agent` (T-304) ada di `bins/postren-agent` (soket Unix `SO_PEERCRED`, 7 operasi tetap, verifikasi paket Ed25519) + template `infra/systemd/`; gateway memakainya untuk pasang/copot modul bila `POSTREN_AGENT_SOCKET` diisi. Sisa: supervisi systemd menggantikan `ProcessRunner` dan unit multi-modul (T-293). WP-4.1 (benchmark runtime) **BLOCKED**: angka butuh host Linux Ubuntu 24.04/Debian 13, harness `infra/loadtest/bench-runtime.sh` sudah siap.
- Uji DB di `backend/tests/tenant` (perlu `postren-db` hidup). Di Windows, `PoolTimedOut`/`LNK1102` sesekali muncul (port-forward Podman, linker); ulangi uji yang gagal sebelum menyimpulkan regresi. Jalankan `cargo test` per paket/per berkas bila linker kehabisan memori/disk.
- Rahasia di `backend/.env`/`infra/.env`; repo git lokal, commit lokal saja (belum ada remote).
- Pemasangan modul butuh `POSTREN_MODULE_ARTIFACT_PUBLIC_KEY` (T-125: checksum tanpa tanda tangan Ed25519 ditolak). Runbook backup/restore + rotasi rahasia: `docs/07-deployment/backup-restore-runbook.md` (uji pulih 2026-12-16).
- Kernel orang (WP-5.1/5.3): `core_person_roles` ber-RLS, trigger `person_id` di `mod_students`/`mod_employees`, dan migrasi `000060`/`000061` memasang `person_id` + indeks + trigger pengisi di 63 tabel siswa/pegawai (`postren_fill_person_from_student`/`_from_employee`); 3 FK lintas modul sudah menjadi referensi lunak. Modul invoicing/industry/library memakai port `people::student_person` + `assert_role`; port baca `people::employee_in_scope`/`student_name`/`student_in_scope`/`employee_person`/`student_labels`/`student_homeroom_is` + predikat `portal_self::owned_person`/`owned_employee_person`, port pemilik `mod_academic` (rombel/jadwal/anggota), `mod_approvals::request_status`, `mod_employees`/`mod_expenses`/`mod_attendance`/`mod_id_cards`/`mod_elearning`/`mod_higher_ed`, dan port tulis `publish_lesson`/`record_leave_days` menghapus 29 pasangan SQL lintas modul (hutang 32 → 3). T-222(d) selesai: migrasi `000079` (`m_attendance`) + `000080` (209 tabel modul lain) memindahkan seluruh 210 tabel modul ke 36 skema `m_<modul>`; `public` hanya `core_*` + `_sqlx_migrations`; `MODULE_SCHEMAS` 37 skema di `postren-core/src/db.rs` dengan GUC tenant + `search_path` di `after_connect` dan `before_acquire`; katalog `generic_crud`/`archive` memakai `current_schemas(false)`. T-222(e) selesai: seluruh SQL statis modul/intis (988 pasangan terverifikasi), `refs`, `sharing`, `archive`, `generic_crud`, helper `in_scope`/`scoped_exists`/`require` menyebut `m_<modul>.<tabel>`. Sisa T-222: 2 pasangan siklus `invoicing<->wallet` (`mod_wallets`/`mod_wallet_transactions`, butuh keputusan arah dependensi atau event/outbox).
- Migrasi modul (WP-5.2): `core_module_migrations` + runner `postren-core/src/migrate` (checksum SHA-256, kunci advisory per modul, satu transaksi per berkas) menerapkan `<POSTREN_MODULES_DIR>/migrations/<modul>/*.sql` saat start; migrasi inti dicatat `legacy`. Generator tenancy `tools/analysis/gen_module_migration.py` + lint `rls_no_policy` di `db_lint.py`.
- Domain (WP-6.1): `core_domain_bindings` (target WORKSPACE/GROUP/MODULE, host+path unik global) dengan backfill dari `core_workspace_domains`; resolver `domains::lookup` (path terpanjang, MODULE > GROUP > WORKSPACE, hanya VERIFIED) ber-cache TTL 5 dtk; middleware menolak token yang tidak cocok dengan Host (`HOST_CONTEXT_MISMATCH`); verifikasi domain kustom via TXT/CNAME (DoH) dan `GET /api/v1/internal/domain-ask` untuk on-demand TLS. UI `/domain` (grup, domain kustom, verifikasi) selesai; `POST /api/v1/internal/domain-tls` (kunci `POSTREN_PROXY_SECRET`) menulis `tls_status` setelah proxy menerbitkan sertifikat.
- Arsip/hapus permanen (WP-5.4): `postren-core/src/archive.rs` (NDJSON `postren-archive/1` + checksum per tabel, impor idempoten, purge anak→induk) dan endpoint `/api/v1/apps/{code}/archive|purge|import` (arsip di `core_tenant_archives` ber-RLS; purge wajib arsip + konteks yayasan). T-227 SEBAGIAN: `infra/postgres/module-roles.sql` (role `postren_mod_<modul>`, isolasi skema teruji) dan `pg_dump -n m_<modul>` + `pg_restore` teruji (`m_appraisals`); sisa peer auth role modul (butuh PostgreSQL Linux).
- Identitas & akses (WP-6.2): IdP OIDC di inti `postren-core/src/sso.rs` (discovery, JWKS EdDSA, authorize/token/userinfo/logout, klien otomatis per domain — publik wajib PKCE `S256`), IdP eksternal Google/Microsoft dengan kebijakan per ruang kerja + tiket sekali pakai, akun layanan/API key `pk_` (hanya hash SHA-256, peran admin ditolak), dan MFA TOTP + kode pemulihan + kebijakan per peran. Rahasia provider hanya di env (`POSTREN_SSO_*`).
- Catatan dev: `sqlx::migrate!` menanam isi berkas saat kompilasi - setelah menambah migrasi, sentuh berkas uji agar binary uji di-rebuild (kalau tidak: `VersionMissing`).
- Payroll (WP-10.1 DONE): `POST /payroll/runs/{id}/post` (izin `PayrollPost`, audit domain, cutoff, tolak posting ganda; slip terkunci `RUN_POSTED`), `PATCH /payroll/payslips/{id}`, `GET/POST /payroll/rates` (tarif berlaku-tanggal BPJS/PPh 21 TER + bracket, migrasi `000073`), hitung server + snapshot tarif + `POST /payroll/runs/{id}/calculate` massal; jam mengajar dari `mod-academic::teaching_hours_for_period` (guru pengganti menerima jam) dan hari alpa dari `mod-attendance::attendance_summary` (`LEAVE` bukan alpa). Nilai tarif resmi K-21 diisi admin (belum diverifikasi ke sumber primer).
- Keuangan (WP-10.2 DONE, K-41): mesin jurnal idempoten `postren-shared/src/journal.rs` + `mod_journal_sources`/`mod_journal_account_mappings` (`GET/POST /accounting/mappings`, migrasi `000074`), hook `invoice_payment`/`invoice_credit_note`/`wallet_topup`/`pos_sale`/`expense_claim`/`payroll_run`; tagihan induk `FOUNDATION` + alokasi per lembaga + pembayaran terpecah idempoten + jurnal per unit (migrasi `000077`, T-044); port `PaymentGateway` + adapter HMAC sandbox, `POST /invoicing/{id}/gateway-charge` (kapabilitas `payments.gateway`), webhook publik bertanda tangan idempoten + audit + job `invoicing.gateway_reconcile` (T-045; penyedia PJP nyata belum); `price_minor` master + `PATCH /inventory/items/{id}/price` (migrasi `000075`), POS harga master/override `StoreManage`, void lewat approval `pos/POS_VOID` + outbox mengembalikan stok/dompet + balik jurnal (migrasi `000076`, T-046). Uji `wp102_finance` 5/5; peta dan celah di `docs/1797410000_WP102_JURNAL_TAGIHAN_INDUK_GATEWAY_POS.md`.
- Akademik/remedial (WP-10.3 DONE, K-42, T-053): nilai akhir `grd_scores.score` dihitung dari `grd_components.remedial_policy` (`HIGHEST`/`CAPPED_KKM`/`AVERAGE`; alias `HIGHEST_SCORE`/`CAPPED_AT_KKM` diterima) dan tiap nilai asli tercatat di `grd_remedial_logs` (`raw_score`, `source_type`, `source_id`, migrasi `000078`, unik per sumber); port `mod_academic::sync_external_score_tx` dipanggil `mod-cbt::submit_attempt` (source `CBT`) dan `mod-elearning::grade_submission` (source `LMS`, nilai ternormalisasi 0–100) dalam transaksi yang sama; komponen dicocokkan dari scope + rombel + mapel, dilewati bila belum ada; rapor ikut nilai akhir. Uji `wp103_grades` 3/3; celah: kuis LMS tanpa pengerjaan (G-04), penugasan remedial otomatis belum ada; rincian di `docs/1797410400_WP103_SINKRON_CBT_LMS_REMEDIAL_RAPOR.md`.
- Tingkat kepercayaan (WP-11.1 SEBAGIAN, K-43, T-297): `postren-core/src/module_trust.rs` menegakkan aturan manifest tingkat 0/1/2 (`trust_tier`, `runtime.isolation/data_access/resources/network/image`), dipanggil preflight `POST /system/modules/packages/install` dan `PUT /system/placements`; layanan ber-`isolation: container` tidak pernah dijalankan `ProcessRunner`, dan `sidecar_env` tidak memberi `DATABASE_URL` untuk tingkat 2/`api_only`. T-295 (driver Podman rootless) BLOCKED: butuh host Ubuntu 24.04+/Debian 13, Quadlet/read-only/cgroup, dan image bertanda tangan (T-298). Uji `postren-core --lib` 109 lulus; rincian di `docs/1797418936_WP111_TINGKAT_KEPERCAYAAN_DAN_DRIVER_CONTAINER.md`.
- WASM/pihak ketiga (WP-11.2 SEBAGIAN, K-44): laporan kelayakan Wasmtime + Component Model dan prototipe wasm inti `infra/wasm-spike/validate.mjs` (74 byte, tanpa impor host, memori maksimum 64 KiB, 7 kasus lulus via Node) + `validator.wit`; WASM hanya untuk validator/templat read-only, bukan modul domain. T-302 BLOCKED: daftar periksa 8 syarat (runner resmi, tingkat 2, tanda tangan/pencabutan, lisensi, model bisnis, tinjauan keamanan, SDK berversi, persetujuan pemilik produk) belum lengkap (T-295/T-298 terbuka). Rincian di `docs/1797419000_WP112_SPIKE_WASM_GERBANG_PIHAK_KETIGA.md`.

Rencana: 12 milestone (M0–M11), 46 paket kerja (WP), 129 tugas. **Milestone M7 selesai**: WP-7.1 (katalog dataset berbagi dari manifest, kebijakan dua sisi ber-RLS, Sharing Gateway `/api/v1/shared/{dataset}` dengan masker/agregasi + log akses); WP-7.2 (preflight bergabung, rekonsiliasi identitas `core_person_links`, lepas mencabut kebijakan, desain modul tingkat yayasan); WP-7.3 (federasi lintas instance: `fed_peers`/`fed_dataset_grants`/`fed_access_log`, peer masuk `/api/v1/public/federation/{dataset}` dengan kunci peer, `POST /federation/pull`). **Milestone M8 selesai** — WP-8.1 DONE (token desain `@postren/ui/tokens.css`, komponen baku dipetakan satu nama satu berkas di kit `apps/web/src/lib` (K-40), tab riwayat audit di halaman detail, uji konformansi UI + langkah CI "UI conformance (T-264)"); WP-8.2 DONE (slot ekstensi lintas modul `lib/app/slots.ts` — tab BK di detail siswa saat modul `counseling` + izin, `session.terminology` dari `/auth/me` untuk istilah per jenis lembaga, menu dari manifest dengan batas domain lewat `GET /api/v1/public/host-context`, merek `core_mobile_brand_configs` di halaman masuk); WP-8.3 DONE (UI 7 modul prioritas diaudit + dikunci uji konformansi, T-111); WP-8.4 DONE (portal wali/peserta didik + preferensi kanal notifikasi tersimpan di server). **Milestone M9 selesai** — WP-9.1 DONE (bootstrap mobile `GET /api/v1/mobile/bootstrap`, kebijakan fitur per merek/merek-modul-peran dengan rollout dan `min_app_version`, kanal OTA rollout + rollback + penandatanganan kode, negosiasi kapabilitas native, UI admin `/mobile`, dokumentasi pipeline OTA); WP-9.2 DONE (manifest layar JSON bertanda tangan JWS EdDSA diverifikasi klien via JWKS, negosiasi `renderer_version=1`, renderer SDUI `list/detail/form/dashboard/approval/scan`, migrasi `approvals`/`expenses`/`wallet`/`operasional` ke SDUI, layar baru `my_invoices`, cache berversi + ETag/304 + TTL dengan fallback offline, tinjauan keamanan/kebijakan toko D-08). Sisa M5: T-222 c (siklus `invoicing↔wallet`) dan retensi arsip. Status terkini selalu di `docs/implementation-plan/PROGRESS.md`.

## 3. Urutan Baca

1. `docs/implementation-plan/PROGRESS.md` — WP aktif.
2. `docs/implementation-plan/03-AGENT-WORKFLOW.md` — protokol sesi (wajib diikuti).
3. Baris WP di `docs/implementation-plan/00-MASTER-PLAN.md` → blok T-xxx di `docs/system-analysis/TASKS.md`.
4. `GUIDELINE.md` (aturan) + `docs/implementation-plan/02-ENGINEERING-STANDARDS.md` (templat) bagian yang relevan.
5. `docs/implementation-plan/01-TARGET-STRUCTURE.md` bila menambah/memindah folder atau crate.
6. `docs/implementation-plan/DECISIONS.md` bila WP bertanda "butuh D-xx/K-xx".

## 4. Sumber Kebenaran

**Kode** > `DECISIONS.md` > `GUIDELINE.md` + `02-ENGINEERING-STANDARDS.md` > `docs/system-analysis/` > dokumen produk lama (`docs/01-…07-`, `00 REFERENCE`). Dokumen produk lama berisi rancangan dan sebagian tertinggal dari kode; bila bertentangan, verifikasi ke kode dan perbaiki dokumennya.

## 5. Aturan Keras

1. Kerjakan hanya WP di PROGRESS sesuai urutan; setiap pekerjaan punya task file `docs/<UNIX>_<NAMA>.md`.
2. Setiap endpoint tulis: periksa izin, scope dari token (bukan body), transaksi tenant, audit (GUIDELINE §5).
3. Jangan mencetak nilai rahasia (`.env`, kredensial); sebut nama key saja.
4. Jangan mengedit migrasi yang sudah ada; migrasi baru mulai `20261210000023_…`.
5. Jangan commit/push kecuali diminta; jangan hapus berkas di luar daftar WP tanpa konfirmasi.
6. Jangan menulis "sudah diuji" tanpa menjalankan gate (GUIDELINE §13); catat perintah + hasil.
7. Jangan memperbaiki pelanggaran lain sambil lalu (GUIDELINE §15) — catat dan biarkan untuk WP-nya.
8. Gunakan `bun run check-types`, bukan `bun run check` (Biome menulis ulang berkas).
9. Akhiri setiap sesi dengan memperbarui task file, PROGRESS.md, dan (bila ada) DECISIONS.md.

## 6. Perintah Penting

```
# backend (dari backend/)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
APP_MODE=migrate cargo run --quiet --bin postren-server

# frontend (dari frontend/)
bun install && bun run check-types && bun run test && bun run build

# audit & rencana (dari akar repo; PowerShell: $env:PYTHONIOENCODING='utf-8')
python tools/analysis/inventory.py
python tools/analysis/fkscan.py
python tools/analysis/check_plan.py
python docs/system-analysis/specs/validate_manifests.py
```

Lingkungan dev: Windows 11, PostgreSQL di container Podman `postren-db` port host 5434. Bahasa dokumen dan pesan pengguna: Indonesia; identifier kode: Inggris.
