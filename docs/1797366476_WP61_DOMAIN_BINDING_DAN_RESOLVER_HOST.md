# WP-6.1 — Pengikatan domain, resolver Host, verifikasi DNS/TLS (T-230, T-231, T-232)

- Tanggal: 2026-12-16
- Milestone: M6
- Task: T-230 (binding domain), T-231 (resolver Host + token), T-232 (verifikasi domain + TLS terdaftar)
- Status: **DONE** — T-230, T-231, dan T-232 selesai (termasuk UI `/domain` dan callback status TLS dari proxy).

## 1. Skema dan migrasi data (T-230)

Migrasi `20261210000063_domain_bindings.sql`:

| Kolom | Isi |
|---|---|
| `scope_type`, `scope_id` | ruang kerja pemilik binding (RLS + FORCE + `edutren_scope_allowed`) |
| `target_type`, `target_code` | `WORKSPACE` (kode NULL) / `GROUP` / `MODULE` |
| `hostname`, `path_prefix` | unik global per `(hostname, path_prefix)` |
| `kind` | `PLATFORM_SUBDOMAIN` (dibuat dari pola `/domains`) atau `CUSTOM` (domain milik lembaga) |
| `is_primary` | satu per target (indeks unik parsial `NULLS NOT DISTINCT`) |
| `verification_status` | `PENDING` → `VERIFIED` / `FAILED` |
| `verification_token`, `tls_status`, `sso_mode` | token DNS, status sertifikat, mode SSO |

Backfill: setiap baris `core_workspace_domains` menjadi binding — `module_code` NULL → `WORKSPACE`, selain itu → `MODULE`, status `VERIFIED`/`ACTIVE` karena domain itu sudah dilayani. Tabel lama dibiarkan sebagai arsip historis (tidak dihapus agar baseline `db_lint` dan rollback tetap aman).

## 2. API pengelolaan (T-230)

| Endpoint | Perilaku |
|---|---|
| `GET /api/v1/domains` | pola tersimpan (`SINGLE`/`SUBDOMAIN`) + daftar modul **dan grup**; hanya binding `PLATFORM_SUBDOMAIN` |
| `PUT /api/v1/domains` | tulis ulang binding platform untuk target WORKSPACE/MODULE/GROUP; binding `CUSTOM` tidak tersentuh; hostname dipakai ruang kerja lain → `409 DOMAIN_ALREADY_USED` |
| `GET /api/v1/domains/bindings` | semua binding ruang kerja (admin) |
| `POST /api/v1/domains/bindings` | tambah hostname kustom untuk satu target; status `PENDING` + token verifikasi |
| `POST /api/v1/domains/bindings/{id}/verify` | periksa DNS, tandai `VERIFIED`/`FAILED` |
| `GET /api/v1/internal/domain-ask?domain=` | jawaban 200 hanya untuk hostname terverifikasi (reverse proxy on-demand TLS) |

Semua aksi tulis memakai `ensure_admin` (Admin ruang kerja/Superadmin), scope dari token, transaksi tenant, dan dicatat di `core_audit_logs` (`DOMAIN_SETTINGS_UPDATED`, `DOMAIN_BINDING_CREATED`, `DOMAIN_BINDING_VERIFIED`).

## 3. Resolver Host dan validasi token (T-231)

`edutren_core::domains::lookup(pool, host, path)`:

```sql
WHERE hostname = $1 AND verification_status = 'VERIFIED'
  AND (path_prefix = '/' OR $2 = path_prefix OR $2 LIKE path_prefix || '/%')
ORDER BY length(path_prefix) DESC,
         CASE target_type WHEN 'MODULE' THEN 3 WHEN 'GROUP' THEN 2 ELSE 1 END DESC
```

- Prioritas: path terpanjang, lalu **modul > grup > ruang kerja**.
- Query memakai `begin_system_tx` (bypass RLS) karena tujuannya justru melihat binding tenant lain untuk menolaknya.
- `resolve` membungkusnya dengan cache moka TTL **5 detik** (`AppState::host_bindings`), sehingga perubahan binding efektif ≤ 5 detik; setiap perubahan lokal memanggil `invalidate_all`.
- `AuthContext::from_request_parts` memeriksa `Host` + path: binding `FOUNDATION` menuntut `foundation_id` token sama; binding `INSTITUTION` menuntut `institution_id` sama, atau konteks yayasan induknya. Pelanggaran → `403 HOST_CONTEXT_MISMATCH`; superadmin dikecualikan; host tak dikenal (IP/localhost/host API) tidak mengikat konteks.

## 4. Verifikasi domain dan TLS (T-232)

- Token `edutren-verify-<uuid>`; bukti kontrol lewat TXT `_edutren-verify.<host>` = token, atau CNAME `_edutren-verify.<host>` → `<token>.<tujuan>`.
- Pemeriksaan DNS memakai DNS-over-HTTPS (`EDUTREN_DOH_RESOLVER`, bawaan `https://cloudflare-dns.com/dns-query`, timeout 5 dtk) agar bekerja di belakang NAT/container. Fungsi pencocokan TXT/CNAME murni dan diuji unit.
- `domain_ask` (tanpa sesi) memakai `tls_allowed`: `verification_status = 'VERIFIED'` dan `tls_status <> 'FAILED'`. Setelah proxy menerbitkan sertifikat, `POST /api/v1/internal/domain-tls` (`{"domain","status":"ACTIVE"|"FAILED"}`) menulis `tls_status` sehingga UI tidak tertinggal `PENDING`; dilindungi kunci bersama `EDUTREN_PROXY_SECRET` (kosong = 403, salah = 401, perbandingan waktu tetap), hanya untuk hostname `VERIFIED`, dan dicatat di `core_audit_logs` sebagai `DOMAIN_TLS_STATUS_UPDATED` dengan `actor_user_id` NULL (aktor = proxy).
- Dokumentasi Caddy `on_demand_tls.ask` ditambahkan di `docs/07-deployment/deployment-guide.md` §1.5.

## 5. Uji dan gerbang

| Perintah | Hasil |
|---|---|
| `cargo test -p edutren-core --lib -j 1` | **81 lulus** (6 uji baru: path/domain/label, TXT/CNAME, permits, kunci proxy) |
| `cargo test -p edutren-tenant-tests --test domain_bindings -- --test-threads=1` | **5 lulus** (baru) |
| `cargo clippy -p edutren-core -p edutren-server --all-targets -j 1 -- -D warnings` | 0 |
| `cargo fmt --all -- --check` | 0 |
| `python tools/analysis/db_lint.py` | OK |
| `python tools/analysis/scope_lint.py` | OK |
| `python tools/analysis/check_endpoint_guards.py` | 200/200 tulis, 177/177 baca |
| `python tools/analysis/check_plan.py` | 129/129 tugas, 46 WP |
| `bun run check-types` (frontend) | 5 paket lulus, 0 error/0 warning |
| `cargo clippy -p edutren-core -p edutren-tenant-tests -p edutren-server --all-targets -j 1 -- -D warnings` | 0 |

Uji DB `domain_bindings.rs`:

- `resolusi_host_memilih_target_paling_spesifik` — `/` → WORKSPACE, `/g/...` → GROUP, `/g/m/...` → MODULE; `/group-lain` tidak tertangkap prefiks `/g`; host asing → `None`.
- `hostname_unik_dan_pending_tidak_dilayani` — hostname sama di ruang kerja lain → `23505`; `(host, path)` unik; PENDING tidak dilayani dan tidak boleh dapat sertifikat; VERIFIED dilayani; `tls_status='FAILED'` menutup penerbitan.
- `token_terikat_ruang_kerja_binding` — token lembaga/yayasan lain ditolak, yayasan induk boleh, superadmin dikecualikan.
- `http_menolak_token_pada_domain_ruang_kerja_lain` — request bertoken lembaga A ke Host milik lembaga B → **403**; host tak dikenal → 200; host sendiri → 200.
- `callback_tls_proxy_menandai_sertifikat_aktif` — callback mati → 403, kunci salah → 401 (status tidak berubah), status asing → 400, hostname PENDING → 404, `ACTIVE` → 200 + `domain-ask` melayani, `FAILED` → `domain-ask` menolak.

## 6. Sisa

| Butir | Status |
|---|---|
| UI `/domain`: pengikatan grup, daftar binding, dan alur verifikasi domain kustom | selesai (`apps/web/src/routes/domain/+page.svelte`, `check-types` 0 error) |
| `tls_status` kembali `ACTIVE` setelah proxy menerbitkan sertifikat | selesai: `POST /api/v1/internal/domain-tls` (dokumentasi Caddy di deployment guide) |
| Verifikasi tanpa internet keluar (resolver sistem) | DoH saja (`shortcut` di `doh`) |
| SSO lintas domain berbeda basis | WP-6.2 (modul `sso`) |
