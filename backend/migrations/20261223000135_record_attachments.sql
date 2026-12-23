-- Files attached to academic records and incoming letters use the private storage as well.
ALTER TABLE core_private_files
    DROP CONSTRAINT IF EXISTS core_private_files_purpose_check;

ALTER TABLE core_private_files
    ADD CONSTRAINT core_private_files_purpose_check
        CHECK (purpose IN (
            'PERSON_DOCUMENT',
            'EMPLOYEE_DOCUMENT',
            'EXPENSE_RECEIPT',
            'APPLICANT_ATTACHMENT',
            'BUILDER_ASSET',
            'ACADEMIC_ATTACHMENT',
            'LETTER_ATTACHMENT'
        ));
