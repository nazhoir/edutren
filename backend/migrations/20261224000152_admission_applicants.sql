-- Online admission: an application belongs to the account that sent it, and becomes a student.
ALTER TABLE m_students.ppdb_applications
    ADD COLUMN applicant_user_id UUID REFERENCES core_users (id) ON DELETE SET NULL,
    ADD COLUMN enrolled_student_id UUID REFERENCES m_students.mod_students (id) ON DELETE SET NULL;

-- One application per account and institution.
CREATE UNIQUE INDEX uq_ppdb_applications_applicant
    ON m_students.ppdb_applications (scope_id, applicant_user_id)
    WHERE applicant_user_id IS NOT NULL;

INSERT INTO core_notification_templates (code, title_template, body_template) VALUES
    (
        'admission.status.changed',
        'Status pendaftaran: {{status}}',
        'Pendaftaran {{number}} atas nama {{name}} sekarang berstatus {{status}}. {{next}}'
    )
ON CONFLICT (code) DO NOTHING;
