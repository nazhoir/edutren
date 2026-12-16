# Alur Kerja Git & Konvensi Rilis (Git Workflow) - Edutren

Dokumen ini mengatur strategi percabangan, format pesan komit di seluruh modul, aturan migrasi database, serta alur rilis Web dan Mobile (termasuk *Custom Branding*).

---

## 1. Strategi Percabangan

Edutren menerapkan alur **Trunk-Based Terkendali** dengan `main` sebagai cabang utama yang selalu siap rilis, didampingi cabang fitur pendek:
- `feat/<cakupan>-<ringkasan>` (contoh: `feat/sign-pdf-sealing`, `feat/pos-inventory-hook`, `feat/mobile-expenses-camera`)
- `fix/<cakupan>-<ringkasan>` (contoh: `fix/time-off-quota-leap-year`)
- `refactor/<cakupan>-<ringkasan>`
- `docs/<ringkasan>`
- `chore/<cakupan>-<ringkasan>`

---

## 2. Konvensi Pesan Commit (Conventional Commits)

Format wajib: `<tipe>(<cakupan>): <deskripsi singkat imperatif>`

### Cakupan (`<cakupan>`) Resmi Monorepo:
- **Core & Platform:** `core`, `auth`, `org`, `apps-registry`, `entitlement`
- **Modul ERP (Ala Odoo):** `accounting`, `invoicing`, `expenses`, `pos`, `inventory`, `employees`, `recruitment`, `time-off`, `payroll`, `appraisals`, `approvals`, `sign`, `website`, `blog`, `elearning`
- **Modul Pendidikan & Pesantren:** `students`, `attendance`, `academic`, `boarding`
- **Client & Infrastruktur:** `web`, `mobile`, `whitelabel`, `api-client`, `infra`, `ci`, `docs`

---

## 3. Aturan Migrasi Database Modular

1. Seluruh migrasi SQLx disimpan berurutan di `backend/migrations/` dan bersifat *idempotent/forward-compatible* (file migrasi yang sudah masuk `main` pantang diedit ulang).
2. Pemasangan atau penonaktifan modul oleh pengguna melalui menu **Apps** hanya mengubah state pada tabel `core_workspace_modules`, **bukan** menjalankan `DROP TABLE` di produksi, sehingga pengaktifan kembali modul di masa depan berlangsung instan dan aman.

---

## 4. Manajemen Rilis Web, Mobile Resmi, & *Custom Branding*

1. **Backend & Desktop Web (`vX.Y.Z`):** Mengikuti *Semantic Versioning* melalui Git Tag yang memicu build Docker image `edutren-api` dan `edutren-web`.
2. **Aplikasi Mobile Android & iOS (`apps/mobile`):**
   - **Perubahan JavaScript/UI Murni (Tanpa Perubahan Modul Native):** Dapat dikirimkan dengan cepat melalui **EAS Update (OTA)** sesuai saluran versi runtime (`runtimeVersion`) yang kompatibel, baik untuk aplikasi resmi *Edutren Mobile* maupun seluruh aplikasi *Custom Branding* klien aktif.
   - **Perubahan SDK Expo / Kode Native Baru:** Memicu pipeline kompilasi binary baru (`.aab` untuk Google Play dan `.ipa` untuk App Store Connect) secara terjadwal.
3. **Kontrak Kompatibilitas Mundur API untuk Mobile:** Karena pengguna ponsel tidak selalu memperbarui aplikasi di Play Store/App Store pada hari yang sama, perubahan pada `/api/v1` wajib menjaga kompatibilitas mundur minimal selama **2 versi minor mobile sebelumnya**.
