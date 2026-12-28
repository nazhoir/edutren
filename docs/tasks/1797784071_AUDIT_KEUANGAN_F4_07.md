# F4.07 — Audit keuangan (invoicing, accounting, expenses, wallet, pos, inventory, assets)

- **Status**: SEBAGIAN. Audit kurasi tingkat nama, rute, slug, dan kode galat. Alur tagihan → pembayaran → jurnal → laporan belum diuji end-to-end.
- **Waktu**: 2026-12-20T23:27:51+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F4.07 (kriteria: alur tagihan → pembayaran (gateway, dompet, POS) → jurnal otomatis → laporan seimbang teruji; uang selalu `*_minor`).

## Pemeriksaan
- Rute API: semua 15 temuan `reverse_check.py` sudah berlabel target/Belum di bagian A dan bagian H masing-masing dokumen. Callback `POST /public/payments/webhook` ada di inti (ditulis Ada).
- `pos_sale` yang tampil sebagai "tabel tak dikenal" adalah nilai sumber jurnal (`journal source`), bukan nama tabel. Tidak ada masalah.
- Kode galat yang disebut: semua ada di `backend/crates`.
- Uang `*_minor`: pemindaian migrasi untuk kolom uang keuangan (`amount`, `price`, `total`, `balance`, `fee`, dan sejenisnya) tidak menemukan kolom desimal di tujuh modul ini.

## Perbaikan (rute web dan slug)
- `invoicing.md`: H-04 `tagihan-massal`, H-06 `/guardian/invoices` (sebelumnya `/portal/invoicing`, tidak ada). H-05 `laporan` diberi label target (view tidak ada).
- `accounting.md`: slug `accounts`, `journals`, `journals/{id}`, `budgets`, `reports`. Baris rute diperbarui. Tabel lama dengan `jurnal`, `anggaran`, `laporan` diganti.
- `wallet.md`: H-03 `counter` (custom `wallet/counter`); H-05 `/student/wallet` dan `/guardian/wallet` (ada di portal).
- `assets.md`: `tickets`, `loans`; H-05 `/a/{asset_code}` diberi label target (tidak ada `routes/a`).
- `inventory.md`: `/modules/inventory/warehouses`; H-04 `opname` diberi label target (view belum diverifikasi).
- `pos.md`: `/modules/pos/cashier` (custom `pos/cashier`) dan `/modules/pos/reports`.
- Gerbang `gen_module_specs.py --check` OK; `check_plan.py` OK.

## Temuan di luar lingkup (dicatat, belum diperbaiki)
- **`library.fine_amount NUMERIC(12,2)`** (migrasi `20261209000100_fase4_library.sql`, baris 41) melanggar aturan uang `*_minor`. Modul `library` ada di F4.04. Perbaikannya perlu migrasi baru (AGENTS: jangan edit migrasi lama), dan dicatat untuk tugas tersendiri.

## Belum / catatan
- Alur uji end-to-end F4.07 (tagihan → pembayaran gateway/dompet/POS → jurnal otomatis → laporan seimbang) belum dijalankan.
- Pemeriksaan `*_minor` memakai pola nama kolom; belum mencakup semua tabel keuangan secara ketat.
- Status "Belum"/"Sebagian" di bagian 5 tidak diverifikasi dari perilaku.
