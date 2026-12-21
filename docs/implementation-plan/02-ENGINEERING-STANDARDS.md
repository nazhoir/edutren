# 02 — Standar Teknis dan Templat

Pelengkap rinci [`GUIDELINE.md`](../../GUIDELINE.md). GUIDELINE memuat aturan singkat dan daftar pelanggaran aktual; dokumen ini memuat **cara menulisnya** (templat yang mengikuti API nyata di repo). Templat yang memakai API yang belum ada ditandai `[belum ada: F<x>.<yy>]` beserta tugas yang membuatnya.

API repo yang dirujuk (terverifikasi 2026-12-19):
- `AuthContext`, `require_roles` (`edutren-core/src/middleware.rs`); `auth.active_module_scope()`.
- `require_permission`, `require_read_permission`, `require_any_permission`, enum `Permission` (`edutren-core/src/permissions.rs`). Varian: `Manage`, `Approve`, `FinanceRead`, `FinanceWrite`, `HrRead`, `HrWrite`, `AcademicRead`, `AcademicWrite`, `CounselingRead`, `CounselingWrite`, `ContentPublish`, `PortalSelf`, `SelfService`, `LetterProcess`, `StoreSell`, `StoreManage`, `AssetManage`, `PayrollPost`.
- `begin_tenant_tx(pool, foundation_id, institution_id)`, `begin_system_tx(pool)` (`edutren-core/src/db.rs`).
- `AppError::{bad_request, not_found, forbidden, conflict, validation}` (`edutren-shared/src/error.rs`); `edutren_shared::http_helpers` (`invalid`, `clean_text`, `allowed`, `parse_date`, `in_scope`).
- `ApiResponse::new`, `KeysetQuery { cursor, limit }`, `PaginatedResponse::from_keyset` (`edutren-shared/src/response.rs`).
- `AuditRecorder::record` + `AuditEntry` (`edutren-shared/src/audit.rs`).
- `SequenceNumberEngine::next_formatted(conn, scope_id, key, prefix)` (`edutren-shared/src/numbering.rs`).
- `ApprovalBridge::enqueue` (`edutren-shared/src/approval.rs`) dan `notifications::publish` (`edutren-core/src/notifications.rs`), keduanya menulis `core_integration_outbox`.

---

## 1. Bahasa dan Penamaan

| Hal | Aturan | Contoh |
|---|---|---|
| Identifier kode (Rust, TS, SQL) | bahasa Inggris, `snake_case` (Rust/SQL), `camelCase`/`PascalCase` (TS) | `record_payment`, `InvoiceRow` |
| Pesan untuk pengguna (`AppError`, UI) | bahasa Indonesia, kalimat lengkap, tanpa detail internal | "Tagihan tidak ditemukan." |
| Komentar | bahasa Indonesia, menjelaskan **mengapa**, bukan mengulang kode; rujuk aturan (`BR-…`, `FR-…`) atau keputusan (`K-…`) bila relevan. Jangan merujuk ID tugas (`F…`) di kode: tugas berganti, aturan tetap | `// BR-FIN-01: koreksi lewat entri balik` |
| Kode galat | `UPPER_SNAKE` berbahasa Inggris, diawali domain bila baru | `INVOICING_OVERPAYMENT` |
| URL dan slug | bahasa Inggris, `kebab-case` atau kata tunggal (K-52) | `/employees/new`, `/modules/academic/academic-years` |
| `rule_ref` | `BR-…`, `FR-…`, `NFR-…` dari `docs/01-business` / `docs/03-requirements` | `Some("BR-GOV-01")` |
| Izin manifest | `modul.aksi` (`read`, `write`, `portal`, `self_service`, …); dipetakan ke varian `Permission` | `invoicing.write` |
| Event | `modul.entitas.kejadian.v<n>` | `invoicing.invoice.paid.v1` |
| Migrasi | `YYYYMMDDNNNNNN_nama_singkat.sql` | `20261210000094_core_memberships_rls.sql` |
| Branch | `feat|fix|refactor|docs|chore/<cakupan>-<ringkas>` | `fix/invoicing-atomic-payment` |
| Commit | Conventional Commits `<tipe>(<cakupan>): <deskripsi imperatif>`, cakupan = nama modul/area | `fix(invoicing): kunci baris saat mencatat pembayaran` |

## 2. Struktur Crate Modul

**Aktual (2026-12-21)**: 26 dari 38 crate modul masih satu berkas `src/lib.rs` berisi router, DTO, handler, query, dan test; 12 sisanya sudah dipecah per area (mis. `mod-employees/src/hr_admin.rs`).

**Target** (dipakai untuk modul baru; modul lama dipecah **hanya** saat tugasnya menyentuh sebagian besar berkas, tidak sebagai pekerjaan terpisah):

```
crates/modules/mod-<id>/
├── Cargo.toml          dependensi hanya ke edutren-core, edutren-shared (dan modul dependensi keras)
├── <kode>.module.json  manifest, dibangkitkan tools/analysis/gen_module_manifests.py
│                       (skema: docs/system-analysis/specs/module-manifest.schema.json)
├── api/<kode>.openapi.json   OpenAPI modul, dibangkitkan gen_module_openapi.py
├── migrations/         migrasi milik modul untuk paket .pmod (K-32); migrasi lama tetap di backend/migrations/
└── src/
    ├── lib.rs          router() + ekspor publik (port) + daftar OpenAPI
    ├── dto.rs          request/response (serde, utoipa::ToSchema, validasi)
    ├── handlers.rs     handler HTTP tipis: otorisasi → validasi → panggil service
    ├── service.rs      aturan bisnis; transaksi; audit; event
    ├── repo.rs         semua SQL modul (selalu ber-scope)
    ├── ports.rs        fungsi publik untuk modul lain (menggantikan akses tabel langsung)
    └── tests.rs        unit test fungsi murni
```

Aturan:
1. Handler tidak menulis SQL langsung bila modul sudah dipecah; SQL hanya di `repo.rs`.
2. Fungsi yang dipakai modul lain hanya lewat `ports.rs` dan wajib memeriksa scope sendiri (tidak mempercayai pemanggil).
3. Fungsi murni (perhitungan, validasi) dipisah agar dapat di-unit-test tanpa DB (pola yang sudah baik: `apply_delta`, `resolve_decision`, `validate_hr_profile`).

## 3. Templat Handler Tulis

Urutan wajib: **(1) izin → (2) validasi input → (3) scope dari token → (4) transaksi tenant → (5) baca dengan kunci + scope → (6) aturan bisnis → (7) tulis → (8) audit → (9) commit → (10) respons**.

```rust
pub async fn record_payment(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<PayRequest>,
) -> Result<Json<ApiResponse<InvoiceRow>>, AppError> {
    // (1) izin di baris pertama
    require_permission(&auth, Permission::FinanceWrite)?;

    // (2) validasi di batas kepercayaan
    if req.amount_minor <= 0 {
        return Err(AppError::bad_request("INVALID_PAYMENT", "Jumlah pembayaran harus positif."));
    }

    // (3) scope SELALU dari token, tidak pernah dari body
    let (scope_type, scope_id) = auth.active_module_scope()?;

    // (4) transaksi dengan konteks tenant (RLS)
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;

    // (5) baca ber-scope + kunci baris (mencegah lost update)
    let invoice = sqlx::query_as::<_, InvoiceRow>(
        r#"SELECT id, scope_type, scope_id, invoice_number, student_id, total_minor, paid_minor,
                  status, channel, created_at
           FROM mod_invoices
           WHERE id = $1 AND scope_type = $2 AND scope_id = $3
           FOR UPDATE"#,
    )
    .bind(id).bind(scope_type.as_str()).bind(scope_id)
    .fetch_optional(&mut *tx).await?
    .ok_or_else(|| AppError::not_found("INVOICE_NOT_FOUND", "Tagihan tidak ditemukan."))?;

    // (6) aturan bisnis (fungsi murni bila memungkinkan)
    let new_paid = invoice.paid_minor.checked_add(req.amount_minor)
        .filter(|v| *v <= invoice.total_minor)
        .ok_or_else(|| AppError::bad_request("OVERPAYMENT", "Jumlah pembayaran melebihi sisa tagihan."))?;

    // (7) tulis (relatif terhadap nilai terkunci; scope tetap disertakan)
    sqlx::query("UPDATE mod_invoices SET paid_minor = $1, status = $2 WHERE id = $3 AND scope_id = $4")
        .bind(new_paid).bind(status_for(new_paid, invoice.total_minor)).bind(id).bind(scope_id)
        .execute(&mut *tx).await?;

    // (8) audit di transaksi yang sama
    AuditRecorder::record(&mut *tx, AuditEntry {
        actor_user_id: Some(auth.user_id),
        foundation_id: auth.foundation_id,
        institution_id: auth.institution_id,
        entity_table: "mod_invoices",
        entity_id: id,
        action: "PAYMENT_RECORDED",
        before_state: AuditRecorder::to_json_opt(Some(&invoice)),
        after_state: Some(serde_json::json!({ "paid_minor": new_paid })),
        ip_address: auth.client_ip.as_deref(), // IP dari proxy tepercaya (config)
    }).await?;

    // (9) commit, (10) respons
    tx.commit().await?;
    fetch_invoice_scoped(&state, &auth, id).await.map(|row| Json(ApiResponse::new(row)))
}
```

Catatan:
- Event lintas modul ditulis ke `core_integration_outbox` **di transaksi yang sama** (mis. `ApprovalBridge::enqueue`, `notifications::publish`).
- Identitas pelaku swalayan (pegawai, siswa, wali) diambil dari token lewat `core_users.person_id` (`portal_self`), bukan body.
- Endpoint yang memindahkan uang diberi `Idempotency-Key` (middleware `idempotency_guard` + `key_required`).

## 4. Templat Handler Baca (daftar)

```rust
pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>, // cursor: Option<Uuid>, limit: Option<i64>
) -> Result<Json<PaginatedResponse<InvoiceRow>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit(); // bawaan 25, batas 1..100
    let rows = sqlx::query_as::<_, InvoiceRow>(
        r#"SELECT ... FROM mod_invoices
           WHERE scope_type = $1 AND scope_id = $2
             AND ($3::uuid IS NULL OR id < $3)
           ORDER BY id DESC
           LIMIT $4"#,
    )
    .bind(scope_type.as_str()).bind(scope_id).bind(page.cursor).bind(limit + 1)
    .fetch_all(&state.pool).await?;
    // ambil limit + 1 baris; from_keyset memotong dan mengisi next_cursor/has_more
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |r| r.id)))
}
```
UUIDv7 membuat urutan `id` sama dengan urutan waktu. Kondisi aktual: baru 5 handler memakai `PaginatedResponse::from_keyset`; 71 query masih `LIMIT 200` tanpa kursor (F4.01).

## 5. SQL

1. Setiap query ke tabel ber-scope memuat predikat scope (GUIDELINE §5.2), termasuk `UPDATE ... WHERE id = $1` setelah pembacaan ber-scope.
2. Tabel anak tanpa kolom scope: `JOIN` ke induk ber-scope.
3. Perubahan status: `UPDATE ... WHERE id = $1 AND status = 'PENDING'` lalu periksa `rows_affected() == 1`, atau `SELECT ... FOR UPDATE`.
4. Massal: `UNNEST($1::uuid[], $2::bigint[])`; dilarang query dalam loop.
5. Uang: `BIGINT` `*_minor`; aritmetika di Rust memakai `checked_add`/`checked_mul`.
6. Jangan membaca/menulis tabel modul lain (GUIDELINE §5.4); gunakan fungsi port modul pemilik.
7. Query string runtime (`sqlx::query*`) dipertahankan; tidak ada makro `query!` di repo (0 pemakaian) sehingga tabel dapat dipindah skema tanpa metadata compile-time.

## 6. Templat Migrasi

```sql
-- 20261210000094_invoice_payment_notes.sql
-- Tahap: EXPAND (tidak menghapus apa pun).
-- Tujuan: catatan kasir per pembayaran tagihan.
-- Pembatalan: lihat bagian Pembatalan di task file (migrasi maju-saja).

-- 1. objek baru, nama tabel selalu berkualifikasi skema modul
CREATE TABLE IF NOT EXISTS m_invoicing.mod_invoice_payment_notes (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    payment_id UUID NOT NULL REFERENCES m_invoicing.mod_invoice_payments(id),
    note TEXT NOT NULL CHECK (length(note) BETWEEN 1 AND 500),
    created_by UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_invoice_payment_notes_scope
    ON m_invoicing.mod_invoice_payment_notes (scope_type, scope_id, id);

-- 2. RLS standar (setiap tabel ber-tenant baru)
ALTER TABLE m_invoicing.mod_invoice_payment_notes ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_invoicing.mod_invoice_payment_notes FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_invoice_payment_notes ON m_invoicing.mod_invoice_payment_notes
    USING (edutren_scope_allowed(scope_type, scope_id));
```

Aturan: satu tujuan per migrasi; header menyebut tahap (EXPAND/MIGRATE/CONTRACT) dan tujuan; tabel modul dibuat di skema `m_<modul>`; `IF NOT EXISTS` bila aman; tidak ada `DROP` tanpa tugas CONTRACT yang disetujui; tidak mengedit migrasi lama.

## 7. OpenAPI

Setiap handler baru/diubah:
```rust
#[utoipa::path(
    post, path = "/api/v1/invoicing/{id}/pay", tag = "Invoicing",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "ID tagihan")),
    request_body = PayRequest,
    responses((status = 200, body = ApiResponse<InvoiceRow>), (status = 404), (status = 409))
)]
```
Daftarkan ke dokumen OpenAPI (inti: `CoreApiDoc` di `edutren-core/src/lib.rs`; modul: daftar OpenAPI modul yang dibangkitkan `gen_module_openapi.py` lalu digabung gateway di `/api/docs/openapi.json`).

## 8. Pengujian

| Jenis | Lokasi | Kapan wajib |
|---|---|---|
| Unit (fungsi murni) | `#[cfg(test)] mod tests` di crate | setiap aturan bisnis baru/diubah; setiap perbaikan bug (regresi) |
| Matriks otorisasi | `backend/tests/authz/` | setiap endpoint tulis baru |
| Integrasi API + DB | `backend/tests/tenant/` memakai PostgreSQL nyata | lintas tenant, alur uang, alur approval, siklus modul |
| Alur lisensi dashboard Edutren | `backend/tests/tenant/tests/license_console_flow.rs` (server tiruan) | perubahan lisensi |
| Kontrak artefak | `tools/analysis/*` (`--check`), skema manifest/event | perubahan manifest, event, OpenAPI, rute |
| Web | `bun run test` (konformansi UI, logika murni `lib/app/*.ts`) | setiap perubahan konfigurasi tampilan atau logika |
| Ujung-ke-ujung browser | belum ada (F5.02) | alur kritis sebelum rilis |

Kondisi aktual (2026-12-19): `cargo test --workspace` menjalankan 497 uji (493 lulus; 1 uji usang dan 3 uji rapuh saat paralel, F0.11); web 164 uji lulus.

Gerbang analisis di `tools/analysis/`:

| Alat | Fungsi |
|---|---|
| `check_endpoint_guards.py` | menolak endpoint tulis tanpa guard/audit (baseline `endpoint_guards.json`) |
| `scope_lint.py` | menolak pembacaan ulang tanpa predikat scope baru (baseline `scope_debt.json`) |
| `db_lint.py` | RLS, FK/SQL lintas modul, uang `float` (baseline `db_debt.json`) |
| `fkscan.py` | daftar FK lintas modul |
| `check_event_contracts.py` | kontrak event beku (`event_contract_frozen.json`) |
| `check_module_conformance.py` | kelengkapan modul |
| `check_plan.py` | konsistensi rencana `docs/implementation-plan/` |
| `gen_module_manifests.py`, `gen_module_openapi.py`, `gen_module_specs.py`, `gen_writable_columns.py`, `gen_ui_capabilities.py`, `gen_demo_schema.py`, `gen_role_grants.py`, `gen_event_catalog.py` | generator artefak; jalankan dengan `--check` di gerbang bila tersedia |
| `inventory.py`, `gen_inventory_md.py` | inventaris endpoint (`gen_inventory_md.py` langsung menulis ulang `docs/system-analysis/07-endpoint-inventory.md`) |

Aturan:
1. Test integrasi memakai database uji terpisah dan role non-owner agar RLS ikut teruji.
2. Setiap test memakai minimal dua tenant (A dan B) bila menyentuh data ber-scope.
3. Penamaan: `<aksi>_<kondisi>_<hasil>` (mis. `pay_by_guardian_is_forbidden`).

## 9. Manifest Modul

Mengikuti `docs/system-analysis/09-module-manifest-spec.md` dan skema JSON. Aturan pelaksanaan:
1. `<kode>.module.json` di akar crate modul, dibangkitkan `tools/analysis/gen_module_manifests.py` dan divalidasi `docs/system-analysis/specs/validate_manifests.py`. Jangan menyunting manifest dengan tangan; ubah generatornya.
2. Kunci manifest: `id`, `name`, `summary`, `version`, `kind`, `publisher`, `trust_tier`, `category`, `applies_to`, `dependencies`, `runtime`, `data`, `sharing`, `contracts`, `permissions`, `ui`, `license`.
3. Manifest adalah sumber metadata modul untuk katalog, kecocokan, menu web (`ui.web`, K-48), dan berbagi data. `ModuleCode` dan `MODULE_ROUTES` di `edutren-shared` tetap sumber rute dan guard untuk modul bawaan; selisih dependensinya diselaraskan di F3.04 (K-25).
4. Perubahan dependensi di manifest = perubahan `Cargo.toml` yang sama (GUIDELINE §5.4).

## 10. Frontend Web (SvelteKit)

```svelte
<script lang="ts">
	import { EmptyState, ErrorState, LoadingState } from "@edutren/ui";
	import { api, type InvoiceRow, EdutrenApiError } from "@edutren/api-client";

	let rows = $state<InvoiceRow[]>([]);
	let loading = $state(true);
	let error = $state<string | null>(null);

	async function load() {
		loading = true;
		error = null;
		try {
			rows = await api.invoicing.list();
		} catch (e) {
			error = e instanceof EdutrenApiError ? e.message : "Data tidak dapat dimuat. Coba lagi.";
		} finally {
			loading = false;
		}
	}
	$effect(() => { load(); });
</script>

{#if loading}<LoadingState />
{:else if error}<ErrorState message={error} onRetry={load} />
{:else if rows.length === 0}<EmptyState title="Belum ada tagihan" />
{:else}<!-- tabel -->{/if}
```
Nama fungsi klien (`api.invoicing.list`) ilustratif; ikuti ekspor nyata `@edutren/api-client`. Aturan: tiga state wajib; tidak ada input UUID manual; tombol aksi disembunyikan bila tidak berizin **dan** server tetap menolak; teks tidak ditulis ulang di banyak tempat (gunakan `@edutren/i18n-terms` untuk istilah per jenis lembaga).

## 11. Mobile (Expo)
Mengikuti GUIDELINE §11. Tambahan: layar baru berbentuk daftar/form/persetujuan dibuat sebagai **layar server-driven** (SDUI deklaratif, D-08); layar statis memakai `lib/api.ts` dan tidak menyimpan token selain di `expo-secure-store`. Aplikasi resmi tidak mengirim header merek; build white-label mengirim `x-tenant-brand-id`/`x-brand-app-id`.

## 12. Larangan Ringkas

- Endpoint tulis tanpa pemeriksaan izin, tanpa scope, atau tanpa audit.
- Query berbasis ID tanpa `scope_id`; `UPDATE` status tanpa kunci/kondisi status lama.
- `f32`/`f64` untuk uang; `.unwrap()`/`.expect()` di jalur request.
- FK atau SQL ke tabel modul lain; impor crate modul yang bukan dependensi keras.
- Mengedit migrasi lama; `DROP` tanpa tugas CONTRACT.
- Rahasia di repo, log, atau environment proses modul.
- `bun run check` tanpa sengaja (menulis ulang berkas); mengubah `bun.lock` manual.
- Menulis "sudah diuji" tanpa menjalankan perintah; menandai tugas `DONE` tanpa bukti di task file.
- Mengerjakan tugas di luar urutan fase tanpa catatan di PROGRESS.md.
- Teks untuk pengguna berbahasa Inggris; URL, identifier, atau kode galat berbahasa Indonesia (K-67 butir 12).
