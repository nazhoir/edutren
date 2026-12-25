# Deploy di Dokploy dan Coolify

## Informasi Task
- ID: 1798101499
- Tugas: permintaan pemilik (2026-12-24): deploy lewat compose untuk Dokploy/Coolify gagal tanpa diketahui sebabnya; dokumentasi perlu diperjelas; rahasia sebaiknya dibuat otomatis. Lanjutan (2026-12-25): compose hanya boleh meminta yang benar-benar dibutuhkan, sisanya ikut sendiri seperti pemasangan biner
- Keputusan terkait: K-67, K-95, K-96
- Status: DONE
- Dibuat: 2026-12-24T15:38:19+07:00
- Agent/Pengembang: Claude (AI agent)

## Deskripsi Permasalahan
Log galat dari server pemilik tidak tersedia. Penyebab dicari dengan menjalankan compose seperti cara kedua panel memprosesnya.

1. **Compose meminta 28 isian**, padahal installer biner hanya meminta alamat situs. Alamat dashboard dan layanan lisensi sudah ada di `/etc/edutren/edutren.toml` di dalam image, tetapi panel tetap menampilkannya sebagai isian kosong.
2. **Coolify mengisi variabel wajib dengan teks pesan galat.** `${NAMA:?NAMA wajib diisi}` disimpan Coolify sebagai nilai (`bootstrap/helpers/parsers.php`, v4.7.13). Hasil uji: `web` mati dengan `ERR_INVALID_URL`, dan `JWT_ACCESS_SECRET` berisi teks yang bisa dibaca di repositori publik.
3. **Semua pengguna tercatat dengan satu IP di Docker** sejak alamat tetap container dilepas (`d79ea39`). Kunci login per IP (20 kali salah) bisa mengunci semua orang. `TRUSTED_PROXIES` hanya menerima alamat persis, sehingga tidak bisa diisi benar oleh siapa pun.
4. **Image hanya untuk amd64**, sedangkan panduan menyebut aarch64 didukung.
5. **Image API 5,27 GB** (unduhan 1,6 GB). Sebanyak 4,7 GB adalah biner modul sidecar yang tidak dipakai compose.
6. Panduan tidak menjelaskan urutan layanan, status `db-init` yang memang berhenti, atau arti baris galat di log deploy.

## Fitur/Target
- [x] Compose hanya mengenal `PUBLIC_APP_URL` (wajib) dan `EDUTREN_VERSION` (opsional); di Coolify tidak ada yang perlu diketik karena alamat mengikuti domain
- [x] `db-init` membuat semua rahasia saat pertama menyala dan menyimpannya di volume `app_config`; urutannya: environment, simpanan, lalu acak
- [x] Environment lama tetap dipakai dan disalin ke volume; teks petunjuk dari berkas lama diganti otomatis, termasuk sandi superuser
- [x] `db-init` menolak membuat rahasia baru bila database sudah berisi data tetapi rahasianya hilang
- [x] `db-init` memakai soket, sehingga `POSTGRES_PASSWORD` tidak bisa lagi salah
- [x] Variabel server lain terbaca lewat `env_file` tanpa ditulis di compose
- [x] `TRUSTED_PROXIES` menerima rentang CIDR; compose mengisinya dengan rentang jaringan privat
- [x] API produksi menolak nilai yang masih berisi teks petunjuk dan `PUBLIC_APP_URL` tanpa skema
- [x] Image API tidak lagi memuat biner modul terpisah (disetujui pemilik)
- [x] `infra/coolify/docker-compose.yml` dibangkitkan dan dijaga `tools/analysis/gen_coolify_compose.py --check` di CI, yang juga menolak isian baru
- [x] `dokploy-coolify.md`, `docker-compose.md`, `deployment-guide.md`, dan `.env.selfhosted.example` diselaraskan

## Solusi & Rencana
- Tanpa migrasi. Pemasangan lama cukup memakai compose baru dengan environment yang sama.
- Kunci SSO Ed25519 disusun dari awalan PKCS#8 tetap ditambah 32 byte acak, sehingga tidak perlu `openssl`.
- Container `api` membaca `/app/.env` sebelum server menyala, jadi isian kosong di panel tidak menutupi rahasia yang sudah dibuat.
- `EDUTREN_VERSION` bawaan berubah dari `main` ke `latest`, sama seperti installer biner.
- Butuh Docker Compose 2.24 (`env_file` dengan `required: false`).

## Progress
### Sudah Dikerjakan
- Lihat Fitur/Target.
### Belum Dikerjakan
- Belum dicoba di panel Dokploy dan Coolify sungguhan; pengolahan compose keduanya ditiru dari kode sumbernya.
- Perbaikan IP pengguna baru berlaku setelah rilis sesudah `0.1.3`.
- Ukuran image API yang baru dicek setelah dibangun CI. API sudah terbukti berjalan dengan `/opt/edutren/modules` kosong.
- Image untuk ARM.

## Gate
| Perintah | Hasil |
|---|---|
| `cargo test -p edutren-core --lib` | 261 lulus, 0 gagal, 1 dilewati |
| `cargo clippy -p edutren-core --all-targets -- -D warnings`, `cargo fmt --all --check` | OK |
| `python tools/analysis/gen_coolify_compose.py --check`, `check_plan.py` | OK |
| Pemasangan baru dengan image `0.1.3`: server biasa, ala Dokploy, ala Coolify | empat layanan benar; `/login`, `/api/v1/setup`, `/api/v1/public/sso/jwks` 200 lewat `web` |
| Container dihapus dan dibuat ulang; isian kosong ditambahkan ke environment | rahasia tetap sama |
| Compose `0.1.3` dengan `.env` lengkap diganti compose baru, lalu `.env` dikurangi menjadi satu baris | rahasia tetap sama, situs berjalan |
| Coolify lama dengan teks petunjuk, lalu compose baru ditempel | sebelum: `web` mati; sesudah: berjalan tanpa mengubah environment, sandi superuser lama ditolak |
| Volume `app_config` dihapus | `db-init` berhenti dengan penjelasan; berjalan lagi setelah rahasia diisi |
| `/app/.env` dipindah ke pemasangan lain | rahasia sama |
| Masuk dari dua IP berbeda lewat `web` di Docker | rilis `0.1.3`: keduanya dihitung sebagai IP container `web`; server hasil perbaikan: dihitung terpisah |

## Riwayat Pengerjaan
- 2026-12-24T15:38:19+07:00: penyebab diulang; compose, server, dan panduan diperbaiki.
- 2026-12-25T17:17:15+07:00: compose diringkas menjadi satu isian, rahasia dibuat sendiri, dan IP pengguna di Docker diperbaiki.
