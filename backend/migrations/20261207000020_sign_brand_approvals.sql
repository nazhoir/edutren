-- BR-GOV-02: a hash of the sealed PDF bytes lets a downloaded file be checked against
-- the registry (TC-GOV-02). sha256_hex keeps hashing the signed content.
ALTER TABLE mod_sign_documents ADD COLUMN pdf_sha256 VARCHAR(64);

CREATE OR REPLACE FUNCTION postren_block_sealed_change() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Dokumen tersegel tidak boleh dihapus (BR-GOV-02)';
    END IF;
    IF NEW.sha256_hex IS DISTINCT FROM OLD.sha256_hex
        OR NEW.pdf_bytes IS DISTINCT FROM OLD.pdf_bytes
        OR NEW.pdf_sha256 IS DISTINCT FROM OLD.pdf_sha256
        OR NEW.title IS DISTINCT FROM OLD.title
        OR NEW.signed_by IS DISTINCT FROM OLD.signed_by
        OR NEW.signed_at IS DISTINCT FROM OLD.signed_at
        OR NEW.ip_address IS DISTINCT FROM OLD.ip_address THEN
        RAISE EXCEPTION 'Isi dokumen tersegel tidak boleh diubah (BR-GOV-02)';
    END IF;
    RETURN NEW;
END $$;

-- FR-MOD-04: store build versions on the brand config.
ALTER TABLE core_mobile_brand_configs
    ADD COLUMN latest_android_version VARCHAR(20),
    ADD COLUMN latest_ios_version VARCHAR(20);

-- BR-GOV-01: approvals can be sent back for revision and restart from step one.
ALTER TABLE mod_approval_requests DROP CONSTRAINT mod_approval_requests_status_check;
ALTER TABLE mod_approval_requests
    ADD CONSTRAINT mod_approval_requests_status_check
        CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'REVISION_REQUESTED'));
