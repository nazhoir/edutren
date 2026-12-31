-- A requester can take a request back; its record must then stop waiting for a decision.
ALTER TABLE m_expenses.mod_expense_claims DROP CONSTRAINT mod_expense_claims_status_check;
ALTER TABLE m_expenses.mod_expense_claims ADD CONSTRAINT mod_expense_claims_status_check
    CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'CANCELLED', 'PAID', 'REIMBURSED_IN_PAYROLL'));
ALTER TABLE m_time_off.mod_leave_requests DROP CONSTRAINT mod_leave_requests_status_check;
ALTER TABLE m_time_off.mod_leave_requests ADD CONSTRAINT mod_leave_requests_status_check
    CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'CANCELLED'));
ALTER TABLE m_invoicing.mod_invoice_adjustments DROP CONSTRAINT mod_invoice_adjustments_status_check;
ALTER TABLE m_invoicing.mod_invoice_adjustments ADD CONSTRAINT mod_invoice_adjustments_status_check
    CHECK (status IN ('PENDING', 'APPLIED', 'REJECTED', 'CANCELLED'));
ALTER TABLE m_pos.mod_pos_void_requests DROP CONSTRAINT mod_pos_void_requests_status_check;
ALTER TABLE m_pos.mod_pos_void_requests ADD CONSTRAINT mod_pos_void_requests_status_check
    CHECK (status IN ('PENDING', 'APPLIED', 'REJECTED', 'CANCELLED'));

-- A notice for a whole role is read by each person on their own.
CREATE TABLE core_notification_reads (
    notification_id UUID NOT NULL REFERENCES core_notifications (id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES core_users (id) ON DELETE CASCADE,
    read_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (notification_id, user_id)
);

-- Set while the email of a notice waits for the daily digest.
ALTER TABLE core_notifications ADD COLUMN email_held BOOLEAN NOT NULL DEFAULT FALSE;
CREATE INDEX idx_notifications_email_held ON core_notifications (scope_id, user_id) WHERE email_held;

-- Devices an account signed in from, so a sign-in from a new one can be reported. Only a hash of
-- the device is kept. Read at sign-in, before a tenant is known, like `core_refresh_tokens`.
CREATE TABLE core_user_devices (
    user_id UUID NOT NULL REFERENCES core_users (id) ON DELETE CASCADE,
    device_hash VARCHAR(64) NOT NULL,
    label VARCHAR(80) NOT NULL,
    first_seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, device_hash)
);

INSERT INTO core_notification_templates (code, title_template, body_template) VALUES
    ('announcement.published', '{{title}}', '{{body}}'),
    ('security.password_changed', 'Kata sandi akun Anda diganti',
     'Kata sandi diganti pada {{at}}. Semua perangkat lain sudah dikeluarkan. Bila bukan Anda, segera hubungi admin lembaga.'),
    ('security.new_device', 'Akun Anda masuk dari perangkat baru',
     'Akun Anda masuk dari {{device}} pada {{at}}. Bila bukan Anda, segera ganti kata sandi.'),
    ('invoicing.due_reminder.guardian', 'Tagihan {{student}} jatuh tempo {{due_date}}',
     'Tagihan {{invoice_number}} belum lunas, sisa {{outstanding}}. Buka Tagihan anak di portal wali untuk membayar.'),
    ('boarding.permit.decided', 'Izin {{student}} {{status}}',
     '{{purpose}}, {{from}} sampai {{until}}.'),
    ('boarding.health.visited', '{{student}} berobat ke petugas kesehatan',
     'Tanggal {{date}}. {{outcome}} Hubungi pengasuh atau petugas kesehatan untuk rinciannya.'),
    ('counseling.summons.issued', '{{level}}: {{student}}',
     'Diterbitkan tanggal {{date}}. Silakan hubungi guru bimbingan konseling untuk keterangan dan waktu bertemu.'),
    ('attendance.absent.guardian', '{{student}} tidak hadir tanpa keterangan',
     'Tercatat alpa pada {{date}}. Bila ada keterangan, sampaikan kepada wali kelas atau tata usaha.'),
    ('transport.boarding.recorded', '{{student}} {{what}}', 'Tercatat pukul {{at}}.'),
    ('front_office.visitor.arrived', 'Tamu untuk Anda: {{visitor}}',
     'Keperluan: {{purpose}}. Tamu menunggu di lobi.'),
    ('parent_shop.order.updated', 'Pesanan {{order}} {{status}}',
     'Buka Toko sekolah di portal wali untuk melihat rincian pesanan Anda.')
ON CONFLICT (code) DO NOTHING;

-- A quiz takes its questions from a CBT question bank and is worked on in the exam room.
ALTER TABLE m_elearning.lms_quizzes
    ADD COLUMN bank_id UUID,
    ADD COLUMN starts_at TIMESTAMPTZ,
    ADD COLUMN ends_at TIMESTAMPTZ,
    ADD COLUMN duration_minutes SMALLINT,
    ADD COLUMN cbt_session_id UUID;

ALTER TABLE core_private_files DROP CONSTRAINT core_private_files_purpose_check;
ALTER TABLE core_private_files ADD CONSTRAINT core_private_files_purpose_check
    CHECK (purpose IN ('PERSON_DOCUMENT', 'EMPLOYEE_DOCUMENT', 'EXPENSE_RECEIPT',
                       'APPLICANT_ATTACHMENT', 'BUILDER_ASSET', 'ACADEMIC_ATTACHMENT',
                       'LETTER_ATTACHMENT', 'STUDENT_WORK'));

-- An order of the parent shop is paid when the goods are handed over.
ALTER TABLE m_parent_shop.shp_orders
    ADD COLUMN payment_method VARCHAR(16)
        CONSTRAINT shp_orders_payment_method_check CHECK (payment_method IN ('CASH', 'TRANSFER', 'QRIS')),
    ADD COLUMN paid_at TIMESTAMPTZ;

-- The candidates on the ballot; a vote names one of them.
CREATE TABLE m_evote.saf_evote_candidates (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    election_id UUID NOT NULL REFERENCES m_evote.saf_evote_elections (id) ON DELETE CASCADE,
    position SMALLINT NOT NULL,
    name VARCHAR(120) NOT NULL,
    description VARCHAR(2000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (election_id, position)
);
CREATE INDEX idx_saf_evote_candidates_scope ON m_evote.saf_evote_candidates (scope_type, scope_id, created_at);
ALTER TABLE m_evote.saf_evote_candidates ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_evote.saf_evote_candidates FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_saf_evote_candidates ON m_evote.saf_evote_candidates
    USING (edutren_scope_allowed(scope_type::text, scope_id));

-- Rows that kept an outdated status before the screens above moved it along.
SELECT set_config('app.bypass_rls', 'on', true);
UPDATE m_library.lib_circulations SET status = 'RETURNED' WHERE returned_on IS NOT NULL AND status <> 'RETURNED';
UPDATE m_assets.mod_asset_loans SET status = 'RETURNED' WHERE returned_at IS NOT NULL AND status <> 'RETURNED';
UPDATE m_assets.mod_assets a SET status = 'DAMAGED'
WHERE a.status = 'IN_USE'
  AND EXISTS (SELECT 1 FROM m_assets.mod_asset_tickets t WHERE t.asset_id = a.id AND t.status <> 'CLOSED');
UPDATE m_expenses.mod_expense_claims c SET status = 'CANCELLED'
FROM m_approvals.mod_approval_requests r
WHERE r.id = c.approval_id AND r.status = 'CANCELLED' AND c.status = 'PENDING';
UPDATE m_time_off.mod_leave_requests l SET status = 'CANCELLED'
FROM m_approvals.mod_approval_requests r
WHERE r.id = l.approval_id AND r.status = 'CANCELLED' AND l.status = 'PENDING';
-- An election that opened without candidates cannot take a vote; it goes back to being prepared.
UPDATE m_evote.saf_evote_elections e SET status = 'DRAFT'
WHERE e.status = 'OPEN'
  AND NOT EXISTS (SELECT 1 FROM m_evote.saf_evote_ballots b WHERE b.election_id = e.id);

-- The app now runs its sessions in Indonesian time, so `CURRENT_DATE` is the day users see. The
-- monthly audit partitions were cut at midnight UTC and must keep touching each other.
ALTER FUNCTION edutren_ensure_audit_partitions(integer) SET timezone = 'UTC';
