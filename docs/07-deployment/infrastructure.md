# Topologi Infrastruktur (Infrastructure Architecture) - Postren

Dokumen ini merinci topologi infrastruktur produksi Postren untuk melayani **Desktop Web Browser (SvelteKit)**, **Aplikasi Mobile Android & iOS (Expo)**, serta build farm **Custom Branding Mobile App**, baik pada skema Cloud SaaS maupun Self-Hosted.

---

## 1. Topologi Postren Cloud SaaS & Build Farm Mobile

```mermaid
flowchart TB
    UsersWeb(["Pengguna Desktop & Mobile Web\n(Akses UI Gratis)"]) --> CF["Cloudflare DNS, WAF, CDN,\n& Custom Website SSL"]
    UsersMob(["Pengguna Android & iOS\n(Postren Mobile & White-Label Apps)"]) --> CF

    CF --> LB["Ingress / Reverse Proxy (Caddy)"]

    subgraph AppCluster["Cluster Aplikasi Utama"]
        Web["SvelteKit SSR Cluster (apps/web)\n(Workspace ERP + Public Website/Blog/LMS)"]
        API["Postren Rust API Cluster\n(postren-api --mode=api)"]
        Worker["Postren Rust Worker Cluster\n(postren-api --mode=worker)"]
    end

    subgraph DataServices["Penyimpanan & Antrean"]
        PG[("PostgreSQL 17 Primary + Replica\n(RLS Multi-Tenant)")]
        Redis[("Redis 7 HA\n(Module Cache, Session, Queue)")]
        S3Priv[("Bucket Privat S3/R2\n(Sign PDF, SK, Ijazah, Nota Expenses)")]
        S3Pub[("Bucket Publik S3/R2 + CDN\n(Aset Website, Blog, Video E-Learning)")]
    end

    subgraph MobileInfra["Infrastruktur Mobile & Push"]
        EAS["Expo EAS Build & Submit Pipeline\n(Kompilasi Otomatis Custom Branding .aab & .ipa)"]
        Push["FCM (Android) & APNs (iOS) Push Gateway"]
    end

    LB --> Web
    LB --> API
    API --> PG & Redis & S3Priv & S3Pub
    Worker --> PG & Redis & S3Priv & Push
    EAS -. "Tarik Aset Brand" .-> S3Pub
```

### Pemisahan Penyimpanan Objek:
1. **Bucket Privat (`postren-private`):** Tanpa akses publik langsung; seluruh dokumen `Sign`, SK `Employees`, KK/Akta `Students`, dan struk `Expenses` diakses hanya melalui *Presigned URL* berumur pendek.
2. **Bucket Publik Terakselerasi CDN (`postren-public`):** Melayani gambar halaman `Website`, sampul artikel `Blog`, materi publik `E-Learning`, serta ikon *Custom Branding* agar halaman publik institusi dimuat sangat cepat.

---

## 2. Topologi Self-Hosted / On-Premise (Docker Compose)

Yayasan atau Lembaga yang menjalankan Postren di server sendiri tetap menggunakan satu bundel Docker Compose (`caddy`, `postren-web`, `postren-api` dalam `MODE=all`, `postgres:17`, `redis:7`, dan `minio` dengan 2 bucket terpisah). Apabila institusi Self-Hosted berlangganan add-on **Mobile App** atau **Custom Branding Mobile App**, aplikasi Android/iOS dari Play Store/App Store dapat langsung diarahkan ke URL domain server lokal/publik institusi tersebut.

---

## 3. Rekomendasi Spesifikasi Server Self-Hosted

| Skala Penggunaan & Profil | Peserta Didik & Staf | vCPU Minimum | RAM Minimum | SSD NVMe | Catatan Arsitektur Hemat Sumber Daya |
| :--- | :---: | :---: | :---: | :---: | :--- |
| **Ultra-Lean (`--profile=lite`, 1-5 Modul)** | s/d 1.000 | 1-2 Core | **2 GB** | 40 GB | Tanpa Redis & MinIO terpisah (cukup `postren-server` < 300 MB RAM + PostgreSQL + `Moka` L1 + antrean `SKIP LOCKED` + disk lokal). |
| **Menengah (`--profile=scale`, ERP + Pondok)** | 1.000 s/d 5.000 | 4 Core | 8 GB | 200 GB | Mengaktifkan L1 `Moka` + L2 Redis + MinIO/S3 untuk multi-modul penuh. |
| **Penuh (`--profile=scale`, semua 30 Modul)** | > 5.000 | 8 Core | 16 GB | 500 GB | Pisahkan replika `api` dan `worker` + `PgBouncer` + partisi tabel & CDN eksternal. |
| **Layanan Sidecar Opsional: Face AI (`face-recognition`)** | Per Lembaga aktif | +4 Core (atau GPU NVIDIA/ONNX) | +4 GB | +10 GB | Hanya dinyalakan bila lembaga mengaktifkan **Absensi Wajah AI (*Group Photo*)**; PostgreSQL mengaktifkan ekstensi `pgvector`. |
| **Node Opsional: CBT Lokal LAN (`cbt-lan-node`)** | 100-500 Peserta/Lab | 2 Core | 2 GB | 20 GB | Berjalan di PC/Mini-PC ruang lab sekolah tanpa internet selama ujian, sinkronisasi terenkripsi ke server pusat sebelum & sesudah sesi. |
