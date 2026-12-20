# Dokumen Deployment dan Operasi

## Informasi Task
- ID: 1797694468
- Tugas: F0.08
- Keputusan terkait: K-26, K-34, K-67
- Status: DONE
- Dibuat: 2026-12-19T22:34:28+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
Enam berkas di `docs/07-deployment/` memuat rujukan tugas lama (T-xxx, WP-x), klaim yang tidak sesuai kode (Redis di CI,
`infra/docker-compose.saas.yml` (sudah tidak ada), tag rilis yang memicu Docker), angka modul lama (37), dan referensi ke berkas yang
tidak ada (`docs/1797420500_…`, `LOCAL_STORAGE_DIR` sebagai variabel yang dibaca kode).

## Fitur/Target
- [x] Semua variabel env yang dibaca `config.rs` terdokumentasi, nama saja (50 nama; tabel §6 `deployment-guide.md`).
  Diperiksa ulang: tidak ada nama yang belum muncul di `docs/07-deployment` atau `docs/04-architecture`.
- [x] Celah yang belum ada diberi ID tugas F6/F7 (atau F1–F3 bila terkait).
- [x] Unit systemd yang disebut (`edutren.service`, `edutren-web.service`) sesuai `installer.rs`.
- [x] Image Docker: `infra/docker-compose.selfhosted.yml` diperiksa (layanan `db`, `api`, `web`; variabel lisensi tidak
  diteruskan, dicatat sebagai celah F6.02).
- [x] Workflow CI: `ci.yml` dan `whitelabel-mobile-factory.yml` dibaca ulang (job, input, layanan `pgvector`).
- [x] Rute OTA (`/api/v1/mobile/bootstrap`, `/api/v1/mobile/ota-channels`) sesuai `mobile.rs`.
- [ ] Langkah installer biner (`edutren-server install`) tidak dijalankan ulang pada sesi ini; hanya nama unit dan
  variabel yang diperiksa.

## Solusi & Rencana
1. Tambah tabel referensi variabel lingkungan ke `deployment-guide.md`.
2. Ganti semua rujukan T-xxx/WP-x dengan F-ID; hapus rujukan Redis dan berkas saas yang tidak ada.
3. Tandai penyimpanan berkas dan pooler sebagai [TARGET]; koreksi jumlah modul.
4. Koreksi `backup-restore-runbook.md`: nama basis data menjadi placeholder; `LOCAL_STORAGE_DIR` dicatat tidak dibaca kode.

## Progress
### Sudah Dikerjakan
- Tabel 50 variabel di `deployment-guide.md` §6; default diambil dari `config.rs` bila ditetapkan kode, "—" bila tidak.
- Rujukan T-xxx/WP-x diganti F-ID di enam berkas (`deployment-guide`, `ci-cd-pipeline`, `backup-restore-runbook`,
  `mobile-ota-pipeline`, `mobile-security-review`, `infrastructure`).
- `infrastructure.md`: penyimpanan berkas ditandai [TARGET F1.06] karena backend belum menyimpan berkas; "37" menjadi "36".
- `ci-cd-pipeline.md`: klaim Redis dihapus (tidak ada di `ci.yml` atau manifes).
- `backup-restore-runbook.md`: `edutren_dev` menjadi placeholder; `LOCAL_STORAGE_DIR` dicatat sebagai variabel yang tidak
  dibaca kode.

### Belum Dikerjakan
- Pengujian ulang langkah installer biner pada host Linux bersih (F6.01).
- `validate_manifests.py` belum dijalankan; paket `jsonschema` belum terpasang di host (ini juga tercatat di F0.06).

## Gate
| Perintah | Hasil |
|---|---|
| Pembandingan 50 nama dari `config.rs` dengan `docs/07-deployment` + `docs/04-architecture` | 0 nama tidak terdokumentasi |
| `grep -rn "T-[0-9]\|WP-\|Redis\|FlashList\|Epic" docs/07-deployment` | tidak ada rujukan aktif; satu kemunculan "Redis" berupa pernyataan negatif di `infrastructure.md` |
| `python3 tools/analysis/check_plan.py` | OK |
| Tautan relatif `docs/` dengan decode URL | 0 rusak (diperiksa setelah penulisan) |

## Riwayat Pengerjaan
- 2026-12-19T22:34:28+07:00 — penulisan ulang dan verifikasi terhadap `config.rs`, `installer.rs`, `ci.yml`, `mobile.rs`, dan compose; bukti: tabel Gate.
