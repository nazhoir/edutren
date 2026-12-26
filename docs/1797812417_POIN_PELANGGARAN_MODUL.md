# Poin Pelanggaran & Pengasuhan menjadi modul sendiri

## Informasi Task
- ID: 1797812417
- Tugas: keputusan pemilik (2026-12-21): "Jadikan modul terpisah dari BK tapi buat agar bisa terhubung dengan BK". Pencatatan pelanggaran berlaku untuk sekolah, pesantren, dan perguruan tinggi; data tetap per lembaga.
- Keputusan terkait: [1797810000](./1797810000_RUTE_GANDA.md) (pelanggaran tercatat di dua modul)
- Status: DONE
- Dibuat: 2026-12-21T07:20:17+07:00
- Agent/Pengembang: Claude (AI agent, sesi cloud, cabang `feat/poin-pelanggaran`)

## Deskripsi Permasalahan
Pelanggaran dicatat di dua tempat: `m_boarding.pst_violations` (pesantren, dengan sanksi dan status) dan `m_student_affairs.saf_discipline_points` (poin disiplin Kesiswaan). Modul `discipline` hanya facet Kesiswaan, jadi lembaga tanpa Kesiswaan tidak bisa memakainya, dan BK tidak punya jalur resmi menerima rujukan.

## Fitur/Target
- [x] Crate `mod-discipline` (sidecar `edutren-mod-discipline`), prefix `/api/v1/discipline` dan `/api/v1/portal/discipline`, skema `m_discipline`; bukan facet lagi
- [x] Migrasi `20261210000115`: tabel poin dan SP pindah skema tanpa mengubah data; kolom `sanction`, `status` (`OPEN`/`PROCESSED`/`CLOSED`), `referred_at`; catatan pesantren disalin utuh (id, tanggal, kategori, uraian, sanksi, poin asli, status) lalu `pst_violations` dihapus; modul aktif di ruang kerja yang memakai Kesiswaan atau Pesantren
- [x] Aksi `POST /discipline/points/{id}/status` (penanganan + sanksi) dan `POST /discipline/points/{id}/refer` (rujuk ke BK)
- [x] Hubungan ke BK lewat outbox: event `discipline.point.referred.v1` (skema di `mod-discipline/contracts`), worker gateway → `mod_counseling::apply_discipline_referral` → sesi BK `DISCIPLINE_ALERT`; migrasi `20261210000116` menambah `bk_sessions.source_ref` + indeks unik supaya event ulang tidak membuat sesi ganda; tidak ada query lintas skema
- [x] Web: modul "Poin Pelanggaran & Pengasuhan" (Catatan poin, Surat peringatan, aksi Ubah penanganan dan Rujuk ke BK), menu pelanggaran pesantren dan menu poin di Kesiswaan dipindah ke modul ini, portal guru/siswa/wali memakai `/portal/discipline/points`, sesi BK menampilkan sumber rujukan
- [x] Notifikasi wali ([1798299576](./1798299576_CETAK_RAPOR_PORTAL_DAN_KABAR_WALI.md))
- [ ] Ambang sanksi otomatis (gap G-01 di `docs/modules/discipline.md`)

## Dihapus atau dipindah
| Yang dihapus | Alasan | Pengganti |
|---|---|---|
| Tabel `m_boarding.pst_violations` | data pelanggaran ganda | `m_discipline.saf_discipline_points` (data disalin dalam migrasi yang sama) |
| `GET/POST /boarding/violations` | tabel di atas | `GET/POST /discipline/points` |
| `GET/POST /student_affairs/discipline-points`, `GET/POST /student_affairs/warning-letters` | modul pindah | `/discipline/points`, `/discipline/warning-letters` |
| `GET /portal/student_affairs/discipline-points` | modul pindah | `GET /portal/discipline/points` |
| Facet `discipline` di `facets.rs`/`facets.ts`, manifest facet di `mod-student-affairs` | bukan facet lagi | manifest `mod-discipline/discipline.module.json` |

## Solusi & Rencana
- Pembatalan: migrasi baru yang membuat ulang `m_boarding.pst_violations` dan menyalin kembali baris lembaga pesantren (id catatan tidak berubah); tabel poin bisa dikembalikan ke `m_student_affairs` dengan `ALTER TABLE ... SET SCHEMA`.
- Pemakai luar API lama menerima 404; dicatat di PR.
- Alat analisis: `module_facts.py` kini membuang tabel yang di-`DROP TABLE`; `gen_module_manifests.py` mendukung event selain approvals; `gen_writable_columns.py` menolak `source_ref` di PATCH generik.

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x], uji `discipline_referral.rs` (rujukan ditolak bila BK nonaktif, sekali saja, worker idempoten, lembaga lain ditolak).
- Uji migrasi pada basis data baru berisi data pesantren (poin 0, 250, dan −5) dan poin sekolah: semua baris tersalin dengan nilai asli, tabel lama hilang, modul aktif.
### Belum Dikerjakan
- Gap G-01 dan G-02.

## Gate
| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` | OK |
| `cargo test --workspace --all-features` (DB `edutren_test`) | 625 lulus, 0 gagal |
| semua skrip `tools/analysis` (guard, fkscan, db_lint, scope_lint, pii, bahasa, plan, manifest, openapi, event, conformance, spesifikasi) | OK |
| `bun run check-types`, `bun test` (apps/web) | 0 galat, 176/0 |
