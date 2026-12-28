# Katalog mapel per kurikulum dan item tagihan

## Informasi Task
- ID: 1797982728
- Tugas: permintaan pemilik; terkait F4.02 dan F4.08
- Keputusan terkait: K-60, K-61, K-75, K-76
- Status: DONE
- Dibuat: 2026-12-23T06:38:48+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
- Mapel diketik satu per satu tanpa kurikulum, rumpun, kelompok, atau fase, dan mapel Yayasan selalu tampil di semua lembaga.
- Tagihan untuk banyak siswa dibuat ulang tiap bulan tanpa jadwal, pencegah tagihan ganda, atau pilihan penerima yang digabung.

## Fitur/Target
- [x] Katalog 183 mapel Kurikulum Merdeka dan K13 dengan saringan kurikulum, jenjang, fase, rumpun, dan kelompok.
- [x] Yayasan memilih lembaga penampil; lembaga mandiri memilih sendiri; keduanya dapat menambah mapel manual.
- [x] Item tagihan dengan penerima gabungan, pratinjau jumlah dan nama, serta pengecualian per siswa.
- [x] Terbit otomatis harian, mingguan, bulanan, per 6 bulan, tahunan, atau tanggal tertentu; jeda, lanjut, akhiri.

## Solusi & Rencana
- Migrasi `20261223000129_subject_catalog.sql` dan `20261223000130_billing_items.sql`.
- Katalog adalah berkas JSON di crate `mod-academic`; mapel baru dibuat di `edu_subjects` saat dipilih.
- Indeks unik `uq_mod_invoices_billing` mencegah tagihan ganda untuk item, periode, dan siswa yang sama.
- Layar "Tagihan massal" diganti "Item tagihan" di alamat yang sama (`/modules/invoicing/bulk-invoices`).

## Progress
### Sudah Dikerjakan
- Semua target bertanda [x].
### Belum Dikerjakan
- Pengingat jatuh tempo ke wali.
- Katalog PAUD, pendidikan khusus, dan K13 SMK kelompok C.
- `schema.generated.ts` hanya diperbarui untuk tabel mapel dan tagihan. Regenerasi penuh ikut memunculkan kolom sistem surat (mis. `verification_token`) di formulir surat; perlu dibereskan lebih dulu.

## Gate
| Perintah | Hasil |
|---|---|
| `cargo test --workspace` (PostgreSQL 17) | 703 lulus, 0 gagal |
| `cargo clippy --workspace --all-targets -- -D warnings`, varian `--no-default-features`, `cargo fmt --check` | OK |
| `tools/analysis/*` sesuai CI | OK |
| `bun run check-types`, `bun test`, `bun run build` | 0 galat; 303 lulus; OK |
| Peramban (Chromium, server uji): pilih mapel untuk satu lembaga, buat, terbitkan, jeda, lanjutkan, ubah, dan akhiri item; tampilan 375px dan tema gelap | OK |
| Terbit otomatis | Lewat uji basis data; belum ditunggu di server yang berjalan sampai tanggalnya |

## Riwayat Pengerjaan
- 2026-12-23T06:38:48+07:00 — backend, layar web, dan dokumen; bukti: tabel Gate.
