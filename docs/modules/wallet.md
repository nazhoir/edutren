# Dompet & Tabungan — `wallet`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `wallet` |
| Nama tampil | Dompet & Tabungan |
| Tier / kategori | Plugin / Keuangan |
| Prefix API | `/api/v1/wallet` |
| Crate | `mod-wallet` |
| Rute web | `/modules/wallet` (daftar), `/modules/wallet/{id}` (target); mobile `wallet.tsx` |
| Menu | Plugin › Keuangan › Dompet & Tabungan |
| Prasyarat (informasi) | `id_cards` (kartu RFID/QR) |
| Terkait | `pos` (belanja), `invoicing` (auto-debit, refund credit note), `pos-hardware-bridge` (pembaca kartu/sidik jari) |
| Status implementasi | Backend: dompet, topup, debit (kartu/sidik jari/PIN + batas harian), PIN + lockout, tabungan bertarget, transfer internal, penarikan tabungan, auto-debit tagihan dengan mandat wali. UI web: generik (buat dompet, Top Up, Debit, Bayar Tagihan). Mobile: `wallet.tsx`. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Dompet cashless siswa/GTK untuk belanja kantin/koperasi, tabungan pendidikan
bertarget, dan pembayaran tagihan otomatis atas persetujuan wali (mandat).

**Termasuk.** Dompet per orang, transaksi (topup, debit, transfer, pembalikan), otorisasi kartu,
sidik jari, PIN, batas harian, tabungan & penarikan, mandat auto-debit, riwayat transaksi, portal
wali (saldo anak, topup, mandat).

**Tidak termasuk.** Penerbitan kartu (`id_cards`), kasir (`pos`), gateway pembayaran topup online (WP-10.2).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Dompet per orang | Satu dompet per orang per jenis (GTK/STUDENT) untuk **seluruh Yayasan**; dipakai di lembaga mana pun di bawahnya (K-108). Lembaga mandiri: per lembaga. | Ada | K-108 |
| F-02 | Topup | Tambah saldo (tunai di loket) dengan `Idempotency-Key`; pelaku tercatat. | Ada | T-070 |
| F-03 | Debit berotorisasi | Debit dengan UID kartu, ID sidik jari dari perangkat, atau PIN; kartu dicabut ditolak. | Ada | BR-CARD-01 |
| F-04 | Batas harian | Batas belanja harian; reset per tanggal. | Ada | — |
| F-05 | PIN + lockout | PIN 4–6 digit (hash); terkunci setelah gagal berulang. | Ada | T-062 |
| F-06 | Tabungan bertarget | Kantong tabungan bernama dengan target. | Ada | 00 REFERENCE/06 |
| F-07 | Transfer internal | Pindah saldo dompet ↔ tabungan. | Ada | — |
| F-08 | Penarikan tabungan | Diotorisasi pengguna yang login (penandatangan = pelaku). | Ada | BR-FIN-03 |
| F-09 | Mandat auto-debit | Wali memberi mandat batas per periode; auto-debit tagihan dalam satu transaksi. | Ada | T-042, BR-FIN-02 |
| F-10 | Riwayat transaksi | Mutasi per dompet dengan saldo berjalan. | Belum (tidak ada endpoint daftar transaksi) | — |
| F-11 | Bekukan/aktifkan | Bekukan dompet (kartu hilang) dan aktifkan kembali. | Belum (status `FROZEN` ada, endpoint tidak) | — |
| F-12 | Reset PIN | Admin membuka kunci PIN. | Belum | catatan WP-1.7 |
| F-13 | Portal wali | Saldo anak, riwayat, topup online, kelola mandat. | Belum | T-112 |
| F-15 | Rekap antarlembaga | Per bulan: uang masuk, terpakai, dan dikembalikan di tiap lembaga, serta selisih yang perlu diselesaikan antarlembaga. Yayasan melihat semua lembaga, lembaga hanya barisnya sendiri. | Ada | K-108 |
| F-14 | Jurnal liabilitas | Topup dompet dijurnal `wallet_topup` (debit CASH, kredit WALLET_LIABILITY); penarikan di loket dijurnal `wallet_withdrawal` (kebalikannya). Jurnal masuk ke buku lembaga tempat transaksi; penjualan dan tagihan punya jurnal sendiri. | Ada | T-092 |
| F-20 | Bayar tagihan oleh wali | Wali membayar tagihan anak dari dompet anak di portal; akunnya menjadi persetujuan, ditandai `GUARDIAN` dan tidak memakai batas mandat. | Ada | K-116 |

## 4. Entitas dan Relasi

| Entitas | Tabel | Deskripsi | Kunci/unik | Siklus |
|---|---|---|---|---|
| Dompet | `mod_wallets` | Saldo, kartu, hash sidik jari, PIN, batas harian, penghitung PIN gagal. | unik `(scope_id, person_id, person_type)`, scope = Yayasan | `ACTIVE`, `FROZEN` |
| Transaksi | `mod_wallet_transactions` | Mutasi saldo + pelaku + lembaga tempat transaksi (`institution_id`). | — | `TOPUP`, `DEBIT`, `TRANSFER_IN`, `TRANSFER_OUT`, `REVERSAL` (jenis, final) |
| Tabungan | `mod_savings` | Kantong tabungan per dompet. | — | — |
| Penarikan | `mod_savings_withdrawals` | Penarikan tabungan + penandatangan. | — | `PENDING`, `APPROVED`, `REJECTED` (kode menulis `APPROVED` langsung) |
| Mandat | `mod_wallet_mandates` | Izin wali mendebit untuk tagihan. | unik `(wallet_id, guardian_person_id)` | aktif / dicabut (`revoked_at`) / kedaluwarsa |

| Relasi | Ketentuan |
|---|---|
| `mod_wallets.person_id` (tanpa FK) + `person_type` | Target: `person_id` = `core_persons.id` dipilih lewat NIK (G-05). |
| `mod_wallet_transactions.wallet_id`, `mod_savings.wallet_id`, `mod_savings_withdrawals.wallet_id/savings_id`, `mod_wallet_mandates.wallet_id` → `mod_wallets` | — |
| `mod_wallet_transactions.actor_user_id`, `mod_savings_withdrawals.authorized_by` → `core_users` | pelaku. |
| `mod_wallet_mandates.guardian_person_id` → `core_persons` | wali pemberi mandat. |
| Masuk: `mod_invoice_adjustments.refund_wallet_id` | refund credit note. |

```mermaid
erDiagram
    mod_wallets ||--o{ mod_wallet_transactions : mutasi
    mod_wallets ||--o{ mod_savings : tabungan
    mod_savings ||--o{ mod_savings_withdrawals : penarikan
    mod_wallets ||--o{ mod_wallet_mandates : mandat
    core_persons ||--o{ mod_wallet_mandates : wali
```

## 5. Halaman dan UI

| ID | Rute web | Jenis | Izin lihat | Status |
|---|---|---|---|---|
| H-01 | `/modules/wallet` | list + kartu ringkasan | `FinanceRead` | Sebagian |
| H-02 | `/modules/wallet/{id}` | detail | `FinanceRead` | Belum |
| H-03 | `/modules/wallet/counter` | custom (loket topup/tarik cepat: pindai kartu → nominal) | `FinanceWrite` | Belum |
| H-04 | mobile `wallet.tsx` | custom | sesuai peran | Ada |
| H-05 | `/student/wallet` (dan `/guardian/wallet`) | detail | `PortalSelf` | Belum |

**H-01:** kartu total saldo titipan, topup hari ini, dompet beku. Cari nama/NIK/UID kartu; filter
jenis (GTK/STUDENT), status, saldo rendah. Kolom: Pemilik (nama), Jenis, Saldo (Rp), Kartu (UID
termasker), Batas harian, Status. Aksi baris: **Top Up**, **Lihat**; Lainnya: Bekukan, Atur batas,
Daftarkan PIN. Kondisi kode: kolom ID orang (UUID), saldo sen, kartu, status; aksi Top Up, Debit,
Bayar Tagihan (ID tagihan).

**H-02:** header pemilik + saldo + status; tab **Mutasi** (riwayat transaksi), **Tabungan**
(kantong + target + progres; tombol Setor, Tarik, Transfer), **Penarikan** (`GET /wallet/{id}/savings/withdrawals`),
**Mandat** (wali, batas periode, kedaluwarsa, cabut), **Keamanan** (PIN, kartu, sidik jari, batas harian),
**Riwayat** (audit).

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Buat dompet | `POST /wallet` | Pemilik (`person_id`, picker orang via NIK; ya), Jenis (`person_type` GTK/STUDENT; ya), UID kartu (`card_uid`; tidak), ID sidik jari (`fingerprint_id`, alias `fingerprint_template`, ID pendaftaran dari perangkat, K-68; tidak) | `INVALID_PERSON_TYPE`, `INVALID_CARD_UID`, `FINGERPRINT_TEMPLATE_NOT_ACCEPTED`, `WALLET_EXISTS` | Ada |
| FM-02 Top up | `POST /wallet/{id}/topup` | Jumlah (`amount_minor`, `MoneyInput`; ya) | > 0 (`INVALID_AMOUNT`) | Ada |
| FM-03 Debit | `POST /wallet/{id}/debit` | Jumlah (ya), UID kartu / sidik jari / PIN (salah satu) | `WALLET_FROZEN`, `CARD_REVOKED`, `PIN_NOT_ENROLLED`, `PIN_REQUIRED`, `INVALID_PIN`, `WALLET_PIN_LOCKED`, `DAILY_LIMIT_EXCEEDED`, `INSUFFICIENT_BALANCE` | Ada |
| FM-04 Batas harian | `PATCH /wallet/{id}/limit` | Batas harian (`daily_limit_minor`; 0 = tanpa batas) | ≥ 0 (`INVALID_LIMIT`) | Ada (API) |
| FM-05 PIN | `POST /wallet/{id}/pin` | PIN (`pin`, input tersembunyi 4–6 digit; ya) + ulangi PIN (UI) | `INVALID_PIN_FORMAT` | Ada (API) |
| FM-06 Tabungan | `POST /wallet/{id}/savings` | Nama (ya), Target (`target_minor`; ya) | `INVALID_SAVINGS` | Ada (API) |
| FM-07 Setor tabungan | `POST /wallet/{id}/savings/{savings_id}/save` | Jumlah (ya) | `INSUFFICIENT_BALANCE`, `SAVINGS_NOT_FOUND` | Ada (API) |
| FM-08 Transfer internal | `POST /wallet/{id}/internal-transfer` | Tabungan (`savings_id`), Arah (`direction` TO_SAVINGS/TO_SPENDING), Jumlah | `INVALID_DIRECTION`, `INSUFFICIENT_BALANCE` | Ada (API) |
| FM-09 Tarik tabungan | `POST /wallet/{id}/savings/{savings_id}/withdraw` | Jumlah (ya), Penandatangan (`authorized_by` = pengguna login, terisi otomatis) | `AUTHORIZER_MISMATCH` (BR-FIN-03), `INSUFFICIENT_SAVINGS` | Ada (API) |
| FM-10 Bayar tagihan | `POST /wallet/{id}/auto-debit` | Tagihan (`invoice_id`, picker tagihan pemilik dompet dari `GET /wallet/{id}/bills`) | `BILL_OF_ANOTHER_PERSON`, `MANDATE_REQUIRED`, `MANDATE_LIMIT_EXCEEDED` (BR-FIN-02), `ALREADY_PAID` | Ada |
| FM-11 Mandat | `POST /wallet/{id}/mandates` | Wali (`guardian_person_id`; pilihan hanya wali siswa pemilik dompet, atau pemiliknya bila pegawai/dewasa), Batas per bulan (ya), Kedaluwarsa | `INVALID_MANDATE_LIMIT`, `WALLET_GUARDIAN_MISSING`, `NOT_WALLET_GUARDIAN` | Ada |

## 7. Tombol dan Aksi

| ID | Tombol | Lokasi | Izin | Konfirmasi | Endpoint | Status |
|---|---|---|---|---|---|---|
| A-01 | Lihat dompet | H-01 | `FinanceRead` | — | `GET /wallet` | Ada (tanpa izin baca khusus) |
| A-02 | Buat dompet | H-01 | `FinanceWrite` | — | `POST /wallet` | Ada |
| A-03 | Top Up | H-01, H-02, H-03 | peran keuangan | ya: nominal | `POST /wallet/{id}/topup` | Ada |
| A-04 | Debit (belanja manual) | H-02, POS | peran keuangan | — | `POST /wallet/{id}/debit` | Ada |
| A-05 | Atur batas harian | H-02 | peran keuangan | — | `PATCH /wallet/{id}/limit` | Ada (API) |
| A-06 | Transfer internal | H-02 tab Tabungan | peran keuangan | — | `POST /wallet/{id}/internal-transfer` | Ada (API) |
| A-07 | Daftarkan PIN | H-02 tab Keamanan | peran keuangan | — | `POST /wallet/{id}/pin` | Ada (API) |
| A-08 | Buat tabungan | H-02 | peran keuangan | — | `POST /wallet/{id}/savings` | Ada (API) |
| A-09 | Setor tabungan | H-02 | `FinanceWrite` | — | `POST /wallet/{id}/savings/{savings_id}/save` | Ada (API) |
| A-10 | Lihat penarikan | H-02 | `FinanceRead` | — | `GET /wallet/{id}/savings/withdrawals` | Ada (API) |
| A-11 | Tarik tabungan | H-02 | peran keuangan | ya: nominal + penandatangan | `POST /wallet/{id}/savings/{savings_id}/withdraw` | Ada (API) |
| A-12 | Bayar tagihan (auto-debit) | H-02 | `FinanceWrite` | ya | `POST /wallet/{id}/auto-debit` | Ada |
| A-13 | Buat mandat | H-02, portal wali | `FinanceWrite` (target: wali `PortalSelf`) | — | `POST /wallet/{id}/mandates` | Ada (API) |
| A-14 | Cabut mandat | H-02, portal | `FinanceWrite` | ya | `POST /wallet/{id}/mandates/{mandate_id}/revoke` | Ada (API) |
| A-20 | Pilih pemilik dompet dari seluruh Yayasan | H-01 | `FinanceRead` | — | `GET /wallet/people/{kind}` | Ada |
| A-21 | Pilih wali pemberi mandat | H-02 | `FinanceRead` | — | `GET /wallet/{id}/mandate-guardians` | Ada |
| A-22 | Pilih tagihan pemilik dompet | H-02 | `FinanceRead` | — | `GET /wallet/{id}/bills` | Ada |
| A-23 | Rekap antarlembaga | `/modules/wallet/rekap` | `FinanceRead` | — | `GET /wallet/recap` | Ada |
| A-15 | Bekukan / aktifkan | H-02 | peran keuangan | ya: alasan wajib saat membekukan | `POST /wallet/{id}/status` | Ada; mengaktifkan kembali juga membuka kunci PIN |
| A-16 | Buka kunci PIN | H-02 | peran keuangan | ya | sama dengan A-15 | Ada |
| A-17 | Riwayat transaksi | H-02 | `FinanceRead` | — | target, belum ada di kode: `GET /wallet/{id}/transactions` | Belum |
| A-18 | Portal wali/siswa: dompet sendiri | portal | `PortalSelf` | — | `GET /portal/wallet` | identitas dari token; tanpa hash PIN dan sidik jari | API Ada |
| A-19 | Ekspor daftar dompet (CSV) | H-01 | `FinanceRead` | — | `GET /wallet/export` | UID kartu dimasker; saldo rupiah utuh | API Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Buat dompet massal | Untuk semua siswa/GTK aktif tanpa dompet (berdasarkan NIK). | Belum |
| B-02 | Impor saldo awal/topup | CSV NIK + nominal + referensi; idempoten per referensi. | Belum |
| B-03 | Atur batas harian massal | Per tingkat/rombel. | Belum |
| B-04 | Ekspor saldo & mutasi | Per periode untuk rekonsiliasi kas. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip | Catatan |
|---|---|---|---|---|---|---|
| Dompet | Ada `POST /wallet` | Ada `GET /wallet` | Belum | batas `PATCH /wallet/{id}/limit`; bekukan Belum | **Tidak boleh** (saldo/riwayat); tutup = bekukan + saldo 0 | — |
| Transaksi | otomatis (topup/debit/transfer/auto-debit) | Belum | Belum | Tidak boleh | Tidak boleh; koreksi = `REVERSAL` | — |
| Tabungan | Ada | lewat dompet (Belum endpoint daftar) | Belum | Belum (nama/target) | Belum (hanya saldo 0) | — |
| Penarikan | Ada | Ada | — | Tidak boleh | Tidak boleh | — |
| Mandat | Ada | Belum | — | Tidak boleh (buat ulang) | cabut Ada | — |

## 10. Alur Status

Dompet: `ACTIVE ↔ FROZEN` (target endpoint). PIN: gagal berulang → terkunci sampai `pin_locked_until`
(otomatis) atau dibuka admin (target). Mandat: aktif → dicabut (`revoked_at`) atau kedaluwarsa
(`expires_at`). Penarikan: kode menulis `APPROVED` langsung; target `PENDING → APPROVED/REJECTED`
bila nominal di atas ambang (approval).

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-09 | Tagihan dibayar dari dompet lewat auto-debit atau dialog Catat pembayaran di modul Tagihan; keduanya memotong saldo pada transaksi yang sama. Di loket dompet dibuka dengan PIN atau mandat wali. | `INSUFFICIENT_BALANCE`, `WALLET_PIN_REQUIRED`, `BILL_OF_ANOTHER_PERSON` | Ada |
| R-01 | Satu dompet per orang per jenis di seluruh Yayasan. | `WALLET_EXISTS` | Ada |
| R-02 | Nominal positif; saldo tidak negatif. | `INVALID_AMOUNT`, `INSUFFICIENT_BALANCE`, CHECK `balance_minor >= 0` | Ada |
| R-03 | Debit: dompet aktif, kartu belum dicabut, PIN benar bila wajib, batas harian. | `WALLET_FROZEN`, `CARD_REVOKED` (BR-CARD-01), `INVALID_PIN`, `WALLET_PIN_LOCKED`, `DAILY_LIMIT_EXCEEDED` | Ada |
| R-04 | PIN 4–6 digit, disimpan hash. | `INVALID_PIN_FORMAT` | Ada |
| R-05 | Penarikan tabungan ditandatangani pengguna yang login. | `AUTHORIZER_MISMATCH` (BR-FIN-03) | Ada |
| R-06 | Auto-debit wajib mandat aktif dan dalam batas periode; semua pembayaran bermandat pada bulan berjalan ikut dihitung. | `MANDATE_REQUIRED`, `MANDATE_LIMIT_EXCEEDED` (BR-FIN-02) | Ada |
| R-07 | Transaksi uang idempoten. | `Idempotency-Key` wajib pada topup/debit/save/withdraw/internal-transfer/auto-debit | Ada |
| R-08 | Setiap mutasi mencatat pelaku. | `mod_wallet_transactions.actor_user_id` | Ada |

## 12. Hak Akses

| Aksi | Izin | Peran bawaan | Catatan |
|---|---|---|---|
| Lihat | `FinanceRead` (target) | ADMIN, FINANCE, TREASURER, CASHIER | Kode: hanya login. |
| Topup, debit, batas, PIN, tabungan, tarik, transfer | `require_roles(FINANCE_ROLES)` | ADMIN, TREASURER, FINANCE, CASHIER/KASIR … | setara izin keuangan (catatan WP-1.2). |
| Buat dompet, setor, auto-debit, mandat | `FinanceWrite` | peran keuangan | — |
| Portal wali (saldo anak, mandat) | `PortalSelf` | GUARDIAN | target. |

## 13. Integrasi, Audit, dan Notifikasi

- **POS:** pembayaran kartu/sidik jari memakai debit dompet. **ID Cards:** UID kartu & pencabutan.
- **Invoicing:** auto-debit (`mod_invoice_payments` kanal WALLET), refund credit note (`REVERSAL`).
- **Accounting:** topup dijurnal `wallet_topup` (debit CASH, kredit WALLET_LIABILITY); refund POS memakai `refund_tx` (mutation `REVERSAL`), jurnal pembalik dibuat oleh POS.
- **Hardware:** `services/pos-hardware-bridge` (RFID, sidik jari).
- **Audit:** gateway (PIN disensor); pelaku per transaksi.
- **Notifikasi (target):** wali — debit/topup, saldo rendah, mandat dipakai; admin — PIN terkunci.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | Riwayat transaksi tidak dapat dibaca (tidak ada endpoint). | Wali/keuangan tidak dapat menelusuri mutasi. | P1 | — |
| G-02 | Bekukan/aktifkan & buka kunci PIN belum ada. | Kartu hilang tidak dapat dibekukan dari aplikasi. | P1 | — |
| G-03 | Detail dompet & loket belum ada; UI meminta UUID orang/tagihan. | Operasional loket lambat. | P1 | T-110 |
| G-04 | `GET /wallet` tanpa izin baca khusus. | Saldo terbaca semua pengguna. | P1 | §10 standar |
| G-05 | `person_id` tanpa FK dan makna ambigu. | Dompet dapat menunjuk orang yang tidak ada. | P2 | T-102 |
| G-06 | Portal wali dan topup online belum ada. | Topup hanya di loket. | P2 | T-112, WP-10.2 |
| G-07 | Topup sudah dijurnal; debit, auto-debit, dan refund belum dijurnal sebagai liabilitas dana titipan. | Sebagian saldo dompet belum tercermin di neraca. | P2 | T-092 lanjutan |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `wallet` |
| Nama manifest | Tabungan |
| Tier | Plugin |
| Kategori | Keuangan (`Finance`) |
| Crate | `mod-wallet` |
| Prefix API | `/api/v1/portal/wallet`, `/api/v1/wallet` |
| Prasyarat (informasi, tidak ditegakkan) | `id_cards` |
| Peran terkait | — |
| UI web generik `/modules/wallet` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/finance/screens/WalletCounter.svelte`, `frontend/apps/web/src/lib/modules/finance/screens/WalletRecap.svelte`, `frontend/apps/web/src/lib/modules/operations/screens/PosCashier.svelte` |
| Jumlah endpoint / tabel | 20 / 5 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/portal/wallet` | `portal_wallets` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | Response | — | — |
| GET | `/wallet` | `list` | staff | FinanceRead | WalletQuery | halaman `WalletRow` | — | — |
| POST | `/wallet` | `create` | staff | FinanceWrite | CreateRequest | `WalletRow` | gateway | — |
| GET | `/wallet/export` | `export_wallets` | staff | FinanceRead | KeysetQuery | Response | — | — |
| GET | `/wallet/people/{kind}` | `list_people` | staff | terautentikasi (tanpa izin khusus) | — |  | — | — |
| GET | `/wallet/recap` | `show_recap` | staff | FinanceRead | RecapQuery | `Recap` | — | — |
| POST | `/wallet/{id}/topup` | `topup` | staff | peran FINANCE_ROLES | AmountRequest | `WalletRow` | gateway | wajib |
| POST | `/wallet/{id}/debit` | `debit` | staff | peran FINANCE_ROLES | DebitRequest | `WalletRow` | gateway | wajib |
| POST | `/wallet/{id}/status` | `set_status` | staff | peran FINANCE_ROLES | WalletStatusRequest | `WalletRow` | gateway | — |
| POST | `/wallet/{id}/internal-transfer` | `internal_transfer` | staff | peran FINANCE_ROLES | InternalTransferRequest | `Value` | gateway | wajib |
| GET | `/wallet/{id}/savings` | `list_savings` | staff | FinanceRead | KeysetQuery | halaman `SavingsRow` | — | — |
| POST | `/wallet/{id}/savings` | `create_savings` | staff | peran FINANCE_ROLES | SavingsRequest | `Value` | gateway | — |
| POST | `/wallet/{id}/savings/{savings_id}/save` | `save` | staff | FinanceWrite | AmountRequest | `Value` | gateway | wajib |
| GET | `/wallet/{id}/savings/withdrawals` | `list_withdrawals` | staff | FinanceRead | KeysetQuery | halaman `WithdrawalRow` | — | — |
| POST | `/wallet/{id}/savings/{savings_id}/withdraw` | `withdraw_savings` | staff | peran FINANCE_ROLES | WithdrawalRequest | `WithdrawalRow` | gateway | wajib |
| POST | `/wallet/{id}/auto-debit` | `auto_debit` | staff | FinanceWrite | AutoDebitRequest | `Value` | gateway | wajib |
| GET | `/wallet/{id}/bills` | `list_bills` | staff | FinanceRead | path:Uuid | daftar `ReferenceRow` | — | — |
| POST | `/wallet/{id}/mandates` | `create_mandate` | staff | FinanceWrite; identitas: current_person | MandateRequest | `Value` | gateway | — |
| POST | `/wallet/{id}/mandates/{mandate_id}/revoke` | `revoke_mandate` | staff | FinanceWrite | — | `Value` | gateway | — |
| GET | `/wallet/{id}/mandate-guardians` | `list_mandate_guardians` | staff | FinanceRead | path:Uuid | daftar `ReferenceRow` | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /portal/wallet`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`WalletQuery`** — dipakai `GET /wallet`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `q` | `Option<String>` | tidak | — |

**`CreateRequest`** — dipakai `POST /wallet`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `person_id` | `Uuid` | ya | — |
| `person_type` | `String` | ya | — |
| `card_uid` | `Option<String>` | tidak | — |
| `fingerprint_template` | `Option<String>` | tidak | Reader enrollment identifier (K-68); `fingerprint_id` is the preferred name. |
| `daily_limit_minor` | `Option<i64>` | tidak | — |

**`RecapQuery`** — dipakai `GET /wallet/recap`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `month` | `Option<String>` | tidak | `YYYY-MM`; empty means this month. |

**`AmountRequest`** — dipakai `POST /wallet/{id}/topup`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `amount_minor` | `i64` | ya | — |

**`DebitRequest`** — dipakai `POST /wallet/{id}/debit`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `amount_minor` | `i64` | ya | — |
| `card_uid` | `Option<String>` | tidak | — |
| `fingerprint_template` | `Option<String>` | tidak | — |
| `pin` | `Option<String>` | tidak | — |

**`WalletStatusRequest`** — dipakai `POST /wallet/{id}/status`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `status` | `String` | ya | — |
| `reason` | `Option<String>` | tidak | — |

**`InternalTransferRequest`** — dipakai `POST /wallet/{id}/internal-transfer`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `savings_id` | `Uuid` | ya | — |
| `direction` | `String` | ya | — |
| `amount_minor` | `i64` | ya | — |

**`SavingsRequest`** — dipakai `POST /wallet/{id}/savings`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `target_minor` | `i64` | ya | — |

**`WithdrawalRequest`** — dipakai `POST /wallet/{id}/savings/{savings_id}/withdraw`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `amount_minor` | `i64` | ya | — |
| `authorized_by` | `String` | ya | — |

**`AutoDebitRequest`** — dipakai `POST /wallet/{id}/auto-debit`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `invoice_id` | `Uuid` | ya | — |

**`MandateRequest`** — dipakai `POST /wallet/{id}/mandates`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `guardian_person_id` | `Option<Uuid>` | tidak | The approving guardian; default: the person bound to the caller's account. |
| `period_limit_minor` | `i64` | ya | — |
| `expires_at` | `Option<chrono::DateTime<chrono::Utc>>` | tidak | — |

### A.4 DTO response

- **`WalletRow`**: `id`, `person_id`, `person_name`?, `person_type`, `institution_name`?, `balance_minor`, `card_uid`?, `status`, `created_at`, `daily_limit_minor`, `spent_today_minor`
- **`Recap`**: `month`, `balance_minor`, `wallet_count`, `rows`
- **`SavingsRow`**: `id`, `wallet_id`, `name`, `target_minor`, `saved_minor`, `created_at`
- **`WithdrawalRow`**: `id`, `savings_id`, `wallet_id`, `amount_minor`, `status`, `authorized_by`, `created_at`

### A.5 Tabel dan kolom

**`mod_savings`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `wallet_id` | `UUID` | ya | — | — | `mod_wallets` |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `target_minor` | `BIGINT` | ya | — | — | — |
| `saved_minor` | `BIGINT` | ya | 0 | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`mod_savings_withdrawals`** — migrasi `20261206000030_wallet_limits.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `savings_id` | `UUID` | ya | — | — | `mod_savings` |
| `wallet_id` | `UUID` | ya | — | — | `mod_wallets` |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'PENDING' | `PENDING`, `APPROVED`, `REJECTED` | — |
| `authorized_by` | `UUID` | ya | — | — | `core_users` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`mod_wallet_mandates`** — migrasi `20261210000014_billing_integrity.sql`; RLS: ya; T-042: mandat wali untuk mendebit dompet otomatis membayar tagihan.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `wallet_id` | `UUID` | ya | — | — | `mod_wallets` |
| `guardian_person_id` | `UUID` | ya | — | — | `core_persons` |
| `period_limit_minor` | `BIGINT` | ya | — | — | — |
| `active` | `BOOLEAN` | ya | TRUE | — | — |
| `expires_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `revoked_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (wallet_id, guardian_person_id)`

**`mod_wallet_transactions`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `wallet_id` | `UUID` | ya | — | — | `mod_wallets` |
| `tx_type` | `VARCHAR(20)` | ya | — | `TOPUP`, `DEBIT`, `TRANSFER_IN`, `TRANSFER_OUT`, `REVERSAL` | — |
| `amount_minor` | `BIGINT` | ya | — | — | — |
| `reference` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `actor_user_id` | `UUID` | tidak | — | — | `core_users` |
| `institution_id` | `UUID` | tidak | — | — | `core_institutions` |

**`mod_wallets`** — migrasi `20261204000001_fase2_modules.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `person_id` | `UUID` | ya | — | — | — |
| `person_type` | `VARCHAR(20)` | ya | — | `GTK`, `STUDENT` | — |
| `balance_minor` | `BIGINT` | ya | 0 | — | — |
| `card_uid` | `VARCHAR(32)` | tidak | — | — | — |
| `fingerprint_hash` | `VARCHAR(64)` | tidak | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'ACTIVE' | `ACTIVE`, `FROZEN` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `pin_hash` | `TEXT` | tidak | — | — | — |
| `daily_limit_minor` | `BIGINT` | ya | 0 | — | — |
| `spent_today_minor` | `BIGINT` | ya | 0 | — | — |
| `spending_date` | `DATE` | tidak | — | — | — |
| `pin_failed_count` | `INTEGER` | ya | 0 | — | — |
| `pin_locked_until` | `TIMESTAMPTZ` | tidak | — | — | — |

Unik: `UNIQUE (scope_id, person_id, person_type)`

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `mod_savings.wallet_id` | `mod_wallets` | `wallet` | tidak |
| `mod_savings_withdrawals.savings_id` | `mod_savings` | `wallet` | tidak |
| `mod_savings_withdrawals.wallet_id` | `mod_wallets` | `wallet` | tidak |
| `mod_savings_withdrawals.authorized_by` | `core_users` | `core` | tidak |
| `mod_wallet_mandates.wallet_id` | `mod_wallets` | `wallet` | tidak |
| `mod_wallet_mandates.guardian_person_id` | `core_persons` | `core` | tidak |
| `mod_wallet_transactions.wallet_id` | `mod_wallets` | `wallet` | tidak |
| `mod_wallet_transactions.actor_user_id` | `core_users` | `core` | tidak |
| `mod_wallet_transactions.institution_id` | `core_institutions` | `core` | tidak |
| `mod_invoice_adjustments.refund_wallet_id` (modul `invoicing`) | `mod_wallets` | `wallet` | masuk |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `ALREADY_PAID` | — | Tagihan sudah lunas. | POST /wallet/{id}/auto-debit |
| `AUTHORIZER_MISMATCH` | BR-FIN-03 | Penarikan tabungan harus diotorisasi oleh pengguna yang sedang login. | POST /wallet/{id}/savings/{savings_id}/withdraw |
| `BILL_OF_ANOTHER_PERSON` | BR-FIN-02 | Tagihan ini bukan milik pemilik dompet. | POST /wallet/{id}/auto-debit |
| `CARD_REVOKED` | BR-CARD-01 | Kartu sudah dicabut atau diganti kartu baru. | POST /wallet/{id}/debit |
| `DAILY_LIMIT_EXCEEDED` | — | Batas belanja harian dompet terlampaui. | POST /wallet/{id}/auto-debit; POST /wallet/{id}/debit |
| `INSUFFICIENT_BALANCE` | — | Saldo dompet hanya {balance}. | POST /wallet/{id}/auto-debit; POST /wallet/{id}/debit; POST /wallet/{id}/internal-transfer; POST /wallet/{id}/savings/{savings_id}/save |
| `INSUFFICIENT_SAVINGS` | — | Saldo tabungan tidak mencukupi untuk penarikan. | POST /wallet/{id}/savings/{savings_id}/withdraw |
| `INVALID_AMOUNT` | — | Jumlah harus positif. | POST /wallet/{id}/auto-debit; POST /wallet/{id}/debit; POST /wallet/{id}/internal-transfer; POST /wallet/{id}/savings/{savings_id}/save; POST /wallet/{id}/savings/{savings_id}/withdraw; POST /wallet/{id}/topup |
| `INVALID_AUTHORIZED_BY` | — | Penandatangan harus berupa UUID. | POST /wallet/{id}/savings/{savings_id}/withdraw |
| `INVALID_CARD_UID` | — | UID kartu tidak valid. | POST /wallet |
| `INVALID_DAILY_LIMIT` | — | Batas belanja harian tidak boleh kurang dari 0. | POST /wallet |
| `INVALID_DIRECTION` | — | Arah harus TO_SAVINGS atau TO_SPENDING. | POST /wallet/{id}/internal-transfer |
| `INVALID_MANDATE_LIMIT` | — | Batas mandat harus positif. | POST /wallet/{id}/mandates |
| `INVALID_MONTH` | — | Bulan harus berformat YYYY-MM. | GET /wallet/recap |
| `INVALID_PERSON_TYPE` | — | Jenis orang harus GTK atau STUDENT. | POST /wallet |
| `INVALID_PIN` | — | PIN tidak valid. | POST /wallet/{id}/debit |
| `INVALID_SAVINGS` | — | Nama dan target tabungan wajib diisi. | POST /wallet/{id}/savings |
| `MANDATE_LIMIT_EXCEEDED` | BR-FIN-02 | Sisa batas mandat wali bulan ini hanya {left}. | POST /wallet/{id}/auto-debit |
| `MANDATE_NOT_FOUND` | — | Mandat tidak ditemukan atau sudah dicabut. | POST /wallet/{id}/mandates/{mandate_id}/revoke |
| `MANDATE_REQUIRED` | BR-FIN-02 | Auto-debit memerlukan mandat wali yang aktif untuk dompet ini. | POST /wallet/{id}/auto-debit |
| `NOT_WALLET_GUARDIAN` | BR-FIN-02 | Mandat hanya bisa diberikan oleh wali pemilik dompet ini. | POST /wallet/{id}/mandates |
| `PIN_NOT_ENROLLED` | — | PIN belum didaftarkan pada dompet. | POST /wallet/{id}/debit |
| `PIN_REQUIRED` | — | PIN diperlukan. | POST /wallet/{id}/debit |
| `SAVINGS_NOT_FOUND` | — | Tabungan tidak ditemukan. | POST /wallet/{id}/internal-transfer; POST /wallet/{id}/savings/{savings_id}/save; POST /wallet/{id}/savings/{savings_id}/withdraw |
| `WALLET_EXISTS` | — | Dompet untuk orang ini sudah ada. | POST /wallet |
| `WALLET_FROZEN` | — | Dompet sedang dibekukan. | POST /wallet/{id}/auto-debit; POST /wallet/{id}/debit |
| `WALLET_GUARDIAN_MISSING` | BR-FIN-02 | Pemilik dompet belum punya wali. Tambahkan wali di data peserta didik dulu. | POST /wallet/{id}/mandates |
| `WALLET_NOT_FOUND` | — | Dompet tidak ditemukan. | GET /wallet/{id}/bills; GET /wallet/{id}/mandate-guardians; POST /wallet; POST /wallet/{id}/auto-debit; POST /wallet/{id}/debit; POST /wallet/{id}/internal-transfer; POST /wallet/{id}/mandates; POST /wallet/{id}/savings; POST /wallet/{id}/status; POST /wallet/{id}/topup |
| `WALLET_PIN_LOCKED` | — | PIN terkunci karena terlalu banyak percobaan gagal. Hubungi admin. | POST /wallet/{id}/debit |
| `WALLET_REASON_REQUIRED` | — | Tulis alasan dompet dibekukan. | POST /wallet/{id}/status |

### A.8 Konfigurasi UI web generik

Judul: **Tabungan** — layar `/wallet/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `dompet` | Dompet | `mod_wallets` | ya |
| `loket` | Loket isi saldo | `mod_wallets` | ya |
| `transaksi` | Transaksi | `mod_wallet_transactions` | ya |
| `rekap` | Rekap antarlembaga | `mod_wallet_transactions` | ya |
| `tabungan` | Tabungan | `mod_savings` | ya |
| `penarikan` | Penarikan tabungan | `mod_savings_withdrawals` | ya |
| `mandat` | Mandat auto-debit | `mod_wallet_mandates` | ya |

<!-- AUTO:END -->
