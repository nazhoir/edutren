# Katalog Modul dan Rekayasa Performa

Dokumen ini adalah rujukan kebutuhan pemilik untuk katalog modul pasang-lepas dan rekayasa performa. Setiap bagian
menyatakan:
- **Kondisi kode [AKTUAL]**: crate, manifest, mekanisme, dan tabel yang ada (diverifikasi 2026-12-19).
- **Celah [TARGET]**: yang belum ada, dengan tugas F-ID yang menutupnya.

Katalog resmi ada di `crates/edutren-core/src/module_manifests.json` dan manifest per modul (**63 kode modul** di
`ModuleCode` dalam **38 crate `mod-*`**, ditambah 4 entri `platform` sehingga total **67 entri manifest**). Dokumen ini
sebelumnya menyebut 30, 34, dan 36; ketiganya sudah tidak benar.

---

## 1. Pasang-Lepas Modul

### 1.1 Kondisi kode [AKTUAL]
- **Lapis runtime per ruang kerja**: status aktif modul disimpan dan di-cache (`core_workspace_modules`, cache
  memori). Penolakan endpoint dilakukan oleh guard modul sebelum akses data.
- **Penempatan modul** (`core_module_placements`): driver `EMBEDDED`, `PROCESS`, `CONTAINER`, atau `REMOTE`.
- **Paket `.pmod` bertanda tangan Ed25519** dapat dipasang dan dicopot tanpa restart oleh superadmin.
- **Modul berdata hanya dapat dinonaktifkan**, tidak dicopot (K-67; F2.01).
- **Prasyarat modul** diatur di manifest (`depends_on`). Penegakan prasyarat saat aktivasi: diverifikasi di
  `module_guard` (lihat catatan H-04 di `01-module-catalog.md`).

### 1.2 Celah
- **Lapis kompilasi (fitur crate) untuk binary kecil**: belum ada fitur Cargo per modul di `bins/edutren-server`.
  Target F3.10 atau keputusan pemilik.
- **Pelepasan bundel klien**: pemuatan lazy per modul di web dan mobile belum diverifikasi. Target F5.05.
- **Penjadwal dan worker hanya untuk ruang kerja yang menyalakan modul**: belum diverifikasi. Target F3.06.
- **Data tetap utuh saat nonaktif**: berlaku; diuji ulang dalam F3.09.

---

## 2. Katalog Modul (AKTUAL vs dokumen lama)

Katalog manifest memuat **67 entri**: **63 modul aplikasi** (5 Inti + 58 Plugin) plus 4 entri platform (`files`, `notifications`,
`payments_gateway`, `webhooks`). Beberapa nama dalam dokumen lama tidak sesuai dengan kode:

| Nama di dokumen lama | Nama di kode | Catatan |
|---|---|---|
| `pddikti_connector` (crate `mod-pddikti`) | sama | ok |
| `quality_assurance` (nama lama: penjaminan mutu SPMI) | crate `mod-qa` | juga memuat `lppm_activities` & `lecturer_workload` |
| `lppm_activities` (nama lama: LPPM) | crate `mod-qa` (`lppm_activities.module.json`) | berbagi crate `mod-qa` |
| `blog` | crate `mod-website` (`blog.module.json`) | berbagi crate `mod-website` |
| `students` dengan PPDB | `students` + `admissions` (crate `mod-students`) | sudah dipisah menjadi dua modul |
| `academic`, `teaching_modules`, `journal` | ada | ok |
| `mod-siakad`, `mod-higher-ed` | `mod-higher-ed` (`thesis.module.json`) | nama `mod-siakad` tidak ada |

Konsekuensi: setiap tabel "katalog" dalam dokumen lain harus memakai nama kode modul (`module_manifests.json`) dan
nama crate yang diverifikasi. Penyelarasan manifest dan crate: F3.04.

---

## 3. Hemat Memori dan CPU

### 3.1 Kondisi kode [AKTUAL]
- **Alokator `mimalloc`** dipakai di binary (ditemukan di kode).
- **Cache memori** dengan `moka` untuk status modul dan izin.
- **Invalidasi cache** lewat PostgreSQL `LISTEN`/`NOTIFY`.
- **Antrean kerja** dengan `SKIP LOCKED` untuk outbox dan penjadwal.

### 3.2 Celah
- **Impor dan ekspor berkas besar dengan streaming per baris atau halaman** (`tokio_stream`, penulisan bertahap):
  pustaka itu tidak dipakai di kode; ekspor dan impor masih memuat seluruh data. Target F4.11 dan F6.06.
- **Penyimpanan berkas & S3/R2/MinIO**: berkas privat dikelola oleh `edutren-core/src/files.rs` (`EDUTREN_PRIVATE_STORAGE_DIR`) dan `edutren-core/src/storage_bridge.rs` (mendukung mode `local`, bucket S3-compatible/R2/MinIO pengguna, dan bridge R2 Edutren). **Redis tetap tidak dipakai** di kode maupun CI.
- **Batas RAM backend (150–300 MB)**: belum diukur. Target F6.06.

---

## 4. Optimasi PostgreSQL

### 4.1 Kondisi kode [AKTUAL]
- **Partisi deklaratif** `PARTITION BY RANGE (created_at)` sudah dipakai di `20261202000002_core_auth_modules_audit.sql`
  (audit log). Tabel lain belum dipartisi.
- **Daftar besar** masih memakai `OFFSET`: 42 kemunculan di `crates` (dihitung 2026-12-19).

### 4.2 Celah
- **Paginasi keyset (`UUIDv7`, `WHERE id < $cursor`)** untuk semua daftar besar: belum ada; `OFFSET` masih dipakai.
  Target F4.01.
- **Nol query di dalam perulangan (N+1)** dan penulisan massal dengan `UNNEST`: tidak ditemukan `UNNEST` di kode.
  Target F4.11 dan F6.06.
- **Partisi untuk `edu_attendance_records`, `pos_orders`, `fin_journal_lines`**: nama tabel ini tidak ada di kode
  (tabel aktual: `mod_pos_sales`, `mod_journal_lines`, dan entri presensi di `m_attendance`). Dokumen ini diperbaiki;
  keputusan partisi per tabel ada di F6.06.
- **Indeks parsial (`WHERE deleted_at IS NULL`) dan `INCLUDE`**: belum diverifikasi. Target F6.06.
- **Tampilan terwujud (materialized view)** untuk neraca saldo dan LKPS dengan `REFRESH ... CONCURRENTLY`: tidak
  ditemukan di kode. Target F4.07 (neraca) dan F4.09 (LKPS).

---

## 5. Pustaka Bersama

### 5.1 Backend (`crates/edutren-shared`)
- **Penomoran dokumen**: belum diverifikasi sebagai satu mesin bersama (`SequenceNumberEngine`); penomoran ada di
  `numbering.rs` di `edutren-core`. Target F3.03 (pemisahan modul).
- **Mesin PDF, QR, dan kartu**: belum diverifikasi sebagai satu mesin. Target F4.10 dan F4.04.
- **Mesin tabular streaming CSV dan XLSX**: impor CSV dan XLSX ada per modul; mesin bersama belum diverifikasi.
  Target F4.11.
- **Trait `ApprovalBridge` dan `AuditRecorder`**: audit ada (`core_audit_logs`, dengan guard di setiap tulis); trait
  bersama belum diverifikasi. Target F3.03.

### 5.2 Frontend (`frontend/packages/*`)
Paket yang ada: `api-client`, `config`, `i18n-terms`, `schemas`, `ui`.
- **`@edutren/api-client` dari OpenAPI `utoipa`**: `utoipa` dipakai di backend; generasi klien otomatis diverifikasi
  per tahap. Target F5.01 atau F7.02.
- **`@edutren/schemas` dengan Zod v4**: paket ada.
- **`@edutren/i18n-terms`** untuk empat istilah rumpun: paket ada; pemakaian lintas web dan mobile diverifikasi di F2.07.
- **`@edutren/ui` dengan tabel virtual, form builder, approval timeline, PDF/QR viewer**: paket ada; komponen tabel
  virtual dan pembangkit form belum diverifikasi. Target F5.05.

---

## 6. Tugas Penutup

| Celah | Tugas |
|---|---|
| Katalog, nama crate, manifest | F3.04 |
| Prasyarat modul dan penjadwal per ruang kerja | F3.06 |
| Fitur Cargo per modul, bundel lazy | F3.10, F5.05 |
| Paginasi keyset, N+1, UNNEST, tabel dipartisi, indeks, materialized view | F4.01, F4.11, F4.07, F4.09, F6.06 |
| Streaming impor dan ekspor | F4.11, F6.06 |
| Profil `scale` (Redis, S3/MinIO) dan penyimpanan berkas | Keputusan pemilik; F1.06 |
| Penomoran, PDF, tabular, trait persetujuan dan audit | F3.03, F4.04, F4.10 |
| Paket frontend dan generasi klien | F5.01, F7.02 |
