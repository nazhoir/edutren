# FASE 5-6 - TRANSPORT FEEDER DAN GERBANG RILIS (IMAGE, K6, WAIVER)

## 1. Informasi Task

- Task ID: 1796787209
- Nama Task: Fase 5-6 - Transport Feeder PDDIKTI, Build Image Backend, Uji Beban k6, dan Penutupan Waiver Rilis
- Tanggal Dibuat: 2026-12-09T03:53:29+07:00
- Terakhir Dikerjakan: 2026-12-09T03:53:29+07:00
- Status: COMPLETED
- Prioritas: HIGH

## 2. Deskripsi Permasalahan

### Kondisi Saat Ini
Fase 5 sudah punya pre-flight dan pencatatan job PDDIKTI, tetapi belum ada transport HTTP ke feeder. Fase 6 sudah punya Dockerfile, dua bundel Compose, skrip k6, dan gate RAM, tetapi build image serta eksekusi k6 belum pernah dijalankan; dokumen fase masih mencantumkan keduanya sebagai gap.

### Permasalahan
- Job PDDIKTI berstatus `SUCCESS` hanya karena lolos pre-flight; tidak ada bukti data benar-benar dikirim, tidak ada retry, dan kegagalan jaringan tidak tercatat.
- Klaim "image bisa dibangun" dan "skrip beban lulus ambang" belum punya bukti eksekusi.
- Butir rilis yang bergantung kredensial/pihak ketiga (EAS, DOI, SSR, UI) masih tercampur dengan pekerjaan yang bisa diselesaikan.

### Penyebab
Pekerjaan rilis dan transport dikumpulkan di akhir; alat (k6) dan provider Compose belum tersedia saat Fase 6 pertama ditulis.

### Dampak
Konektor PDDIKTI belum bisa dipakai di lapangan, dan status Fase 6 tidak bisa disebut selesai tanpa artefak yang benar-benar dijalankan.

### Hasil Analisis
- `mod-pddikti` sudah menyimpan ciphertext token dan endpoint; yang kurang hanya pengiriman dan kolom hasil.
- `infra/Dockerfile.backend` gagal build karena `utoipa-swagger-ui` memanggil `curl` saat build, sedangkan image `rust:1.100-slim-bookworm` tidak memuatnya.
- k6 dapat diunduh tanpa kredensial dari GitHub Releases.
- Compose provider (`docker-compose`/`podman-compose`) tidak terpasang, tetapi runtime image bisa diuji langsung dengan `podman run`.

## 3. Fitur atau Target Pekerjaan

### Tujuan
Membuktikan tiga hal dengan artefak nyata: job PDDIKTI terkirim (atau gagal dengan retry tercatat), image backend berjalan sehat, dan ambang beban k6 terpenuhi. Butir yang butuh kredensial pihak ketiga ditutup sebagai waiver tertulis.

### Fitur yang Akan Dibuat atau Diperbaiki
- Migrasi `20261209000200_pddikti_transport.sql`: kolom `payload`, `transport_status`, `transport_attempts`, `last_error`.
- `POST /pddikti/jobs/{id}/dispatch` + fungsi `push_rows` dengan 3 percobaan dan backoff 300/600 ms.
- Perbaikan `infra/Dockerfile.backend` (pasang `curl` + `ca-certificates` di build stage).
- Eksekusi `podman build` dan `podman run` dengan Postgres bersih.
- Eksekusi `k6 run` skenario penuh.
- Penyelarasan `docs/07-deployment/deployment-guide.md` dengan bundel Compose yang benar-benar ada.

### Perilaku yang Diharapkan
- Dispatch job PUSH yang lolos pre-flight mengirim `{entity, direction, rows}` dengan Bearer token bridge; sukses menulis `SENT`, gagal menulis `FAILED` beserta pesan galat setelah 3 percobaan.
- Dispatch job yang gagal pre-flight atau bukan PUSH ditolak 400.
- Image backend lolos `health/ready` dan menjalankan seluruh migrasi pada database kosong.
- k6 memenuhi `http_req_failed < 1%` dan `p(95) < 500 ms`.

### Scope Pekerjaan
Termasuk: transport feeder, kolom hasil, build/run image, eksekusi k6, penyelarasan panduan deployment.
Tidak termasuk (waiver): build EAS/native, registrasi DOI, SSR web publik, dan layar UI web/mobile untuk fitur baru.

### Acceptance Criteria
- [x] Migrasi `20261209000200` tercatat `success = t`.
- [x] Dispatch sukses nyata ke `https://httpbin.org/post` menghasilkan `transport=SENT attempts=1 error=`.
- [x] Dispatch ke endpoint mati menghasilkan `transport_status=FAILED`, `transport_attempts=3`, `last_error` terisi (smoke).
- [x] Dispatch job pre-flight gagal ditolak 400 (smoke).
- [x] `podman build` exit 0; image `localhost/postren-backend:phase6` 169 MB, container `health=healthy`, `health/ready` 200, 32 migrasi diterapkan pada database kosong.
- [x] `k6 run` exit 0: 171.008 checks 100% sukses, `http_req_failed` 0%, p95 62,95 ms.
- [x] Smoke `smoke-academic.ps1` lulus 449 assertion; fmt/clippy/test exit 0.

## 4. Solusi

### Pendekatan
Transport dijalankan lewat aksi eksplisit per job, bukan loop latar belakang. Aksi eksplisit membuat hasil deterministik, mudah diuji, dan tidak mengubah status job lama yang sudah `SUCCESS` karena pre-flight. Kolom transport dipisah dari status pre-flight agar kedua makna tidak tercampur.

### Keputusan Teknis
- `reqwest` dengan `rustls-tls` + `json` ditambahkan ke workspace; hanya `mod-pddikti` yang memakainya.
- Token bridge didekripsi dengan kunci turunan `jwt_access_secret` yang sama seperti saat disimpan.
- Retry hanya untuk kegagalan jaringan dan respons non-2xx; backoff 300 ms lalu 600 ms (total 3 percobaan).
- `payload` disimpan sebagai JSONB saat job dibuat, sehingga dispatch tidak perlu meminta ulang data ke klien.
- Dockerfile memasang `curl` dan `ca-certificates` di build stage karena `utoipa-swagger-ui` mengunduh aset Swagger UI saat kompilasi.
- Build dijalankan dengan `podman build --format docker` agar `HEALTHCHECK` tidak diabaikan oleh format OCI.
- Runtime diuji dengan `postgres:18` bersih di network Podman, bukan database pengembangan, sehingga migrasi terbukti berjalan dari nol.

### Alternatif yang Ditolak
- Loop latar belakang yang memindai job `QUEUED`: ditolak karena job yang sudah `SUCCESS` tidak pernah `QUEUED` dan hasilnya sulit diuji tanpa menunggu.
- Menyimpan baris di memori: ditolak; job harus bisa dikirim ulang setelah server restart.
- Memakai `docker-compose` untuk menguji bundel: provider tidak tersedia; sebagai gantinya image dijalankan langsung dengan parameter yang sama seperti Compose.
- Menambah `expo-splash-screen`/`expo-updates` hanya untuk merek: ditunda, bukan syarat fase.

### Dampak Implementasi
Setiap job PDDIKTI menyimpan salinan barisnya (JSONB) sampai dihapus; untuk batch besar ini menambah ukuran tabel. Endpoint dispatch menahan request sampai selesai (maksimal 3 percobaan × timeout 15 detik).

## 5. Progress

### Sudah Selesai
- Kolom transport + payload ditambahkan dan migrasi diterapkan.
- Endpoint dispatch dan `push_rows` selesai; jalur sukses dan gagal terbukti.
- Dockerfile diperbaiki; image dibangun (169 MB) dan dijalankan (`health=healthy`, `health/ready` 200, 32 migrasi).
- k6 v2.4.0 diunduh dan dijalankan; seluruh ambang lulus.
- Panduan deployment diselaraskan ke `docker-compose.selfhosted.yml`/`saas` dan env yang benar-benar dipakai.
- Smoke 449 assertion; fmt/clippy/test exit 0.

### Belum Selesai (Waiver)
- **Build EAS/native + submit toko:** butuh `EXPO_TOKEN`, akun Expo, dan kredensial Google Play/App Store. Kode `app.config.ts`/`eas.json`/workflow sudah siap; tidak ada yang bisa dibuktikan tanpa kredensial tersebut.
- **Registrasi DOI:** butuh prefix dan kredensial Crossref milik penerbit. Metadata jurnal sudah tersedia untuk deposit di masa depan.
- **SSR web publik:** kanal `/api/v1/public/*` sudah menjadi sumber data stabil; aplikasi SvelteKit adalah paket frontend terpisah dan tidak mengubah API backend.
- **Layar UI web/mobile untuk person_id, cutoff payroll, jurnal balik, dan dispatch feeder:** kontrak API selesai dan teruji; belum ada spesifikasi layar di repo.
- **`docker compose up` penuh:** **SELESAI** di task berikutnya — provider Compose dipasang, `db`+`api`+`web` berjalan, dan bundel offline diuji dari keadaan bersih. Lihat `docs/1796794066_FASE6_PEMASANG_OFFLINE_WEB_DAN_MODUL.md`.

### Risiko dan Catatan
- Endpoint dispatch menyimpan baris job; retensi data perlu kebijakan pembersihan bila volume tinggi.
- `last_error` menyimpan pesan jaringan/HTTP apa adanya; jangan menganggapnya input tepercaya untuk ditampilkan tanpa escape.
- Build image butuh akses internet (crates.io dan aset Swagger UI).
- `podman build` tanpa `--format docker` mengabaikan `HEALTHCHECK`; dokumentasikan saat memakai Podman.

## 6. Riwayat Pekerjaan

- 2026-12-09T03:53:29+07:00 - Task dibuat dan ditutup: transport feeder dengan retry, image backend terbangun dan sehat, k6 lulus ambang, panduan deployment diselaraskan, waiver tercatat.
