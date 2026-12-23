-- A cashier counts one drawer at a time: sales go into their open shift, so there may only be one.
SELECT set_config('app.bypass_rls', 'on', true);

ALTER TABLE m_pos.pos_shifts ADD COLUMN note VARCHAR(500);

-- Shifts could be opened but never closed. Keep the newest one of each cashier and close the rest
-- without a count: no sale was ever linked to them.
UPDATE m_pos.pos_shifts shift
SET status = 'CLOSED', closed_at = NOW(), updated_at = NOW(),
    note = 'Ditutup otomatis: ada shift lain yang lebih baru.'
WHERE status = 'OPEN'
  AND EXISTS (
      SELECT 1 FROM m_pos.pos_shifts newer
      WHERE newer.scope_type = shift.scope_type AND newer.scope_id = shift.scope_id
        AND newer.cashier_user_id = shift.cashier_user_id AND newer.status = 'OPEN'
        AND (newer.opened_at, newer.id) > (shift.opened_at, shift.id)
  );

UPDATE m_pos.pos_shifts SET expected_cash_minor = opening_cash_minor WHERE status = 'OPEN';

CREATE UNIQUE INDEX pos_shifts_one_open_per_cashier
    ON m_pos.pos_shifts (scope_type, scope_id, cashier_user_id) WHERE status = 'OPEN';

CREATE INDEX mod_pos_sales_shift_idx ON m_pos.mod_pos_sales (shift_id) WHERE shift_id IS NOT NULL;
