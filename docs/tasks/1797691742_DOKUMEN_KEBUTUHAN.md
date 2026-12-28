# Dokumen Kebutuhan

## Informasi Task
- ID: 1797691742
- Tugas: F0.05
- Keputusan terkait: K-67
- Status: DONE
- Dibuat: 2026-12-19T21:49:02+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
Dokumen kebutuhan di `docs/03-requirements/` belum sesuai kode dan K-67:
- `functional-requirements.md`: FR-CORE-02 masih memuat mode `AFFILIATED`. Kode merujuk `FR-EDU-11`, `FR-EDU-12`,
  dan `FR-EDU-13` (`backend/crates/modules/mod-industry`, `mod-library`, `mod-boarding`), tetapi ID itu tidak
  terdefinisi di dokumen.
- `non-functional-requirements.md`: NFR tidak memiliki cara ukur dan tidak terhubung ke tugas penegak. Beberapa klaim
  teknologi tidak ada di kode: presigned URL/S3-MinIO (tidak ada dependensi maupun kode), materialized view,
  PgBouncer, `FlashList`, dan Keychain.
- `srs.md`: diagram dan teks masih menulis "37 kode modul" (yang benar 36), merujuk `BR-ORG-04` dan `AFFILIATED`
  yang sudah dihapus, serta menggambar S3/MinIO seolah sudah ada.

## Fitur/Target
- [x] Setiap FR/NFR yang dirujuk kode terdefinisi. Pemeriksaan: kode `FR-*`/`NFR-*` di `backend`, `frontend`,
  `tools`, dan `docs/system-analysis` dibandingkan dengan `docs/03-requirements/*.md`; selisih kosong.
- [x] Setiap NFR punya cara ukur dan tugas penegak di TASKS.md. Semua ID penegak yang dipakai sudah ada di TASKS.md.

## Solusi & Rencana
1. `functional-requirements.md`: FR-CORE-02 tanpa `AFFILIATED`. FR-EDU-11..13 ditambahkan dengan aturan dari pesan
   galat di kode (kode galat `IND_*`, `IND_PARTNER_DUPLICATE`, dan pesan validasi `library` dan `boarding`).
   FR-EDU-11 dan FR-EDU-13 ditautkan ke FR-EDU-09 dan FR-EDU-10 karena cakupannya sama.
2. `non-functional-requirements.md`: ditulis ulang. Setiap NFR memuat **Ukur**, **Status** (`DITEGAKKAN` atau
   `TARGET`), dan **Penegak**. Klaim yang tidak ada di kode ditandai `TARGET`. NFR-INT-04 mengacu trigger
   `trg_audit_logs_append_only` yang sudah ada.
3. `srs.md`: "37" menjadi "36"; `BR-ORG-04`/`AFFILIATED` diganti dengan `BR-ORG-02` dan catatan K-67; S3/MinIO diberi
   label TARGET.

## Progress
### Sudah Dikerjakan
- Semua butir solusi 1–3.
- Pemeriksaan tautan `docs/`: 0 tautan rusak. `check_plan.py`: OK.

### Belum Dikerjakan
- **Kesenjangan penegak NFR-SEC-04** (berkas privat dengan tautan sementara). F1.06 hanya mencakup masking, akses, dan
  retensi data pribadi. Penyimpanan berkas privat dan presigned URL belum punya tugas tersendiri. Perlu keputusan
  pemilik: menambah lingkup F1.06 atau membuat tugas baru (mengubah jumlah 72 tugas).
- Sisa angka "37 kode modul" di dokumen lain: `docs/modules/conformance.md`, `docs/07-deployment/infrastructure.md`,
  `docs/04-architecture/*`, `docs/06-testing/test-plan.md`, `docs/04-architecture/api-design.md`, dan `docs/02-product/prd.md`.
  Itu lingkup F0.06, F0.07, F0.08, dan F0.10, bukan F0.05.
- Dokumen NFR tidak mengukur angka. Target memori dan latensi di NFR-PERF-01..03 menunggu F6.06.

## Gate
| Perintah | Hasil |
|---|---|
| Selisih kode FR/NFR vs `docs/03-requirements` (`comm -23`) | kosong |
| Pemeriksaan tautan `docs/` | 0 tautan rusak |
| `python3 tools/analysis/check_plan.py` | OK |
