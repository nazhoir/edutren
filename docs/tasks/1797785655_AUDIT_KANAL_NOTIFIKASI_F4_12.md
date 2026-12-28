# F4.12 — Audit kanal notifikasi produksi (email, push, WhatsApp)

- **Status**: SEBAGIAN (audit). Mekanisme outbox dengan retry dan dead-letter ada dan diuji di DB. Kriteria selesai belum terpenuhi: push tidak sesuai dengan token mobile (Expo), dead-letter tidak terlihat di UI admin, dan uji kirim lewat penyedia uji belum ada.
- **Waktu**: 2026-12-20T23:54:15+07:00
- **Dasar**: `docs/implementation-plan/TASKS.md` F4.12 — email (SMTP), push (Expo), WhatsApp (penyedia diputuskan pemilik) lewat outbox dengan retry dan dead-letter; preferensi pengguna. Kriteria: uji kirim lewat penyedia uji; kegagalan masuk dead-letter dan terlihat di UI admin.

## Matriks kanal vs kode
| Kanal | Adapter | Konfigurasi | Status |
|---|---|---|---|
| Email (SMTP) | `bins/edutren-server/src/notifications.rs` `send_email` (lettre, STARTTLS/relay 465) | `SMTP_HOST`, `SMTP_PORT`, `SMTP_USERNAME`, `SMTP_PASSWORD`, `SMTP_FROM` | Ada. Bila `SMTP_HOST` kosong, dilewati dan dianggap sukses. |
| Push | `send_push` (HTTP ke `fcm.googleapis.com/fcm/send`) | `fcm_server_key` | **Tidak sesuai** (lihat temuan 1). Bila kosong dilewati dan dianggap sukses. |
| WhatsApp | tidak ada | — | Belum (penyedia belum diputuskan; F4.12 menunggu keputusan pemilik). Tidak ada di enum `Channel`. |
| Retry & dead-letter | `edutren-core/src/outbox.rs`: `MAX_ATTEMPTS = 5`, backoff eksponensial, status `FAILED` | — | Ada. Diuji: `backend/tests/tenant/tests/outbox.rs` (`repeated_failures_end_in_dead_letter`). |
| Preferensi pengguna | `GET/PUT /notifications/preferences`, UI di `LiveNotifications.svelte` | — | Ada. |

## Temuan
1. **Push tidak bisa mengirim ke perangkat mobile.** `frontend/apps/mobile/lib/push.ts` mendaftarkan `Notifications.getExpoPushTokenAsync()` (token Expo). Server mengirim ke `fcm.googleapis.com/fcm/send` (API FCM legacy). Token Expo bukan token FCM, dan API FCM legacy sudah dihentikan Google, jadi push tidak akan sampai. Ini dari pembacaan kode; belum diuji dengan pengiriman nyata.
2. **Kegagalan konfigurasi dianggap sukses.** Bila `SMTP_HOST` atau `fcm_server_key` kosong, `deliver` mengembalikan `Ok` dan outbox menandai event selesai. Tidak ada dead-letter dan tidak ada yang terlihat. Ini disengaja untuk instalasi tanpa kanal, tetapi berarti notifikasi hilang tanpa jejak.
3. **Dead-letter tidak terlihat di UI admin.** Status `FAILED` di `core_integration_outbox` tidak ditampilkan di web (tidak ada halaman outbox). `queue_depth` didefinisikan di `outbox.rs` tetapi tidak dipakai di luar modul itu. Kriteria "terlihat di UI admin" belum terpenuhi.
4. **Uji kirim lewat penyedia uji belum ada.** Tidak ada penyedia uji (mis. SMTP palsu atau server FCM tiruan) di `backend/tests`. Uji outbox hanya menguji status di DB.

## Yang sudah benar
- Alamat email penerima disamarkan di log (`mask_email`).
- Retry dan dead-letter diuji dan sesuai dengan spesifikasi (lima percobaan lalu `FAILED`).
- Preferensi kanal dan UI-nya ada.

## Perubahan
- Tidak ada perubahan kode. Gerbang `check_plan.py` dijalankan setelah entri log.

## Belum / keputusan
- Keputusan pemilik: (a) penyedia WhatsApp, (b) apakah push memakai Expo Push API (sesuai F4.12) dan mengganti FCM legacy, (c) apakah konfigurasi kanal kosong harus menjadi galat yang masuk dead-letter, bukan sukses diam-diam.
- Implementasi: Expo Push adapter, dead-letter view di UI admin, dan penyedia uji untuk email dan push.
- Uji nyata: kirim email lewat SMTP uji dan push lewat Expo ke perangkat uji. Ini butuh kredensial penyedia yang tidak ada di lingkungan ini.
