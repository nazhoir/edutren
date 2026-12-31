-- Rencana cicilan mengikuti tagihannya. Setiap perubahan pembayaran tagihan (loket, dompet, gateway,
-- tagihan induk, koreksi, pencocokan malam) lewat satu tempat ini, sehingga jadwal angsuran tidak
-- pernah meminta lebih dari sisa tagihannya.

-- Kanal dan rujukan pembayaran terakhir satu angsuran.
ALTER TABLE m_installments.ins_schedules
    ADD COLUMN channel VARCHAR(20),
    ADD COLUMN reference VARCHAR(120);

CREATE INDEX idx_ins_plans_invoice ON m_installments.ins_plans (invoice_ref)
    WHERE invoice_ref IS NOT NULL;

-- SECURITY DEFINER: proses modul Tagihan yang berjalan terpisah tidak punya hak di skema cicilan.
-- RLS tetap berlaku lewat konteks tenant, dan ruang kerjanya disebut di setiap kueri.
CREATE FUNCTION m_installments.ins_follow_bill() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public AS $$
DECLARE
    plan RECORD;
    item RECORD;
    part BIGINT;
    returned BIGINT;
    excess BIGINT;
BEGIN
    FOR plan IN
        SELECT p.id FROM m_installments.ins_plans p
        WHERE p.invoice_ref = NEW.id AND p.scope_type = NEW.scope_type AND p.scope_id = NEW.scope_id
          AND p.status IN ('ACTIVE', 'COMPLETED')
        ORDER BY p.created_at, p.id
        FOR UPDATE
    LOOP
        -- Uang yang dikembalikan membuka lagi angsuran terakhir yang sudah dibayar.
        returned := OLD.paid_minor - NEW.paid_minor;
        IF returned > 0 THEN
            FOR item IN
                SELECT s.id, s.paid_minor FROM m_installments.ins_schedules s
                WHERE s.plan_id = plan.id AND s.paid_minor > 0 ORDER BY s.seq DESC
            LOOP
                EXIT WHEN returned <= 0;
                part := LEAST(returned, item.paid_minor);
                UPDATE m_installments.ins_schedules
                SET paid_minor = paid_minor - part, paid_at = NULL, updated_at = NOW()
                WHERE id = item.id;
                returned := returned - part;
            END LOOP;
        END IF;
        IF NEW.status IN ('VOID', 'CREDITED') THEN
            UPDATE m_installments.ins_plans SET status = 'CANCELLED', updated_at = NOW()
            WHERE id = plan.id;
            CONTINUE;
        END IF;
        -- Yang dibayar di luar rencana melunasi angsuran paling awal.
        SELECT COALESCE(SUM(s.amount_minor - s.paid_minor), 0) - (NEW.total_minor - NEW.paid_minor)
        INTO excess
        FROM m_installments.ins_schedules s WHERE s.plan_id = plan.id;
        IF excess > 0 THEN
            FOR item IN
                SELECT s.id, s.amount_minor - s.paid_minor AS due FROM m_installments.ins_schedules s
                WHERE s.plan_id = plan.id AND s.paid_minor < s.amount_minor ORDER BY s.seq
            LOOP
                EXIT WHEN excess <= 0;
                part := LEAST(excess, item.due);
                UPDATE m_installments.ins_schedules
                SET paid_minor = paid_minor + part,
                    paid_at = CASE WHEN part = item.due THEN NOW() ELSE paid_at END,
                    channel = NEW.channel, reference = NULL, updated_at = NOW()
                WHERE id = item.id;
                excess := excess - part;
            END LOOP;
        END IF;
        UPDATE m_installments.ins_plans p
        SET status = CASE WHEN rest.open THEN 'ACTIVE' ELSE 'COMPLETED' END, updated_at = NOW()
        FROM (SELECT EXISTS (
                  SELECT 1 FROM m_installments.ins_schedules s
                  WHERE s.plan_id = plan.id AND s.paid_minor < s.amount_minor) AS open) rest
        WHERE p.id = plan.id AND p.status <> CASE WHEN rest.open THEN 'ACTIVE' ELSE 'COMPLETED' END;
    END LOOP;
    RETURN NULL;
END $$;

CREATE TRIGGER trg_ins_follow_bill
    AFTER UPDATE OF paid_minor, total_minor, status ON m_invoicing.mod_invoices
    FOR EACH ROW
    WHEN (OLD.paid_minor IS DISTINCT FROM NEW.paid_minor
          OR OLD.total_minor IS DISTINCT FROM NEW.total_minor
          OR OLD.status IS DISTINCT FROM NEW.status)
    EXECUTE FUNCTION m_installments.ins_follow_bill();
