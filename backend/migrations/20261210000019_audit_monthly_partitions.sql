-- WP-2.4 / T-070 (DB-07): partisi bulanan core_audit_logs.
--
-- Partisi DEFAULT lama tetap menampung baris yang sudah ada. Fungsi ini membuat
-- partisi bulan berjalan dan N bulan ke depan bila belum ada; bulan yang sudah
-- punya baris di DEFAULT dilewati (memindahkannya butuh jendela pemeliharaan).
-- SECURITY DEFINER agar role aplikasi (non-owner) dapat memanggilnya saat start.
CREATE OR REPLACE FUNCTION edutren_ensure_audit_partitions(months_ahead integer DEFAULT 3)
RETURNS integer
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = public
AS $$
DECLARE
    month_start date;
    month_end date;
    part_name text;
    created integer := 0;
BEGIN
    FOR i IN 0..GREATEST(months_ahead, 0) LOOP
        month_start := (date_trunc('month', now()) + make_interval(months => i))::date;
        month_end := (month_start + interval '1 month')::date;
        part_name := format('core_audit_logs_%s', to_char(month_start, 'YYYYMM'));
        CONTINUE WHEN to_regclass(part_name) IS NOT NULL;
        CONTINUE WHEN EXISTS (
            SELECT 1 FROM core_audit_logs_default
            WHERE created_at >= month_start AND created_at < month_end
        );
        EXECUTE format(
            'CREATE TABLE %I PARTITION OF core_audit_logs FOR VALUES FROM (%L) TO (%L)',
            part_name, month_start, month_end
        );
        created := created + 1;
    END LOOP;
    RETURN created;
END;
$$;

REVOKE ALL ON FUNCTION edutren_ensure_audit_partitions(integer) FROM PUBLIC;
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT EXECUTE ON FUNCTION edutren_ensure_audit_partitions(integer) TO edutren_app;
    END IF;
END $$;

SELECT edutren_ensure_audit_partitions(3);
