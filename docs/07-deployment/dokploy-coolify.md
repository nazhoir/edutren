# Deploy Edutren di Dokploy atau Coolify

Yang perlu Anda isi hanya **alamat situs**. Sandi database, kunci, alamat dashboard Edutren, dan pengaturan lisensi dibuat atau diisi sendiri saat pertama menyala, sama seperti pemasangan biner.

| Panel | Berkas compose | Yang diisi |
|---|---|---|
| Coolify | [`infra/compose/docker-compose.coolify.yml`](../../infra/compose/docker-compose.coolify.yml) | Domain |
| Dokploy, Portainer, panel lain | [`infra/compose/docker-compose.selfhosted.yml`](../../infra/compose/docker-compose.selfhosted.yml) | Domain dan `PUBLIC_APP_URL` |

Untuk VPS biasa tanpa panel, pakai [docker-compose.md](./docker-compose.md).

**Sedang gagal deploy?** Langsung ke [Mencari penyebab galat](#5-mencari-penyebab-galat).

## 1. Siapkan dulu

| Kebutuhan | Keterangan |
|---|---|
| Server **x86_64 (amd64)** | Image Docker Edutren belum tersedia untuk ARM (Ampere, Graviton, Raspberry Pi). Periksa dengan `uname -m`; hasilnya harus `x86_64`. Server ARM memakai [jalur biner](./deployment-guide.md). |
| Ruang disk kosong **minimal 5 GB** (15 GB untuk rilis `0.1.3`) | Semua image memakan sekitar 1,5 GB, sedangkan rilis sampai `0.1.3` sekitar 6 GB. Saat pembaruan, versi lama dan baru tersimpan bersamaan. Periksa dengan `df -h /`. |
| Domain | Record DNS `A` sudah mengarah ke IP server, misalnya `erp.sekolah.sch.id`. |
| Port 80 dan 443 terbuka | Dipakai Traefik bawaan panel untuk HTTPS. |
| Token lisensi gratis | Dari `dash.edutren.com`. Dimasukkan nanti di peramban, **bukan** di environment. |

## 2. Pasang di Coolify

Nama tombol di bawah mengikuti Coolify 4.7.

1. Buka proyek, tambah resource baru, lalu pilih **Docker Compose Empty**.
2. Tempel seluruh isi [`infra/compose/docker-compose.coolify.yml`](../../infra/compose/docker-compose.coolify.yml), lalu simpan.
3. Buka **Domains**. Layanan `web` sudah mendapat alamat sementara. Ganti dengan domain Anda:

   | Isian | Nilai |
   |---|---|
   | Protocol | `https` |
   | Domain | `erp.sekolah.sch.id` |
   | Port | `3000` |
   | Service | `web` (bukan `api`) |

4. Klik **Deploy**.

**Environment Variables** tidak perlu disentuh. Bila domain diganti kelak, cukup ubah di **Domains** lalu deploy ulang.

## 3. Pasang di Dokploy

Nama tombol di bawah mengikuti Dokploy 0.31.

1. Buka proyek, pilih **Create Service**, lalu **Compose**. Biarkan **Compose Type** pada **Docker Compose**, bukan **Stack**.
2. Tempel seluruh isi [`infra/compose/docker-compose.selfhosted.yml`](../../infra/compose/docker-compose.selfhosted.yml) sebagai sumber **Raw**, lalu simpan. Bila memakai sumber Git: repositori `https://github.com/nazhoir/edutren.git`, cabang `main`, Compose Path `./infra/compose/docker-compose.selfhosted.yml` (dulu `./infra/docker-compose.selfhosted.yml`; aplikasi lama mengganti path ini sekali, volume tetap karena Dokploy memakai nama proyeknya sendiri).
3. Buka tab **Environment**, isi satu baris ini dengan domain Anda, lalu simpan:

   ```dotenv
   PUBLIC_APP_URL=https://erp.sekolah.sch.id
   ```

4. Buka tab **Domains**, lalu tambahkan domain yang sama:

   | Isian | Nilai |
   |---|---|
   | Service Name | `web` (bukan `api`) |
   | Host | `erp.sekolah.sch.id` (tanpa `https://`) |
   | Container Port | `3000` |
   | HTTPS | aktif |
   | Certificate Provider | Let's Encrypt |

5. Klik **Deploy**. Bila domain diganti kelak, ulangi langkah 3 sampai 5.

> Bila server yang sama menjalankan aplikasi lain yang juga punya layanan bernama `api`, log deploy Dokploy menampilkan peringatan `another app on dokploy-network also has a service called "api"`. Akibatnya Edutren bisa memanggil API aplikasi lain. Ganti nama layanan `api` di aplikasi lain itu, atau lepaskan layanan tersebut dari `dokploy-network`.

**Portainer dan panel lain:** langkahnya sama. Tempel berkas yang sama, isi `PUBLIC_APP_URL`, lalu arahkan reverse proxy ke layanan `web` port `3000`.

## 4. Periksa hasilnya

Deploy pertama perlu beberapa menit karena mengunduh semua image. Hasil yang benar:

| Layanan | Status yang benar | Tugas |
|---|---|---|
| `db` | healthy | Database |
| `db-init` | **Exited (0)** | Membuat rahasia dan menyiapkan database, lalu berhenti. Status berhenti ini normal. |
| `api` | healthy | Server Edutren |
| `web` | healthy | Halaman yang dibuka pengguna |

Buka `https://erp.sekolah.sch.id`. Halaman penyiapan admin pertama akan muncul. Lanjutkan ke [docker-compose.md §7](./docker-compose.md#7-penyiapan-pertama-di-peramban).

Rahasia yang dibuat otomatis tersimpan di volume `app_config`. Salin sekali ke pengelola kata sandi Anda: buka **Terminal** container `api` di panel, lalu jalankan `cat /app/.env`. Tanpa salinan ini, sebagian isi cadangan database (misalnya kredensial Google Workspace) tidak terbaca di server lain.

## 5. Mencari penyebab galat

Layanan menyala berurutan: `db` → `db-init` → `api` → `web`. Yang perlu diperiksa adalah **layanan pertama** yang tidak sesuai tabel di atas; layanan sesudahnya hanya ikut tertahan.

**Langkah 1.** Baca baris terakhir log deploy:

| Baris di log deploy | Artinya | Yang dilakukan |
|---|---|---|
| `required variable PUBLIC_APP_URL is missing a value` | Alamat situs belum diisi | Isi `PUBLIC_APP_URL` ([§3](#3-pasang-di-dokploy)). Di Coolify, pakai berkas khusus Coolify ([§2](#2-pasang-di-coolify)). |
| `required variable NAMA is missing a value` dengan nama lain | Berkas compose versi lama | Tempel ulang berkas compose terbaru |
| `no matching manifest for linux/arm64` | Server ARM | Pakai server x86_64 atau [jalur biner](./deployment-guide.md) |
| `no space left on device` | Disk penuh | Hapus image yang tidak dipakai container mana pun dengan `docker image prune -a`, lalu periksa `df -h /` |
| `manifest unknown` atau `not found` pada image | Nilai `EDUTREN_VERSION` salah | Hapus variabel itu, atau isi versi yang ada di halaman rilis GitHub tanpa huruf `v` (misalnya `0.1.3`) |
| `service "db-init" didn't complete successfully: exit 1` | Penyiapan database gagal | Buka log **`db-init`** |
| `dependency failed to start: container … api … is unhealthy` | API tidak menyala | Buka log **`api`** |
| Berhenti lama di `… api … Waiting` | API menyala lalu mati berulang | Tidak perlu ditunggu; buka log **`api`** |
| Galat yang menyebut `depends_on` | Tipe layanan Dokploy adalah Stack | Buat ulang layanan dengan Compose Type **Docker Compose** |
| Galat yang menyebut `env_file` | Docker Compose di server lebih lama dari 2.24 | Perbarui Docker di server |

**Langkah 2.** Buka log layanan yang disebut (Dokploy: tab **Logs**, pilih container; Coolify: menu **Logs**), lalu cocokkan:

| Layanan | Isi log | Penyebab dan perbaikan |
|---|---|---|
| `db-init` | `database sudah berisi data, tetapi rahasianya tidak ditemukan` | Volume `app_config` hilang, atau environment lama tidak ikut terbaca. Isi lagi ketiga rahasia yang disebut di log, lalu deploy ulang. Bila **belum ada data**, hapus layanan beserta volumenya, lalu deploy ulang. |
| `api` | `Konfigurasi produksi tidak valid:` | Baris di bawahnya menyebut variabel yang salah dan cara mengisinya. |
| `web` | `Invalid ORIGIN` atau `Invalid URL` | `PUBLIC_APP_URL` bukan alamat lengkap. Isi seperti `https://erp.sekolah.sch.id`. |

**Langkah 3.** Semua layanan sehat, tetapi situs bermasalah:

| Gejala di peramban | Penyebab dan perbaikan |
|---|---|
| `404` dengan halaman kosong | Domain diarahkan ke `api`. Pindahkan ke `web` port `3000`, lalu deploy ulang. |
| `404 page not found` dari Traefik | Domain belum tersimpan atau belum di-deploy ulang. |
| `502 Bad Gateway` | Port domain bukan `3000`, atau `web` belum healthy. |
| Peringatan sertifikat tidak aman | DNS belum mengarah ke server atau port 80 tertutup, sehingga Let's Encrypt gagal. |
| Masuk atau simpan ditolak `CSRF_ORIGIN_MISMATCH` | Alamat di peramban berbeda dari `PUBLIC_APP_URL` (Dokploy) atau domain `web` (Coolify), misalnya beda `www` atau masih `http://`. |

**Masih buntu?** Sertakan tiga hal ini saat bertanya: 20 baris terakhir log deploy, status keempat layanan, dan log layanan pertama yang gagal. Jangan mengirim isi `/app/.env` karena memuat rahasia.

## 6. Pengaturan opsional

Tidak ada yang wajib. Tambahkan ke environment panel hanya bila diperlukan, lalu deploy ulang:

| Variabel | Kapan diisi |
|---|---|
| `EDUTREN_VERSION` | Mengunci versi, misalnya `0.1.3`. Tanpa ini, yang dipakai adalah rilis terbaru saat image ditarik. |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_USERNAME`, `SMTP_PASSWORD`, `SMTP_FROM` | Mengirim email lewat server SMTP sendiri |

Variabel server lain di [deployment-guide.md §6](./deployment-guide.md#6-referensi-variabel-lingkungan) juga langsung terbaca bila ditambahkan, tanpa mengubah berkas compose.

## 7. Sudah terpasang dengan berkas compose lama

Tempel berkas compose terbaru, lalu deploy ulang. **Jangan hapus environment lama sebelum deploy itu berhasil**: rahasianya disalin ke volume `app_config` pada deploy pertama. Sesudahnya, baris sandi, kunci, dan isian kosong seperti `EDUTREN_LICENSE_DASHBOARD_URL` boleh dihapus.

**Khusus Coolify sebelum 24 Desember 2026.** Berkas lama membuat Coolify menyimpan teks petunjuk seperti `JWT_ACCESS_SECRET wajib diisi` sebagai isi rahasia. Akibatnya `web` gagal dengan `Invalid URL`, dan rahasianya bisa dibaca siapa saja di repositori publik. Berkas baru mengenali teks itu dan menggantinya otomatis; log `db-init` menyebut apa saja yang diganti. Data tetap ada, tetapi semua pengguna perlu masuk kembali, dan kredensial layanan luar yang tersimpan di aplikasi (misalnya kunci Google Workspace) perlu diisi ulang.

## 8. Memperbarui versi

### Dari halaman Edutren

Setelah disiapkan sekali, superadmin cukup menekan **Perbarui ke x.y.z** di **Server → Versi & pembaruan**. Edutren meminta panel menarik image terbaru dan menjalankan ulang layanan. Panel tidak mencadangkan database, jadi cadangkan dulu; Edutren meminta konfirmasinya.

Tambahkan ke environment panel, lalu deploy ulang. Jangan mengisi `EDUTREN_VERSION`, karena versi yang dikunci tidak bisa berubah lewat deploy ulang.

Coolify (buat token di **Keys & Tokens → API tokens**; UUID layanan ada di alamat halamannya):

```dotenv
EDUTREN_UPDATE_WEBHOOK_URL=https://coolify.contoh.id/api/v1/services/<uuid>/restart?latest=true
EDUTREN_UPDATE_WEBHOOK_TOKEN=<token API>
```

Dokploy (buat token di **Settings → Profile → API/CLI**; `composeId` ada di alamat halaman compose):

```dotenv
EDUTREN_UPDATE_WEBHOOK_URL=https://dokploy.contoh.id/api/compose.deploy
EDUTREN_UPDATE_WEBHOOK_TOKEN=<token API>
EDUTREN_UPDATE_WEBHOOK_BODY={"composeId":"<composeId>"}
EDUTREN_PULL_POLICY=always
```

Token itu bisa mengatur panel. Beri hak sekecil mungkin yang masih bisa men-deploy. Alamat panel harus dapat dijangkau dari container `api`. Token tidak pernah tampil di Edutren.

### Dari panel

1. Cadangkan database lebih dulu ([docker-compose.md §9](./docker-compose.md#9-cadangan-dan-pemulihan)). Nama volume di panel berawalan nama aplikasi (Dokploy) atau UUID (Coolify); lihat dengan `docker volume ls`.
2. Bila versi dikunci, ganti `EDUTREN_VERSION`, lalu deploy ulang.
3. Bila tidak dikunci, pastikan panel menarik image baru: di Coolify pilih **Pull latest and restart**; di Dokploy jalankan `docker pull` untuk kedua image di server sebelum deploy.
4. Berkas compose yang ditempel ke panel tidak ikut berubah. Bandingkan dengan versi terbaru di repositori, lalu tempel ulang bila berbeda. Rahasia yang sudah dibuat tidak ikut terganti.
5. Setelah versi baru berjalan baik, hapus image lama dengan `docker image prune -a`. Perintah ini menghapus semua image yang tidak sedang dipakai container, termasuk milik aplikasi lain yang sedang berhenti.
