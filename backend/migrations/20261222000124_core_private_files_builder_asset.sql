-- Core private files: allow BUILDER_ASSET purpose so letter & ID card image assets
-- can be stored via storage_bridge (S3/R2 or private local disk) instead of inline base64 DB rows.

ALTER TABLE core_private_files
    DROP CONSTRAINT IF EXISTS core_private_files_purpose_check;

ALTER TABLE core_private_files
    ADD CONSTRAINT core_private_files_purpose_check
        CHECK (purpose IN (
            'PERSON_DOCUMENT',
            'EMPLOYEE_DOCUMENT',
            'EXPENSE_RECEIPT',
            'APPLICANT_ATTACHMENT',
            'BUILDER_ASSET'
        ));
