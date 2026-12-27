# F4.14 — Audit SISTER (BKD) dan DOI Crossref untuk jurnal

- **Status**: BELUM (audit). Tidak ada ekspor BKD ke format impor SISTER, dan tidak ada generasi XML deposit Crossref. Kriteria selesai tidak tercapai.
- **Waktu**: 2026-12-21T00:18:08+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F4.14 — ekspor draf BKD dalam format impor SISTER; generasi XML deposit DOI Crossref dari `jrn_submissions` terbit. Kriteria: berkas BKD dan XML Crossref lolos validasi skema penyedia; diuji dengan contoh data.

## Temuan
1. **BKD: `sister_payload` hanya salinan input.** `mod-qa/src/lib.rs` `upsert_bkd` membangun `sister` dari field yang dikirim pengguna (`employee_id`, `period_label`, empat nilai SKS) dan menyimpannya di `lppm_bkd_summaries.sister_payload`. Struktur itu bukan format impor SISTER. Tidak ada endpoint ekspor. Satu-satunya rute BKD adalah `GET/POST /bkd` (daftar dan simpan).
2. **Tidak ada XML Crossref.** `mod-journal` hanya menyimpan `doi_prefix` dan `ojs_url`. Rute jurnal: `/journals`, `/journals/{id}/issues`, `/submissions/{id}/status`, `/submissions/{id}/review-package`. Tidak ada rute deposit atau generasi XML.
3. **Yang ada di `mod-repository`** adalah XML OAI-DC (`oai_dc`) untuk repositori, bukan deposit Crossref. Tidak bisa dipakai untuk DOI.
4. **Tidak ada skema validasi penyedia** di repo (XSD SISTER atau Crossref). Kriteria "lolos validasi skema yang disediakan penyedia" belum bisa dijalankan.
5. **Tidak ada uji.** Tidak ada uji ekspor BKD maupun XML Crossref di `backend/tests`.

## Konsistensi dokumen
- `docs/modules/journal.md`: F-11 (DOI & portal publik) dan B-02 (ekspor metadata Crossref/OAI) berstatus **Belum**. Sesuai kode.
- `docs/modules/lppm_activities.md`: F-08 (sinkron SISTER) berstatus **Belum (kolom `sister_payload`)**. Sesuai kode, tetapi perlu dicatat bahwa kolomnya hanya salinan input.

## Perubahan
- Tidak ada perubahan kode atau dokumen.

## Belum / keputusan
- Keputusan pemilik: (a) sumber skema SISTER dan Crossref yang berlaku (versi dan berkas XSD resmi), (b) apakah deposit Crossref memakai akun dan kredensial penyedia (tidak boleh dicetak), (c) daftar kolom BKD yang wajib masuk SISTER.
- Implementasi: ekspor BKD berformat SISTER, generasi XML Crossref untuk naskah terbit, validasi terhadap skema penyedia, dan uji dengan contoh data.
