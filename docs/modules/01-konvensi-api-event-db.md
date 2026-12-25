# Konvensi API, Event, dan Database Modul

Berlaku untuk setiap modul di `backend/crates/modules/mod-*`. Diperiksa otomatis
oleh `tools/analysis/check_module_conformance.py` (laporan di
[`conformance.md`](./conformance.md)); modul yang gagal tidak boleh diterbitkan
ke katalog.

## 1. API

- Semua rute di bawah `/api/v1`. Rute staf memakai prefix modul
  (`runtime.api_prefix` di manifest); rute wali/siswa di `/api/v1/portal/...`;
  permukaan publik di `/api/v1/public/...`.
- Setiap rute ber-guard `module_guard` (modul aktif di ruang kerja) dan izin
  kasar dari `edutren-core/src/permissions.rs`. Izin manifest diturunkan dari
  guard: `<modul>.read`, `.write`, `.approve`, `.manage`, `.publish`, `.sell`,
  `.store_manage`, `.asset_manage`, `.letter_process`, `.self_service`,
  `.portal`, `.role_access`.
- Endpoint tulis teraudit gateway (`module_guard` + `tools/analysis/endpoint_guards.json`);
  scope tenant selalu dari token, bukan body.
- Kontrak per modul: `api/<id>.openapi.json` di paket. Berkas dibangkitkan dari
  kode (`tools/analysis/gen_module_openapi.py`), bukan ditulis tangan; setiap
  operasi memuat `x-edutren-module` dan `x-edutren-permission`.
- `/api/docs/openapi.json` adalah gabungan inti + modul yang dilayani build ini
  (`edutren_core::module_openapi::merged`). Modul yang tidak terpasang tidak
  muncul, baik path maupun tag.
- Nama field JSON: `snake_case`. Daftar memakai `ListQuery` inti (page/limit/
  search/sort) dan membalas `ApiResponse`.

## 2. Galat

Bentuk galat seragam (`edutren_shared::ErrorBody`):

```json
{ "code": "MODULE_NOT_ENABLED", "rule_ref": "NFR-SEC-02", "message": "...", "trace_id": "..." }
```

- `code` = `<DOMAIN>_<ALASAN>` huruf besar, stabil, tidak diterjemahkan;
  tugas menyebut pola ini sebagai `MODUL_ALASAN`. Kode yang sudah ada:
  `MODULE_NOT_ENABLED`, `MODULE_ACCESS_RESTRICTED`, `ROLE_NOT_ALLOWED`,
  `ACCOUNT_DISABLED`, `MODULE_INDEX_SIGNATURE_INVALID`, `MODULE_ARTIFACT_NOT_LISTED`.
- `message` bahasa Indonesia untuk pengguna; `rule_ref` diisi bila ada aturan
  bisnis di dokumen produk.
- Galat modul tidak boleh membocorkan SQL, path server, atau nilai rahasia.
- Kode baru wajib muncul di `responses` OpenAPI modul bila khusus untuk endpoint
  tersebut.

## 3. Event

- Nama: `<modul>.<entitas>.<kejadian>.v<n>`, snake_case, versi bilangan bulat.
  Contoh: `approvals.request.decided.v1`.
- Penerbit mendeklarasikan `contracts.events_published` (+ `schema`), konsumen
  `contracts.events_consumed` (+ `from_module`, `optional`).
- Skema JSON berada di paket penerbit (`contracts/*.schema.json`) beserta contoh
  payload `*.example.json`. Katalog dibangkitkan dari manifest:
  `docs/system-analysis/specs/events-catalog.json`.
- `python tools/analysis/check_event_contracts.py` menolak perubahan tidak
  kompatibel (properti wajib baru, properti hilang, tipe berubah, event dihapus)
  dibanding `tools/analysis/event_contract_frozen.json`. Perubahan yang disengaja
  diperbarui dengan `--write` setelah disetujui.
- Konsumen wajib idempoten (outbox memakai `idempotency_key` unik) dan toleran
  terhadap properti tambahan versi berikutnya; konsumen `optional: true` tidak
  boleh gagal bila penerbit tidak terpasang.
- Pengiriman lewat `core_integration_outbox`; worker gateway mengklaim dengan
  backoff dan dead-letter (`edutren_core::outbox`).

## 4. Database

- Tabel modul hanya di skema modul (`m_<id>` saat pindah skema; hari ini masih
  prefix legacy `data.legacy_prefix`). Setiap tabel punya `scope_type` +
  `scope_id` (kolom tenant dari `data.tenant_column`).
- Wajib `ALTER TABLE ... ENABLE ROW LEVEL SECURITY` **dan** `FORCE`, dengan
  policy `edutren_scope_allowed(scope_type, scope_id)`; indeks keyset
  `(scope_type, scope_id, created_at, id)`.
- Uang selalu `*_minor BIGINT` + `currency CHAR(3)`; tidak ada `FLOAT/REAL/
  DOUBLE PRECISION` untuk nilai uang (diperiksa `tools/analysis/db_lint.py`).
- FK lintas modul hanya ke tabel yang dipublikasikan penerbit
  (`data.public_tables`); selebihnya lewat port/API, bukan FK langsung.
- Migrasi baru maju-saja dan tidak boleh mengubah berkas lama. Untuk tabel baru
  pakai generator: `python tools/analysis/gen_module_migration.py <modul>`.
- Tabel ledger/keuangan masuk `data.uninstall.protected_tables` (arsip, bukan
  purge).

## 5. Konformansi dan CI

`check_module_conformance.py` memeriksa: manifest + skema, sinkron dengan kode,
paritas tabel, izin guard ↔ manifest, guard + audit endpoint tulis, OpenAPI
sesuai manifest, RLS/FORCE, uang, privasi FK, dan UI generik. Ambang lulus:
**semua modul hijau**; kegagalan menghentikan CI sebelum paket diterbitkan.

Perintah lokal:

```
python tools/analysis/gen_module_manifests.py --check
python tools/analysis/gen_module_openapi.py --check
python tools/analysis/gen_event_catalog.py --check
python tools/analysis/check_event_contracts.py
python tools/analysis/check_module_conformance.py
python tools/modules/edutren_pack.py self-test
python tools/analysis/gen_module_migration.py --self-test
```
