-- The shop now sells from its own products, so their stock has to go down with every sale. A
-- product whose stock was never filled in (food made to order, printing) keeps selling without a
-- limit: its stock is only counted after goods are received or counted by hand.
SELECT set_config('app.bypass_rls', 'on', true);

ALTER TABLE m_pos.pos_products ADD COLUMN track_stock BOOLEAN NOT NULL DEFAULT FALSE;

UPDATE m_pos.pos_products SET stock_qty = 0 WHERE stock_qty < 0;

UPDATE m_pos.pos_products product SET track_stock = TRUE
WHERE stock_qty > 0
   OR EXISTS (SELECT 1 FROM m_pos.pos_stock_moves WHERE product_id = product.id);

ALTER TABLE m_pos.pos_products
    ADD CONSTRAINT pos_products_stock_not_negative CHECK (stock_qty >= 0);
