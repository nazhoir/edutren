-- T-030/T-034: antrean outbox tahan lama dan pembatalan approval.
-- Outbox tidak ber-RLS (tabel infrastruktur lintas tenant); handler modul
-- berjalan dengan konteks tenant dari payload event.

ALTER TABLE core_integration_outbox
    ADD COLUMN IF NOT EXISTS attempts INTEGER NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    ADD COLUMN IF NOT EXISTS last_error TEXT,
    ADD COLUMN IF NOT EXISTS locked_at TIMESTAMPTZ;

-- Penjadwalan ulang memakai `next_attempt_at`, bukan `created_at`.
CREATE INDEX IF NOT EXISTS idx_integration_outbox_ready
    ON core_integration_outbox (next_attempt_at)
    WHERE status = 'PENDING';

ALTER TABLE mod_approval_requests DROP CONSTRAINT IF EXISTS mod_approval_requests_status_check;
ALTER TABLE mod_approval_requests
    ADD CONSTRAINT mod_approval_requests_status_check
        CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'REVISION_REQUESTED', 'CANCELLED'));

-- T-035: cuti terhubung ke permintaan approval kategori LEAVE.
ALTER TABLE mod_leave_requests
    ADD COLUMN IF NOT EXISTS approval_id UUID REFERENCES mod_approval_requests(id);

-- T-031/BR-HR-02: SK yang terbit dari approval SK_REVIEW dicatat pada pegawai.
ALTER TABLE mod_employees
    ADD COLUMN IF NOT EXISTS sk_letter_id UUID REFERENCES mod_letters(id),
    ADD COLUMN IF NOT EXISTS sk_issued_at TIMESTAMPTZ;
