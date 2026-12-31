-- Akun ditautkan sendiri ke data orangnya. Sebelumnya core_users.person_id hanya diisi untuk
-- pendaftar SPMB yang diterima, sehingga pegawai yang diundang admin melihat "Akun belum
-- terhubung ke data orang" di Presensi saya, cuti, dan slip gaji.
SELECT set_config('app.bypass_rls', 'on', true);

-- NIK yang sama, di Yayasan atau lembaga tempat akun itu punya peran. Peran pendaftar SPMB tidak
-- dihitung: NIK-nya diketik sendiri oleh pendaftar dan belum diperiksa siapa pun.
CREATE FUNCTION edutren_link_account_person(p_user UUID) RETURNS VOID
LANGUAGE plpgsql AS $$
DECLARE
    bypass TEXT := COALESCE(current_setting('app.bypass_rls', true), '');
BEGIN
    -- Orang dan keanggotaan dibaca lintas lembaga satu Yayasan, lalu setelan dikembalikan.
    PERFORM set_config('app.bypass_rls', 'on', true);
    UPDATE core_users u
    SET person_id = found.person_id, updated_at = NOW()
    FROM (
        SELECT p.id AS person_id
        FROM core_users a
        JOIN core_context_memberships m ON m.user_id = a.id
        LEFT JOIN core_institutions i ON i.id = m.institution_id
        JOIN core_persons p ON p.nik = a.nik AND p.deleted_at IS NULL
        LEFT JOIN core_institutions o ON o.id = p.owner_institution_id
        WHERE a.id = p_user AND a.person_id IS NULL AND a.nik IS NOT NULL
          AND m.is_active AND m.role_code <> 'PPDB_APPLICANT'
          AND (p.owner_institution_id = m.institution_id
               OR COALESCE(p.owner_foundation_id, o.foundation_id)
                  = COALESCE(m.foundation_id, i.foundation_id))
        ORDER BY (p.owner_foundation_id IS NOT NULL) DESC, p.created_at, p.id
        LIMIT 1
    ) found
    WHERE u.id = p_user AND u.person_id IS NULL;
    PERFORM set_config('app.bypass_rls', bypass, true);
END $$;

CREATE FUNCTION edutren_link_account_trigger() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    account UUID;
BEGIN
    IF TG_TABLE_NAME = 'core_context_memberships' THEN
        PERFORM edutren_link_account_person(NEW.user_id);
    ELSIF TG_TABLE_NAME = 'core_users' THEN
        PERFORM edutren_link_account_person(NEW.id);
    ELSE
        SELECT id INTO account FROM core_users WHERE nik = NEW.nik AND person_id IS NULL;
        IF account IS NOT NULL THEN
            PERFORM edutren_link_account_person(account);
        END IF;
    END IF;
    RETURN NULL;
END $$;

CREATE TRIGGER trg_core_context_memberships_link_person
    AFTER INSERT OR UPDATE OF is_active, role_code ON core_context_memberships
    FOR EACH ROW WHEN (NEW.is_active) EXECUTE FUNCTION edutren_link_account_trigger();
CREATE TRIGGER trg_core_users_link_person
    AFTER UPDATE OF nik ON core_users
    FOR EACH ROW WHEN (NEW.nik IS NOT NULL AND NEW.person_id IS NULL)
    EXECUTE FUNCTION edutren_link_account_trigger();
CREATE TRIGGER trg_core_persons_link_account
    AFTER INSERT OR UPDATE OF nik ON core_persons
    FOR EACH ROW EXECUTE FUNCTION edutren_link_account_trigger();

DO $$
DECLARE
    account UUID;
BEGIN
    FOR account IN SELECT id FROM core_users WHERE person_id IS NULL AND nik IS NOT NULL LOOP
        PERFORM edutren_link_account_person(account);
    END LOOP;
END $$;
