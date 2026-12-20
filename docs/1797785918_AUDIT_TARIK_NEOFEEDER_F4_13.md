# F4.13 — Audit tarik Neo Feeder dan Local Bridge

- **Status**: BELUM (audit). Tarik data (PULL), pra-validasi sesuai aturan PDDIKTI yang dipakai modul, dan agen jembatan LAN/VPN belum ada. Tidak ada uji terhadap tiruan Feeder. Kriteria selesai tidak tercapai.
- **Waktu**: 2026-12-20T23:58:38+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F4.13 — tarik tabel referensi dan entitas; pra-validasi lengkap; agen jembatan terenkripsi bila Feeder hanya di LAN/VPN. Kriteria: uji tarik dan dorong lulus terhadap tiruan Feeder; daftar baris bermasalah tampil; token tidak tercetak.

## Temuan
1. **PULL belum berfungsi, tetapi tampak tersedia.** `POST /pddikti/jobs` menerima `direction = PULL` (`mod-pddikti/src/lib.rs`, `allowed(..., &["PUSH", "PULL"])`). Namun `dispatch_job` menolak setiap job selain PUSH dengan `PDDIKTI_PUSH_ONLY`. Tidak ada jalur tarik dari Feeder.
2. **Tidak ada tarik tabel referensi.** Wilayah, agama, PT asal, dan prodi tidak diambil dari Feeder.
3. **Pra-validasi hanya cek baris kosong.** `preflight_rows` hanya memastikan setiap baris adalah objek tidak kosong. Logika pra-validasi dengan pemetaan (`preflight`, `resolve`, `parse_errors`, `retryable`) ada di `services/neofeeder-bridge`, tetapi crate itu **tidak** menjadi dependensi `mod-pddikti` (`Cargo.toml` modul tidak menyebutnya). Kode itu tidak dipakai di jalur produksi.
4. **Agen jembatan tidak ada.** `services/neofeeder-bridge` hanya pustaka (`src/lib.rs`, tanpa binary dan tanpa transport). Server mengirim langsung ke `endpoint_url` dengan token yang didekripsi (`dispatch_job`). Tidak ada agen di LAN/VPN dan tidak ada transport terenkripsi ke agen.
5. **Kunci enkripsi token diturunkan dari `jwt_access_secret`.** `encrypt_token` dan `decrypt_token` memakai `state.config.jwt_access_secret`. Mengganti secret JWT membuat token tersimpan tidak bisa didekripsi. Ini perlu kunci terpisah sebelum agen jembatan dibangun.
6. **Tidak ada tiruan Feeder di uji.** `backend/tests` hanya menyebut `pddikti` di `module_registry.rs`. Uji yang ada untuk modul ini hanya `encrypts_and_decrypts_tokens`, `preflight_flags_empty_rows`, `parses_csv_with_consistent_columns`, dan `dispatch_never_reaches_internal_addresses` (SSRF).
7. **Dokumen modul melebih-lebihkan.** `docs/modules/pddikti_connector.md` F-03 menulis "PUSH/PULL ... Ada" dan baris 19 "job PUSH/PULL ... kirim (dispatch) ke bridge". Pada kenyataannya PULL tidak bisa dikirim. Perbaikan dokumen belum dilakukan di audit ini.

## Yang sudah benar
- Token bridge tidak dikembalikan di respons konfigurasi (`ConfigRow` tidak memuat token).
- Galat per baris disimpan di job (`errors`), sehingga daftar baris bermasalah bisa tampil di UI.
- Dispatch hanya untuk job PUSH yang lolos pre-flight dan konfigurasi aktif.

## Perubahan
- Tidak ada perubahan kode atau dokumen modul.

## Belum / keputusan
- Keputusan pemilik: (a) apakah Feeder bisa dijangkau langsung dari server gateway, atau harus lewat agen jembatan di LAN/VPN, (b) daftar tabel referensi yang wajib ditarik, (c) kunci terpisah untuk enkripsi token.
- Implementasi: jalur PULL dan tiruan Feeder untuk uji, pemakaian `neofeeder-bridge` di `mod-pddikti` atau penghapusan logika yang tidak dipakai, dan agen jembatan bila diperlukan.
