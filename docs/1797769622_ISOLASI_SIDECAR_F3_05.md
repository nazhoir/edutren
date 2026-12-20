# F3.05 — Isolasi sidecar: env bersih, kredensial dan peran DB per modul

- **Status**: DONE. Kriteria: proses modul tidak dapat membaca skema modul lain; tidak mewarisi env gateway.
- **Waktu**: 2026-12-20T19:27:02+07:00
- **Pelaksana**: Claude (AI agent)
- **Dependensi**: F1.01 (DONE).

## Kondisi sebelum
- Env proses modul sudah minimum (`env_clear` + daftar env), rahasia JWT tidak diwariskan, dan soket UID sudah
  diperiksa (`SO_PEERCRED`). Ini sudah ada sebelum tugas ini.
- Namun `DATABASE_URL` yang diterima sidecar memakai peran `edutren_app` yang bisa membaca seluruh skema modul dan
  tabel kredensial inti (`core_users`, `core_refresh_tokens`, dll.).

## Yang dibuat
- **Penurunan kredensial**: `backend/crates/edutren-core/src/module_db.rs`. Password per modul =
  HMAC-SHA256(`EDUTREN_MODULE_DB_SECRET`, kode modul) dalam hex; URL modul mengganti peran menjadi
  `edutren_mod_<modul>`, host dan basis data tetap. Rahasia minimal 32 karakter.
- **Konfigurasi**: `AppConfig.module_db_secret` (env `EDUTREN_MODULE_DB_SECRET`).
- **Sidecar**: `sidecar_env` (`module_host.rs`) memakai URL per modul bila rahasia diisi. Bila URL tidak bisa dibuat,
  modul tidak dijalankan (fail-closed) dan galat dicatat.
- **Produksi**: `bins/edutren-server/src/main.rs` menolak start bila `EDUTREN_MODULE_DB_SECRET` kosong atau pendek.
- **Skrip**: `infra/module-db-roles.sh --db <basis data> [--container NAMA]` membuat/memperbarui 36 peran
  `edutren_mod_<modul>` secara idempoten. Hak: DML pada skema `m_<modul>` dan default privileges untuk pemilik skema;
  DML pada tabel `public` kecuali daftar DENY (16 tabel kredensial/sesi) dan `_sqlx_migrations`. Password dibaca
  dari env dan dikirim ke psql lewat stdin, tidak lewat argumen proses.
- **Uji**: `backend/tests/tenant/tests/module_db_isolation.rs` (2 tes): peran `academic` bisa membaca
  `m_academic.pt_tracer_studies`, ditolak (`42501`) saat membaca `m_student_affairs.saf_discipline_points` dan
  `core_users`.
- **Dokumen**: `docs/07-deployment/deployment-guide.md` §6, baris `EDUTREN_MODULE_DB_SECRET`.

## Hasil gerbang
| Perintah | Hasil |
|---|---|
| `infra/dev-rust.sh cargo fmt --all -- --check` | OK |
| `infra/dev-rust.sh cargo clippy --workspace --all-targets -- -D warnings` | OK |
| `infra/dev-rust.sh cargo test -p edutren-core` | 173 passed, 0 failed (termasuk 5 uji `module_db`) |
| `infra/module-db-roles.sh --container edutren-db --db edutren_test` | 36 peran, exit 0 |
| peran produksi, `module_db_isolation` | 2/2 (dijalankan dengan `--nocapture`, tidak dilewati) |
| peran produksi, `edutren-tenant-tests` | 154 passed, 0 failed |
| `infra/dev-test.sh cargo test -p edutren-authz-tests` | 3 passed, 0 failed |
| `db_lint.py`, `scope_lint.py`, `check_endpoint_guards.py` | OK |

Secret uji dibuat acak per perintah (`openssl rand -hex 32`) dan tidak disimpan di berkas mana pun.

## Sisa / batasan
1. **Modul EMBEDDED** (dalam proses gateway) tetap memakai peran aplikasi. Isolasi ini hanya untuk sidecar.
2. **Rotasi password**: ubah `EDUTREN_MODULE_DB_SECRET`, jalankan ulang skrip, lalu restart sidecar. Prosedur ini belum
   diuji di server nyata.
3. **Daftar DENY** bersifat tetap dalam skrip. Tabel inti baru yang berisi kredensial harus ditambahkan manual.
4. **Peran pada basis data produksi** belum dibuat; pembuatan peran di server menunggu langkah operator (lihat
   `infra/module-db-roles.sh`). Skrip dijalankan oleh pemilik basis data (edutren_migrator atau superuser).
5. **Modul CONTAINER/REMOTE** belum diuji dengan peran ini.
6. **Risiko log**: bila salah satu pernyataan gagal, psql dapat mencetak teks pernyataan yang memuat password peran
   (`CREATE/ALTER ROLE ... PASSWORD`). Perbaikan: ambil password lewat variabel psql yang tidak tercetak, atau
   jalankan pernyataan peran lewat fungsi yang menerima password sebagai parameter. Belum dikerjakan.
