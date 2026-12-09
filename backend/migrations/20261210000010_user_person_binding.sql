-- T-016: ikatan wali -> siswa. Identitas pelaku di endpoint swalayan diambil dari
-- core_users.person_id (lewat token), bukan dari body permintaan.
CREATE TABLE core_guardianships (
    guardian_person_id UUID NOT NULL REFERENCES core_persons(id) ON DELETE CASCADE,
    student_person_id UUID NOT NULL REFERENCES core_persons(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (guardian_person_id, student_person_id),
    CONSTRAINT chk_guardianship_distinct CHECK (guardian_person_id <> student_person_id)
);

CREATE INDEX idx_guardianships_student ON core_guardianships (student_person_id);
