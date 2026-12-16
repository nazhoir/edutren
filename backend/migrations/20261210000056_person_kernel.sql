-- T-223/T-102: kernel orang. Peran orang per ruang kerja, penjaminan
-- `person_id` pada baris siswa/pegawai (termasuk penulisan lewat /rows), dan
-- aliran pembaruan identitas ke `core_persons`.
--
-- K-22: profil dimiliki ruang kerja tempat orang terdaftar; identitas lintas
-- lembaga ditautkan lewat `core_person_links` (T-255), bukan penggabungan
-- otomatis. Karena itu kunci unik `core_persons` tetap per pemilik.

CREATE TABLE core_person_roles (
    id UUID PRIMARY KEY,
    person_id UUID NOT NULL REFERENCES core_persons (id) ON DELETE CASCADE,
    role VARCHAR(16) NOT NULL
        CHECK (role IN ('STUDENT', 'EMPLOYEE', 'GUARDIAN', 'ALUMNI')),
    scope_type VARCHAR(20) NOT NULL
        CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    organization_unit VARCHAR(120),
    valid_from DATE NOT NULL DEFAULT CURRENT_DATE,
    valid_to DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (valid_to IS NULL OR valid_to >= valid_from)
);

-- Satu peran aktif per orang per ruang kerja; riwayat (valid_to terisi) boleh
-- berulang.
CREATE UNIQUE INDEX uq_person_roles_active
    ON core_person_roles (person_id, role, scope_id)
    WHERE valid_to IS NULL;
CREATE INDEX idx_person_roles_person ON core_person_roles (person_id);
CREATE INDEX idx_person_roles_scope ON core_person_roles (scope_type, scope_id);

ALTER TABLE core_person_roles ENABLE ROW LEVEL SECURITY;
ALTER TABLE core_person_roles FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_person_roles ON core_person_roles
    USING (postren_scope_allowed(scope_type, scope_id));

-- Backfill `person_id` untuk baris lama. `postren_ensure_person` memakai NIK +
-- ruang kerja, sesuai kunci unik `core_persons`. Baris dengan `scope_id` yang
-- tidak lagi ada di `core_institutions`/`core_foundations` (sisa impor/uji)
-- dilewati: membuat profil tanpa pemilik akan tak terlihat oleh tenant mana pun.
UPDATE mod_students s
SET person_id = postren_ensure_person(
    gen_random_uuid(),
    CASE WHEN s.scope_type = 'FOUNDATION'
              AND EXISTS (SELECT 1 FROM core_foundations f WHERE f.id = s.scope_id)
         THEN s.scope_id END,
    CASE WHEN s.scope_type = 'INSTITUTION'
              AND EXISTS (SELECT 1 FROM core_institutions i WHERE i.id = s.scope_id)
         THEN s.scope_id END,
    s.nik, s.full_name, s.birth_date, s.birth_place, s.gender
)
WHERE s.person_id IS NULL;

UPDATE mod_employees e
SET person_id = postren_ensure_person(
    gen_random_uuid(),
    CASE WHEN e.scope_type = 'FOUNDATION'
              AND EXISTS (SELECT 1 FROM core_foundations f WHERE f.id = e.scope_id)
         THEN e.scope_id END,
    CASE WHEN e.scope_type = 'INSTITUTION'
              AND EXISTS (SELECT 1 FROM core_institutions i WHERE i.id = e.scope_id)
         THEN e.scope_id END,
    e.nik, e.full_name, e.birth_date, e.birth_place, e.gender
)
WHERE e.person_id IS NULL;

-- Pelamar boleh belum punya NIK/tanggal lahir; hanya yang lengkap yang ditautkan.
UPDATE mod_applicants a
SET person_id = postren_ensure_person(
    gen_random_uuid(),
    CASE WHEN a.scope_type = 'FOUNDATION'
              AND EXISTS (SELECT 1 FROM core_foundations f WHERE f.id = a.scope_id)
         THEN a.scope_id END,
    CASE WHEN a.scope_type = 'INSTITUTION'
              AND EXISTS (SELECT 1 FROM core_institutions i WHERE i.id = a.scope_id)
         THEN a.scope_id END,
    a.nik, a.full_name, a.birth_date, a.birth_place, a.gender
)
WHERE a.person_id IS NULL
  AND a.nik IS NOT NULL
  AND a.birth_date IS NOT NULL;

-- `person_id` sengaja belum NOT NULL: baris lama dengan ruang kerja yang sudah
-- tidak ada tidak dapat diberi profil ber-RLS. Setelah profil data bersih di
-- produksi, kolom dijadikan NOT NULL (sisa T-223).

-- Penulisan baru (termasuk jalur generik /rows) selalu mendapat person_id bila
-- ruang kerjanya sah; bila tidak, baris tetap ditulis tanpa profil (perilaku
-- lama) agar impor/uji dengan ruang kerja fiktif tidak gagal.
CREATE OR REPLACE FUNCTION postren_fill_person() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.person_id IS NULL
       AND (EXISTS (SELECT 1 FROM core_institutions i WHERE i.id = NEW.scope_id)
            OR EXISTS (SELECT 1 FROM core_foundations f WHERE f.id = NEW.scope_id))
    THEN
        NEW.person_id := postren_ensure_person(
            gen_random_uuid(),
            CASE WHEN NEW.scope_type = 'FOUNDATION' THEN NEW.scope_id END,
            CASE WHEN NEW.scope_type = 'INSTITUTION' THEN NEW.scope_id END,
            NEW.nik, NEW.full_name, NEW.birth_date, NEW.birth_place, NEW.gender);
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER trg_students_person_fill BEFORE INSERT ON mod_students
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person();
CREATE TRIGGER trg_employees_person_fill BEFORE INSERT ON mod_employees
    FOR EACH ROW EXECUTE FUNCTION postren_fill_person();

-- T-102: pembaruan identitas di modul mengalir ke profil orang.
CREATE OR REPLACE FUNCTION postren_sync_person_identity() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    UPDATE core_persons
    SET full_name = NEW.full_name,
        birth_date = NEW.birth_date,
        birth_place = NEW.birth_place,
        gender = NEW.gender,
        updated_at = NOW()
    WHERE id = NEW.person_id
      AND (full_name IS DISTINCT FROM NEW.full_name
        OR birth_date IS DISTINCT FROM NEW.birth_date
        OR birth_place IS DISTINCT FROM NEW.birth_place
        OR gender IS DISTINCT FROM NEW.gender);
    RETURN NEW;
END $$;

CREATE TRIGGER trg_students_person_sync
    AFTER UPDATE OF full_name, birth_date, birth_place, gender ON mod_students
    FOR EACH ROW EXECUTE FUNCTION postren_sync_person_identity();
CREATE TRIGGER trg_employees_person_sync
    AFTER UPDATE OF full_name, birth_date, birth_place, gender ON mod_employees
    FOR EACH ROW EXECUTE FUNCTION postren_sync_person_identity();

-- Satu orang dapat memiliki beberapa peran; peran dicatat dari baris modul.
-- shortcut: perubahan scope_type/scope_id tanpa perubahan person_id tidak
-- menutup peran lama, tutup lewat T-222 saat kolom student_id/employee_id diganti.
CREATE OR REPLACE FUNCTION postren_record_person_role() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.person_id IS NOT NULL THEN
        INSERT INTO core_person_roles (id, person_id, role, scope_type, scope_id)
        VALUES (gen_random_uuid(), NEW.person_id, TG_ARGV[0], NEW.scope_type, NEW.scope_id)
        ON CONFLICT DO NOTHING;
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER trg_students_person_role
    AFTER INSERT OR UPDATE OF person_id ON mod_students
    FOR EACH ROW EXECUTE FUNCTION postren_record_person_role('STUDENT');
CREATE TRIGGER trg_employees_person_role
    AFTER INSERT OR UPDATE OF person_id ON mod_employees
    FOR EACH ROW EXECUTE FUNCTION postren_record_person_role('EMPLOYEE');

INSERT INTO core_person_roles (id, person_id, role, scope_type, scope_id, valid_from)
SELECT gen_random_uuid(), s.person_id, 'STUDENT', s.scope_type, s.scope_id, s.created_at::date
FROM mod_students s
WHERE s.person_id IS NOT NULL
ON CONFLICT DO NOTHING;

INSERT INTO core_person_roles (id, person_id, role, scope_type, scope_id, valid_from)
SELECT gen_random_uuid(), e.person_id, 'EMPLOYEE', e.scope_type, e.scope_id, e.created_at::date
FROM mod_employees e
WHERE e.person_id IS NOT NULL
ON CONFLICT DO NOTHING;
