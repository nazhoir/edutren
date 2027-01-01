-- Updates started from the web (K-124): who asked for which version, and how it ended. One row
-- per server-wide update, not per workspace, so it has no scope and no RLS; only the superadmin
-- endpoints read it.
CREATE TABLE core_update_runs (
    id UUID PRIMARY KEY,
    method VARCHAR(16) NOT NULL CHECK (method IN ('SYSTEMD', 'WEBHOOK')),
    from_version VARCHAR(64) NOT NULL,
    target_version VARCHAR(64) NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'RUNNING' CHECK (status IN ('RUNNING', 'SUCCEEDED', 'FAILED')),
    message TEXT,
    requested_by UUID REFERENCES core_users (id) ON DELETE SET NULL,
    requested_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    finished_at TIMESTAMPTZ
);
-- Two people pressing the button at once: only one update runs.
CREATE UNIQUE INDEX uq_core_update_runs_running ON core_update_runs ((TRUE)) WHERE status = 'RUNNING';
CREATE INDEX idx_core_update_runs_requested_at ON core_update_runs (requested_at DESC);
CREATE INDEX idx_core_update_runs_requested_by ON core_update_runs (requested_by);
