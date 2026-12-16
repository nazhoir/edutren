-- Jalur CRUD generik dapat menahan perubahan sebagai permintaan approval
-- (`mod_approval_policies`). Indeks ini mencegah perubahan yang sama mengantre dua kali
-- selagi masih PENDING; setelah diputuskan, pengajuan baru boleh dibuat lagi.

CREATE UNIQUE INDEX IF NOT EXISTS uq_approval_requests_pending_change
    ON mod_approval_requests (scope_id, feature_key, action, entity_id)
    WHERE status = 'PENDING' AND feature_key IS NOT NULL AND payload IS NOT NULL;
