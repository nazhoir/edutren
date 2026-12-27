# 09 — Spesifikasi Format Modul (Manifest, Paket, Konvensi)

Standar ini membuat setiap modul **dapat dipasang, dicopot, di-upgrade, dan diperiksa secara seragam**. Konteks dan alasan ada di [08-modular-platform-blueprint.md](./08-modular-platform-blueprint.md). Skema formal ada di [specs/](./specs/) dan dapat divalidasi otomatis.

Kedudukan: **rancangan v1**. Satu-satunya hal yang sudah ada di kode adalah `ModuleManifest` statis (kode, nama, ringkasan, kategori, `depends_on`) pada `edutren-shared/src/modules.rs`; seluruh isi dokumen ini memperluasnya menjadi data.

## 1. Berkas

| Berkas | Isi |
|---|---|
| [specs/module-manifest.schema.json](./specs/module-manifest.schema.json) | JSON Schema (draft 2020-12) manifest modul |
| [specs/module-group.schema.json](./specs/module-group.schema.json) | JSON Schema grup modul (bundle/suite) |
| [specs/validate_manifests.py](./specs/validate_manifests.py) | Validator skema + pemeriksaan semantik (`pip install jsonschema`) |
| [specs/examples/](./specs/examples/) | Contoh: `invoicing`, `boarding`, `pddikti_connector`, `sso`, `paket-pesantren`, `suite-keuangan` |

Menjalankan validasi: `python specs/validate_manifests.py` (bawaan memeriksa `specs/examples/`; argumen dapat berupa direktori lain). Keenam contoh lulus; manifest dengan `kind` salah, versi bukan semver, `min_core` hilang, tingkat 2 tanpa container/`api_only`, image tanpa digest, `embedded` dengan tingkat bukan 0, atau sidecar tanpa `resources` ditolak.

## 2. Identitas dan Versi

- `id`: `^[a-z][a-z0-9_]{1,39}$`, **stabil selamanya**. Saat ini terdapat **63** kode modul (`ModuleCode::as_str()`, kompatibel dengan `core_workspace_modules.module_code`) plus **4** manifest `platform` internal di `module_manifests.json` (total 67 entri) [AKTUAL 2026-12-21].
- `version`: semver. Perubahan skema data tidak kompatibel = versi **mayor** baru.
- `kind`: `domain` (fungsi pendidikan/keuangan), `platform` (menyediakan kapabilitas: `sso`, `notifications`, `payments`), `connector` (integrasi eksternal, mis. PDDIKTI).
- `runtime.min_core`: rentang versi inti yang didukung; gerbang menolak pasang bila tidak terpenuhi.

## 3. Bagian Manifest

### 3.1 `applies_to` — kecocokan
- `scopes` menggantikan `ModuleAudience` (`Unit`→`["institution"]`, `Both`→`["foundation","institution"]`) [AKTUAL: `audience()`].
- `categories`: `["*"]` atau subset `FORMAL`, `PESANTREN`, `NON_FORMAL`, `HIGHER_ED`.
- `institution_types.include/exclude`: kode jenis (mis. `SMK`, `AKADEMI`, `LKP_KURSUS`).
- `requires_capabilities`: kapabilitas lembaga (mis. `boarding`) yang **harus** aktif di lembaga; `suggested_capabilities` hanya rekomendasi.
- `fit`: `required | recommended | optional | hidden` per kategori untuk katalog.
- `platforms`: `web`, `mobile`.

Aturan evaluasi: gagal pada `scopes`, `categories`, `institution_types`, atau `requires_capabilities` → **tidak dapat dipasang** (`MODULE_NOT_APPLICABLE`). `fit: hidden` → disembunyikan dari katalog tetapi tidak dilarang bila memenuhi aturan keras.

### 3.2 `dependencies`
- `requires`: dependensi keras dengan rentang versi; `inheritable: true` bila boleh dipenuhi pemasangan di yayasan induk.
- `recommends`: dependensi lunak; `enables` menamai fitur yang aktif bila modul itu ada.
- `conflicts`: modul yang tidak boleh bersama.
- `capabilities.provides/requires`: abstraksi kapabilitas (`identity.sso`, `payments.gateway`, …); `optional: true` untuk kebutuhan yang tidak wajib.
- Aturan semantik yang diperiksa validator: modul tidak boleh sekaligus di `requires` dan `recommends`, tidak boleh bergantung pada dirinya sendiri.
- Aturan yang diperiksa resolver saat runtime (F3.04): siklus, ketersediaan penyedia kapabilitas, kecocokan versi, lingkup (ruang kerja vs yayasan).

### 3.2a `trust_tier` (wajib)
`0` resmi Edutren, `1` mitra terverifikasi, `2` tidak tepercaya. Skema menegakkan: `embedded` hanya tingkat 0 dengan `isolation: none`; `sidecar` wajib menyatakan `isolation` (`os_sandbox`|`container`), `data_access`, dan `resources`; **tingkat 2** wajib `container` + `data_access: api_only` + `image` bersematan digest + `network.egress_mode` ∈ {`none`,`allowlist`} dan tidak boleh mendeklarasikan `sharing`. Lihat [11-module-runtime-analysis.md](./11-module-runtime-analysis.md) §7.

### 3.3 `runtime`
- `model`: `embedded` atau `sidecar`. Sidecar **wajib** punya `binary.targets[]` (`os` = `linux` saja, `arch`, `libc` = `gnu`|`musl`, `sha256`) dan `health`. Gerbang memverifikasi checksum **dan tanda tangan paket** (F3.08) sebelum menjalankan.
- `api_prefix`: prefix di `/api/v1/` (mis. `invoicing`).
- `unit`: unit runtime; beberapa modul bertingkat kepercayaan sama dapat berbagi satu proses/container (menekan jumlah proses).
- `isolation`: `none` (embedded), `os_sandbox` (unit systemd dengan pengguna OS terpisah, cgroup, sandbox), `container` (image OCI).
- `data_access`: `db_role` (role DB khusus skema modul) atau `api_only` (tanpa kredensial DB; wajib tingkat 2).
- `resources`: `memory_mb`, `cpu_millicores`, `db_connections`, `disk_mb` — ditegakkan runner (tugas F3.06); gateway menolak pasang bila melampaui kebijakan instance.
- `network`: `egress_mode` (`none`|`allowlist`|`admin_configured`) dan `egress_hosts`.
- `image`: referensi image OCI **bersematan digest** dan tanda tangan, untuk runner container.
- `idempotent_paths`: endpoint yang mewajibkan `Idempotency-Key` (menggantikan `ModuleRoute.idempotent` dan fungsi `key_required` yang hardcode) [AKTUAL: `idempotency.rs`].

### 3.4 `data` — kontrak database
Lihat [10-database-modularity-plan.md](./10-database-modularity-plan.md). Di manifest:
- `schema`: skema PostgreSQL milik modul (`m_<modul>`).
- `legacy_prefix`: prefiks tabel lama untuk migrasi bertahap (mis. `mod_invoice`).
- `tenant_column`: `scope` (kolom `scope_type` + `scope_id`, RLS standar) atau `none`.
- `tables[]`: nama, klasifikasi PII (`none|personal|sensitive`), `ledger` (append-only), `retention_days`, `exportable`.
- `public_tables`: tabel yang **boleh** dirujuk FK oleh modul dependen keras; selainnya privat.
- `core_references`: entitas inti yang dirujuk lewat FK (`person`, `org_unit`, `academic_period`, `user`, `file`).
- `uninstall.default_policy`, `allow_purge`, `protected_tables` (retensi hukum, mis. jurnal posted, dokumen tersegel).

### 3.5 `contracts`
- `api`: OpenAPI modul.
- `events_published/consumed`: nama `<modul>.<entitas>.<kejadian>.v<n>`, skema JSON; `consumed.optional=true` berarti dependensi lunak.
- `ports`: kontrak sinkron antar modul (mis. `people.lookup`, `attendance.record_leave`) sebagai pengganti pembacaan tabel modul lain.

### 3.6 `permissions`
Kunci `modul.entitas.aksi` (wajib berawalan `id` modul; diperiksa validator), deskripsi, peran bawaan, dan `portal: true` bila boleh dipanggil konteks wali/siswa. Menjadi sumber `Permission` (F1.02) dan matriks akses.

### 3.7 `sharing`
`datasets[]` yang dapat dibagikan lewat yayasan: `id`, `classification`, mode yang didukung, `default_mode` (bawaan `OFF`).

### 3.8 `ui`
- `web.menu`, `web.pages` (jenis `list|detail|form|dashboard|report|custom`, dengan skema halaman), `slots_provided`, `slots_contributed` (mengisi slot modul lain; hanya berlaku bila `requires_module` terpasang).
- `mobile.screens` (jenis `list|detail|form|dashboard|approval|scan|custom`), `api_allowlist` (endpoint yang boleh dipanggil layar), `requires_native`, `min_app`.
- Setiap `permission` yang disebut di UI harus ada di `permissions` (diperiksa validator); setiap kebutuhan native layar harus diumumkan di `ui.mobile.requires_native`.

### 3.9 `domain`, `jobs`, `settings_schema`, `license`
- `domain.default_subdomain`, `path_prefix`, `allow_custom_domain`: usulan alamat modul (nilai awal; admin dapat mengubah).
- `jobs`: tugas terjadwal (`cron` atau `on_event:`), didaftarkan ke scheduler (F4.12).
- `settings_schema`: JSON Schema pengaturan per ruang kerja (membentuk formulir pengaturan otomatis).
- `license`: **tidak berlaku** (K-67: semua modul gratis). Skema dan contoh masih memuat kolom ini; kode tidak memakainya. Penghapusan dari skema dan contoh: F3.04.

## 4. Grup Modul

`kind: bundle` untuk paket pasang bersama (anggota `required`/`optional`, `recommended_for` per kategori/jenis/kapabilitas); `kind: suite` untuk kelompok runtime dengan `menu` dan `domain` bersama. Bundle **tidak** boleh punya `menu`/`domain` (dicek skema). Lihat contoh pada `specs/examples/*.group.json`.

## 5. Format Paket (`.pmod`)

Struktur dan alasan: lihat blueprint §9.1. Aturan pembuatan paket:
1. `module.json` lulus validator; `version` naik setiap rilis.
2. `migrations/` berurutan, **hanya** menyentuh skema modul sendiri (`m_<modul>`) dan tabel inti yang dideklarasikan di `core_references`.
3. Biner sidecar dibangun per target, checksum SHA-256 tercantum di manifest; paket ditandatangani publisher.
4. `api/openapi.yaml` dibangkitkan dari kode (utoipa) agar tidak menyimpang.
5. Skema event ada di `contracts/` dan divalidasi pada uji kontrak.

## 6. Konvensi Penamaan

| Objek | Aturan | Contoh |
|---|---|---|
| Modul | `snake_case`, stabil | `time_off` |
| Skema DB | `m_<modul>` | `m_invoicing` |
| Tabel | `snake_case` jamak, tanpa prefiks modul (skema sudah menjadi namespace) | `m_invoicing.invoices` |
| Kolom kunci | `id` UUIDv7; referensi lintas: `<entitas>_id` | `person_id` |
| Kolom uang | `*_minor BIGINT` + `currency CHAR(3)` bila multi-mata-uang | `amount_minor` |
| Kolom tenant | `scope_type`, `scope_id` (RLS standar) | — |
| Izin | `modul.entitas.aksi` | `invoicing.payment.record` |
| Event | `modul.entitas.kejadian.v<n>` | `invoicing.invoice.paid.v1` |
| Kode galat | `MODUL_ALASAN` | `INVOICING_OVERPAYMENT` |
| Slot UI | `entitas.bagian.jenis` | `student.detail.tabs` |
| Kapabilitas | `domain.kemampuan` | `payments.gateway` |

## 7. Siklus Hidup (kontrak yang harus dipenuhi modul)

Modul tidak menulis alur pasang sendiri; ia **menyatakan** data (manifest, migrasi, seed) dan boleh menyediakan hook:

| Hook | Kapan | Aturan |
|---|---|---|
| `on_install(workspace)` | setelah migrasi dan registrasi | idempoten; hanya menulis data milik modul |
| `on_enable(workspace)` / `on_disable(workspace)` | aktivasi/nonaktif | tidak boleh menghapus data |
| `on_upgrade(from, to)` | setelah migrasi versi | harus aman diulang |
| `export(workspace)` | arsip/ekspor | mengeluarkan seluruh data ruang kerja milik modul dalam format NDJSON berversi |
| `purge(workspace)` | hapus permanen | hanya untuk tabel yang tidak `protected`; tidak boleh menyentuh data modul lain |
| `health()` | pemeriksaan kesehatan | cepat, tanpa efek samping |

## 8. Daftar Periksa Konformansi Modul

Sebuah modul "lulus standar" bila seluruh butir berikut terpenuhi (sebagian dapat diotomasi di CI, F0.11 dan F1.09):

1. Manifest valid dan semantik lulus (`validate_manifests.py`).
2. Tidak ada FK atau SQL ke tabel privat modul lain; referensi lintas lewat entitas inti, ID lunak, port, atau tabel `public_tables` dengan dependensi keras.
3. Semua tabel ber-tenant memakai `scope_type/scope_id` dan kebijakan RLS standar; migrasi menyertakan `FORCE ROW LEVEL SECURITY` (F1.04).
4. Semua endpoint tulis memiliki izin di `permissions` dan guard di handler; mencatat audit.
5. Uang `*_minor BIGINT`; tidak ada `f64` untuk uang.
6. Event diterbitkan lewat outbox, skema tercantum, konsumen idempoten.
7. UI memakai komponen `@edutren/ui`, memiliki state kosong/memuat/gagal, lulus pemeriksaan aksesibilitas (`DESIGN.md`), dan tidak memakai input UUID manual.
8. `export`/`purge` terimplementasi dan teruji; tabel yang tak boleh hilang tercantum di `protected_tables`.
9. Pasang → copot (nonaktifkan) → pasang ulang → copot (arsip) → pasang dari arsip menghasilkan data identik pada uji otomatis.
10. Dokumentasi modul (OpenAPI, izin, event, dataset berbagi) dihasilkan dari manifest.

## 9. Manifest 34 Modul Saat Ini (snapshot rancangan awal)

Tabel ini adalah **bahan historis** saat merancang otomatisasi manifest dari 34 modul awal (F3.04). Sumber manifest aktual saat ini (63 modul aplikasi + 4 platform = 67 entri) ada di `backend/crates/edutren-modhost/src/module_manifests.json` dan `backend/crates/modules/*/*.module.json`. Kolom "Dependensi saat ini" berasal dari `ModuleCode::depends_on` saat analisis awal; kolom "Target" adalah usulan hasil koreksi (bagian 4.3 blueprint). Lingkup: Y = yayasan, L = lembaga. Kategori: F/P/N/H sesuai matriks blueprint §3.3; `*` = semua.

| Modul | Lingkup | Kategori | Dependensi saat ini | Target `requires` | Target `recommends` | Catatan |
|---|---|---|---|---|---|---|
| invoicing | Y+L | * | students | students | wallet, accounting, notifications | FK ke siswa → dependensi keras sah |
| accounting | Y+L | * | invoicing | — | invoicing, expenses, payroll, pos | dependensi keras saat ini tidak terpakai |
| expenses | Y+L | * | employees, approvals | employees, approvals | accounting | FK ke klaim ↔ approval |
| wallet | Y+L | * | id_cards | — | id_cards, pos, invoicing | membaca `mod_id_cards`; gunakan port kartu |
| pos | Y+L | * | invoicing, inventory | — | inventory, wallet, invoicing, accounting | BR-OPS-01: tanpa inventory harus jalan |
| inventory | Y+L | * | — | — | pos | |
| assets | Y+L | * | — | — | accounting | |
| employees | Y+L | * | — | — | — | entitas inti SDM (lihat dokumen 10 §4) |
| recruitment | Y+L | * | employees | employees | website | FK konversi ke pegawai |
| time_off | Y+L | * | employees, attendance | employees | attendance, payroll | menulis presensi `LEAVE`; ganti dengan port |
| payroll | Y+L | * | employees, attendance, time_off, expenses | employees | attendance, time_off, expenses, accounting | membaca klaim biaya; ganti dengan port |
| appraisals | Y+L | * | employees | employees | — | |
| approvals | Y+L | * | — | — | — | `inheritable` untuk lembaga `MANAGED` |
| sign | Y+L | * | — | — | — | |
| letters | Y+L | * | sign | — | sign, approvals | FK `sign_document_id` nullable → lunak |
| id_cards | Y+L | * | — | — | students, employees, wallet | |
| website | Y+L | * | — | — | — | |
| blog | Y+L | * | website | website | — | berbagi crate dengan website |
| elearning | L | * | academic, students | academic, students | teaching_modules, cbt | |
| cbt | L | * | academic, students | academic, students | elearning, sign | |
| library | L | * | students | students | employees | |
| students | Y+L | * | — | — | — | entitas inti peserta didik |
| attendance | Y+L | * | — | — | students, employees | |
| academic | L | * (mode SIAKAD: H + `siakad_pt`) | students, employees | students, employees | — | memuat rute `/higher_ed` (lihat F4.02) |
| teaching_modules | L | F, P, ◐N | academic, elearning | academic | elearning, cbt, ai | |
| counseling | L | F, P, ◐N, ◐H | students, employees | students, employees | student_affairs | |
| student_affairs | L | F, P, H | students, employees | students | employees, sign | FK pembina → ID lunak |
| industry | L | ◐ (`vocational`) | students | students | — | |
| boarding | L | P, ◐F, ◐H (`boarding`) | students | students | wallet, attendance | |
| pddikti_connector | L | H | academic | academic | scheduler | sidecar |
| repository | L | H | academic | academic | journal | membaca siswa dan tesis; gunakan port |
| journal | L | H | — | — | repository | |
| quality_assurance | L | H | academic | academic | lppm_activities | |
| lppm_activities | L | H | employees | employees | quality_assurance | FK ke standar mutu → referensi lunak |

Modul platform baru yang diusulkan: `sso`, `notifications`, `payments_*`, `webhooks`, `federation`, `ai`, `reports` (lihat blueprint §7).
