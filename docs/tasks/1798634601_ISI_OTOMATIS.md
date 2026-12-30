# Isi Otomatis yang Masih Manual

## Informasi Task
- ID: 1798634601
- Tugas: permintaan pemilik (2026-12-30): perbaiki input yang seharusnya terisi otomatis tetapi masih diketik manual
- Keputusan terkait: K-52 (bahasa), K-67 (satu instalasi = satu ruang kerja); tidak ada keputusan baru
- Status: DONE
- Dibuat: 2026-12-30T12:43:21+07:00
- Agent/Pengembang: Claude (AI agent)

## Temuan Awal
- Teks form siswa (`students.ts`) dan pegawai (`employees.ts`) menjanjikan nomor terbit otomatis, tetapi backend tidak menerbitkannya: `insert_student` menyimpan `nis` apa adanya, dan `issue_employee` tidak menyimpan `member_number` sama sekali (kolom tidak ada di `INSERT`, dan `CreateRequest` tidak memuatnya sehingga isian form dibuang diam-diam).
- Jalur penomoran `STUDENT` dan `EMPLOYEE` sudah ada di `edutren-shared/src/numbering.rs`, tetapi default reset `MONTHLY` akan mengulang nomor tiap bulan. Pengaturan Nomor induk sudah menampilkan kedua subject.
- Form menyatakan "terbit otomatis saat SK disetujui", padahal tidak ada kode penerbitan saat SK disetujui. Teks diubah agar sesuai perilaku.
- Mekanisme nilai awal `initial` hanya mengenal `CURRENT_DATE`. `enrolled_on`, `started_on`, `appointed_on`, `entry_year`, dan `due_on` tagihan belum memakainya.

## Keputusan
- NIS dan nomor induk pegawai terbit otomatis **hanya bila kolom kosong**; nilai yang diisi dipakai apa adanya (data lama tetap bisa dimasukkan).
- Nomor yang terbit melewati nomor yang sudah dipakai (`next_unused_number`), karena nomor manual bisa sudah ada.
- Default reset `STUDENT`/`EMPLOYEE` adalah `NEVER` bila format belum diatur; dokumen tetap `MONTHLY`.
- Impor massal siswa (`import_row`) ikut menerbitkan NIS untuk baris yang kosong, karena memakai `insert_student` yang sama.

## Fitur/Target
- [x] Backend: `next_unused_number` dan `default_reset` di `edutren-shared/src/numbering.rs`
- [x] Backend: NIS terbit di `insert_student` (`mod-students`), termasuk impor massal
- [x] Backend: `member_number` ditambahkan ke `CreateRequest` dan terbit di `issue_employee` (`mod-employees`); konstruktor di `mod-recruitment` ikut diperbarui
- [x] Frontend: `initial` mendukung `CURRENT_DATE + N` (`form.ts`); dipakai untuk jatuh tempo tagihan (+30 hari)
- [x] Frontend: `enrolled_on` dan `entry_year` (siswa); `started_on` dan `appointed_on` (pegawai, form `employees/new`)
- [x] Teks "terbit otomatis saat SK disetujui" diganti (`hr/employees.ts`)
- [ ] Migrasi: tidak ada (tidak diperlukan)

## Gerbang dan Hasil
Lingkungan: PostgreSQL 16 lokal sementara (bukan 17 seperti produksi; Docker/Podman tidak tersedia di sesi ini, sehingga `infra/dev/db-test.sh` tidak bisa dijalankan). Basis data `edutren_test`, peran superuser.

| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | OK |
| `cargo clippy -p edutren-shared -p mod-students -p mod-employees -p mod-recruitment -p edutren-tenant-tests --all-targets -- -D warnings` | OK |
| `cargo test -p edutren-tenant-tests --test auto_person_numbers` | 4/4 (NIS kosong terbit dan berurutan unik; NIS diisi tidak ditimpa; NIP kosong terbit; NIP diisi tidak ditimpa) |
| `cargo test -p edutren-tenant-tests --test bulk_import --test create_keeps_fields --test numbering --test edit_after_save --test crud_approval --test wp23_integrity` | OK (4, 6, 9, 5, 6, 3 uji) |
| `cargo test -p edutren-shared -p mod-students -p mod-employees -p mod-recruitment --lib` | OK (termasuk `person_numbers_never_restart_by_default`) |
| `bun run check-types` (frontend) | 0 error |
| `bun run test` (frontend) | 486 lulus, 0 gagal (termasuk `formDefaults.test.ts`, 3 uji) |
| `python3 tools/analysis/inventory.py` lalu `tools/check/check_endpoint_guards.py` | OK (360/360 ber-guard) |
| `scope_lint.py`, `db_lint.py`, `pii_log_lint.py`, `lang_gate.py` | OK |

Belum diuji: suite tenant penuh dengan peran produksi (`--prod-roles`), dan uji di UI browser.

## Catatan
- Nomor yang terbit dari sekuens tetap dinaikkan walau `ON CONFLICT` membuat NIK ganda ditolak; ada lompatan nomor pada kasus itu.
- AGENTS.md §5 melarang commit tanpa permintaan; instruksi sesi meminta push ke `claude/awesome-ride-zb4vjo`. Menunggu konfirmasi pemilik.
