-- K-62: tautan notifikasi persetujuan menunjuk halaman detail modul, bukan
-- rute lama `/approvals/{id}` yang tidak dilayani UI.
-- Notifikasi pembuatan dikirim ke peran penyetuju (`user_id` kosong) sehingga
-- membuka kotak masuk; notifikasi keputusan dikirim ke pemohon (`user_id`
-- terisi) sehingga membuka daftar permintaan miliknya. Hanya tautan berbentuk
-- rute lama yang diubah agar baris lain tidak tersentuh.
UPDATE core_notifications
SET link = '/modules/approvals/'
        || CASE WHEN user_id IS NULL THEN 'inbox/' ELSE 'requests/' END
        || regexp_replace(link, '^/approvals/', '')
WHERE link ~ '^/approvals/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$';
