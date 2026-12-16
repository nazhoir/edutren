-- NIK menjadi identitas wajib setiap pengguna dan kunci penghubung orang
-- lintas modul. Akun lama diisi dari profil orang yang sudah tertaut.
ALTER TABLE core_users ADD COLUMN nik VARCHAR(20);

UPDATE core_users u
SET nik = p.nik
FROM core_persons p
WHERE p.id = u.person_id
  AND u.nik IS NULL
  AND p.nik ~ '^[0-9]{16}$';

-- Satu NIK hanya boleh dipakai satu akun. Akun lama tanpa NIK tetap NULL sampai
-- diperbaiki admin; endpoint pembuatan akun selalu mewajibkan NIK.
CREATE UNIQUE INDEX uq_core_users_nik ON core_users (nik) WHERE nik IS NOT NULL;

ALTER TABLE core_users
    ADD CONSTRAINT chk_core_users_nik_format
    CHECK (nik IS NULL OR nik ~ '^[0-9]{16}$');

-- Nama resmi pemilik NIK dari akun pengguna. Dipakai modul agar tidak perlu
-- mengetik ulang nama saat menautkan data hanya dengan NIK.
CREATE OR REPLACE FUNCTION postren_person_name(p_nik TEXT)
RETURNS TEXT
LANGUAGE sql
STABLE
AS $$
    SELECT full_name
    FROM core_users
    WHERE nik = p_nik
    ORDER BY created_at
    LIMIT 1
$$;
