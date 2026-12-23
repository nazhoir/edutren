# Google Workspace — `google_workspace`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-24).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `google_workspace` |
| Nama tampil | Google Workspace |
| Tier / kategori | Plugin / Integrasi |
| Prefix API | `/api/v1/google_workspace`, `/api/v1/portal/google_workspace` |
| Crate | `mod-google-workspace` |
| Skema data | `m_google_workspace` |
| Menu | Plugin › Integrasi › Google Workspace |
| Prasyarat | — (memakai data siswa dan pegawai bila ada) |
| Status implementasi | Backend dan UI web tersedia. Diuji dengan tiruan layanan Google, belum dengan Workspace sungguhan. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Mengelola akun email Google siswa dan pegawai dari Edutren: membuat, menautkan, mengatur ulang kata sandi, mengelompokkan, dan menangguhkan.

**Termasuk.** Koneksi per yayasan dan per lembaga, izin memakai Workspace yayasan, buat massal, pengajuan alamat, reset kata sandi oleh pemilik atau admin, unit organisasi, grup, penangguhan otomatis.

**Tidak termasuk.** Membaca isi email atau Drive, mengatur layanan Google, menghapus akun di Google, dan masuk ke Edutren dengan Google (itu bagian SSO).

## 3. Fitur

| ID | Fitur | Ketentuan | Status |
|---|---|---|---|
| F-01 | Koneksi per pemilik | Yayasan dan tiap lembaga menghubungkan Workspace masing-masing. Satu domain hanya punya satu pemilik. | Ada |
| F-02 | Berbagi milik yayasan | Lembaga tanpa Workspace memakai satu domain dan satu unit organisasi milik yayasan bila diizinkan. Unit antar lembaga tidak boleh bertumpuk. | Ada |
| F-03 | Buat massal | Alamat diusulkan dari pola siswa atau pegawai, bisa diubah, dan dikirim 20 orang sekali jalan. Kata sandi sementara tampil sekali. | Ada |
| F-04 | Tautkan akun lama | Email yang sudah ada di Google dihubungkan ke pemiliknya, atau dicatat sebagai alamat bersama. | Ada |
| F-05 | Pengajuan alamat | Siswa dan pegawai mengajukan alamat; akun dibuat setelah admin menyetujui. | Ada |
| F-06 | Reset oleh pemilik | Memasukkan kata sandi Edutren, lalu kata sandi sementara langsung berlaku. Persetujuan admin adalah pengaturan opsional, bawaan mati. | Ada |
| F-07 | Reset oleh admin | Admin mereset satu atau banyak akun di ruang kerjanya, juga dari halaman pengguna di samping reset kata sandi Edutren. | Ada |
| F-08 | Unit organisasi | Melihat, membuat, dan memindahkan akun. | Ada |
| F-09 | Grup | Membuat, menautkan, mengatur anggota, melepas, atau menghapus di Google. | Ada |
| F-10 | Tangguhkan | Oleh admin, atau otomatis setelah pemilik keluar atau lulus (bawaan 7 hari, admin diberi tahu lebih dulu). | Ada |
| F-11 | Ringkasan yayasan | Yayasan hanya melihat jumlah akun tiap lembaga kecuali lembaga mengizinkan daftar akunnya dilihat. | Ada |

## 4. Entitas dan Relasi

| Entitas | Tabel | Keterangan | Siklus |
|---|---|---|---|
| Koneksi | `gws_connections` | Kunci service account terenkripsi milik satu yayasan atau lembaga | `ACTIVE`, `ERROR` |
| Domain | `gws_domains` | Domain terverifikasi milik satu koneksi | — |
| Izin lembaga | `gws_shares` | Domain dan unit organisasi yayasan yang boleh dikelola satu lembaga | ada atau dihapus |
| Pengaturan | `gws_settings` | Pola alamat, unit bawaan, persetujuan, penangguhan | — |
| Akun | `gws_accounts` | Email Google dan pemiliknya; satu orang boleh punya beberapa | `ACTIVE`, `SUSPENDED` |
| Grup | `gws_groups` | Grup Google yang dikelola ruang kerja ini | — |
| Pengajuan | `gws_requests` | Permintaan alamat atau reset | `PENDING` → `APPROVED`/`REJECTED`/`CANCELLED` → `DONE` |

## 5. Halaman dan UI

| ID | Rute web | Jenis | Tabel |
|---|---|---|---|
| H-01 | `/modules/google_workspace/accounts` (Akun) | layar kustom | `gws_accounts` |
| H-02 | `/modules/google_workspace/requests` (Pengajuan) | layar kustom | `gws_requests` |
| H-03 | `/modules/google_workspace/groups` (Grup dan unit) | layar kustom | `gws_groups` |
| H-04 | `/modules/google_workspace/institutions` (Lembaga, khusus yayasan) | layar kustom | `gws_shares` |
| H-05 | `/modules/google_workspace/connection` (Koneksi dan pengaturan) | layar kustom | `gws_connections`, `gws_domains`, `gws_settings` |
| H-06 | `/profile` dan `/student/profile`, kartu Akun Google | kartu | `gws_accounts`, `gws_requests` |
| H-07 | `/users/{id}`, bagian Akun Google | panel | `gws_accounts` |

## 6. Form dan Input

| Form | Endpoint | Field | Galat | Status |
|---|---|---|---|---|
| FM-01 Hubungkan | `PUT /google_workspace/connection` | `admin_email`, `private_key_json` (wajib), `replace` | `GWS_KEY_INVALID`, `GWS_ADMIN_REQUIRED`, `GWS_NO_DOMAIN`, `GWS_DOMAIN_TAKEN`, `GWS_OTHER_WORKSPACE`, `GWS_ACCESS_DENIED` | Ada |
| FM-02 Pengaturan | `PUT /google_workspace/settings` | domain, pola, dan unit untuk siswa dan pegawai; `reset_needs_approval`, `claims_enabled`, `auto_suspend`, `suspend_after_days`, `foundation_can_view` | `GWS_PATTERN_INVALID`, `GWS_DOMAIN_NOT_ALLOWED`, `GWS_ORG_UNIT_INVALID`, `GWS_SUSPEND_DAYS_INVALID` | Ada |
| FM-03 Izin lembaga | `PUT /google_workspace/institutions/{id}/share` | `domain`, `org_unit_path` (wajib) | `GWS_SHARE_NEEDS_UNIT`, `GWS_UNIT_IN_USE`, `GWS_FOUNDATION_ONLY` | Ada |
| FM-04 Buat akun | `POST /google_workspace/accounts` | `role`, `items` (1–20, wajib), `org_unit_path` | `GWS_BATCH_SIZE`, `GWS_ROLE_INVALID` | Ada |
| FM-05 Tautkan akun | `POST /google_workspace/accounts/link` | `items` (1–50, wajib) | `GWS_BATCH_SIZE` | Ada |
| FM-06 Pindah unit | `PATCH /google_workspace/accounts/{id}` | `org_unit_path` (wajib) | `GWS_OUTSIDE_SHARE`, `GWS_ORG_UNIT_INVALID` | Ada |
| FM-07 Unit organisasi | `POST /google_workspace/org-units` | `name` (wajib), `parent_path` | `GWS_ORG_UNIT_INVALID` | Ada |
| FM-08 Grup | `POST /google_workspace/groups` | `name`, `email` (wajib), `description` | `GWS_DOMAIN_NOT_ALLOWED` | Ada |
| FM-09 Tautkan grup | `POST /google_workspace/groups/link` | `email` (wajib) | `GWS_SHARED_GROUP_LINK` | Ada |
| FM-10 Ajukan alamat | `POST /portal/google_workspace/claims` | `email` (wajib) | `GWS_CLAIMS_CLOSED`, `GWS_ADDRESS_TAKEN`, `GWS_CLAIM_WAITING`, `GWS_PERSON_NOT_LISTED` | Ada |
| FM-11 Reset sendiri | `POST /portal/google_workspace/accounts/{id}/reset` | `password` (wajib) | `CURRENT_PASSWORD_INVALID`, `PASSWORD_NOT_SET`, `GWS_RESET_TOO_SOON`, `GWS_ACCOUNT_SUSPENDED` | Ada |

## 7. Tombol dan Aksi

| ID | Aksi | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Periksa koneksi | `Manage` | `POST /google_workspace/connection/check` | Ada |
| A-02 | Putuskan koneksi | `Manage` | `DELETE /google_workspace/connection` | Ada |
| A-03 | Reset kata sandi | `Manage` | `POST /google_workspace/accounts/{id}/reset` | Ada |
| A-04 | Tangguhkan, aktifkan lagi | `Manage` | `POST /google_workspace/accounts/{id}/suspend`, `POST /google_workspace/accounts/{id}/restore` | Ada |
| A-05 | Lepas akun dari Edutren | `Manage` | `DELETE /google_workspace/accounts/{id}` | Ada |
| A-06 | Setujui, tolak pengajuan | `Manage` | `POST /google_workspace/requests/{id}/approve`, `POST /google_workspace/requests/{id}/reject` | Ada |
| A-07 | Anggota grup | `Manage` | `POST /google_workspace/groups/{id}/members`, `DELETE /google_workspace/groups/{id}/members/{member_id}` | Ada |
| A-08 | Lepas atau hapus grup | `Manage` | `POST /google_workspace/groups/{id}/remove` | Ada |
| A-09 | Hentikan izin lembaga | `Manage` (yayasan) | `DELETE /google_workspace/institutions/{id}/share` | Ada |
| A-10 | Batalkan pengajuan sendiri | `SelfService` | `POST /portal/google_workspace/requests/{id}/cancel` | Ada |

Pembacaan data untuk layar:

| Endpoint | Isi |
|---|---|
| `GET /google_workspace/overview` | koneksi (tanpa kunci), pengaturan, dan jumlah |
| `GET /google_workspace/accounts` | daftar akun, disaring pemilik, status, kelas atau jabatan, atau pengguna Edutren |
| `GET /google_workspace/candidates` | orang yang belum punya akun beserta usulan alamat |
| `GET /google_workspace/directory` | akun di Google yang belum ditautkan beserta dugaan pemiliknya |
| `GET /google_workspace/org-units` | unit organisasi yang boleh dikelola |
| `GET /google_workspace/groups`, `GET /google_workspace/groups/{id}/members` | grup dan anggotanya |
| `GET /google_workspace/requests` | pengajuan yang menunggu, atau semuanya |
| `GET /google_workspace/institutions` | ringkasan tiap lembaga untuk yayasan |
| `GET /google_workspace/institutions/{id}/accounts` | daftar akun satu lembaga, hanya bila lembaga mengizinkan |
| `GET /portal/google_workspace/accounts` | akun dan pengajuan milik sendiri |

## 8. Operasi Massal

Membuat akun, menautkan akun, mereset kata sandi, menangguhkan, dan menambah anggota grup bisa untuk banyak orang. Setiap orang adalah langkah sendiri: satu penolakan Google tidak membatalkan yang lain, dan hasilnya disebutkan per orang. Kata sandi sementara hasil buat massal diunduh sebagai CSV.

## 9. Matriks CRUD

| Tabel | Create | Read daftar | Update | Hapus/Arsip |
|---|---|---|---|---|
| `gws_connections` | Ada | Ada (tanpa kunci) | ganti kunci | putuskan |
| `gws_domains` | dari Google | Ada | dari Google | ikut koneksi |
| `gws_shares` | Ada | Ada | Ada | Ada |
| `gws_settings` | Ada | Ada | Ada | Tidak perlu |
| `gws_accounts` | Ada | Ada | unit, status, kata sandi | lepas tautan |
| `gws_groups` | Ada | Ada | anggota | Ada |
| `gws_requests` | Ada | Ada | keputusan | Tidak boleh (riwayat) |

## 10. Alur Status

Pengajuan alamat: PENDING → DONE (akun dibuat) atau REJECTED/CANCELLED. Pengajuan reset: PENDING → APPROVED (berlaku 24 jam, satu kali) → DONE, atau REJECTED/CANCELLED. Akun: ACTIVE ↔ SUSPENDED.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Workspace milik sendiri selalu didahulukan; milik yayasan hanya dipakai bila tidak ada. | `workspace::find` | Ada |
| R-02 | Lembaga peminjam hanya menyentuh akun di domain dan unit yang diizinkan. | `Workspace::check_user` | Ada |
| R-03 | Akun admin Google tidak bisa direset, ditangguhkan, atau ditautkan dari Edutren. | `Workspace::check_user` | Ada |
| R-04 | Kunci disimpan terenkripsi dengan kunci turunan per modul dan pemilik, tidak pernah dikirim ke browser, ke yayasan, atau ke edutren-website, dan tidak ikut arsip modul. | `secret_box`, `overview`, `protected_tables` | Ada |
| R-05 | Kata sandi tidak disimpan dan tidak masuk audit. Google meminta kata sandi sementara diganti saat masuk. | `accounts::reset_password` | Ada |
| R-06 | Reset sendiri memeriksa kata sandi Edutren dengan batas percobaan. | `auth::confirm_password` | Ada |
| R-07 | Akun orang yang sudah keluar tetapi diaktifkan lagi oleh admin tidak ditangguhkan ulang. | `keep_active` | Ada |
| R-08 | Memutus koneksi menghapus kunci dan tautan; akun di Google tidak berubah. | `connection::disconnect` | Ada |
| R-09 | Data modul ikut cadangan otomatis ruang kerja (kelompok "Persuratan, TTE & modul lain") tanpa kunci akun layanan. Setelah pemulihan, kunci diunggah ulang. | `edutren-core/src/backups.rs` | Ada |

## 12. Hak Akses

Admin yayasan dan admin lembaga (`Manage`) mengelola akun di ruang kerjanya. Siswa dan pegawai (`PortalSelf`, `SelfService`) hanya melihat dan mereset akunnya sendiri. Wali tidak punya akses. Admin yayasan yang membuka lembaga ditolak dengan `GWS_PRIVATE` selama lembaga belum mengizinkan. Semua data dibatasi RLS.

## 13. Integrasi, Audit, dan Notifikasi

Google Admin SDK (Directory API) dengan service account dan delegasi seluruh domain. Notifikasi: `google_workspace.request.new`, `google_workspace.request.decided`, `google_workspace.password.reset`, `google_workspace.accounts.departed`, `google_workspace.connection.failed`. Setiap perubahan di Google tercatat di audit.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas |
|---|---|---|---|
| G-01 | Belum diuji dengan Google Workspace sungguhan. | Perbedaan kecil dari tiruan baru terlihat saat dipakai. | P1 |
| G-02 | Aplikasi mobile belum menampilkan Akun Google. | Siswa memakai portal web. | P2 |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/analysis/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/analysis/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `google_workspace` |
| Nama manifest | Google Workspace |
| Tier | Plugin |
| Kategori | Integration (`Integration`) |
| Crate | `mod-google-workspace` |
| Prefix API | `/api/v1/google_workspace`, `/api/v1/portal/google_workspace` |
| Prasyarat (informasi, tidak ditegakkan) | — |
| Peran terkait | — |
| UI web generik `/modules/google_workspace` | ya |
| Halaman/layar lain yang memanggil API | — |
| Jumlah endpoint / tabel | 35 / 7 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/google_workspace/overview` | `overview` | staff | Manage | — | `Value` | — | — |
| PUT | `/google_workspace/connection` | `connect` | staff | Manage | ConnectRequest | `Value` | domain + gateway | — |
| DELETE | `/google_workspace/connection` | `disconnect` | staff | Manage | — | `Value` | domain + gateway | — |
| POST | `/google_workspace/connection/check` | `check_connection` | staff | Manage | — | `Value` | gateway | — |
| PUT | `/google_workspace/settings` | `save_settings` | staff | Manage | SettingsRequest | `Settings` | domain + gateway | — |
| GET | `/google_workspace/institutions` | `institutions` | staff | Manage | — | daftar `InstitutionSummary` | — | — |
| PUT | `/google_workspace/institutions/{id}/share` | `share_with_institution` | staff | Manage | ShareRequest | `Value` | domain + gateway | — |
| DELETE | `/google_workspace/institutions/{id}/share` | `stop_sharing` | staff | Manage | path:Uuid | `Value` | domain + gateway | — |
| GET | `/google_workspace/institutions/{id}/accounts` | `institution_accounts` | staff | Manage | path:Uuid | Response | — | — |
| GET | `/google_workspace/accounts` | `list_accounts` | staff | Manage | AccountQuery | halaman `Account` | — | — |
| POST | `/google_workspace/accounts` | `create_accounts` | staff | Manage | CreateRequest | daftar `CreateResult` | domain + gateway | — |
| POST | `/google_workspace/accounts/link` | `link_accounts` | staff | Manage | LinkRequest | `Value` | gateway | — |
| PATCH | `/google_workspace/accounts/{id}` | `move_account` | staff | Manage | MoveRequest | `Value` | domain + gateway | — |
| DELETE | `/google_workspace/accounts/{id}` | `unlink_account` | staff | Manage | path:Uuid | `Value` | domain + gateway | — |
| POST | `/google_workspace/accounts/{id}/reset` | `reset_account` | staff | Manage | path:Uuid | `Value` | domain + gateway | — |
| POST | `/google_workspace/accounts/{id}/suspend` | `suspend_account` | staff | Manage | path:Uuid | `Value` | domain + gateway | — |
| POST | `/google_workspace/accounts/{id}/restore` | `restore_account` | staff | Manage | path:Uuid | `Value` | domain + gateway | — |
| GET | `/google_workspace/candidates` | `candidates` | staff | Manage | CandidateQuery | `Value` | — | — |
| GET | `/google_workspace/directory` | `directory_search` | staff | Manage | DirectoryQuery | `Value` | — | — |
| GET | `/google_workspace/org-units` | `list_org_units` | staff | Manage | — | daftar `OrgUnit` | — | — |
| POST | `/google_workspace/org-units` | `create_org_unit` | staff | Manage | OrgUnitRequest | `OrgUnit` | domain + gateway | — |
| GET | `/google_workspace/groups` | `list_groups` | staff | Manage | — | daftar `Group` | — | — |
| POST | `/google_workspace/groups` | `create_group` | staff | Manage | GroupRequest | `Group` | domain + gateway | — |
| POST | `/google_workspace/groups/link` | `link_group` | staff | Manage | LinkGroupRequest | `Group` | domain + gateway | — |
| POST | `/google_workspace/groups/{id}/remove` | `remove_group` | staff | Manage | RemoveGroupRequest | `Value` | domain + gateway | — |
| GET | `/google_workspace/groups/{id}/members` | `list_members` | staff | Manage | path:Uuid | daftar `Value` | — | — |
| POST | `/google_workspace/groups/{id}/members` | `add_members` | staff | Manage | MembersRequest | `Value` | domain + gateway | — |
| DELETE | `/google_workspace/groups/{id}/members/{member_id}` | `remove_member` | staff | Manage | — | `Value` | domain + gateway | — |
| GET | `/google_workspace/requests` | `list_requests` | staff | Manage | RequestQuery | daftar `AccountRequest` | — | — |
| POST | `/google_workspace/requests/{id}/approve` | `approve_request` | staff | Manage | ApproveRequest | `Value` | domain + gateway | — |
| POST | `/google_workspace/requests/{id}/reject` | `reject_request` | staff | Manage | RejectRequest | `Value` | domain + gateway | — |
| GET | `/portal/google_workspace/accounts` | `own_accounts` | portal | PortalSelf + SelfService | — | `Value` | — | — |
| POST | `/portal/google_workspace/accounts/{id}/reset` | `reset_own_password` | portal | SelfService | OwnResetRequest | `Value` | domain + gateway | — |
| POST | `/portal/google_workspace/claims` | `claim_address` | portal | SelfService | ClaimRequest | `AccountRequest` | domain + gateway | — |
| POST | `/portal/google_workspace/requests/{id}/cancel` | `cancel_request` | portal | SelfService | path:Uuid | `Value` | domain + gateway | — |

### A.3 DTO request

**`ConnectRequest`** — dipakai `PUT /google_workspace/connection`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `admin_email` | `String` | ya | A super admin of the Workspace; Edutren acts in their name. |
| `private_key_json` | `String` | ya | The service account key file as downloaded from Google Cloud. |
| `replace` | `Option<bool>` | tidak | Needed when accounts of another Workspace are still linked: they are unlinked. |

**`SettingsRequest`** — dipakai `PUT /google_workspace/settings`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `reset_needs_approval` | `bool` | ya | — |
| `foundation_can_view` | `bool` | ya | — |
| `claims_enabled` | `bool` | ya | — |
| `auto_suspend` | `bool` | ya | — |
| `suspend_after_days` | `i32` | ya | — |
| `staff_domain` | `Option<String>` | tidak | — |
| `student_domain` | `Option<String>` | tidak | — |
| `staff_pattern` | `String` | ya | — |
| `student_pattern` | `String` | ya | — |
| `staff_org_unit` | `Option<String>` | tidak | — |
| `student_org_unit` | `Option<String>` | tidak | — |

**`ShareRequest`** — dipakai `PUT /google_workspace/institutions/{id}/share`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `domain` | `String` | ya | — |
| `org_unit_path` | `String` | ya | Everything the institution manages stays inside this unit. It is made when missing. |

**`AccountQuery`** — dipakai `GET /google_workspace/accounts`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `q` | `Option<String>` | tidak | — |
| `kind` | `Option<String>` | tidak | — |
| `status` | `Option<String>` | tidak | — |
| `unit` | `Option<String>` | tidak | Class or position. |
| `user_id` | `Option<Uuid>` | tidak | The accounts of the person behind one Edutren user. |
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateRequest`** — dipakai `POST /google_workspace/accounts`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `role` | `String` | ya | `STUDENT` or `EMPLOYEE`. |
| `org_unit_path` | `Option<String>` | tidak | — |
| `items` | `Vec<CreateItem>` | ya | — |

**`LinkRequest`** — dipakai `POST /google_workspace/accounts/link`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `items` | `Vec<LinkItem>` | ya | — |

**`MoveRequest`** — dipakai `PATCH /google_workspace/accounts/{id}`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `org_unit_path` | `String` | ya | — |

**`CandidateQuery`** — dipakai `GET /google_workspace/candidates`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `role` | `String` | ya | `STUDENT` or `EMPLOYEE`. |
| `unit` | `Option<String>` | tidak | — |
| `q` | `Option<String>` | tidak | — |
| `domain` | `Option<String>` | tidak | — |
| `pattern` | `Option<String>` | tidak | — |
| `again` | `Option<bool>` | tidak | Also list people who already have an account; one person may have several. |

**`DirectoryQuery`** — dipakai `GET /google_workspace/directory`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `q` | `Option<String>` | tidak | — |
| `page` | `Option<String>` | tidak | — |

**`OrgUnitRequest`** — dipakai `POST /google_workspace/org-units`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `parent_path` | `Option<String>` | tidak | — |

**`GroupRequest`** — dipakai `POST /google_workspace/groups`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `email` | `String` | ya | — |
| `description` | `Option<String>` | tidak | — |

**`LinkGroupRequest`** — dipakai `POST /google_workspace/groups/link`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `email` | `String` | ya | — |

**`RemoveGroupRequest`** — dipakai `POST /google_workspace/groups/{id}/remove`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `delete_at_google` | `bool` | ya | Also delete it at Google. Otherwise only Edutren forgets the group. |

**`MembersRequest`** — dipakai `POST /google_workspace/groups/{id}/members`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `account_ids` | `Vec<Uuid>` | ya | — |

**`RequestQuery`** — dipakai `GET /google_workspace/requests`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `show` | `Option<String>` | tidak | `open` (default) lists what waits for a decision; `all` adds the latest decided ones. |

**`ApproveRequest`** — dipakai `POST /google_workspace/requests/{id}/approve`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `email` | `Option<String>` | tidak | A different address than the one asked for. |
| `org_unit_path` | `Option<String>` | tidak | — |

**`RejectRequest`** — dipakai `POST /google_workspace/requests/{id}/reject`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `note` | `Option<String>` | tidak | — |

**`OwnResetRequest`** — dipakai `POST /portal/google_workspace/accounts/{id}/reset`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `password` | `String` | ya | The caller's Edutren password, typed again. |

**`ClaimRequest`** — dipakai `POST /portal/google_workspace/claims`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `email` | `String` | ya | — |

### A.4 DTO response

- **`Settings`**: `reset_needs_approval`, `foundation_can_view`, `claims_enabled`, `auto_suspend`, `suspend_after_days`, `staff_domain`?, `student_domain`?, `staff_pattern`, `student_pattern`, `staff_org_unit`?, `student_org_unit`?
- **`InstitutionSummary`**: `institution_id`, `name`, `has_own_workspace`, `shared_domain`?, `shared_org_unit_path`?, `accounts`, `suspended`, `pending_requests`, `details_visible`
- **`Account`**: `id`, `connection_id`, `google_user_id`, `person_id`?, `kind`, `email`, `full_name`, `org_unit_path`, `status`, `origin`, `password_issued`, `password_reset_at`?, `departed_at`?, `keep_active`, `created_at`, `number`?, `unit`?
- **`CreateResult`**: `person_id`, `full_name`, `email`, `result`, `message`?, `temporary_password`?
- **`OrgUnit`**: `name`, `path`
- **`Group`**: `id`, `connection_id`, `google_group_id`, `email`, `name`, `description`?, `created_at`
- **`AccountRequest`**: `id`, `kind`, `user_id`, `person_id`, `person_kind`, `full_name`, `account_id`?, `email`, `status`, `note`?, `decided_at`?, `created_at`

### A.5 Tabel dan kolom

**`gws_accounts`** — migrasi `20261224000150_google_workspace.sql`; RLS: ya; Akun Google yang dikelola ruang kerja ini. Kata sandi tidak pernah disimpan.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `connection_id` | `UUID` | ya | — | — | `gws_connections` |
| `person_id` | `UUID` | tidak | — | — | — |
| `kind` | `VARCHAR(16)` | ya | — | `STAFF`, `STUDENT`, `OTHER` | — |
| `google_user_id` | `VARCHAR(64)` | ya | — | — | — |
| `email` | `VARCHAR(254)` | ya | — | — | — |
| `full_name` | `VARCHAR(200)` | ya | — | — | — |
| `org_unit_path` | `VARCHAR(400)` | ya | '/' | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `SUSPENDED` | — |
| `origin` | `VARCHAR(16)` | ya | — | `CREATED`, `CLAIMED`, `LINKED` | — |
| `password_issued` | `BOOLEAN` | ya | TRUE | — | — |
| `password_reset_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `departed_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `keep_active` | `BOOLEAN` | ya | FALSE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (connection_id, google_user_id)`; `UNIQUE (email)`

**`gws_connections`** — migrasi `20261224000150_google_workspace.sql`; RLS: ya; Koneksi ke satu Google Workspace, milik tepat satu ruang kerja.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `admin_email` | `VARCHAR(254)` | ya | — | — | — |
| `client_email` | `VARCHAR(254)` | ya | — | — | — |
| `credentials_ciphertext` | `TEXT` | ya | — | — | — |
| `customer_id` | `VARCHAR(64)` | ya | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `ERROR` | — |
| `last_error` | `TEXT` | tidak | — | — | — |
| `checked_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id)`

**`gws_domains`** — migrasi `20261224000150_google_workspace.sql`; RLS: ya; Satu domain hanya boleh dimiliki satu koneksi di server ini.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `connection_id` | `UUID` | ya | — | — | `gws_connections` |
| `domain` | `VARCHAR(253)` | ya | — | — | — |
| `is_primary` | `BOOLEAN` | ya | FALSE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`gws_groups`** — migrasi `20261224000150_google_workspace.sql`; RLS: ya; Grup Google yang dikelola ruang kerja ini. Anggota dibaca langsung dari Google.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `connection_id` | `UUID` | ya | — | — | `gws_connections` |
| `google_group_id` | `VARCHAR(64)` | ya | — | — | — |
| `email` | `VARCHAR(254)` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `description` | `VARCHAR(300)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (connection_id, google_group_id)`

**`gws_requests`** — migrasi `20261224000150_google_workspace.sql`; RLS: ya; Pengajuan pemilik akun: alamat email baru, atau reset kata sandi yang perlu persetujuan.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `kind` | `VARCHAR(16)` | ya | — | `CLAIM`, `RESET` | — |
| `user_id` | `UUID` | ya | — | — | — |
| `person_id` | `UUID` | ya | — | — | — |
| `person_kind` | `VARCHAR(16)` | ya | — | `STAFF`, `STUDENT` | — |
| `full_name` | `VARCHAR(200)` | ya | — | — | — |
| `account_id` | `UUID` | tidak | — | — | `gws_accounts` |
| `email` | `VARCHAR(254)` | ya | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'PENDING' | `PENDING`, `APPROVED`, `REJECTED`, `DONE`, `CANCELLED` | — |
| `note` | `VARCHAR(300)` | tidak | — | — | — |
| `decided_by` | `UUID` | tidak | — | — | — |
| `decided_at` | `TIMESTAMPTZ` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`gws_settings`** — migrasi `20261224000150_google_workspace.sql`; RLS: ya; Pengaturan per ruang kerja. Tanpa baris berarti semua bawaan.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `reset_needs_approval` | `BOOLEAN` | ya | FALSE | — | — |
| `foundation_can_view` | `BOOLEAN` | ya | FALSE | — | — |
| `claims_enabled` | `BOOLEAN` | ya | TRUE | — | — |
| `auto_suspend` | `BOOLEAN` | ya | TRUE | — | — |
| `suspend_after_days` | `INTEGER` | ya | 7 | — | — |
| `staff_domain` | `VARCHAR(253)` | tidak | — | — | — |
| `student_domain` | `VARCHAR(253)` | tidak | — | — | — |
| `staff_pattern` | `VARCHAR(80)` | ya | '{depan}.{belakang}' | — | — |
| `student_pattern` | `VARCHAR(80)` | ya | '{nomor}' | — | — |
| `staff_org_unit` | `VARCHAR(400)` | tidak | — | — | — |
| `student_org_unit` | `VARCHAR(400)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_type, scope_id)`

**`gws_shares`** — migrasi `20261224000150_google_workspace.sql`; RLS: ya; Izin yayasan agar satu lembaga memakai Workspace milik yayasan. Akun dan grup lembaga itu dibatasi pada satu domain dan satu unit organisasi.

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | 'FOUNDATION' | — | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `connection_id` | `UUID` | ya | — | — | `gws_connections` |
| `institution_id` | `UUID` | ya | — | — | — |
| `domain` | `VARCHAR(253)` | ya | — | — | — |
| `org_unit_path` | `VARCHAR(400)` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `gws_accounts.connection_id` | `gws_connections` | `google_workspace` | tidak |
| `gws_domains.connection_id` | `gws_connections` | `google_workspace` | tidak |
| `gws_groups.connection_id` | `gws_connections` | `google_workspace` | tidak |
| `gws_requests.account_id` | `gws_accounts` | `google_workspace` | tidak |
| `gws_shares.connection_id` | `gws_connections` | `google_workspace` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `GWS_ACCOUNT_NOT_FOUND` | — | Akun Google tidak ditemukan. | DELETE /google_workspace/accounts/{id}; PATCH /google_workspace/accounts/{id}; POST /google_workspace/accounts/{id}/reset; POST /google_workspace/accounts/{id}/restore; POST /google_workspace/accounts/{id}/suspend; POST /portal/google_workspace/accounts/{id}/reset |
| `GWS_ACCOUNT_SUSPENDED` | — | Akun Google ini sedang ditangguhkan. Aktifkan dulu, lalu atur ulang kata sandinya. | POST /google_workspace/accounts/{id}/reset; POST /portal/google_workspace/accounts/{id}/reset |
| `GWS_ADDRESS_TAKEN` | — | Alamat itu sudah dipakai atau diajukan orang lain. Pilih alamat lain. | POST /portal/google_workspace/claims |
| `GWS_ADMIN_REQUIRED` | — | Akun itu bukan super admin Google Workspace. Isi email super admin. | PUT /google_workspace/connection |
| `GWS_ALREADY_LINKED` | — | Akun {} sudah tercatat di Edutren. | DELETE /google_workspace/accounts/{id}; DELETE /google_workspace/connection; DELETE /google_workspace/groups/{id}/members/{member_id}; DELETE /google_workspace/institutions/{id}/share; PATCH /google_workspace/accounts/{id}; POST /google_workspace/accounts; POST /google_workspace/accounts/link; POST /google_workspace/groups; POST /google_workspace/groups/link; POST /google_workspace/groups/{id}/members; POST /google_workspace/groups/{id}/remove; POST /google_workspace/org-units; POST /google_workspace/requests/{id}/approve; POST /portal/google_workspace/accounts/{id}/reset; POST /portal/google_workspace/claims; POST /portal/google_workspace/requests/{id}/cancel; PUT /google_workspace/connection; PUT /google_workspace/institutions/{id}/share; PUT /google_workspace/settings |
| `GWS_BATCH_SIZE` | — | Buat 1 sampai {CREATE_LIMIT} akun sekali jalan. | POST /google_workspace/accounts; POST /google_workspace/accounts/link; POST /google_workspace/groups/{id}/members |
| `GWS_CLAIMS_CLOSED` | — | Lembaga ini tidak menerima pengajuan email. Hubungi admin lembaga. | POST /portal/google_workspace/claims |
| `GWS_CLAIM_WAITING` | — | Pengajuan Anda sebelumnya masih menunggu admin. Batalkan dulu bila ingin mengganti alamatnya. | POST /portal/google_workspace/claims |
| `GWS_DOMAIN_NOT_ALLOWED` | — | Alamat Anda harus berakhiran @{}. | POST /portal/google_workspace/claims |
| `GWS_DOMAIN_TAKEN` | — | Domain {domain} sudah dihubungkan oleh yayasan atau lembaga lain. Satu domain hanya punya satu pemilik. Bila ini Workspace yayasan, minta admin yayasan mengizinkan lembaga ini memakainya. | PUT /google_workspace/connection |
| `GWS_EMAIL_INVALID` | — | Alamat email tidak valid. Pakai huruf, angka, titik, atau tanda hubung, misalnya siti.aisyah@sekolah.sch.id. | POST /google_workspace/accounts; POST /google_workspace/groups; POST /google_workspace/groups/link; POST /google_workspace/requests/{id}/approve; POST /portal/google_workspace/claims; PUT /google_workspace/connection |
| `GWS_FOUNDATION_ONLY` | — | Halaman ini hanya ada di ruang kerja yayasan. | DELETE /google_workspace/institutions/{id}/share; GET /google_workspace/institutions; GET /google_workspace/institutions/{id}/accounts; PUT /google_workspace/institutions/{id}/share |
| `GWS_GROUP_NOT_FOUND` | — | Grup tidak ditemukan. | DELETE /google_workspace/groups/{id}/members/{member_id}; GET /google_workspace/groups/{id}/members; POST /google_workspace/groups/{id}/members; POST /google_workspace/groups/{id}/remove |
| `GWS_NOT_CONNECTED` | — | Google Workspace belum terhubung. | DELETE /google_workspace/connection; DELETE /google_workspace/groups/{id}/members/{member_id}; GET /google_workspace/candidates; GET /google_workspace/directory; GET /google_workspace/groups/{id}/members; GET /google_workspace/org-units; PATCH /google_workspace/accounts/{id}; POST /google_workspace/accounts; POST /google_workspace/accounts/link; POST /google_workspace/accounts/{id}/reset; POST /google_workspace/connection/check; POST /google_workspace/groups; POST /google_workspace/groups/link; POST /google_workspace/groups/{id}/members; POST /google_workspace/groups/{id}/remove; POST /google_workspace/org-units; POST /google_workspace/requests/{id}/approve; POST /portal/google_workspace/accounts/{id}/reset; POST /portal/google_workspace/claims; PUT /google_workspace/institutions/{id}/share |
| `GWS_NO_DOMAIN` | — | Workspace ini belum punya domain yang terverifikasi. | PUT /google_workspace/connection |
| `GWS_ORG_UNIT_INVALID` | — | Unit organisasi ditulis seperti di Google, misalnya /Siswa atau /Pegawai/Guru. | POST /google_workspace/org-units; PUT /google_workspace/institutions/{id}/share; PUT /google_workspace/settings |
| `GWS_OTHER_WORKSPACE` | — | Kunci ini milik Google Workspace yang berbeda. {linked} akun dari Workspace lama masih tercatat dan tautannya akan dilepas bila Anda melanjutkan. Akunnya di Google tidak berubah. | PUT /google_workspace/connection |
| `GWS_PATTERN_INVALID` | — | Pola alamat memakai {depan}, {belakang}, {nama}, atau {nomor}, ditambah huruf, angka, titik, atau tanda hubung. | GET /google_workspace/candidates; PUT /google_workspace/settings |
| `GWS_PERSON_NOT_FOUND` | — | Ada orang yang tidak lagi aktif di lembaga ini. Muat ulang daftarnya. | POST /google_workspace/accounts; POST /google_workspace/accounts/link |
| `GWS_PERSON_NOT_LISTED` | — | Akun Anda belum terhubung ke data siswa atau pegawai yang aktif di lembaga ini. Hubungi admin lembaga. | POST /portal/google_workspace/claims |
| `GWS_PRIVATE` | — | Lembaga ini belum mengizinkan yayasan melihat rincian akun Google. Ringkasannya ada di ruang kerja yayasan. | GET /google_workspace/accounts; GET /google_workspace/candidates; GET /google_workspace/directory; GET /google_workspace/groups; GET /google_workspace/groups/{id}/members; GET /google_workspace/institutions/{id}/accounts; GET /google_workspace/org-units; GET /google_workspace/overview; GET /google_workspace/requests |
| `GWS_REQUEST_DECIDED` | — | Pengajuan ini sudah diputuskan. | POST /google_workspace/requests/{id}/approve; POST /google_workspace/requests/{id}/reject; POST /portal/google_workspace/requests/{id}/cancel |
| `GWS_REQUEST_NOT_FOUND` | — | Pengajuan tidak ditemukan. | POST /google_workspace/requests/{id}/approve; POST /google_workspace/requests/{id}/reject |
| `GWS_RESET_TOO_SOON` | — | Kata sandi akun ini baru saja diatur ulang. Tunggu setengah menit bila ingin mengulang. | POST /portal/google_workspace/accounts/{id}/reset |
| `GWS_ROLE_INVALID` | — | Pilih siswa atau pegawai. | GET /google_workspace/candidates; POST /google_workspace/accounts; POST /google_workspace/accounts/link |
| `GWS_SHARED_GROUP_LINK` | — | Di Google Workspace yayasan, lembaga hanya mengelola grup yang dibuatnya sendiri di sini. | POST /google_workspace/groups/link |
| `GWS_SHARE_ENDED` | — | Akun ini ada di Google Workspace yayasan, dan yayasan tidak lagi mengizinkan lembaga ini mengelolanya. | DELETE /google_workspace/groups/{id}/members/{member_id}; GET /google_workspace/groups/{id}/members; PATCH /google_workspace/accounts/{id}; POST /google_workspace/accounts/{id}/reset; POST /google_workspace/groups/{id}/members; POST /google_workspace/groups/{id}/remove; POST /portal/google_workspace/accounts/{id}/reset |
| `GWS_SHARE_NEEDS_UNIT` | — | Pilih satu unit organisasi untuk lembaga ini, misalnya /SMA. Unit utama (/) memuat akun semua lembaga. | PUT /google_workspace/institutions/{id}/share |
| `GWS_SHARE_NOT_FOUND` | — | Lembaga ini belum diberi izin. | DELETE /google_workspace/institutions/{id}/share |
| `GWS_SUSPEND_DAYS_INVALID` | — | Jeda penangguhan antara 0 sampai 365 hari. | PUT /google_workspace/settings |
| `GWS_UNIT_IN_USE` | — | Unit organisasi itu bertumpuk dengan milik {name}. Pilih unit lain. | PUT /google_workspace/institutions/{id}/share |
| `INSTITUTION_NOT_FOUND` | — | Lembaga itu tidak ada di yayasan ini. | GET /google_workspace/institutions/{id}/accounts; PUT /google_workspace/institutions/{id}/share |

### A.8 Konfigurasi UI web generik

Judul: **Google Workspace** — layar `/google_workspace/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `akun` | Akun | `gws_accounts` | ya |
| `pengajuan` | Pengajuan | `gws_requests` | ya |
| `grup` | Grup dan unit | `gws_groups` | ya |
| `lembaga` | Lembaga | `gws_shares` | ya |
| `koneksi` | Koneksi dan pengaturan | `gws_connections` | ya |

<!-- AUTO:END -->
