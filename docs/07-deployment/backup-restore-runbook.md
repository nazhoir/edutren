# Runbook — pencadangan, pemulihan, dan rotasi rahasia (F6.04)

Berlaku untuk pemasangan Linux (systemd) dengan PostgreSQL 17 native. Semua
perintah dijalankan di server; jalur contoh memakai `/var/backups/edutren`.

## 1. Pencadangan harian

```bash
# 1. Dump logis seluruh database (format custom, bisa dipulihkan selektif).
sudo -u postgres pg_dump -Fc -d <nama-basis-data> -f /var/backups/edutren/$(date +%F).dump

# 2. Enkripsi sebelum keluar dari server (jangan simpan dump polos di bucket).
age -r <kunci-publik-operasi> /var/backups/edutren/$(date +%F).dump \
    > /var/backups/edutren/$(date +%F).dump.age && rm /var/backups/edutren/$(date +%F).dump

# 3. Salin ke lokasi terpisah (bucket/S3 lain region) dan hapus lokal > 7 hari.
```

- **Berkas privat** (F1.06): KTP, KK, ijazah, SK, nota, dan lampiran pelamar disimpan di `EDUTREN_PRIVATE_STORAGE_DIR` (bawaan `/var/lib/edutren/private`), bukan di basis data. Dump DB hanya memuat metadata (`core_private_files`), jadi direktori ini wajib ikut dicadangkan pada jadwal yang sama dan dienkripsi:
  `tar -C /var/lib/edutren -cf - private | age -r <kunci-publik-operasi> > /var/backups/edutren/$(date +%F)-private.tar.age`.
  Saat pemulihan, kembalikan direktori dengan pemilik pengguna layanan dan mode `0700`. Lihat `kebijakan-data-pribadi.md`. `LOCAL_STORAGE_DIR` di `backend/.env.example` tidak dibaca kode.
- Kunci enkripsi **tidak** disimpan di server yang sama dengan dump.
- Simpan juga `SELECT version()` dan daftar migrasi (`SELECT version FROM _sqlx_migrations ORDER BY version`) bersama dump agar versi skema terbaca tanpa memulihkan.

Opsional WAL untuk PITR (butuh ruang disk + pengujian sendiri):

```ini
# postgresql.conf
archive_mode = on
archive_command = 'test ! -f /var/lib/postgresql/wal-arsip/%f && cp %p /var/lib/postgresql/wal-arsip/%f'
```

### Skrip bantu

`infra/scripts/backup-restore.sh` membuat dump dengan checksum, menguji pemulihannya, dan menghapus dump lama:

```bash
export DATABASE_URL=postgres://...   # peran yang boleh membuat database, untuk verify
infra/scripts/backup-restore.sh backup /var/backups/edutren
infra/scripts/backup-restore.sh verify /var/backups/edutren/<berkas>.dump   # dipulihkan ke database sementara, lalu dihapus
infra/scripts/backup-restore.sh prune /var/backups/edutren 14               # hapus dump yang lebih tua dari 14 hari
```

Skrip ini tidak mengenkripsi dump. Enkripsi seperti langkah 2 di atas sebelum menyalinnya ke luar server.

## 2. Uji pemulihan (bulanan, wajib)

Dipulihkan ke **database uji terpisah**, bukan menimpa produksi. Langkah ini
diuji pada 2026-12-16 di cluster dev (PostgreSQL 17, container `edutren-db`).

```bash
# 1. Dump sumber.
pg_dump -U edutren -d <nama-basis-data> -Fc -f /tmp/edutren.dump

# 2. Siapkan database kosong.
psql -U edutren -d postgres -c "DROP DATABASE IF EXISTS edutren_restore_test"
psql -U edutren -d postgres -c "CREATE DATABASE edutren_restore_test"

# 3. Pulihkan. `--no-owner --role=edutren` menjaga kepemilikan objek konsisten
#    walau nama role di cluster uji berbeda.
pg_restore -U edutren -d edutren_restore_test --no-owner --role=edutren /tmp/edutren.dump

# 4. Bandingkan dengan sumber.
psql -U edutren -d edutren_restore_test -c "SELECT count(*) FROM _sqlx_migrations"
psql -U edutren -d edutren_restore_test -c "SELECT count(*) FROM information_schema.tables WHERE table_schema NOT IN ('pg_catalog','information_schema')"
psql -U edutren -d edutren_restore_test -c "SELECT count(*) FROM pg_policies WHERE schemaname NOT IN ('pg_catalog','information_schema')"

# 5. Pastikan RLS tetap berlaku untuk peran aplikasi (bukan superuser).
#    Sejak migrasi 000080 tabel modul berada di m_<modul>; psql tidak memakai
#    search_path pool aplikasi, jadi kualifikasi skemanya eksplisit.
psql -U edutren_app -d edutren_restore_test -c "SELECT count(*) FROM m_employees.mod_employees"   # 0 tanpa konteks tenant

# 6. Bersihkan.
psql -U edutren -d postgres -c "DROP DATABASE edutren_restore_test"
rm -f /tmp/edutren.dump
```

Hasil uji 2026-12-16 (dump basis data dev, 1,0 MB):

| Pemeriksaan | Sumber | Hasil pulih |
|---|---|---|
| `_sqlx_migrations` | 82 | 82 |
| Tabel `public` | 247 | 247 |
| Tabel ber-RLS | 214 | 214 |
| Policy | 214 | 214 |
| `core_users` / `core_audit_logs_202612` / `mod_employees` / `core_integration_outbox` | 191 / 334 / 947 / 56 | 191 / 334 / 947 / 56 |
| `SELECT count(*) FROM mod_employees` sebagai `edutren_app` (tanpa konteks) | — | 0 |
> Snapshot migrasi `20261210000079`/`20261210000080` pada 2026-12-16 memiliki 210 tabel modul di 36 skema `m_<modul>`. Per 2026-12-21 terdapat 51 skema `m_<modul>` (+ `public` = 52 entri di `MODULE_SCHEMAS`) dan 240 tabel modul (`module_facts.json`); `public` tetap hanya menyimpan tabel inti `core_*` + `_sqlx_migrations`. Hitung tabel/policy lintas skema seperti langkah 4; `pg_dump -d` tetap mencakup semua skema, dan `pg_dump -n m_<modul>` dapat dipakai untuk mencadangkan satu modul.

Kriteria F6.04 ("restore dari cadangan terbaru berhasil pada lingkungan uji dan
terdokumentasi") terpenuhi oleh langkah 1–6 di atas. Setelah memulihkan ke
produksi, jalankan `APP_MODE=migrate cargo run --bin edutren-server` hanya bila
dump berasal dari versi skema yang lebih lama.

### 2a. Cadangan dan pemulihan satu modul (F6.04)

Setiap modul memiliki skema sendiri `m_<modul>` (migrasi `20261210000079`/
`20261210000080`), sehingga satu modul dapat dicadangkan dan dipulihkan tanpa
menyentuh modul lain. Diuji 2026-12-16 pada cluster dev dengan modul `appraisals`
(`pg_dump -Fc`, 2 tabel, 2 policy RLS).

```bash
# Cadangkan satu modul (skema + tabel + data + policy + ACL tabel).
pg_dump -U edutren -d <nama-basis-data> -Fc -n m_<modul> -f /tmp/m_<modul>.dump

# Pulihkan ke database yang sudah memiliki inti + migrasi skema (mis. hasil
# langkah 1–6 atau instalasi baru yang menjalankan migrasi). Di database itu
# skema m_<modul> dan hak USAGE sudah ada dari migrasi 000080; buang tabel modul
# lalu pulihkan.
psql -U edutren -d edutren_restore_test -c \
  "DROP TABLE IF EXISTS m_<modul>.tabel1, m_<modul>.tabel2 CASCADE"
pg_restore -U edutren -d edutren_restore_test -n m_<modul> --exit-on-error /tmp/m_<modul>.dump
```

Catatan: `pg_dump -n` tidak menyertakan `CREATE SCHEMA`; bila skema belum ada di
database tujuan, buat dulu `CREATE SCHEMA m_<modul>` dan beri
`GRANT USAGE ON SCHEMA m_<modul> TO edutren_app, edutren_mod_<modul>` (setara
migrasi 000080). Verifikasi setelah pulih: jumlah tabel/data sama dengan sumber,
`relrowsecurity` dan `relforcerowsecurity` benar, policy `pg_policies` lengkap,
serta hak `edutren_app`/`edutren_mod_<modul>` pada tabel benar.

Role sidecar per modul (F3.05) dibuat idempoten oleh
`infra/postgres/module-roles.sql` (jalankan sebagai superuser setelah migrasi):

```bash
psql -U edutren -d <nama-basis-data> -v ON_ERROR_STOP=1 -f infra/postgres/module-roles.sql
```

Skrip membuat `edutren_mod_<modul>` (LOGIN, NOINHERIT, NOBYPASSRLS, tanpa kata
sandi) dengan `USAGE` pada skema `m_<modul>` saja serta DML pada tabel/urutan
skema itu (+ default privileges). Hak role lain/core tidak diberikan: uji
`SET ROLE edutren_mod_cbt` berhasil membaca `m_cbt.cbt_exams` (0 baris karena
RLS tanpa konteks tenant) dan ditolak `permission denied for schema m_invoicing`
serta `m_cbt` tidak punya hak pada `public.core_users`. Autentikasi `peer`
(`pg_hba.conf`/`pg_ident.conf`, soket Unix) tetap menunggu host Linux (F3.05);
di dev uji memakai `SET ROLE`.

## 3. Ganti peran DB tanpa downtime panjang (F1.04)

Skema memakai `edutren_app` (non-owner, RLS `FORCE`) dan peran migrasi terpisah.
Bila instalasi lama masih memakai satu peran owner untuk aplikasi:

```sql
-- 1. Siapkan peran (sekali), kata sandi dari manajer rahasia.
CREATE ROLE edutren_app LOGIN PASSWORD '<rahasia>' NOSUPERUSER NOBYPASSRLS;
CREATE ROLE edutren_migrator LOGIN PASSWORD '<rahasia>' NOSUPERUSER;
GRANT edutren_app TO edutren;              -- agar migrator bisa SET ROLE bila perlu
GRANT USAGE ON SCHEMA public TO edutren_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO edutren_app;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO edutren_app;
ALTER DEFAULT PRIVILEGES FOR ROLE edutren IN SCHEMA public
    GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
```

Langkah potong (detik, bukan jam):

1. Ubah `DATABASE_URL` di `/etc/edutren/edutren.env` menjadi peran `edutren_app`; `MIGRATION_DATABASE_URL` memakai `edutren_migrator`.
2. `systemctl restart edutren`; periksa `GET /health/ready` dan satu halaman modul.
3. Bila gagal: kembalikan `DATABASE_URL` ke peran lama, restart, catat galatnya. Peran lama **tidak** dicabut sampai uji otorisasi (`tests/authz`, `tests/tenant`) lulus di staging.
4. Setelah stabil: `REVOKE` hak tulis peran lama, putar kata sandinya, dan perbarui manajer rahasia.

## 4. Rotasi rahasia

| Rahasia | Dampak | Prosedur |
|---|---|---|
| `JWT_ACCESS_SECRET` / `JWT_REFRESH_SECRET` | semua sesi keluar (pengguna login ulang); kunci akun layanan Google Workspace tidak terbaca lagi dan harus diunggah ulang di layar Koneksi | ganti di berkas env → `systemctl restart edutren`; lakukan di luar jam sibuk, umumkan sebelumnya |
| Kata sandi `edutren_app` | koneksi gagal sampai env diperbarui | `ALTER ROLE ... PASSWORD`, ubah env, restart; urutan ini menghindari jendela gagal |
| `SMTP_PASSWORD`, `EXPO_ACCESS_TOKEN` | kanal notifikasi berhenti sesaat | ubah env → restart; outbox menahan pesan, jadi tidak ada yang hilang |
| Kunci publisher artefak (`EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY`) | modul dari kunci lama ditolak | sebarkan kunci baru bersama rilis, tandatangani ulang `index.json`, baru cabut kunci lama |
| Kunci enkripsi dump (`age`) | dump lama tak terbaca | simpan kunci lama minimal selama retensi dump terpanjang |

Setelah setiap rotasi: catat tanggal, siapa, dan berkas env yang berubah (tanpa
menulis nilainya), lalu uji satu login admin, satu kiriman notifikasi, dan satu
pemasangan/penghapusan modul.

## 5. Daftar periksa insiden

1. `systemctl status edutren edutren-agent` dan `journalctl -u edutren -n 200`.
2. `GET /health/ready` (DB + migrasi) dan `psql -c "SELECT count(*) FROM _sqlx_migrations"`.
3. Bila data rusak: hentikan penulisan (`systemctl stop edutren`), simpan dump keadaan sekarang untuk forensik, pulihkan dump terakhir yang lulus uji, lalu hitung selisih dari WAL/outbox.
4. Catat waktu, gejala, tindakan, dan hasil di `docs/implementation-plan/PROGRESS.md` (Log Sesi).
