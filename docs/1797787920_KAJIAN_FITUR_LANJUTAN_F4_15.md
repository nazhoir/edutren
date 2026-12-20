# F4.15 — Kajian absensi wajah, CBT LAN luring, dan AI penyusun perangkat ajar

- **Status**: SELESAI untuk kajian; keputusan menunggu pemilik (K-70, K-71, K-72 berstatus REKOMENDASI di `DECISIONS.md`).
- **Waktu**: 2026-12-21T00:32:00+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F4.15. Kriteria: tiga keputusan tercatat di DECISIONS.md; setiap keputusan lanjut punya tugas baru.

## Matriks kajian
| Fitur | Kondisi kode | Biaya | Risiko utama | Rekomendasi |
|---|---|---|---|---|
| Absensi wajah | `services/face-recognition`: embedding wajah disimpan di server (BYTEA), 4 uji. ONNX tidak ada di repo. | Model + lisensi, kamera, DPIA | Bertentangan dengan K-68 dan D-07; data biometrik spesifik | **Tunda** (K-70) |
| CBT mode LAN | `services/cbt-lan-node`: logika token, jam, penggabungan (3 uji). `mod-cbt` mode `LAN_SYNC`. Paket terenkripsi (F-12) dan transport belum ada. | Menengah | Kecurangan luring; keamanan paket; jam node | **Lanjut bertahap** (K-71) |
| Generator AI perangkat ajar | `mod-teaching-modules` tanpa kode generator (F-07 Belum). Tidak ada penyedia. | Biaya per pemakaian | Data dikirim ke pihak ketiga; tanpa penyedia yang dipilih | **Tunda** (K-72) |

## Temuan
- `face-recognition` menyimpan embedding di server, padahal K-68 memutuskan server tidak menyimpan template biometrik. Ini bukan jalur produksi, tetapi kode itu harus dikeluarkan atau diubah sebelum dipasang.
- `cbt-lan-node` dan `mod-cbt` sudah punya logika sisi server, tetapi belum ada alur luring yang bisa dipakai end-to-end.
- Tidak ada integrasi penyedia AI di seluruh backend (`api.anthropic`, `api.openai`, ONNX tidak ditemukan di kode modul).

## Perubahan
- `docs/implementation-plan/DECISIONS.md`: baris ringkasan K-70, K-71, K-72 dan bagian G dengan rincian ketiganya.
- Tidak ada perubahan kode.

## Tugas lanjutan (dibuat setelah keputusan pemilik)
- Jika K-71 disetujui: tugas baru untuk F-12 (paket terenkripsi) dan transport node. Belum dibuat di TASKS.md.
- Jika K-70 dibatalkan dari tunda: tugas baru DPIA dan pencocokan di perangkat. Belum dibuat.
- K-72: belum ada tugas sampai penyedia dipilih.
