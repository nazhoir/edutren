# 11 — Analisis Runtime Modul (Linux Ubuntu/Debian): Biner vs Container vs Orkestrator

**Revisi 2.** Target penerapan adalah **Linux Ubuntu dan Debian**, bukan Windows (keputusan pemilik produk, D-11). Ini mengubah analisis: tidak ada VM Podman, Windows Service, atau isu lisensi Docker Desktop, dan sebaliknya Linux menyediakan **cgroup v2, systemd, Unix socket, peer credentials, dan autentikasi peer PostgreSQL** yang membuat model proses biner jauh lebih kuat daripada yang dinilai pada revisi 1.

Pertanyaan: modul dijalankan sebagai **biner langsung** atau **container**, dan apakah biner utama menjadi **orkestrator**? Konteks: [08-modular-platform-blueprint.md](./08-modular-platform-blueprint.md) §2.2. Keputusan yang melandasi: modul **sidecar** (D-02); pihak ketiga **diizinkan nanti** dengan standar sejak awal (D-01).

Penanda: **[AKTUAL]** terverifikasi di repo, **[SUMBER]** dari riset luar (tautan di §11), **[ESTIMASI]** perlu diukur, **[VERIFIKASI]** perlu dicek pada distro/versi target, **[REKOMENDASI]**.

---

## 1. Ringkasan Rekomendasi

1. **Platform**: hanya Ubuntu dan Debian. Bundel Windows/Podman (`infra/install.ps1`, `docker-compose.selfhosted.yml`) dipertahankan sebagai **alat pengembangan/demo**, bukan target dukungan.
2. **Bawaan untuk modul resmi: biner bertanda tangan yang dijalankan sebagai unit systemd** (template `edutren-module@.service`), bukan proses anak gateway. Di Linux ini memberi: pengguna OS per unit, batas memori/CPU (cgroup), pengerasan sandbox, kredensial per unit, soket Unix dengan pemeriksaan identitas peer, restart otomatis, dan **pemasangan/upgrade modul tanpa me-restart gateway**.
3. **Container (Podman rootless atau Docker Engine) hanya sebagai runner opsional**: modul **pihak ketiga tingkat 2**, modul dengan dependensi native berat (mis. `face-recognition`), dan **SaaS/multi-node**. Dukungan Quadlet bergantung versi Podman: Ubuntu 24.04 (4.9.3) dan Debian 13 (5.x) vs Ubuntu 22.04 (3.4.4) dan Debian 12 (4.3.1) [SUMBER, bagian 6.5].
4. **Biner utama bukan orkestrator umum.** Ia adalah **control plane** (registri, siklus hidup, perutean, kesehatan). Operasi berhak istimewa (membuat pengguna OS, menulis drop-in unit, membuat role DB, memulai/menghentikan unit) dilakukan oleh **`edutren-agent`** kecil dengan API tetap, bukan oleh gateway yang diberi hak root atau soket daemon.
5. **Distribusi modul resmi dan mitra sebagai paket `.deb` bertanda tangan lewat repositori apt Edutren** (rekomendasi D-10 direvisi, bagian 6.4); modul tingkat 2 sebagai image OCI bertanda tangan.
6. **Database lokal memakai autentikasi `peer` per modul** (pengguna OS modul = role DB), sehingga tidak ada kata sandi DB yang perlu disimpan untuk modul.
7. **Unit runtime multi-modul** untuk menekan jumlah proses; **orkestrator penuh (k3s/Nomad) bukan untuk self-hosted**; **WASM ditunda**.

---

## 2. Fakta Repo [AKTUAL]

| Fakta | Nilai | Sumber |
|---|---|---|
| Memori gateway tertanam (semua 33 crate, profil lite, idle) | **27,3 MB working set**, 18,4 MB private (gate 350 MB) | `docs/1796781803_FASE6_RILIS_PRODUKSI.md` |
| Ukuran image | API 169 MB, web 398 MB | `docs/1796794066_FASE6_PEMASANG_OFFLINE_WEB_DAN_MODUL.md` |
| Installer Linux sudah ada untuk Ubuntu/Debian | `edutren-server install`: instal PostgreSQL native via `apt`, pengguna sistem `edutren`, `/etc/edutren/edutren.env` (0640), unit systemd `edutren.service` dan `edutren-web.service`, sudoers untuk `systemctl restart edutren` | `bins/edutren-server/src/installer.rs` |
| Unit `edutren.service` | `User=edutren`, `Restart=on-failure`, **`KillMode=control-group`**, **tanpa direktif pengerasan** apa pun | `installer.rs: write_api_unit` |
| Koneksi DB | `postgres://edutren:<sandi>@127.0.0.1:5432/edutren` (kata sandi lewat TCP loopback) | `installer.rs: write_env_file` |
| Sidecar saat ini | proses anak (`tokio::process::Command`, `kill_on_drop`), TCP `127.0.0.1:8100+indeks`, tanpa restart, **tanpa `env_clear()`** | `module_host.rs:68-73` |
| Konsekuensi `KillMode=control-group` | sidecar mati bersama gateway; **setiap perubahan modul memerlukan `systemctl restart edutren`** | `installer.rs` (pesan: "Setiap perubahan modul butuh restart") |
| Penempatan jarak jauh | `core_module_placements` (service → `base_url`) | migrasi `20261209000240` |
| Image dasar | `debian:bookworm-slim` | `infra/Dockerfile.backend` |
| CI | `ubuntu-latest` | `.github/workflows/ci.yml` |
| Pengunduhan biner | superadmin, HTTPS, batas ukuran, checksum `.sha256` dari origin yang sama | `module_artifacts.rs` |

Kesimpulan: **jalur Linux native (systemd + PostgreSQL apt) sudah menjadi jalur utama di kode**; yang kurang adalah pengerasan dan model unit-per-modul.

---

## 3. Kelemahan Sidecar dan Unit Saat Ini [AKTUAL]

| ID | Temuan | Dampak |
|---|---|---|
| **H-14** | Sidecar dijalankan **tanpa `env_clear()`**: mewarisi `DATABASE_URL` dan `JWT_ACCESS_SECRET`/`JWT_REFRESH_SECRET` gateway; sidecar memuat `AppConfig::from_env()` penuh | satu modul yang disusupi dapat membaca seluruh database dan menandatangani token siapa pun |
| H-15 | TCP loopback tanpa pengesahan asal | proses lokal mana pun dapat memanggil modul dan melewati gateway |
| H-16 | Tanpa supervisor: tanpa restart, backoff, kesehatan berkelanjutan | modul mati = 503 sampai restart gateway |
| H-17 | Satu kredensial DB untuk semua modul; 4 koneksi per sidecar (33 × 4 = 132) | tidak ada pemisahan hak; tekanan koneksi |
| **H-18** | Unit `edutren.service` **tanpa pengerasan** (`NoNewPrivileges`, `ProtectSystem`, `PrivateTmp`, batas sumber daya, dll.) dan kata sandi DB di berkas environment yang dibaca seluruh proses gateway | permukaan serangan lebih luas dari yang perlu; perbaikan murah di Linux |
| H-19 | Perubahan modul memerlukan restart gateway (`KillMode=control-group`) | tidak sesuai kebutuhan "pasang/copot dengan mudah" |

Perbaikan H-14…H-19 berlaku **apa pun pilihan runtime** (F3.05, F3.06).

---

## 4. Opsi

| Kode | Opsi | Ringkas |
|---|---|---|
| R1 | **Embedded** | modul terkompilasi di gateway [AKTUAL, bawaan] |
| R2 | **Biner — anak proses gateway** | `module_host` [AKTUAL] |
| R3 | **Biner — unit systemd per unit runtime** | gateway mengendalikan lewat `edutren-agent`; systemd mengawasi |
| R4 | **Container** | Podman rootless atau Docker Engine, lewat agen |
| R5 | **Orkestrator** | k3s/Kubernetes, Nomad |
| R6 | **WASM** | komponen WebAssembly di Wasmtime |

### 4.1 Biner di bawah systemd (R3) — pilihan bawaan

**Kelebihan**
- **Paling ringan**: gateway tertanam 27 MB [AKTUAL]; tidak ada runtime tambahan; mulai dalam milidetik.
- **Isolasi yang nyata di Linux tanpa container**: sandbox systemd (`NoNewPrivileges`, `ProtectSystem=strict`, `PrivateTmp`, `SystemCallFilter`, dll.) dan Landlock [SUMBER: Arch Wiki, Debian Wiki, dokumentasi kernel]; batas sumber daya melalui cgroup (`MemoryMax`, `CPUQuota`, `TasksMax`) [VERIFIKASI: `systemd.resource-control(5)`, pencarian saya tidak mengonfirmasi].
- **Identitas dan rahasia per unit**: pengguna OS terpisah per unit; kredensial lewat `LoadCredential=` (berkas dibaca root, disajikan per unit di `$CREDENTIALS_DIRECTORY`) alih-alih environment [SUMBER: dokumentasi systemd; catatan: `SetCredential=` menanam data di berkas unit yang dapat dibaca semua orang, jadi hindari untuk rahasia] [VERIFIKASI: perilaku pada versi systemd target].
- **Soket Unix**: modul mendengarkan `/run/edutren/modules/<unit>.sock` (izin 0660, pemilik pengguna modul, grup `edutren`); modul memeriksa **UID peer** (`SO_PEERCRED`) = `edutren` → menutup H-15 tanpa token tambahan; aktivasi soket (`.socket`) menyalakan modul saat dibutuhkan.
- **Autentikasi `peer` PostgreSQL**: koneksi lokal lewat soket Unix, role DB dipetakan dari pengguna OS lewat `pg_hba.conf` (`peer map=...`) dan `pg_ident.conf` [SUMBER: dokumentasi PostgreSQL] → **tidak ada kata sandi DB** untuk modul, dan role DB per modul (dokumen 10 §3.3) menjadi alami.
- **Restart, backoff, kesehatan, log (journald)** disediakan systemd: menutup H-16 tanpa membangun supervisor sendiri.
- **Pasang/upgrade/copot modul tanpa restart gateway**: unit modul independen dari unit gateway (menutup H-19).
- **Pasang offline sederhana** (satu paket) dan cocok dengan installer yang sudah ada.

**Kekurangan**
- Memasang unit, pengguna OS, dan role DB **memerlukan hak root** → butuh `edutren-agent` (bagian 6.3).
- Sandbox systemd melindungi *sistem dari layanan*, sering tanpa mengeraskan layanan itu sendiri; `SystemCallFilter` berisiko merusak aplikasi bila terlalu ketat; `ProtectSystem=strict` sering memerlukan `ReadWritePaths=` [SUMBER]. Perlu profil yang diuji (`systemd-analyze security`).
- Isolasi tetap **lebih lemah daripada container** terhadap kode yang sengaja berbahaya (kernel yang sama; tanpa namespace jaringan kecuali `PrivateNetwork`/`IPAddressDeny`). Karena itu **tidak cukup untuk tingkat 2**.
- Dependensi native berat (ONNX/Python) sulit dipaketkan; build harus kompatibel glibc distro target (bagian 6.6).
- Sebagian direktif memerlukan systemd baru (mis. kredensial: [VERIFIKASI] versi minimum per distro).

### 4.2 Container (R4) — opsional

**Kelebihan**: namespace + cgroup + seccomp bawaan → isolasi lebih kuat; lingkungan reproduktif termasuk dependensi native; distribusi OCI dengan penyematan digest dan tanda tangan cosign [SUMBER: Sigstore]; rollback mudah; cocok SaaS. Di Linux **tidak ada VM** dan **tidak ada isu lisensi Docker Desktop** (Docker Desktop adalah produk berlisensi; Docker Engine di Linux bukan itu) [SUMBER untuk lisensi Desktop: Docker FAQ; pembedaan Engine vs Desktop dari pengetahuan umum, [VERIFIKASI] syarat terbaru].

**Kekurangan**
- **Soket daemon setara root**: gateway yang memegang `docker.sock`/`podman.sock` menjadi target eskalasi [SUMBER: Quarkslab, Datadog, Elastic]. API Podman sebaiknya hanya di soket Unix [SUMBER: man podman-system-service] → gunakan **agen**, bukan gateway.
- **Versi Podman di distro tidak seragam**: Ubuntu 22.04 = 3.4.4, Ubuntu 24.04 = 4.9.3, Debian 12 = 4.3.1, Debian 13 = 5.x (laporan sumber bertentangan antar halaman, [VERIFIKASI] pada halaman paket langsung) [SUMBER: packages.ubuntu.com, Debian tracker]. Quadlet (unit systemd untuk container) diperkenalkan di Podman 4.4 menurut pengetahuan saya [VERIFIKASI], sehingga hanya tersedia di Ubuntu 24.04+ dan Debian 13.
- **Biaya tetap per container** dan ukuran image; logistik offline lebih berat (image API 169 MB, web 398 MB).
- **Kompleksitas operasional** untuk operator non-IT (jaringan, volume, log).

### 4.3 Orkestrator (R5)
- **k3s**: server minimum 2 inti/2 GB; pengukuran dokumentasi ±1,6 GB RAM untuk satu server dengan beban ringan, agen ±275 MB [SUMBER: dokumentasi k3s] — jauh di atas anggaran 350 MB.
- **Nomad**: tidak ada profil sumber daya resmi yang ditemukan; server menyimpan status di RAM dan tidak disarankan berada di satu mesin dengan klien [SUMBER: forum HashiCorp, anekdot].
- Bernilai untuk **SaaS multi-node**; tidak perlu dibangun ke gateway — dipakai lewat driver `Remote`.

### 4.4 WASM (R6)
WASI 0.2 dan Component Model tersedia; Wasmtime menyediakan batas sumber daya dan kapabilitas eksplisit; **tidak ada antarmuka SQL standar** sehingga akses DB harus berupa impor buatan host [SUMBER]. Cocok untuk **logika ekstensi terbatas** di masa depan (di luar rencana F0–F7), belum untuk modul berbasis database.

---

## 5. Matriks (Linux Ubuntu/Debian)

● baik, ◐ sedang, ○ lemah. Konteks: self-hosted sekolah (offline, operator non-IT, RAM kecil) dan SaaS.

| Kriteria | R1 Embedded | R2 Anak proses | **R3 systemd** | R4 Container | R5 Orkestrator | R6 WASM |
|---|:-:|:-:|:-:|:-:|:-:|:-:|
| Jejak memori / biaya tetap | ● | ◐ | ◐ | ○ | ○ | ◐ |
| Kemudahan pasang offline (non-IT) | ● | ● | ● | ◐ | ○ | ◐ |
| Pasang/copot tanpa rebuild dan **tanpa restart gateway** | ○ | ○ | ● | ● | ● | ● |
| Isolasi keamanan | ○ | ○ | ◐ | ● | ● | ● |
| Pembatasan sumber daya (cgroup) | ○ | ○ | ● | ● | ● | ● |
| Rahasia dan identitas per unit | ○ | ○ | ● (`LoadCredential`, peer DB) | ● | ● | ● |
| Pihak ketiga tidak tepercaya | ○ | ○ | ○ | ● | ● | ● (logika terbatas) |
| Dependensi native berat | ● | ◐ | ◐ | ● | ● | ○ |
| Rollback/versi | ○ | ◐ | ● (paket `.deb`) | ● | ● | ● |
| Rantai pasok (penandatanganan) | ◐ | ◐ | ● (apt/GPG) | ● (cosign) | ● | ● |
| Observabilitas (journald/log) | ● | ◐ | ● | ◐ | ◐ | ○ |
| Skala multi-node (SaaS) | ○ | ○ | ○ | ● | ● | ◐ |
| Kompleksitas operasi | ● | ◐ | ◐ | ○ | ○ | ◐ |
| Kematangan di repo | ● | ◐ | ◐ (installer systemd ada) | ◐ (compose) | ○ | ○ |

Pembacaan: di Linux **R3 menjadi pilihan terkuat untuk modul resmi dan mitra**; **R4 unggul untuk tidak tepercaya dan SaaS**; **R1 tetap paling ringan** bila modul tidak perlu dipasang saat runtime.

---

## 6. Rancangan Rinci

### 6.1 Kontrak runtime (sama untuk semua runner)
Modul = proses yang:
1. melayani HTTP di `/api/v1/<prefix>` dan `/health/live` + `/health/ready` pada **soket Unix** (atau TCP loopback bila runner container);
2. membaca konfigurasi hanya dari `$CREDENTIALS_DIRECTORY`/environment yang diberikan runner; **tidak memegang** rahasia penandatanganan token;
3. memverifikasi **pernyataan identitas gateway** (token internal pendek bertanda tangan, kunci publik) dan **UID peer** soket;
4. log terstruktur ke stdout/journald;
5. menyatakan kebutuhan di manifest (`runtime.resources`, `isolation`, `network`, `data_access`).

### 6.2 Runner `Process` di systemd [REKOMENDASI]

| Aspek | Rancangan |
|---|---|
| Unit | template `edutren-module@.service` (+ `.socket`), satu instance per **unit runtime**; berkas drop-in per instance dari manifest (batas sumber daya, jalur tulis) |
| Pengguna | pengguna sistem statis `edutren-m-<unit>` dibuat agen (dipilih daripada `DynamicUser=` agar dapat dipetakan stabil ke role DB; `DynamicUser` memaksa `PrivateTmp` dan memerlukan `StateDirectory=` dkk. [SUMBER]) |
| Soket | `/run/edutren/modules/<unit>.sock`, mode 0660, pemilik pengguna modul, grup `edutren`; modul memeriksa UID peer |
| Database | role DB `edutren_m_<unit>` dengan hak hanya pada skema modul (`m_<modul>`); lokal: `peer` + `pg_ident` (tanpa kata sandi); DB jarak jauh: kata sandi per modul lewat `LoadCredential=` dari `/etc/edutren/credentials/<unit>` (root, 0600) |
| Sumber daya | `MemoryMax`, `CPUQuota`, `TasksMax` dari `runtime.resources` [VERIFIKASI nama direktif] |
| Pengerasan dasar | `NoNewPrivileges=yes`, `ProtectSystem=strict`, `ProtectHome=yes`, `PrivateTmp=yes`, `ProtectKernel*`, `RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6` (hanya bila perlu jaringan), `IPAddressDeny=any` + `IPAddressAllow` sesuai `runtime.network`, `CapabilityBoundingSet=` kosong, `SystemCallFilter=@system-service` (dimulai konservatif, diuji dengan `systemd-analyze security`) |
| Restart | `Restart=on-failure` + backoff; status `FAILED` ke registri lewat agen |
| Log | journald per unit; gateway membaca lewat agen |
| Pasang/upgrade | tanpa restart gateway: agen memasang paket, menulis drop-in, `daemon-reload`, `start` unit; migrasi dijalankan oleh gateway/agen sebelum `start` |
| Gateway | **juga dikeraskan** (H-18): direktif yang sama, kata sandi DB diganti `peer` bila DB lokal |

### 6.3 `edutren-agent` (root, API tetap)
Gateway berjalan sebagai `edutren` dan tidak boleh memegang root. Agen adalah layanan root kecil yang:
- hanya menerima koneksi di soket Unix agen dari **UID `edutren`** (diperiksa lewat `SO_PEERCRED`);
- menyediakan operasi tetap: `install(module, version)`, `remove`, `start`, `stop`, `status`, `logs`, `create_db_role`, tanpa shell dan tanpa argumen bebas atau jalur bebas;
- **memverifikasi tanda tangan** paket sebelum memasang apa pun, dan hanya menerima paket berawalan `edutren-mod-` dari repositori Edutren;
- menulis berkas hanya di jalur tetap (`/usr/lib/edutren/modules`, `/etc/systemd/system/edutren-module@*.service.d/`, `/etc/edutren/credentials/`);
- mencatat setiap operasi (audit).

Alternatif lebih sempit hanya untuk start/stop/restart: aturan **polkit** (`org.freedesktop.systemd1.manage-units` dengan pemeriksaan nama unit dan verb). Sumber memperingatkan bahwa penyaringan per unit bergantung versi polkit (aturan `.pkla` lama tidak menyediakan variabel unit), ada regresi yang dilaporkan, dan aturan tanpa pemeriksaan unit pernah memberi hak atas semua layanan [SUMBER: freedesktop/Red Hat/Splunk]. Karena pemasangan tetap membutuhkan root, **agen** dipilih; polkit tidak dipakai.

### 6.4 Distribusi: paket `.deb` dan repositori apt [REKOMENDASI D-10 direvisi]
Di Debian/Ubuntu, `dpkg`/`apt` sudah menyediakan penandatanganan repositori, versi, dependensi, verifikasi berkas, dan pembaruan keamanan.

| Aspek | Rancangan |
|---|---|
| Paket | `edutren` (gateway + agen + unit), `edutren-web`, dan `edutren-mod-<id>` per unit runtime; isi: biner, `module.json` (otoritatif), migrasi, i18n, skema UI di `/usr/lib/edutren/modules/<id>/` |
| Dependensi | `Depends:`/`Recommends:` dpkg hanya untuk dependensi **sistem** (mis. `libssl`); dependensi **modul** tetap diatur registri Edutren (bersifat per ruang kerja, kapabilitas, jenis lembaga) — dpkg tidak dapat menyatakannya |
| Penandatanganan | repositori apt bertanda tangan (kunci di keyring `signed-by`); untuk offline: bundel `.deb` + repositori lokal bertanda tangan |
| Pasang/upgrade | agen memanggil `apt-get install edutren-mod-<id>=<versi>` dari repositori terkonfigurasi saja; **migrasi DB dijalankan oleh gateway/agen**, bukan di `postinst`, agar idempoten dan terkait ruang kerja |
| Batas kepercayaan | skrip pemelihara `.deb` berjalan sebagai root → **hanya tingkat 0 dan 1**; tingkat 2 tidak pernah berupa `.deb` |
| Format `.pmod` | menjadi **struktur logis isi paket** (`module.json` + migrasi + kontrak + UI); bukan arsip terpisah yang menduplikasi fungsi dpkg. Untuk image OCI (tingkat 2) manifest tertanam sebagai label/artefak |
| Kekurangan | terikat ekosistem Debian/Ubuntu (dapat diterima untuk target ini); proses rilis repositori apt harus dibangun dan dijaga |

### 6.5 Runner `Container` di Linux
- Podman **rootless** (soket per pengguna atau pemanggilan CLI oleh agen); batas CPU/memori, `--read-only`, jaringan terbatas, **image bersematan digest**, verifikasi tanda tangan sebelum jalan.
- Integrasi systemd: Quadlet pada Ubuntu 24.04+/Debian 13; pada Ubuntu 22.04 (Podman 3.4.4) dan Debian 12 (4.3.1) runner container **tidak didukung** (atau memakai Docker Engine dari repositori Docker) [VERIFIKASI versi dan Quadlet].
- Gateway tidak pernah memegang soket daemon.

### 6.6 Matriks distro yang didukung [REKOMENDASI; verifikasi tanggal pada situs resmi]

| Distro | Status dukungan | Podman | Peran |
|---|---|---|---|
| **Ubuntu 26.04 LTS** | dirilis 23 Apr 2026, dukungan standar hingga Apr 2031; systemd 259.5 [SUMBER] | 5.7 (`resolute`) [SUMBER, daftar paket] | utama |
| **Ubuntu 24.04 LTS** | dukungan standar berjalan | 4.9.3 [SUMBER] | utama |
| **Debian 13 "trixie"** | rilis 9 Agu 2025; dukungan penuh hingga 9 Agu 2028, LTS hingga 30 Jun 2030 [SUMBER] | 5.x [SUMBER, laporan bervariasi] | utama |
| Ubuntu 22.04 LTS | dukungan standar berakhir ±Apr–Mei 2027 [SUMBER] | 3.4.4 [SUMBER] | warisan (tanpa runner container) |
| Debian 12 "bookworm" | [VERIFIKASI] status dukungan keamanan | 4.3.1 [SUMBER] | warisan (tanpa runner container); basis image saat ini |

**Biner**: bangun terhadap glibc terlama yang didukung (atau statis dengan musl) agar berjalan di seluruh distro; manifest menyatakan `libc` (`gnu`/`musl`) per target. CI bangun pada `ubuntu-latest` [AKTUAL] perlu dipin ke baseline glibc agar biner tidak gagal di Debian 12/Ubuntu 22.04 [VERIFIKASI versi glibc].

### 6.7 Granularitas
Unit runtime boleh memuat beberapa modul (suite) untuk menekan jumlah proses dan koneksi DB; aturan: tingkat kepercayaan sama dan role DB gabungan hanya atas skema anggota. Contoh sudah ada (`mod-qa` = `qa`+`lppm`; `mod-website` = `website`+`blog`) [AKTUAL].

### 6.8 Topologi

| Topologi | Gateway | Modul resmi | Tidak tepercaya (nanti) |
|---|---|---|---|
| **Satu server (self-hosted)** | `edutren.service` dikeraskan; PostgreSQL native (apt) | `Embedded` bawaan; `Process` (systemd) untuk modul yang dipasang runtime | `Container` rootless (Ubuntu 24.04+/Debian 13) |
| **SaaS / kampus besar** | beberapa instance + LB [AKTUAL: compose saas] | `Remote` ke platform (k8s/Nomad/Compose) atau `Process` per node | `Container` dengan kebijakan jaringan |
| **Pengembangan** | compose [AKTUAL] | embedded | — |

---

## 7. Tingkat Kepercayaan (keputusan D-01)

| Tingkat | Siapa | Runner minimum | Akses data | Distribusi |
|---|---|---|---|---|
| **0 — Resmi** | tim Edutren | `Embedded` atau `Process` (systemd) | role DB per skema (peer) | `.deb` repositori Edutren |
| **1 — Mitra terverifikasi** | mitra yang ditinjau | `Process` dengan pengguna OS terpisah dan sandbox ketat, atau `Container` | role DB per skema | `.deb` bertanda tangan mitra yang diakui |
| **2 — Tidak tepercaya** | publik/komunitas | **`Container` saja**, egress daftar putih | **API gateway/SDK saja** | image OCI bertanda tangan |

Standar sejak awal untuk semua tingkat: manifest tervalidasi (skema menegakkan aturan tingkat), paket bertanda tangan, `isolation/resources/network/data_access` dideklarasikan, tanpa rahasia gateway di modul, data hanya lewat kontrak, mekanisme pencabutan. Program pihak ketiga dibuka setelah syarat T-302 terpenuhi.

---

## 8. Rencana Bertahap

| Fase | Isi | Tugas |
|---|---|---|
| **R0** | Perketat unit gateway dan sidecar yang ada: pengerasan systemd, `env_clear`, soket Unix + peer, role DB per modul (peer), supervisor atau unit systemd | F3.05, F3.06 |
| **R1** | **Benchmark** RAM/koneksi/mulai: embedded vs N unit systemd vs unit gabungan vs container (Ubuntu 24.04 dan Debian 13) | — (belum ditugaskan) |
| **R2** | `Runner` + `edutren-agent` (root, API tetap) + template unit | F3.06 |
| **R3** | Paket `.deb` dan repositori apt bertanda tangan; installer berbasis `.deb` | F6.03 |
| **R4** | Unit runtime multi-modul | F3.06 |
| **R5** | Runner container (Podman rootless) untuk Ubuntu 24.04+/Debian 13 | F3.10 |
| **R6** | Penegakan tingkat kepercayaan di preflight | F3.05 |
| **R7** | WASM untuk logika ekstensi; program pihak ketiga | di luar rencana F0–F7 |

Gerbang setelah R1: bila banyak unit terpisah melampaui anggaran lite, unit runtime gabungan menjadi bawaan.

---

## 9. Risiko dan Hal yang Belum Diketahui

| No | Risiko / pertanyaan | Penanganan |
|---|---|---|
| 1 | Memori per unit sidecar belum diukur | — (belum ditugaskan) |
| 2 | Versi minimum systemd untuk setiap direktif (kredensial, dll.) per distro | audit dengan `systemd-analyze` pada Ubuntu 24.04/26.04 dan Debian 13; dukung distro warisan secara terbatas |
| 3 | Profil `SystemCallFilter` terlalu ketat merusak modul | mulai konservatif, uji per modul, `systemd-analyze security` |
| 4 | Agen root memperluas permukaan serangan | API tetap, tanpa shell, verifikasi tanda tangan, audit, uji keamanan |
| 5 | Debian 12 dan Ubuntu 22.04 hampir/sudah di akhir dukungan atau berfitur lama | tetapkan matriks resmi; dukungan warisan "sebisanya" |
| 6 | Dua jalur distribusi (`.deb` dan OCI) | satu manifest otoritatif; dua pembungkus |
| 7 | glibc: biner dibangun di CI baru gagal di distro lama | pin baseline build atau musl; uji pasang pada setiap distro di CI |
| 8 | Angka dari sumber luar bersifat anekdot | ukur sendiri di perangkat target |

---

## 10. Dampak pada Dokumen dan Artefak Lain

- Skema manifest: `binary.targets[].os` dibatasi `linux`, ditambah `libc` (`gnu`/`musl`) [diterapkan].
- Blueprint §2.2 dan keputusan D-02/D-10/D-11; TASKS (F3.05–F3.10, F6.01–F6.03); diagram halaman 16–17.
- Bundel Windows/Podman: ditandai alat pengembangan/demo; tidak ada pekerjaan baru untuk Windows.

---

## 11. Sumber

Hasil pencarian web (kualitas bervariasi; angka anekdot ditandai):

- Podman di Debian: [Debian tracker podman](https://tracker.debian.org/pkg/podman), [Debian bookworm podman](https://packages.debian.org/bookworm/podman), [LinuxCapable](https://linuxcapable.com/how-to-install-podman-on-debian-linux/). Podman di Ubuntu: [noble](https://packages.ubuntu.com/noble/podman), [jammy (Launchpad)](https://launchpad.net/ubuntu/jammy/+package/podman).
- Siklus rilis: [Ubuntu 26.04 release notes](https://documentation.ubuntu.com/release-notes/26.04/summary-for-lts-users/), [Debian trixie](https://www.debian.org/releases/trixie/index.en.html), [Ubuntu 22.04 EOL](https://tuxcare.com/blog/ubuntu-22-04-end-of-life/).
- Sandboxing systemd: [Arch Wiki](https://wiki.archlinux.org/title/Systemd/Sandboxing), [Debian Wiki ServiceSandboxing](https://wiki.debian.org/ServiceSandboxing), kredensial: [systemd CREDENTIALS](https://third-party-mirror.googlesource.com/systemd/+/refs/heads/master/docs/CREDENTIALS.md); Landlock: [dokumentasi kernel](https://www.kernel.org/doc./html/latest/userspace-api/landlock.html).
- Polkit dan unit systemd: [Red Hat](https://access.redhat.com/node/3100591), [systemd-devel](https://lists.freedesktop.org/archives/systemd-devel/2019-September/043480.html), [polkit issue #205](https://gitlab.freedesktop.org/polkit/polkit/-/issues/205), [Splunk community](https://community.splunk.com/t5/Splunk-Enterprise/Using-polkit-allows-for-stopping-starting-other-systemd-services/m-p/571385).
- PostgreSQL peer dan peta nama pengguna: [dokumentasi PostgreSQL 16](https://www.postgresql.org/docs/16/auth-username-maps.html).
- Soket daemon setara root: [Quarkslab](https://blog.quarkslab.com/why-is-exposing-the-docker-socket-a-really-bad-idea.html), [Datadog](https://docs.datadoghq.com/security/code_security/iac_security/iac_rules/k8s/docker_daemon_socket_is_exposed_to_containers/), [Elastic](https://www.elastic.co/guide/en/security/current/potential-privilege-escalation-through-writable-docker-socket.html). API Podman: [podman-system-service](https://man.archlinux.org/man/podman-system-service.1.en). Klien Rust: [bollard](https://docs.rs/bollard).
- Lisensi Docker Desktop: [Docker FAQ](https://www.docker.com/pricing/faq), [license agreement](https://docs.docker.com/subscription/desktop-license.md).
- k3s: [persyaratan](https://docs.k3s.io/installation/requirements), [profil sumber daya](https://docs.k3s.io/reference/resource-profiling); Nomad: [forum HashiCorp](https://discuss.hashicorp.com/t/tips-for-running-nomad-in-resource-constrained-environments/28973).
- WASM: [Bytecode Alliance](https://bytecodealliance.org/articles/plumbers-day-1).
- Penandatanganan OCI/blob: [Sigstore cosign](https://docs.sigstore.dev/cosign/specifications).
- Penyedia identitas (SSO, blueprint §7.0): [Skycloak 2026](https://skycloak.io/blog/open-source-authentication-comparison-2026/), [tech-insider 2026](https://tech-insider.org/keycloak-vs-ory-vs-zitadel-2026/), [Kanidm](https://kanidm.com/comparisons), [Rauthy](https://github.com/sebadob/rauthy).
