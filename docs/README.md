# Dokumentasi Edutren

Pusat dokumentasi rekayasa **Edutren**: platform ERP modular untuk Yayasan pendidikan dan lembaga pendidikan mandiri lintas empat rumpun (Formal, Kepesantrenan & Diniyah, Non-Formal/Kursus, Perguruan Tinggi & Ma'had Aly).

> **Status dokumen (2026-12-19).** Dokumen produk dan teknis di bawah (`00 REFERENCE`, `01`–`07`, `modules/`, `system-analysis/`) sedang ditulis ulang dari kode lewat tugas F0.04–F0.10. Sampai tugasnya `DONE` di [PROGRESS](./implementation-plan/PROGRESS.md), sebagian isinya masih rancangan lama. Bila bertentangan, ikuti kode, lalu [`DECISIONS.md`](./implementation-plan/DECISIONS.md), lalu [`GUIDELINE.md`](../GUIDELINE.md).

## Model Produk (K-67)

- **Bebas dipakai.** Semua modul dan aplikasi mobile resmi gratis. Self-hosted gratis selamanya; yang berbayar adalah layanan Edutren managed (dikelola tim Edutren) dan layanan tambahan aplikasi mobile (UI kustom, publikasi di akun Play Store lembaga). Harga resmi: `edutren-website/packages/data/pricing.json`.
- **Lisensi gratis wajib.** Token dari dashboard Edutren (`dash.edutren.com`) diminta saat membuat Yayasan atau lembaga mandiri.
- **Satu instalasi = satu ruang kerja**: satu Yayasan dengan lembaga di bawahnya tanpa batas (`MANAGED`), atau satu lembaga mandiri (`STANDALONE`). Pada instalasi Yayasan seluruh data terikat ke Yayasan; lembaga yang keluar memakai ekspor arsip lalu impor ke instalasi mandiri baru.
- **Pemasangan** lewat biner (systemd) atau image Docker, di Ubuntu/Debian. Modul tertentu dapat dijalankan di server lain.
- **Modul lepas-pasang** bebas selama belum punya data; modul berdata hanya dapat dinonaktifkan.
- **Satu akun, banyak peran** di Yayasan, lembaga, dan portal.
- **Domain**: satu domain untuk semua, atau domain/subdomain per modul (mis. `cbt.domain.example`).
- **Bahasa**: UI dan teks untuk pengguna berbahasa Indonesia; URL, identifier kode, dan kode galat berbahasa Inggris.

## Katalog Modul (64 kode modul + 4 platform)

Sumber: manifest `backend/crates/modules/*/<kode>.module.json` (64 modul aplikasi: 5 Inti + 59 Plugin) dan `backend/crates/edutren-modhost/src/module_manifests.json` (68 entri termasuk 4 platform: `files`, `notifications`, `payments_gateway`, `webhooks`).

| Kategori | Jumlah | Modul (kode) |
|---|---:|---|
| Pendidikan | 18 | `academic`, `admissions`, `alumni`, `attendance`, `boarding`, `counseling`, `courses`, `discipline`, `evote`, `health`, `industry`, `permits`, `report_cards`, `student_affairs`, `students`, `tahfidz`, `teaching_modules`, `timetable` |
| Keuangan | 9 | `accounting`, `cashless_card`, `cooperative`, `expenses`, `installments`, `invoicing`, `payments`, `wallet`, `ziswaf` |
| Perguruan Tinggi | 9 | `course_registration`, `journal`, `lecturer_workload`, `lppm_activities`, `obe`, `pddikti_connector`, `quality_assurance`, `repository`, `thesis` |
| Operasional | 8 | `assets`, `front_office`, `guest_house`, `inventory`, `kiosk`, `parent_shop`, `pos`, `transport` |
| Web & Pembelajaran | 6 | `blog`, `cbt`, `elearning`, `library`, `question_bank`, `website` |
| SDM | 5 | `appraisals`, `employees`, `payroll`, `recruitment`, `time_off` |
| Tata Kelola | 4 | `approvals`, `id_cards`, `letters`, `sign` |
| Integrasi | 5 | `ai_assistant`, `dapodik_emis`, `google_workspace`, `open_api`, `whatsapp` |
| Platform (internal) | 4 | `files`, `notifications`, `payments_gateway`, `webhooks` |

## Mulai di Sini (Pengembang dan AI Agent)

- [`AGENTS.md`](../AGENTS.md): pintu masuk sesi kerja — konteks, aturan keras, urutan baca.
- [implementation-plan/](./implementation-plan/README.md): rencana menuju rilis 1.0 siap produksi — [MASTER-PLAN](./implementation-plan/00-MASTER-PLAN.md) (fase F0–F7), [TASKS](./implementation-plan/TASKS.md) (79 tugas), [PROGRESS](./implementation-plan/PROGRESS.md) (status), [DECISIONS](./implementation-plan/DECISIONS.md) (keputusan berlaku), struktur repo, standar teknis, protokol kerja agent.
- [`GUIDELINE.md`](../GUIDELINE.md): aturan mengikat dan daftar pelanggaran aktual (§15).

## Peta Dokumen

### Rujukan kebutuhan pemilik (`00 REFERENCE`) — ditulis ulang di F0.09
- [01-Alur Tambah GTK.md](./00%20REFERENCE/01-Alur%20Tambah%20GTK.md)
- [02. Alur Tambah Siswa.md](./00%20REFERENCE/02.%20Alur%20Tambah%20Siswa.md)
- [03-Kurikulum-Penilaian-BK-Rapor.md](./00%20REFERENCE/03-Kurikulum-Penilaian-BK-Rapor.md)
- [04-Perguruan-Tinggi-SIAKAD-SPMI-Repository.md](./00%20REFERENCE/04-Perguruan-Tinggi-SIAKAD-SPMI-Repository.md)
- [05-Katalog-30-Modul-dan-Rekayasa-Performa.md](./00%20REFERENCE/05-Katalog-30-Modul-dan-Rekayasa-Performa.md)
- [06-Wallet-Cashless-dan-ID-Card-Studio.md](./00%20REFERENCE/06-Wallet-Cashless-dan-ID-Card-Studio.md)

### Bisnis (`01-business`) — ditulis ulang di F0.04
- [brd.md](./01-business/brd.md): kebutuhan bisnis dan model pemakaian.
- [business-process.md](./01-business/business-process.md): alur lintas modul.
- [business-rules.md](./01-business/business-rules.md): aturan bisnis berkode (`BR-…`) yang dirujuk `rule_ref` di kode.

### Produk (`02-product`) — ditulis ulang di F0.04
- [prd.md](./02-product/prd.md), [user-personas.md](./02-product/user-personas.md), [user-stories.md](./02-product/user-stories.md), [roadmap.md](./02-product/roadmap.md).

### Kebutuhan sistem (`03-requirements`) — ditulis ulang di F0.05
- [functional-requirements.md](./03-requirements/functional-requirements.md) (`FR-…`), [non-functional-requirements.md](./03-requirements/non-functional-requirements.md) (`NFR-…`), [srs.md](./03-requirements/srs.md).

### Arsitektur (`04-architecture`) dan analisis sistem (`system-analysis`) — ditulis ulang di F0.06
- [system-architecture.md](./04-architecture/system-architecture.md), [database-design.md](./04-architecture/database-design.md), [api-design.md](./04-architecture/api-design.md).
- [system-analysis/SYSTEM_ANALYSIS.md](./system-analysis/SYSTEM_ANALYSIS.md): katalog modul, alur bisnis, model data, peran dan API, gap, kepatuhan aturan bisnis, inventaris endpoint (07, dibangkitkan), rancangan platform modul (08), manifest (09, skema di [specs/](./system-analysis/specs/README.md)), modularitas DB (10), runtime modul (11).

### Pengembangan (`05-development`) dan pengujian (`06-testing`) — ditulis ulang di F0.07
- [setup-guide.md](./05-development/setup-guide.md), [coding-standards.md](./05-development/coding-standards.md), [git-workflow.md](./05-development/git-workflow.md).
- [test-plan.md](./06-testing/test-plan.md), [test-cases.md](./06-testing/test-cases.md).

### Deployment dan operasi (`07-deployment`) — ditulis ulang di F0.08
- [infrastructure.md](./07-deployment/infrastructure.md), [deployment-guide.md](./07-deployment/deployment-guide.md), [docker-compose.md](./07-deployment/docker-compose.md), [dokploy-coolify.md](./07-deployment/dokploy-coolify.md), [ci-cd-pipeline.md](./07-deployment/ci-cd-pipeline.md), [backup-restore-runbook.md](./07-deployment/backup-restore-runbook.md), [mobile-ota-pipeline.md](./07-deployment/mobile-ota-pipeline.md), [mobile-security-review.md](./07-deployment/mobile-security-review.md).

### Spesifikasi modul (`modules`)
- [modules/README.md](./modules/README.md): indeks 64 spesifikasi modul, [standar UI & CRUD](./modules/00-standar-ui-crud.md), [konvensi API/event/DB](./modules/01-konvensi-api-event-db.md). Lampiran A tiap modul dibangkitkan `tools/analysis/gen_module_specs.py`.

### Task file (`docs/tasks/<UNIX>_<NAMA>.md`)

Catatan per pekerjaan (templat di [03-AGENT-WORKFLOW](./implementation-plan/03-AGENT-WORKFLOW.md) §7). Task file lama dihapus pada pembersihan 2026-12-19.

- [1797687566_PEMBERSIHAN_K67_DAN_RENCANA_PRODUKSI.md](./tasks/1797687566_PEMBERSIHAN_K67_DAN_RENCANA_PRODUKSI.md): pembersihan berkas dan kode yang bertentangan dengan K-67, rencana baru F0–F7 (F0.01–F0.03).
- [1797691409_GERBANG_UJI_ANDAL.md](./tasks/1797691409_GERBANG_UJI_ANDAL.md): gerbang uji andal, DB uji terpisah (F0.11).

### Dokumen akar
- [DESIGN.md](../DESIGN.md): arah visual dan arsitektur sistem.
- [GLOSARIUM.md](../GLOSARIUM.md): istilah produk, domain, database, API, dan proses.
- [GUIDELINE.md](../GUIDELINE.md): standar coding, migrasi, API, keamanan, dependency, gerbang, dan aturan dokumentasi.
