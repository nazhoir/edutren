-- Cash handed over by the buyer, and debts to consignors from before the shop kept track of them.
SELECT set_config('app.bypass_rls', 'on', true);

-- Empty when nobody filled it in: the buyer then paid the exact amount, or not in cash.
ALTER TABLE m_pos.mod_pos_sales
    ADD COLUMN cash_received_minor BIGINT,
    ADD CONSTRAINT mod_pos_sales_cash_covers_total CHECK (cash_received_minor >= total_minor);

-- A due without a sale was entered by hand.
ALTER TABLE m_pos.pos_consignment_dues ALTER COLUMN sale_id DROP NOT NULL;
