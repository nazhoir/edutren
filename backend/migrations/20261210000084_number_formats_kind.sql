-- K-51: penomoran per jenis dokumen. Kolom `kind` (mis. UNDANGAN untuk subjek LETTER)
-- menjadi bagian kunci format: (scope_id, subject, kind) dengan `kind IS NULL` sebagai
-- format bawaan subjek. Subjek baru: INVOICE, JOURNAL, POS_SALE.

ALTER TABLE core_number_formats
    ADD COLUMN IF NOT EXISTS kind VARCHAR(40);

ALTER TABLE core_number_formats
    DROP CONSTRAINT IF EXISTS core_number_formats_subject_check;

ALTER TABLE core_number_formats
    ADD CONSTRAINT core_number_formats_subject_check CHECK (subject IN (
        'FOUNDATION_PERSON', 'STUDENT', 'EMPLOYEE', 'LETTER', 'CERTIFICATE', 'TRANSFER',
        'INVOICE', 'JOURNAL', 'POS_SALE'
    ));

ALTER TABLE core_number_formats
    DROP CONSTRAINT IF EXISTS core_number_formats_scope_id_subject_key;

CREATE UNIQUE INDEX IF NOT EXISTS uq_number_formats_scope_subject_kind
    ON core_number_formats (scope_id, subject, COALESCE(kind, ''));

COMMENT ON COLUMN core_number_formats.kind IS
    'Jenis dokumen di dalam subjek (K-51); NULL = format bawaan subjek.';
