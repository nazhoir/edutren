# F2.05 — Satu akun banyak peran: uji alur lintas konteks

- **Status**: SEBAGIAN. Uji tenant untuk pindah konteks selesai. Kriteria selesai juga menuntut uji E2E (F5.02) yang belum ada.
- **Waktu**: 2026-12-20T18:00:00+07:00
- **Pelaksana**: Claude (AI agent)
- **Dependensi**: F0.11 (DONE).

## Yang diuji
`backend/tests/tenant/tests/multi_context.rs`, memakai router HTTP sungguhan (`/api/v1/auth`) dan basis data:

1. `satu_akun_pindah_konteks_tanpa_login_ulang`: satu akun dengan empat keanggotaan aktif (admin Yayasan,
   guru di lembaga A, wali murid di lembaga B, pegawai di lembaga C) dan satu nonaktif.
   - `POST /auth/switch-context` mengembalikan daftar konteks berisi empat entri, tanpa yang nonaktif.
   - Setiap pindah menerbitkan token baru tanpa login ulang; klaim JWT (`institution_id`, `foundation_id`,
     `role_code`) sesuai konteks yang dipilih. Admin Yayasan menghasilkan konteks tanpa lembaga.
2. `pindah_ke_keanggotaan_orang_lain_atau_nonaktif_ditolak`: keanggotaan milik akun lain, keanggotaan nonaktif, dan
   keanggotaan milik akun ini yang dipakai akun lain ditolak dengan `403 CONTEXT_NOT_ACCESSIBLE`.

## Perintah dan hasil
| Perintah | Hasil |
|---|---|
| `infra/dev-test.sh cargo test -p edutren-tenant-tests --test multi_context` | 2 lulus |
| peran produksi (`edutren_app` + `edutren_migrator`), perintah yang sama | 2 lulus |
| `cargo fmt --all -- --check` | OK |
| `cargo clippy --workspace --all-targets -- -D warnings` | OK |

## Sisa
1. **Uji E2E** (F5.02): pindah konteks di browser atau aplikasi belum diuji ujung-ke-ujung.
2. **Peran kustom** belum diuji lintas konteks; izin efektif dari `permissions` pada token baru belum diverifikasi.
3. **Portal guru/wali/siswa**: UI yang menampilkan konteks aktif belum diperiksa di sini.
