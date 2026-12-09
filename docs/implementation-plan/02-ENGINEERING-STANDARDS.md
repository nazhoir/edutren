# 02 — Standar Teknis dan Templat

Pelengkap rinci [`GUIDELINE.md`](../../GUIDELINE.md). GUIDELINE memuat aturan singkat dan daftar pelanggaran aktual; dokumen ini memuat **cara menulisnya** (templat yang mengikuti API nyata di repo). Templat yang memakai API yang **belum ada** ditandai `[setelah WP-x.y]` beserta pengganti sementaranya.

API repo yang dirujuk (terverifikasi): `AuthContext` dan `require_roles` (`postren-core/src/middleware.rs`), `auth.active_module_scope()`, `begin_tenant_tx` (`postren-core/src/db.rs`), `AppError::{bad_request, not_found, forbidden, conflict, validation}` (`postren-shared/src/error.rs`), `ApiResponse::new`, `AuditRecorder::record` + `AuditEntry` (`postren-shared/src/audit.rs`), `SequenceNumberEngine::next_formatted(conn, scope_id, key, prefix)` (`postren-shared/src/sequence.rs`).

---

## 1. Bahasa dan Penamaan

| Hal | Aturan | Contoh |
|---|---|---|
| Identifier kode (Rust, TS, SQL) | bahasa Inggris, `snake_case` (Rust/SQL), `camelCase`/`PascalCase` (TS) | `record_payment`, `InvoiceRow` |
| Pesan untuk pengguna (`AppError`, UI) | bahasa Indonesia, kalimat lengkap, tanpa detail internal | "Tagihan tidak ditemukan." |
| Komentar | bahasa Indonesia, menjelaskan **mengapa**, bukan mengulang kode; rujuk aturan (`BR-…`, `T-…`) bila relevan | `// BR-FIN-01: koreksi lewat entri balik` |
| Kode galat | `UPPER_SNAKE`, diawali domain bila baru | `INVOICING_OVERPAYMENT` |
| `rule_ref` | `BR-…`, `FR-…`, `NFR-…` dari `docs/01-business` / `docs/03-requirements` | `Some("BR-GOV-01")` |
| Izin | `modul.entitas.aksi` | `invoicing.payment.record` |
| Event | `modul.entitas.kejadian.v<n>` | `invoicing.invoice.paid.v1` |
| Migrasi | `YYYYMMDDNNNNNN_nama_singkat.sql` | `20261210000010_app_role_force_rls.sql` |
| Branch | `feat|fix|refactor|docs|chore/<cakupan>-<ringkas>` | `fix/invoicing-atomic-payment` |
| Commit | Conventional Commits `<tipe>(<cakupan>): <deskripsi imperatif>`, cakupan = nama modul/area | `fix(invoicing): kunci baris saat mencatat pembayaran` |

## 2. Struktur Crate Modul

**Aktual**: setiap modul satu berkas `src/lib.rs` (159–2.132 baris) berisi router, DTO, handler, query, dan test.

**Target** (dipakai untuk modul baru; modul lama dipecah **hanya** saat WP-nya menyentuh sebagian besar berkas, tidak sebagai pekerjaan terpisah tanpa WP):

```
crates/modules/mod-<id>/
├── Cargo.toml          dependensi hanya ke postren-core, postren-shared (dan modul dependensi keras)
├── module.json         manifest (WP-3.1; skema: docs/system-analysis/specs/module-manifest.schema.json)
├── migrations/         migrasi milik modul (setelah WP-5.2; sebelumnya tetap di backend/migrations/)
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
    // (1) [setelah WP-1.1] require_permission(&auth, Permission::InvoicingPaymentRecord)?;
    //     sementara: require_roles(&auth, FINANCE_ROLES)?;
    require_roles(&auth, FINANCE_ROLES)?;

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
        ip_address: auth.client_ip.as_deref(), // [setelah WP-1.7] IP dari proxy tepercaya
    }).await?;

    // (9) commit, (10) respons
    tx.commit().await?;
    fetch_invoice_scoped(&state, &auth, id).await.map(|row| Json(ApiResponse::new(row)))
}
```

Catatan:
- Event lintas modul ditulis ke outbox **di transaksi yang sama** (setelah WP-2.1).
- Identitas pelaku swalayan (pegawai, siswa) diambil dari token [setelah WP-1.3], bukan body.
- Endpoint yang memindahkan uang diberi `Idempotency-Key` (middleware `idempotency_guard` + `key_required`).

## 4. Templat Handler Baca (daftar)

```rust
pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>, // after: Option<Uuid>, limit: Option<i64>
) -> Result<Json<ApiResponse<Page<InvoiceRow>>>, AppError> {
    // izin baca [setelah WP-1.1]; konteks portal hanya melihat miliknya (WP-1.3)
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.limit.unwrap_or(50).clamp(1, 200);
    let rows = sqlx::query_as::<_, InvoiceRow>(
        r#"SELECT ... FROM mod_invoices
           WHERE scope_type = $1 AND scope_id = $2
             AND ($3::uuid IS NULL OR id < $3)
           ORDER BY id DESC
           LIMIT $4"#,
    )
    .bind(scope_type.as_str()).bind(scope_id).bind(page.after).bind(limit + 1)
    .fetch_all(&state.pool).await?;
    Ok(Json(ApiResponse::new(Page::from_rows(rows, limit))))
}
```
`KeysetQuery`/`Page` belum ada: dibuat di `postren-shared` pada WP-2.4 (T-103). UUIDv7 membuat urutan `id` sama dengan urutan waktu.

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
-- 20261210000010_app_role_force_rls.sql
-- WP-1.5 / T-020. Tahap: EXPAND (tidak menghapus apa pun).
-- Tujuan: role aplikasi non-owner dan FORCE RLS pada tabel ber-tenant.
-- Pembatalan: lihat bagian ROLLBACK di task file (migrasi maju-saja).

-- 1. objek baru
CREATE TABLE IF NOT EXISTS mod_invoice_payments (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    invoice_id UUID NOT NULL REFERENCES mod_invoices(id),
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    channel VARCHAR(20) NOT NULL,
    idempotency_key VARCHAR(120),
    paid_by_user_id UUID NOT NULL,
    paid_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_invoice_payments_scope ON mod_invoice_payments (scope_type, scope_id, id);

-- 2. RLS standar (setiap tabel ber-tenant baru)
ALTER TABLE mod_invoice_payments ENABLE ROW LEVEL SECURITY;
ALTER TABLE mod_invoice_payments FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_mod_invoice_payments ON mod_invoice_payments
    USING (postren_scope_allowed(scope_type, scope_id));
```

Aturan: satu tujuan per migrasi; header menyebut WP/T dan tahap (EXPAND/MIGRATE/CONTRACT); `IF NOT EXISTS` bila aman; tidak ada `DROP` tanpa tugas CONTRACT yang disetujui; tidak mengedit migrasi lama.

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
Daftarkan ke dokumen OpenAPI (inti: `CoreApiDoc`; modul: dokumen modul yang digabung gateway [setelah WP-3.1]).

## 8. Pengujian

| Jenis | Lokasi | Kapan wajib |
|---|---|---|
| Unit (fungsi murni) | `#[cfg(test)] mod tests` di crate | setiap aturan bisnis baru/diubah; setiap perbaikan bug (regresi) |
| Integrasi API + DB | `backend/tests/` (crate uji baru, WP-1.1) memakai PostgreSQL nyata | otorisasi (matriks peran × endpoint), lintas tenant, alur uang, alur approval |
| Kontrak | `tools/` + skema manifest/event | perubahan manifest, event, OpenAPI |
| Smoke | `tools/smoke/` (baru, WP-0.2) | sebelum menutup milestone |

Kondisi aktual: 119 unit test, **0 test integrasi**; skrip smoke "449 assertion" yang disebut dokumen fase **tidak ada di repo**.

Aturan:
1. Test integrasi memakai database uji terpisah dan role non-owner (setelah WP-1.5) agar RLS ikut teruji.
2. Setiap test memakai minimal dua tenant (A dan B) bila menyentuh data ber-scope.
3. Penamaan: `<aksi>_<kondisi>_<hasil>` (mis. `pay_by_guardian_is_forbidden`).

## 9. Manifest Modul

Mengikuti `docs/system-analysis/09-module-manifest-spec.md` dan skema JSON. Aturan pelaksanaan:
1. `module.json` di akar crate modul; divalidasi CI (`validate_manifests.py`).
2. Manifest adalah satu-satunya sumber metadata modul (nama, dependensi, izin, menu, kapabilitas); konstanta `ModuleCode`/`MODULE_ROUTES` di `postren-shared` dipertahankan sebagai **fallback** sampai WP-3.2 selesai, lalu dibangkitkan dari manifest atau dihapus.
3. Perubahan dependensi di manifest = perubahan `Cargo.toml` yang sama (GUIDELINE §5.4).

## 10. Frontend Web (SvelteKit)

```svelte
<script lang="ts">
	import { EmptyState, ErrorState, LoadingState } from "@postren/ui";
	import { api, type InvoiceRow, PostrenApiError } from "@postren/api-client";

	let rows = $state<InvoiceRow[]>([]);
	let loading = $state(true);
	let error = $state<string | null>(null);

	async function load() {
		loading = true;
		error = null;
		try {
			rows = await api.invoicing.list();
		} catch (e) {
			error = e instanceof PostrenApiError ? e.message : "Data tidak dapat dimuat. Coba lagi.";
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
Nama fungsi klien (`api.invoicing.list`) ilustratif; ikuti ekspor nyata `@postren/api-client`. Aturan: tiga state wajib; tidak ada input UUID manual; tombol aksi disembunyikan bila tidak berizin **dan** server tetap menolak; teks tidak ditulis ulang di banyak tempat (gunakan `@postren/i18n-terms` untuk istilah per jenis lembaga).

## 11. Mobile (Expo)
Mengikuti GUIDELINE §11. Tambahan: layar baru berbentuk daftar/form/persetujuan dibuat sebagai **layar server-driven** setelah WP-9.2; sebelum itu, layar statis baru harus memakai `lib/api.ts` dan tidak menyimpan token selain di `expo-secure-store`.

## 12. Larangan Ringkas

- Endpoint tulis tanpa pemeriksaan izin, tanpa scope, atau tanpa audit.
- Query berbasis ID tanpa `scope_id`; `UPDATE` status tanpa kunci/kondisi status lama.
- `f32`/`f64` untuk uang; `.unwrap()`/`.expect()` di jalur request.
- FK atau SQL ke tabel modul lain; impor crate modul yang bukan dependensi keras.
- Mengedit migrasi lama; `DROP` tanpa tugas CONTRACT.
- Rahasia di repo, log, atau environment proses modul.
- `bun run check` tanpa sengaja (menulis ulang berkas); mengubah `bun.lock` manual.
- Menulis "sudah diuji" tanpa menjalankan perintah; menutup WP tanpa bukti.
- Mengerjakan WP di luar urutan tanpa catatan di PROGRESS.md.
