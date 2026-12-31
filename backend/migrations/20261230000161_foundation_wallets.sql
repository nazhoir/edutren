-- Dompet dan tabungan milik Yayasan: satu orang punya satu dompet yang dipakai di semua lembaga
-- (K-108). Lembaga mandiri tanpa Yayasan tetap memiliki dompetnya sendiri.
SELECT set_config('app.bypass_rls', 'on', true);

-- Lembaga tempat uang diterima atau dibelanjakan; kosong berarti kantor Yayasan.
ALTER TABLE m_wallet.mod_wallet_transactions
    ADD COLUMN institution_id UUID REFERENCES core_institutions (id) ON DELETE SET NULL;
UPDATE m_wallet.mod_wallet_transactions t
SET institution_id = w.scope_id
FROM m_wallet.mod_wallets w
JOIN core_institutions i ON i.id = w.scope_id
WHERE w.id = t.wallet_id AND w.scope_type = 'INSTITUTION';
CREATE INDEX idx_mod_wallet_transactions_institution
    ON m_wallet.mod_wallet_transactions (institution_id, created_at);

-- Dompet ganda milik orang yang sama digabung ke satu dompet: yang punya kartu dan PIN lebih
-- dulu, lalu yang paling lama.
CREATE TEMP TABLE wallet_merge ON COMMIT DROP AS
SELECT w.id AS old_id, i.foundation_id,
       FIRST_VALUE(w.id) OVER (
           PARTITION BY COALESCE(i.foundation_id, w.scope_id), w.person_id, w.person_type
           ORDER BY (w.card_uid IS NOT NULL) DESC, (w.pin_hash IS NOT NULL) DESC,
                    w.created_at, w.id
       ) AS keep_id
FROM m_wallet.mod_wallets w
LEFT JOIN core_institutions i ON i.id = w.scope_id AND w.scope_type = 'INSTITUTION'
WHERE w.scope_type = 'FOUNDATION' OR i.foundation_id IS NOT NULL;

UPDATE m_wallet.mod_wallet_transactions t SET wallet_id = m.keep_id
FROM wallet_merge m WHERE t.wallet_id = m.old_id AND m.old_id <> m.keep_id;
UPDATE m_wallet.mod_savings s SET wallet_id = m.keep_id
FROM wallet_merge m WHERE s.wallet_id = m.old_id AND m.old_id <> m.keep_id;
UPDATE m_wallet.mod_savings_withdrawals s SET wallet_id = m.keep_id
FROM wallet_merge m WHERE s.wallet_id = m.old_id AND m.old_id <> m.keep_id;
UPDATE m_invoicing.mod_invoice_adjustments a SET refund_wallet_id = m.keep_id
FROM wallet_merge m WHERE a.refund_wallet_id = m.old_id AND m.old_id <> m.keep_id;
UPDATE m_pos.mod_pos_sales p SET wallet_id = m.keep_id
FROM wallet_merge m WHERE p.wallet_id = m.old_id AND m.old_id <> m.keep_id;

-- Satu mandat per wali: yang masih aktif dan paling baru dipertahankan.
DELETE FROM m_wallet.mod_wallet_mandates d
USING (
    SELECT x.id, ROW_NUMBER() OVER (
        PARTITION BY m.keep_id, x.guardian_person_id
        ORDER BY x.active DESC, x.created_at DESC, x.id DESC) AS place
    FROM m_wallet.mod_wallet_mandates x
    JOIN wallet_merge m ON m.old_id = x.wallet_id
) ranked
WHERE d.id = ranked.id AND ranked.place > 1;
UPDATE m_wallet.mod_wallet_mandates x SET wallet_id = m.keep_id
FROM wallet_merge m WHERE x.wallet_id = m.old_id AND m.old_id <> m.keep_id;

UPDATE m_wallet.mod_wallets w
SET balance_minor = total.balance_minor,
    -- Dompet yang dibekukan di satu lembaga tetap beku sampai petugas membukanya.
    status = CASE WHEN total.frozen THEN 'FROZEN' ELSE w.status END
FROM (
    SELECT m.keep_id, SUM(x.balance_minor)::bigint AS balance_minor,
           BOOL_OR(x.status = 'FROZEN') AS frozen
    FROM wallet_merge m JOIN m_wallet.mod_wallets x ON x.id = m.old_id
    GROUP BY m.keep_id HAVING COUNT(*) > 1
) total
WHERE w.id = total.keep_id;
DELETE FROM m_wallet.mod_wallets w
USING wallet_merge m WHERE w.id = m.old_id AND m.old_id <> m.keep_id;

UPDATE m_wallet.mod_wallets w
SET scope_type = 'FOUNDATION', scope_id = m.foundation_id
FROM wallet_merge m
WHERE w.id = m.old_id AND w.scope_type = 'INSTITUTION' AND m.foundation_id IS NOT NULL;
