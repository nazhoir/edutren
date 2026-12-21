# Topologi Infrastruktur (Infrastructure Architecture) - Edutren

Dokumen ini merinci topologi produksi Edutren sesuai keputusan **K-67**: satu instalasi melayani **satu Yayasan** (dengan lembaga di bawahnya) **atau satu lembaga mandiri**, dipasang lewat **biner** (systemd) atau **image Docker**, dengan modul tertentu dapat dijalankan di server lain. Platform tidak memakai Redis.

---

## 1. Topologi Satu Instalasi

```mermaid
flowchart TB
    UsersWeb(["Pengguna web"]) --> Proxy["Reverse proxy (Caddy/Nginx)\nTLS on-demand via /api/v1/internal/domain-ask"]
    UsersMob(["Aplikasi Android & iOS\n(resmi gratis / white-label)"]) --> Proxy

    subgraph Main["Server utama"]
        Web["edutren-web (SvelteKit SSR)\n:3000, memproksikan /api"]
        API["edutren-server (gateway + inti)\n127.0.0.1:8080"]
        Side["Sidecar modul (opsional)\n127.0.0.1:8100+"]
        PG[("PostgreSQL 17\nRLS + skema m_<modul>")]
        Files[("Penyimpanan berkas\n(disk lokal atau S3/MinIO)")]
    end

    subgraph Node["Server modul (opsional, penempatan REMOTE)"]
        Mod["Biner modul, mis. CBT\n(HTTPS ke gateway, DB pusat)"]
    end

    Proxy --> Web
    Web --> API
    API --> Side
    API --> PG
    API --> Files
    API -. "proksi rute modul" .-> Mod
    Mod --> PG
```

- **Domain**: satu domain untuk semua modul (`erp.yayasan.or.id`), atau domain/subdomain per modul (`cbt.yayasan.or.id`) lewat `core_domain_bindings` target `MODULE`; sesi tunggal lintas subdomain lewat cookie berdomain dasar. Panduan: `deployment-guide.md` §1.5.
- **Modul di server lain**: penempatan diatur di halaman `/server` (`core_module_placements`, driver `REMOTE`). Pemasang node modul belum ada (F3.07).
- **Antrean dan cache**: outbox (`core/src/outbox.rs`) dan scheduler (`core/src/scheduler/`) memakai `FOR UPDATE SKIP LOCKED` di PostgreSQL; cache di memori proses (TTL 60 detik).

### Penyimpanan berkas
1. **Privat** (F1.06, sudah ada): KTP, KK, akta, ijazah (`/persons/{id}/documents`), SK pegawai, nota pengeluaran,
   lampiran pelamar disimpan di `EDUTREN_PRIVATE_STORAGE_DIR` (mode `0700`), metadata di `core_private_files`.
   Unduhan hanya lewat tautan bertanda tangan berumur ≤ 10 menit (`POST /api/v1/files/{id}/link`). Rincian:
   `kebijakan-data-pribadi.md`. PDF `Sign` masih disimpan di basis data.
2. **Publik**: aset halaman `Website`, sampul `Blog`, materi publik `E-Learning`, ikon *Custom Branding*.

---

## 2. Jalur Pemasangan

| Jalur | Isi | Rincian |
|---|---|---|
| Biner (systemd) | `edutren-server install`: PostgreSQL dari apt, `edutren.service`, `edutren-web.service`, sidecar modul opsional | `deployment-guide.md` §1.2 |
| Image Docker | `infra/docker-compose.selfhosted.yml`: `db`, `db-init`, `api`, `web` (plus override opsional `host-ports` & `build`) | `deployment-guide.md` §1.3; panduan lengkap di `docker-compose.md` |

Aplikasi mobile resmi dari Play Store/App Store dapat diarahkan ke alamat instalasi mana pun; aplikasi *white-label* dikunci ke merek ruang kerja pemesannya.

---

## 3. Rekomendasi Spesifikasi Server

| Skala | Peserta didik & staf | vCPU | RAM | SSD | Catatan |
| :--- | :---: | :---: | :---: | :---: | :--- |
| **Kecil (beberapa modul)** | s/d 1.000 | 1-2 | **2 GB** | 40 GB | satu server: `edutren-server` + PostgreSQL + disk lokal |
| **Menengah (ERP + pondok)** | 1.000 s/d 5.000 | 4 | 8 GB | 200 GB | sidecar modul; penyimpanan berkas lokal atau S3-compatible/R2 (`storage_bridge.rs`) |
| **Besar (semua 63 kode modul)** | > 5.000 | 8 | 16 GB | 500 GB | `PgBouncer` (rancangan, belum ada di `infra/`); modul berat (CBT, presensi wajah) dipindah ke server modul |
| **Sidecar opsional: Face AI (`face-recognition`)** | per lembaga aktif | +4 (atau GPU) | +4 GB | +10 GB | hanya bila absensi wajah dipakai; PostgreSQL memakai `pgvector` |
| **Node opsional: CBT LAN (`cbt-lan-node`)** | 100-500 peserta/lab | 2 | 2 GB | 20 GB | PC/mini-PC lab tanpa internet selama ujian, sinkron terenkripsi ke server pusat |

Angka ini perkiraan rancangan, belum hasil ukur. Laporan benchmark lama sudah tidak ada di `docs/`; pengukuran ulang (RAM per unit sidecar, `infra/loadtest/`) belum ditugaskan.
