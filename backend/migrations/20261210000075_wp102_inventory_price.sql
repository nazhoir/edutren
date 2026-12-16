-- WP-10.2 (T-046): harga master barang untuk penjualan POS.

ALTER TABLE mod_inventory_items
    ADD COLUMN IF NOT EXISTS price_minor BIGINT NOT NULL DEFAULT 0
        CHECK (price_minor >= 0);
