-- T-082: penyusutan aset dicatat per bulan oleh job agar angka historis tidak
-- berubah ketika harga perolehan atau masa manfaat diperbarui.

CREATE TABLE mod_asset_depreciations (
    id UUID PRIMARY KEY,
    asset_id UUID NOT NULL REFERENCES mod_assets (id) ON DELETE CASCADE,
    period DATE NOT NULL,
    amount_minor BIGINT NOT NULL CHECK (amount_minor >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (asset_id, period)
);

ALTER TABLE mod_asset_depreciations ENABLE ROW LEVEL SECURITY;
ALTER TABLE mod_asset_depreciations FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_child_asset_depreciations ON mod_asset_depreciations
    USING (EXISTS (
        SELECT 1 FROM mod_assets a
        WHERE a.id = mod_asset_depreciations.asset_id
          AND postren_scope_allowed(a.scope_type, a.scope_id)
    ));
