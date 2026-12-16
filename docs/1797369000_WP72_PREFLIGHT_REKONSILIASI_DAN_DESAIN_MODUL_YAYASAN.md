# WP-7.2 — Preflight & rekonsiliasi gabung/lepas yayasan (T-255) dan desain modul tingkat yayasan (T-254)

- Tanggal: 2026-12-16
- Milestone: M7
- Task: T-255, T-254
- Status: **DONE** — T-255 berjalan dan teruji; T-254 dokumen desain (masukan T-044), tanpa kode.

## 1. T-255 — Pra-pemeriksaan bergabung

`GET /api/v1/organization-links/{link_id}/preflight` (admin yayasan **atau** admin lembaga pada
relasi itu; superadmin). Boleh dipanggil sejak `PENDING_INSTITUTION`, sehingga lembaga dapat
memeriksa dampak sebelum menyetujui.

Isi laporan:

| Bagian | Sumber | Arti |
|---|---|---|
| `status`, `proposed_mode`, `institution_governance_mode` | relasi + `core_institutions` | keadaan sebelum bergabung |
| `foundation_modules`, `institution_modules` | `core_workspace_modules` aktif | modul tingkat yayasan vs lembaga |
| `inherited_modules` | manifest `dependencies.requires[].inheritable` | prasyarat yang tidak dipasang lembaga tetapi tersedia di yayasan dan boleh diwarisi |
| `dependency_conflicts` | idem | prasyarat yang tidak dapat dipenuhi (tidak dipasang dan/atau tidak `inheritable`) |
| `foundation_domains`, `institution_domains` | `core_workspace_domains` | domain/merek; lembaga tetap memakai domainnya sendiri |
| `identity` | `core_persons` + `core_person_links` | jumlah profil tiap sisi, NIK beririsan, tautan terkonfirmasi |
| `sharing_policy_default` | tetap `OFF` | tidak ada dataset dibagikan otomatis setelah bergabung |

## 2. T-255 — Rekonsiliasi identitas

Migrasi `20261210000069_person_links.sql` menambah `core_person_links` (dua profil, dua ruang
kerja, dasar cocok `NIK`, status `PROPOSED`/`CONFIRMED`/`REJECTED`, RLS+FORCE: salah satu sisi
boleh melihat). Tautan **tidak** memindahkan `core_persons.owner_*` (K-22/BR-ORG-05).

`POST /api/v1/organization-links/{link_id}/reconcile` (relasi harus `ACTIVE`; admin salah satu
sisi):

- NIK sama dan tanggal lahir sama → `CONFIRMED` (otomatis).
- NIK sama, tanggal lahir berbeda → `PROPOSED` + anomali `BIRTH_DATE_MISMATCH` (keputusan manusia).
- Nama berbeda → anomali `NAME_MISMATCH` (tautan tetap mengikuti aturan di atas).
- NIK hanya ada di satu sisi → bukan anomali, memang bukan orang yang sama.
- Idempoten: tautan yang sudah ada dihitung `already_linked`, bukan dibuat ulang.
- NIK di laporan dimasker (`***` + 4 digit terakhir); audit `ORG_RECONCILED` mencatat jumlah
  konfirmasi/usulan/anomali (bukan daftar NIK).

NIK ganda dalam satu ruang kerja tidak mungkin terjadi (indeks unik `core_persons`), jadi tidak ada
cabang "pilih salah satu profil" — profil ganda adalah pelanggaran data, bukan kasus rekonsiliasi.

## 3. T-255 — Lepas dari yayasan

`POST /api/v1/organization-links/{link_id}/detach` (sudah ada) diperluas: selain menandai relasi
`DETACHED` dan lembaga `STANDALONE`, semua `core_sharing_policies` pasangan lembaga↔yayasan
**dicabut seketika di kedua arah** (`revoked_at`, `revoked_by`), dan jumlahnya dicatat di audit
`DETACHED`. Data tidak disentuh: setiap baris modul ber-scope lembaga, jadi tetap milik lembaga
tanpa duplikasi. Tautan `core_person_links` tetap ada sebagai riwayat identitas (bukan akses data).

## 4. T-254 — Desain modul tingkat yayasan (masukan T-044)

Prinsip yang sudah berlaku dan dipakai di sini: **data milik ruang kerja asal**; yayasan melihat
lewat kebijakan berbagi (T-251) atau lewat modul yang memang dipasang di lingkup yayasan. Modul
dapat dipasang di `FOUNDATION` dan/atau `INSTITUTION`; `core_workspace_modules` menyimpan per
ruang kerja.

### 4.1 `approvals`

- **Lingkup**: keduanya. Lembaga punya alur persetujuannya sendiri; yayasan punya alur untuk
  dokumen tingkat yayasan (kebijakan, pengadaan bersama, SK).
- **Perilaku per lingkup**: antrean dan delegasi terpisah per `scope_id`; satu permintaan tidak
  pernah berpindah lingkup.
- **Data dibagi**: hanya metadata keputusan (jenis, status, waktu) bila yayasan membutuhkan
  rekap; isi dokumen tetap milik pemohon.
- **Kepemilikan**: pemohon. Keputusan dicatat append-only di lingkup pemutus.

### 4.2 `sign`

- **Lingkup**: keduanya; sertifikat/penandatangan bisa tingkat yayasan (pejabat yayasan) atau
  lembaga (kepala sekolah).
- **Perilaku per lingkup**: kunci dan identitas penandatangan per ruang kerja; dokumen yang
  ditandatangani tetap milik ruang kerja dokumen.
- **Data dibagi**: daftar penandatangan aktif boleh dibaca yayasan untuk verifikasi; berkas
  dokumen tidak.
- **Kepemilikan**: ruang kerja dokumen; jejak tanda tangan tidak dapat dihapus.

### 4.3 Direktori GTK (`employees`)

- **Lingkup**: keduanya. Yayasan punya direktori GTK lintas lembaga (untuk mutasi & penugasan);
  lembaga punya data kepegawaian operasional.
- **Perilaku per lingkup**: profil orang di kernel (`core_persons`) tetap milik ruang kerja asal;
  duplikasi orang yang sama di dua lembaga ditautkan `core_person_links` (T-255), bukan digabung.
- **Data dibagi**: identitas dasar (nama, NIK termasker, unit) untuk direktori yayasan; data
  sensitif (gaji, kontrak, penilaian) hanya lewat kebijakan dataset `employees.directory` (mode
  `READ` dengan masker) atau modul payroll tingkat yayasan.
- **Kepemilikan**: lembaga tempat GTK terdaftar.

### 4.4 Konsolidasi `accounting`

- **Lingkup**: `accounting` dipasang di yayasan untuk konsolidasi; lembaga boleh memasang sendiri
  untuk pembukuan operasional.
- **Perilaku per lingkup**: bagan akun dan jurnal terpisah per lingkup; konsolidasi membaca saldo
  lembaga, bukan memindahkan jurnal.
- **Data dibagi**: saldo agregat per akun/unit (mode `AGGREGATE`) untuk laporan yayasan; rincian
  jurnal tetap di lembaga.
- **Kepemilikan**: lembaga memiliki jurnalnya; yayasan memiliki jurnal konsolidasi/eliminasi.

### 4.5 PPDB tersentral

- **Lingkup**: yayasan dapat menjalankan PPDB bersama (satu formulir, banyak lembaga) dengan
  `students`/`academic` tetap per lembaga.
- **Perilaku per lingkup**: pendaftar masuk ke lembaga tujuan; yayasan melihat pipeline agregat.
- **Data dibagi**: statistik pendaftaran (mode `AGGREGATE`); data pribadi pendaftar hanya ke
  lembaga tujuan.
- **Kepemilikan**: lembaga tujuan sejak pendaftaran disubmit.

### 4.6 Single Invoice (BR-FIN-02, T-044)

- **Lingkup**: `invoicing` di yayasan membuat tagihan induk; alokasi per lembaga disimpan di
  `mod_invoice_allocations` (belum ada, bagian T-044).
- **Perilaku per lingkup**: tagihan anak tetap milik lembaga; pembayaran tunggal memecah penerimaan
  kas ke buku masing-masing unit dalam satu transaksi.
- **Data dibagi**: total tagihan induk dan status alokasi; rincian tagihan anak hanya lewat
  kebijakan `invoicing.receivable_summary` (mode `AGGREGATE`/`READ` bermasker).
- **Kepemilikan**: tagihan anak milik lembaga; tagihan induk milik yayasan. Pembayaran idempoten
  (WP-2.2) wajib berlaku pada tingkat induk agar split tidak berjalan ganda.

### 4.7 Ringkasan keputusan kepemilikan

| Modul | Dipasang di | Pemilik data | Dibagikan ke yayasan |
|---|---|---|---|
| `approvals` | yayasan + lembaga | pemohon | metadata keputusan |
| `sign` | yayasan + lembaga | ruang kerja dokumen | daftar penandatangan |
| `employees` | yayasan + lembaga | lembaga asal | identitas dasar, dataset bermasker |
| `accounting` | yayasan (konsolidasi) + lembaga | lembaga | saldo agregat |
| PPDB | yayasan (kanal) + lembaga | lembaga tujuan | statistik agregat |
| Single Invoice | yayasan + lembaga | anak: lembaga; induk: yayasan | total + status alokasi |

Semua pembagian di kolom terakhir memakai mekanisme yang sudah ada: `core_sharing_policies` dua
sisi (T-251) dan gateway `/api/v1/shared/{dataset}` (T-252). Tidak ada modul yang membaca tabel
modul lain langsung lintas lingkup.

### 4.8 Subtugas yang diusulkan untuk T-044

1. Migrasi `mod_invoice_allocations` + tagihan induk (`parent_invoice_id`, alokasi per lembaga).
2. Pembayaran induk atomik/idempoten yang memecah kas ke buku unit (memakai pola WP-2.2).
3. Dataset `invoicing.receivable_summary` dinaikkan ke mode `READ` bermasker untuk rekap yayasan.
4. Laporan konsolidasi `accounting` membaca saldo lewat gateway (bukan join lintas skema).
5. PPDB bersama: formulir yayasan → `mod_applicants` lembaga tujuan + statistik agregat.

## 5. Bukti

```
cargo test -p edutren-tenant-tests -j 1 --test org_reconcile -- --test-threads=1
  → 3 passed
    preflight_menampilkan_warisan_dan_konflik
    rekonsiliasi_menautkan_tanpa_memindahkan_data
    lepas_mencabut_kebijakan_tanpa_menghapus_data
cargo clippy -p edutren-core -p edutren-server -p edutren-tenant-tests --all-targets -j 1 -- -D warnings
  → bersih
cargo fmt --all -- --check → bersih
```

Yang diuji: warisan `approvals` untuk `expenses` vs konflik `employees`; penolakan preflight bagi
lembaga asing; rekonsiliasi ditolak sebelum relasi aktif; satu `CONFIRMED` (NIK+tanggal lahir sama)
dan satu `PROPOSED` (tanggal lahir beda) dengan anomali `BIRTH_DATE_MISMATCH`/`NAME_MISMATCH`;
kepemilikan profil tidak berubah; rekonsiliasi ulang idempoten; lepas mencabut kebijakan dan
menyisakan data + `STANDALONE`.

## 6. Batas yang tercatat

- `shortcut: tautan PROPOSED belum punya endpoint konfirmasi/tolak; tambahkan saat UI rekonsiliasi dibangun`.
- Preflight belum memeriksa benturan merek (nama/slug) karena belum ada tabel merek per lembaga;
  yang diperiksa baru domain.
- `core_person_links` belum dipakai gateway berbagi (gateway memakai scope, bukan tautan orang).
- UI preflight/rekonsiliasi belum dibuat; endpoint tersedia untuk dipakai halaman onboarding.
