# Asrama & Pesantren — `boarding`

> Spesifikasi fungsional dan UI modul. Versi 1 (2026-12-11).
> Bagian 1–14 adalah **ketentuan** dengan kolom Status terhadap kode (Ada/Sebagian/Belum/Tidak boleh).
> Lampiran A dibangkitkan dari kode. Standar umum: [00-standar-ui-crud.md](./00-standar-ui-crud.md).

## 1. Identitas

| Atribut | Nilai |
|---|---|
| Kode modul | `boarding` |
| Nama tampil | Asrama & Pesantren |
| Tier / kategori | Plugin / Pendidikan |
| Prefix API | `/api/v1/boarding` |
| Crate | `mod-boarding` |
| Rute web | `/modules/boarding` (target) |
| Menu | Plugin › Pendidikan › Asrama & Pesantren |
| Prasyarat (informasi) | `students` |
| Status implementasi | Backend: asrama (putra/putri, kapasitas), penempatan kamar + checkout, setoran tahfidz, izin keluar (QR token), kunjungan kesehatan (poskestren/UKS). UI web: **belum ada**. |

## 2. Tujuan dan Ruang Lingkup

**Tujuan.** Pengelolaan santri mukim: asrama dan kamar, setoran hafalan, perizinan keluar-masuk
dengan QR, serta layanan kesehatan.

**Termasuk.** Asrama, kamar, penempatan & riwayat, musyrif (target), tahfidz (surah, ayat, nilai),
izin keluar (ajukan, setujui, kembali), kunjungan kesehatan + rujukan, portal wali (target).

## 3. Fitur

| ID | Fitur | Ketentuan | Status | Rujukan |
|---|---|---|---|---|
| F-01 | Asrama | Nama unik, putra/putri, kapasitas 1–500. | Ada | FR-EDU-13 |
| F-02 | Penempatan | Santri ke asrama (kamar opsional); kapasitas ditegakkan; satu penempatan aktif per santri. | Ada | FR-EDU-13 |
| F-03 | Checkout | Akhiri penempatan (`ends_on`). | Ada | FR-EDU-13 |
| F-04 | Setoran tahfidz | Surah, ayat dari–sampai, nilai A–D, catatan, tanggal. | Ada | FR-EDU-13 |
| F-05 | Izin keluar | Keperluan, waktu keluar–kembali, QR token; REQUESTED → APPROVED/REJECTED → RETURNED. | Ada | FR-EDU-13 |
| F-06 | Kesehatan | Keluhan, tindakan, dirujuk. | Ada | FR-EDU-13 |
| F-07 | Kamar & musyrif | Master kamar per asrama, musyrif/pembina per kamar. | Belum (`room` teks) | — |
| F-08 | Gender asrama | Santri hanya ditempatkan di asrama sesuai jenis kelamin. | Belum | — |
| F-09 | Pindai QR izin di gerbang | Petugas memindai QR → catat keluar/kembali. | Belum | — |
| F-10 | Rekap tahfidz | Progres juz/halaman per santri, target. | Belum | 00 REFERENCE/03 |
| F-11 | Portal wali | Kamar, hafalan, izin, kesehatan anak. | Belum | T-112 |
| F-12 | Inspeksi kamar | Asrama, tanggal, skor 0–100, pemeriksa, catatan. | Ada | — |
| F-13 | Progres kitab | Halaman terkini per santri dan kitab; selesai otomatis di halaman terakhir. | Ada | — |

## 4. Entitas dan Relasi

| Entitas | Tabel | Kunci/unik | Siklus |
|---|---|---|---|
| Asrama | `edu_dormitories` | unik `(scope_id, name)` | `gender` `PUTRA`/`PUTRI` |
| Penempatan | `edu_dorm_placements` | satu aktif per santri (aturan aplikasi) | aktif (`ends_on` kosong) / berakhir |
| Setoran tahfidz | `edu_tahfidz_logs` | — | `grade` `A`–`D` |
| Izin keluar | `edu_leave_permits` | `qr_token` | `REQUESTED`, `APPROVED`, `REJECTED`, `RETURNED` |
| Kunjungan kesehatan | `edu_health_visits` | — | `referred` |

Relasi: penempatan → asrama, `mod_students`; tahfidz, izin, kesehatan → `mod_students`.

```mermaid
erDiagram
    edu_dormitories ||--o{ edu_dorm_placements : penempatan
    mod_students ||--o{ edu_dorm_placements : santri
    mod_students ||--o{ edu_tahfidz_logs : tahfidz
    mod_students ||--o{ edu_leave_permits : izin
    mod_students ||--o{ edu_health_visits : kesehatan
```

### 4.3 Pesantren: halaqah, kitab, sholat, pelanggaran (migrasi 20261210000039)

| Entitas | Tabel | Siklus/opsi | Rujukan |
|---|---|---|---|
| Halaqah | `pst_halaqahs` | ACTIVE/INACTIVE; guru pembina, label jadwal | `mod_employees` |
| Anggota halaqah | `pst_halaqah_members` | unik per halaqah+santri | `pst_halaqahs`, `mod_students` |
| Kitab | `pst_kitabs` | pengarang, fan, jumlah halaman, tingkat | — |
| Progres kitab | `pst_kitab_progress` | LEARNING/COMPLETED; halaman terkini | `pst_kitabs`, `mod_students` |
| Presensi sholat | `pst_prayer_attendance` | 5 waktu; PRESENT/LATE/SICK/PERMIT/ABSENT | `mod_students` |
| Inspeksi kamar | `pst_room_inspections` | skor, pemeriksa, catatan | `edu_dormitories` |
| Ujian tahfidz | `pst_tahfidz_exams` | `result`: PENDING, PASSED, RETRY; kelancaran/tajwid/fashahah | `mod_students`, `mod_employees` |
| Pelanggaran | ~~`pst_violations`~~ | Dipindah ke modul Poin Pelanggaran & Pengasuhan (`discipline`, tabel `saf_discipline_points`) oleh migrasi `20261210000115`; tabel lama dihapus setelah datanya disalin. | `mod_students` |
| Kunjungan wali | `pst_visits` | `BOOKED → CHECKED_IN → DONE` (`CANCELLED`); QR | `mod_students` |

Anggota halaqah, progres kitab, inspeksi kamar, dan ujian tahfidz ditulis pengasuh lewat endpoint modul (K-79):
§7.2 untuk inspeksi dan kitab, dokumen `tahfidz` untuk dua lainnya. Tabel yang tersisa ditulis admin lewat
`/api/v1/rows/boarding/<tabel>`. Santri/wali membaca lewat `/portal/boarding/*`.

## 5. Halaman dan UI

Semua **Belum**.

| ID | Rute web | Jenis | Izin lihat |
|---|---|---|---|
| H-01 | `/modules/boarding` | dashboard (keterisian asrama, santri izin keluar sekarang, kunjungan kesehatan hari ini) | `AcademicRead` |
| H-02 | `/modules/boarding/asrama` | list + detail (kamar, penghuni, sisa kapasitas) | `AcademicRead` |
| H-03 | `/modules/boarding/tahfidz` | custom (input setoran cepat per halaqah + riwayat santri) | `AcademicRead` |
| H-04 | `/modules/boarding/izin` | list (tab: Menunggu, Di luar, Kembali) + form | `AcademicRead` |
| H-05 | `/modules/boarding/gerbang` | custom (pindai QR izin) | `AcademicWrite` |
| H-06 | `/modules/boarding/kesehatan` | list + form | `AcademicRead` |

## 6. Form dan Input

| Form | Endpoint | Field (Input; Wajib) | Validasi | Status |
|---|---|---|---|---|
| FM-01 Asrama | `POST /boarding/dormitories` | Nama (ya, ≤80), Jenis (PUTRA/PUTRI; ya), Kapasitas (1–500; ya) | `BOARDING_NAME_INVALID`, `BOARDING_CAPACITY_INVALID`, `BOARDING_DORM_DUPLICATE` | Ada (API) |
| FM-02 Penempatan | `POST /boarding/placements` | Asrama (picker; ya), Santri (picker; ya), Kamar | `BOARDING_DORM_NOT_FOUND`, `BOARDING_STUDENT_NOT_FOUND`, `BOARDING_DORM_FULL`, `BOARDING_STUDENT_PLACED` | Ada (API) |
| FM-03 Setoran tahfidz | `POST /boarding/tahfidz` | Santri (ya), Surah (pilihan 114 surah; ya), Ayat dari/sampai (ya), Nilai A–D (ya), Catatan, Tanggal | `BOARDING_SURAH_INVALID`, `BOARDING_AYAH_INVALID` | Ada (API) |
| FM-04 Izin keluar | `POST /boarding/leave-permits` | Santri (ya), Keperluan (ya, ≤200), Keluar/Kembali (waktu; ya) | `BOARDING_PURPOSE_INVALID`, `BOARDING_RANGE_INVALID` | Ada (API) |
| FM-05 Status izin | `POST /boarding/leave-permits/{id}/status` | Status (APPROVED/REJECTED/RETURNED) | `BOARDING_PERMIT_NOT_FOUND` | Ada (API) |
| FM-06 Kesehatan | `POST /boarding/health-visits` | Santri (ya), Keluhan (ya, ≤200), Tindakan, Dirujuk | `BOARDING_COMPLAINT_INVALID` | Ada (API) |
| FM-07 Presensi sholat | `POST /api/v1/rows/boarding/pst_prayer_attendance` | Santri (picker; ya), Tanggal (ya), Waktu (SUBUH…ISYA; ya), Status (PRESENT/LATE/SICK/PERMIT/ABSENT), Catatan | `INVALID_PAYLOAD`, `REFERENCE_NOT_FOUND` (galat `/rows` generik) | Ada (API) |
| FM-08 Inspeksi kamar | `POST /boarding/room-inspections`, `PATCH /boarding/room-inspections/{id}` | Asrama (ya), Tanggal (hari ini bila kosong), Skor 0–100 (ya), Pemeriksa, Catatan | `BOARDING_SCORE_INVALID`, `REFERENCE_NOT_FOUND`, `DATE_IN_FUTURE` | Ada |
| FM-09 Progres kitab | `POST /boarding/kitab-progress`, `PATCH /boarding/kitab-progress/{id}` | Kitab (ya), Santri (ya), Halaman terkini (ya), Status (LEARNING/COMPLETED), Tanggal, Catatan | `BOARDING_PAGE_INVALID`, `BOARDING_STUDENT_NOT_FOUND`, `DUPLICATE_VALUE` | Ada |

## 7. Tombol dan Aksi

| ID | Tombol | Izin | Endpoint | Status |
|---|---|---|---|---|
| A-01 | Asrama: lihat/tambah | login / `AcademicWrite` | `GET /boarding/dormitories`, `POST /boarding/dormitories` | Ada (API) |
| A-02 | Penempatan: lihat/tempatkan | login / `AcademicWrite` | `GET /boarding/placements`, `POST /boarding/placements` | Ada (API) |
| A-03 | Akhiri penempatan | `AcademicWrite` | `POST /boarding/placements/{id}/checkout` | Ada (API) |
| A-04 | Tahfidz: lihat/catat | login / `AcademicWrite` | `GET /boarding/tahfidz`, `POST /boarding/tahfidz` | Ada (API) |
| A-05 | Izin: lihat/ajukan | login / `AcademicWrite` | `GET /boarding/leave-permits`, `POST /boarding/leave-permits` | Ada (API) |
| A-06 | Setujui/Tolak/Tandai kembali | `AcademicWrite` | `POST /boarding/leave-permits/{id}/status` | Ada (API) |
| A-07 | Kesehatan: lihat/catat | login / `AcademicWrite` | `GET /boarding/health-visits`, `POST /boarding/health-visits` | Ada (API) |
| A-08 | Pindai QR izin | `AcademicWrite` | target, belum ada di kode: `POST /boarding/leave-permits/scan` | Belum |
| A-09 | Presensi sholat | login / `AcademicWrite` | `GET /boarding/prayer`; tulis lewat `POST /api/v1/rows/boarding/pst_prayer_attendance` | API Ada |
| A-10 | Portal santri/wali | `PortalSelf` | `GET /portal/boarding/tahfidz`, `GET /portal/boarding/placements`, `GET /portal/boarding/leave-permits`, `GET /portal/boarding/visits`, `GET /portal/boarding/prayer` | API Ada |

### 7.1 Endpoint dari router gabungan

Endpoint berikut dipasang lewat `.merge(...)` di router modul dan baru terdata setelah inventaris mengikuti router gabungan (PR 63 modul). Ketentuannya sama dengan aksi di atas.

| Aksi | Izin | Endpoint | Galat utama | Status |
|---|---|---|---|---|
| list kitabs | `AcademicRead` | `GET /boarding/kitabs` | — | Ada (API) |
| create kitab | `AcademicWrite` | `POST /boarding/kitabs` | — | Ada (API) |
| list violations | `AcademicRead` | ~~`GET /boarding/violations`~~ → `GET /discipline/points` | — | Dipindah ke `discipline` |
| create violation | `AcademicWrite` | ~~`POST /boarding/violations`~~ → `POST /discipline/points` | — | Dipindah ke `discipline` |
### 7.2 Catatan pengasuhan

| Aksi | Izin | Endpoint | Status |
|---|---|---|---|
| Inspeksi kamar: daftar, detail | `AcademicRead` | `GET /boarding/room-inspections`, `GET /boarding/room-inspections/{id}` | Ada |
| Inspeksi kamar: tambah, ubah, hapus | `AcademicWrite` | `POST /boarding/room-inspections`, `PATCH /boarding/room-inspections/{id}`, `DELETE /boarding/room-inspections/{id}` | Ada |
| Progres kitab: daftar, detail | `TeachingRead` | `GET /boarding/kitab-progress`, `GET /boarding/kitab-progress/{id}` | Ada |
| Progres kitab: tambah, ubah, hapus | `TeachingWrite` | `POST /boarding/kitab-progress`, `PATCH /boarding/kitab-progress/{id}`, `DELETE /boarding/kitab-progress/{id}` | Ada |

## 8. Operasi Massal

| ID | Operasi | Ketentuan | Status |
|---|---|---|---|
| B-01 | Penempatan massal | Daftar santri baru → asrama sesuai jenis kelamin & kapasitas. | Belum |
| B-02 | Setoran halaqah massal | Satu layar input untuk semua santri satu halaqah. | Belum |
| B-03 | Izin massal (pulang liburan) | Satu jadwal pulang untuk banyak santri. | Belum |
| B-04 | Ekspor rekap | Hunian, hafalan, kesehatan. | Belum |

## 9. Matriks CRUD

| Entitas | Create | Read daftar | Read detail | Update | Hapus/Arsip |
|---|---|---|---|---|---|
| Asrama | Ada | Ada | Belum | Belum | arsip Belum |
| Penempatan | Ada | Ada | — | checkout Ada; pindah kamar Belum | Tidak boleh (riwayat) |
| Tahfidz | Ada | Ada | — | Belum (koreksi) | Tidak boleh |
| Izin | Ada | Ada | Belum | status Ada | Tidak boleh |
| Kesehatan | Ada | Ada | — | Belum | Tidak boleh |
| Inspeksi kamar, progres kitab | Ada | Ada | Ada | Ada | hapus Ada |

## 10. Alur Status

Izin keluar: `REQUESTED → APPROVED → RETURNED`, `REQUESTED → REJECTED`. **Kondisi kode:** status izin dapat
diubah ke nilai mana pun (G-03). Penempatan: aktif → berakhir.

## 11. Aturan Bisnis dan Validasi

| ID | Aturan | Penegakan | Status |
|---|---|---|---|
| R-01 | Kapasitas asrama tidak terlampaui. | `BOARDING_DORM_FULL` (FR-EDU-13) | Ada |
| R-02 | Satu penempatan aktif per santri. | `BOARDING_STUDENT_PLACED` | Ada |
| R-03 | Rentang ayat valid; waktu kembali setelah keluar. | `BOARDING_AYAH_INVALID`, `BOARDING_RANGE_INVALID` | Ada |
| R-04 | Asrama sesuai jenis kelamin santri. | target | Belum |
| R-05 | Transisi izin berurutan. | target | Belum |

## 12. Hak Akses

Tulis `AcademicWrite` (pengurus asrama/musyrif). Baca: kode hanya login; data kesehatan sensitif (target
izin khusus petugas kesehatan). Wali lewat portal (target).

## 13. Integrasi, Audit, dan Notifikasi

`students`, `academic` (halaqah sebagai rombel), `attendance` (presensi asrama, target), `wallet` (limit jajan
santri). Audit gateway. Notifikasi (target): wali — izin disetujui, santri sakit/dirujuk, setoran tahfidz.

## 14. Gap dan Prioritas

| ID | Gap | Dampak | Prioritas | Tugas terkait |
|---|---|---|---|---|
| G-01 | UI belum ada. | Modul tidak dapat dipakai. | P1 | T-111 (urutan ketujuh WP-8.3) |
| G-02 | Master kamar/musyrif & cek gender belum ada. | Santri dapat ditempatkan di asrama lawan jenis. | P1 | — |
| G-03 | Status izin tanpa aturan transisi; pindai QR belum ada. | Izin dapat dilompati. | P2 | — |
| G-04 | Data kesehatan terbaca semua pengguna login. | Privasi kesehatan. | P1 | §10 standar |

## Lampiran A — Kondisi Kode (otomatis)

<!-- AUTO:BEGIN -->

> Dibangkitkan oleh `tools/gen/gen_module_specs.py` dari kode. Jangan diedit manual;
> jalankan `python tools/gen/gen_module_specs.py` setelah kode berubah.

### A.1 Ringkasan kode

| Atribut | Nilai |
|---|---|
| Kode | `boarding` |
| Nama manifest | Asrama & Kamar |
| Tier | Plugin |
| Kategori | Pendidikan (`Education`) |
| Crate | `mod-boarding` |
| Prefix API | `/api/v1/boarding`, `/api/v1/portal/boarding` |
| Prasyarat (informasi, tidak ditegakkan) | `students` |
| Peran terkait | `MUSYRIF` (Musyrif / Pembina Asrama), `HEALTH_OFFICER` (Petugas UKS / Poskestren) |
| UI web generik `/modules/boarding` | ya |
| Halaman/layar lain yang memanggil API | `frontend/apps/web/src/lib/modules/education/screens/boarding/HalaqahMembers.svelte` |
| Jumlah endpoint / tabel | 20 / 13 |

### A.2 Endpoint

| Method | Path | Handler | Audiens | Guard | Request | Response | Audit | Idempotency |
|---|---|---|---|---|---|---|---|---|
| GET | `/boarding/dormitories` | `list_dormitories` | staff | AcademicRead | KeysetQuery | halaman `DormitoryRow` | — | — |
| POST | `/boarding/dormitories` | `create_dormitory` | staff | AcademicWrite | CreateDormitoryRequest | `DormitoryRow` | gateway | — |
| GET | `/boarding/placements` | `list_placements` | staff | AcademicRead | KeysetQuery | halaman `PlacementRow` | — | — |
| POST | `/boarding/placements` | `create_placement` | staff | AcademicWrite | CreatePlacementRequest | `PlacementRow` | gateway | — |
| POST | `/boarding/placements/{id}/checkout` | `checkout` | staff | AcademicWrite | path:Uuid | `PlacementRow` | gateway | — |
| GET | `/boarding/prayer` | `list_prayer` | staff | AcademicRead | KeysetQuery | halaman `PrayerRow` | — | — |
| GET | `/boarding/kitabs` | `list_kitabs` | staff | AcademicRead | — | daftar `KitabRow` | — | — |
| POST | `/boarding/kitabs` | `create_kitab` | staff | AcademicWrite | CreateKitabRequest | `KitabRow` | gateway | — |
| GET | `/boarding/room-inspections` | `list_room_inspections` | staff | AcademicRead | ListQuery | halaman `Value` | — | — |
| POST | `/boarding/room-inspections` | `create_room_inspection` | staff | AcademicWrite | RoomInspectionRequest | `Value` | gateway | — |
| GET | `/boarding/room-inspections/{id}` | `show_room_inspection` | staff | AcademicRead | path:Uuid | `Value` | — | — |
| PATCH | `/boarding/room-inspections/{id}` | `update_room_inspection` | staff | AcademicWrite | RoomInspectionRequest | `Value` | gateway | — |
| DELETE | `/boarding/room-inspections/{id}` | `delete_room_inspection` | staff | AcademicWrite | path:Uuid | `Value` | gateway | — |
| GET | `/boarding/kitab-progress` | `list_kitab_progresses` | staff | TeachingRead | ListQuery | halaman `Value` | — | — |
| POST | `/boarding/kitab-progress` | `create_kitab_progress` | staff | TeachingWrite | KitabProgressRequest | `Value` | gateway | — |
| GET | `/boarding/kitab-progress/{id}` | `show_kitab_progress` | staff | TeachingRead | path:Uuid | `Value` | — | — |
| PATCH | `/boarding/kitab-progress/{id}` | `update_kitab_progress` | staff | TeachingWrite | KitabProgressRequest | `Value` | gateway | — |
| DELETE | `/boarding/kitab-progress/{id}` | `delete_kitab_progress` | staff | TeachingWrite | path:Uuid | `Value` | gateway | — |
| GET | `/portal/boarding/prayer` | `portal_prayer` | portal | terautentikasi (tanpa izin khusus) | KeysetQuery | halaman `Value` | — | — |
| GET | `/portal/boarding/placements` | `portal_placements` | portal | terautentikasi (tanpa izin khusus) | — | daftar `Value` | — | — |

### A.3 DTO request

**`KeysetQuery`** — dipakai `GET /boarding/dormitories`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`CreateDormitoryRequest`** — dipakai `POST /boarding/dormitories`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `name` | `String` | ya | — |
| `gender` | `String` | ya | — |
| `capacity` | `i16` | ya | — |

**`CreatePlacementRequest`** — dipakai `POST /boarding/placements`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `dormitory_id` | `Uuid` | ya | — |
| `student_id` | `Uuid` | ya | — |
| `room` | `Option<String>` | tidak | — |
| `starts_on` | `Option<NaiveDate>` | tidak | — |

**`CreateKitabRequest`** — dipakai `POST /boarding/kitabs`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `title` | `String` | ya | — |
| `author` | `Option<String>` | tidak | — |
| `fan` | `Option<String>` | tidak | — |
| `total_pages` | `Option<i32>` | tidak | — |
| `level_label` | `Option<String>` | tidak | — |

**`ListQuery`** — dipakai `GET /boarding/room-inspections`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `q` | `Option<String>` | tidak | — |
| `sort` | `Option<String>` | tidak | — |
| `dir` | `Option<String>` | tidak | — |
| `archived` | `Option<bool>` | tidak | — |
| `cursor` | `Option<Uuid>` | tidak | — |
| `limit` | `Option<i64>` | tidak | — |

**`RoomInspectionRequest`** — dipakai `POST /boarding/room-inspections`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `dormitory_id` | `Uuid` | ya | — |
| `inspected_on` | `Option<NaiveDate>` | tidak | — |
| `score` | `i32` | ya | — |
| `inspector_name` | `Option<String>` | tidak | — |
| `note` | `Option<String>` | tidak | — |

**`KitabProgressRequest`** — dipakai `POST /boarding/kitab-progress`

| Field | Tipe Rust | Wajib | Keterangan |
|---|---|---|---|
| `kitab_id` | `Uuid` | ya | — |
| `student_id` | `Uuid` | ya | — |
| `current_page` | `i32` | ya | — |
| `status` | `Option<String>` | tidak | — |
| `recorded_on` | `Option<NaiveDate>` | tidak | — |
| `note` | `Option<String>` | tidak | — |

### A.4 DTO response

- **`DormitoryRow`**: `id`, `name`, `gender`, `capacity`, `created_at`
- **`PlacementRow`**: `id`, `dormitory_id`, `student_id`, `room`?, `starts_on`, `ends_on`?, `created_at`, `status`
- **`PrayerRow`**: `id`, `student_id`, `prayer_date`, `prayer`, `status`, `note`?, `created_at`
- **`KitabRow`**: `id`, `title`, `author`?, `fan`?, `total_pages`?, `level_label`?

### A.5 Tabel dan kolom

**`edu_dorm_placements`** — migrasi `20261209000110_fase4_boarding.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `dormitory_id` | `UUID` | ya | — | — | `edu_dormitories` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `room` | `VARCHAR(40)` | tidak | — | — | — |
| `starts_on` | `DATE` | ya | CURRENT_DATE | — | — |
| `ends_on` | `DATE` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`edu_dormitories`** — migrasi `20261209000110_fase4_boarding.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(80)` | ya | — | — | — |
| `gender` | `VARCHAR(10)` | ya | — | `PUTRA`, `PUTRI` | — |
| `capacity` | `SMALLINT` | ya | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

Unik: `UNIQUE (scope_id, name)`

**`edu_health_visits`** — migrasi `20261209000110_fase4_boarding.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `complaint` | `VARCHAR(200)` | ya | — | — | — |
| `treatment` | `VARCHAR(200)` | tidak | — | — | — |
| `referred` | `BOOLEAN` | ya | FALSE | — | — |
| `visited_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`edu_leave_permits`** — migrasi `20261209000110_fase4_boarding.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `purpose` | `VARCHAR(200)` | ya | — | — | — |
| `starts_at` | `TIMESTAMPTZ` | ya | — | — | — |
| `ends_at` | `TIMESTAMPTZ` | ya | — | — | — |
| `qr_token` | `VARCHAR(32)` | ya | — | — | — |
| `status` | `VARCHAR(20)` | ya | 'REQUESTED' | `REQUESTED`, `APPROVED`, `REJECTED`, `RETURNED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `kind` | `VARCHAR(20)` | tidak | — | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`edu_tahfidz_logs`** — migrasi `20261209000110_fase4_boarding.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `surah` | `VARCHAR(60)` | ya | — | — | — |
| `ayah_from` | `SMALLINT` | ya | — | — | — |
| `ayah_to` | `SMALLINT` | ya | — | — | — |
| `grade` | `VARCHAR(10)` | ya | — | `A`, `B`, `C`, `D` | — |
| `note` | `VARCHAR(200)` | tidak | — | — | — |
| `recorded_on` | `DATE` | ya | CURRENT_DATE | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `kind` | `VARCHAR(20)` | tidak | — | — | — |
| `juz` | `SMALLINT` | tidak | — | — | — |
| `halaqah_id` | `UUID` | tidak | — | — | `pst_halaqahs` |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`pst_halaqah_members`** — migrasi `20261210000039_boarding_pesantren_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `halaqah_id` | `UUID` | ya | — | — | `pst_halaqahs` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `joined_on` | `DATE` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (halaqah_id, student_id)`

**`pst_halaqahs`** — migrasi `20261210000039_boarding_pesantren_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `name` | `VARCHAR(120)` | ya | — | — | — |
| `teacher_employee_id` | `UUID` | tidak | — | — | `mod_employees` |
| `schedule_label` | `VARCHAR(120)` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'ACTIVE' | `ACTIVE`, `INACTIVE` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |
| `period_id` | `UUID` | tidak | — | — | — |

**`pst_kitab_progress`** — migrasi `20261210000039_boarding_pesantren_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `kitab_id` | `UUID` | ya | — | — | `pst_kitabs` |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `current_page` | `INTEGER` | ya | 0 | — | — |
| `status` | `VARCHAR(16)` | ya | 'LEARNING' | `LEARNING`, `COMPLETED` | — |
| `note` | `TEXT` | tidak | — | — | — |
| `recorded_on` | `DATE` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`pst_kitabs`** — migrasi `20261210000039_boarding_pesantren_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `title` | `VARCHAR(160)` | ya | — | — | — |
| `author` | `VARCHAR(160)` | tidak | — | — | — |
| `fan` | `VARCHAR(60)` | tidak | — | — | — |
| `total_pages` | `INTEGER` | tidak | — | — | — |
| `level_label` | `VARCHAR(40)` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`pst_prayer_attendance`** — migrasi `20261210000039_boarding_pesantren_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `prayer_date` | `DATE` | ya | — | — | — |
| `prayer` | `VARCHAR(16)` | ya | — | `SUBUH`, `DZUHUR`, `ASHAR`, `MAGHRIB`, `ISYA` | — |
| `status` | `VARCHAR(16)` | ya | — | `PRESENT`, `LATE`, `SICK`, `PERMIT`, `ABSENT` | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

Unik: `UNIQUE (student_id, prayer_date, prayer)`

**`pst_room_inspections`** — migrasi `20261210000039_boarding_pesantren_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `dormitory_id` | `UUID` | ya | — | — | `edu_dormitories` |
| `inspected_on` | `DATE` | ya | — | — | — |
| `score` | `INTEGER` | ya | — | — | — |
| `inspector_name` | `VARCHAR(160)` | tidak | — | — | — |
| `note` | `TEXT` | tidak | — | — | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |

**`pst_tahfidz_exams`** — migrasi `20261210000039_boarding_pesantren_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `juz` | `SMALLINT` | ya | — | — | — |
| `examined_on` | `DATE` | ya | — | — | — |
| `fluency_score` | `NUMERIC(5, 2)` | tidak | — | — | — |
| `tajwid_score` | `NUMERIC(5, 2)` | tidak | — | — | — |
| `fashahah_score` | `NUMERIC(5, 2)` | tidak | — | — | — |
| `total_score` | `NUMERIC(5, 2)` | tidak | — | — | — |
| `result` | `VARCHAR(16)` | ya | 'PENDING' | `PENDING`, `PASSED`, `RETRY` | — |
| `certificate_number` | `VARCHAR(80)` | tidak | — | — | — |
| `examiner_employee_id` | `UUID` | tidak | — | — | `mod_employees` |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

**`pst_visits`** — migrasi `20261210000039_boarding_pesantren_full.sql`; RLS: ya

| Kolom | Tipe | Wajib | Default | Nilai yang diizinkan | Rujukan |
|---|---|---|---|---|---|
| `id` | `UUID` | ya | — | — | — |
| `scope_type` | `VARCHAR(20)` | ya | — | `FOUNDATION`, `INSTITUTION` | — |
| `scope_id` | `UUID` | ya | — | — | — |
| `student_id` | `UUID` | ya | — | — | `mod_students` |
| `visitor_name` | `VARCHAR(160)` | ya | — | — | — |
| `visit_date` | `DATE` | ya | — | — | — |
| `slot_label` | `VARCHAR(60)` | tidak | — | — | — |
| `qr_token` | `VARCHAR(80)` | tidak | — | — | — |
| `status` | `VARCHAR(16)` | ya | 'BOOKED' | `BOOKED`, `CHECKED_IN`, `DONE`, `CANCELLED` | — |
| `created_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `updated_at` | `TIMESTAMPTZ` | ya | NOW() | — | — |
| `person_id` | `UUID` | tidak | — | — | `core_persons` |

### A.6 Relasi

| Dari | Ke | Modul tujuan | Lintas modul |
|---|---|---|---|
| `edu_dorm_placements.dormitory_id` | `edu_dormitories` | `boarding` | tidak |
| `edu_dorm_placements.student_id` | `mod_students` | `students` | ya |
| `edu_dorm_placements.person_id` | `core_persons` | `core` | tidak |
| `edu_health_visits.student_id` | `mod_students` | `students` | ya |
| `edu_health_visits.person_id` | `core_persons` | `core` | tidak |
| `edu_leave_permits.student_id` | `mod_students` | `students` | ya |
| `edu_leave_permits.person_id` | `core_persons` | `core` | tidak |
| `edu_tahfidz_logs.student_id` | `mod_students` | `students` | ya |
| `edu_tahfidz_logs.halaqah_id` | `pst_halaqahs` | `boarding` | tidak |
| `edu_tahfidz_logs.person_id` | `core_persons` | `core` | tidak |
| `pst_halaqah_members.halaqah_id` | `pst_halaqahs` | `boarding` | tidak |
| `pst_halaqah_members.student_id` | `mod_students` | `students` | ya |
| `pst_halaqah_members.person_id` | `core_persons` | `core` | tidak |
| `pst_halaqahs.teacher_employee_id` | `mod_employees` | `employees` | ya |
| `pst_halaqahs.person_id` | `core_persons` | `core` | tidak |
| `pst_kitab_progress.kitab_id` | `pst_kitabs` | `boarding` | tidak |
| `pst_kitab_progress.student_id` | `mod_students` | `students` | ya |
| `pst_kitab_progress.person_id` | `core_persons` | `core` | tidak |
| `pst_prayer_attendance.student_id` | `mod_students` | `students` | ya |
| `pst_prayer_attendance.person_id` | `core_persons` | `core` | tidak |
| `pst_room_inspections.dormitory_id` | `edu_dormitories` | `boarding` | tidak |
| `pst_tahfidz_exams.student_id` | `mod_students` | `students` | ya |
| `pst_tahfidz_exams.examiner_employee_id` | `mod_employees` | `employees` | ya |
| `pst_tahfidz_exams.person_id` | `core_persons` | `core` | tidak |
| `pst_visits.student_id` | `mod_students` | `students` | ya |
| `pst_visits.person_id` | `core_persons` | `core` | tidak |

### A.7 Kode galat

| Kode | Aturan | Pesan | Endpoint |
|---|---|---|---|
| `BOARDING_CAPACITY_INVALID` | FR-EDU-13 | capacity harus 1-500. | POST /boarding/dormitories |
| `BOARDING_DORM_DUPLICATE` | FR-EDU-13 | Nama asrama sudah ada pada ruang kerja ini. | POST /boarding/dormitories |
| `BOARDING_DORM_FULL` | FR-EDU-13 | Kapasitas asrama sudah penuh. | POST /boarding/placements |
| `BOARDING_DORM_GENDER` | FR-EDU-13 | Asrama ini untuk {}. Pilih asrama yang sesuai dengan jenis kelamin santri. | POST /boarding/placements |
| `BOARDING_DORM_NOT_FOUND` | — | Asrama tidak ditemukan pada ruang kerja ini. | POST /boarding/placements |
| `BOARDING_NAME_INVALID` | FR-EDU-13 | Nama asrama wajib diisi, maksimal 80 karakter. | POST /boarding/dormitories |
| `BOARDING_PLACEMENT_NOT_ACTIVE` | FR-EDU-13 | Penempatan tidak ditemukan atau sudah berakhir. | POST /boarding/placements/{id}/checkout |
| `BOARDING_STUDENT_NOT_FOUND` | — | Santri tidak ditemukan pada ruang kerja ini. | POST /boarding/placements |
| `BOARDING_STUDENT_PLACED` | FR-EDU-13 | Santri masih menempati kamar aktif; akhiri penempatan lama lebih dulu. | POST /boarding/placements |

### A.8 Konfigurasi UI web generik

Judul: **Asrama & Kamar** — layar `/boarding/<key>` dirender `DynamicModuleView`.

| Key | Layar | Tabel | Tampil di menu |
|---|---|---|---|
| `hunian` | Hunian asrama | `edu_dormitories` | ya |
| `asrama` | Data asrama | `edu_dormitories` | ya |
| `penempatan` | Penempatan kamar | `edu_dorm_placements` | ya |
| `kebersihan` | Kebersihan kamar | `pst_room_inspections` | ya |
| `tahfidz` | Rekap hafalan | `edu_tahfidz_logs` | ya |
| `halaqah` | Halaqah | `pst_halaqahs` | ya |
| `anggota-halaqah` | Anggota halaqah | `pst_halaqah_members` | tidak (tab anak/tautan) |
| `setoran` | Setoran tahfidz | `edu_tahfidz_logs` | ya |
| `ujian-tahfidz` | Ujian tahfidz & syahadah | `pst_tahfidz_exams` | ya |
| `ibadah` | Absensi ibadah | `pst_prayer_attendance` | ya |
| `catatan-ibadah` | Catatan ibadah | `pst_prayer_attendance` | tidak (tab anak/tautan) |
| `izin` | Izin keluar & pulang | `edu_leave_permits` | ya |
| `sambang` | Sambang wali | `pst_visits` | ya |
| `kesehatan` | Poskestren | `edu_health_visits` | ya |

<!-- AUTO:END -->
