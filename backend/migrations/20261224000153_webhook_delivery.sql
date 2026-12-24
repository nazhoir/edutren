-- Webhooks of the institution's other apps: until now a delivery was only written down and
-- never sent, and no event ever wrote one.

-- The secret has to be readable to sign with it; it is kept sealed (`secret_box`). Older
-- webhooks only have a hash and need a new secret before they can send.
ALTER TABLE m_open_api.oapi_webhooks
    ADD COLUMN secret_sealed TEXT;

ALTER TABLE m_open_api.oapi_deliveries
    ADD COLUMN next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    ADD COLUMN last_error VARCHAR(300);

CREATE INDEX idx_oapi_deliveries_due
    ON m_open_api.oapi_deliveries (next_attempt_at)
    WHERE status = 'QUEUED';

-- One queue row per active webhook that asked for the event. Runs with the rights of the owner
-- because the module that changes a student may not write to the webhook module; the workspace
-- check of row security still applies.
CREATE FUNCTION edutren_queue_webhook(
    event_name TEXT, row_scope_type TEXT, row_scope_id UUID, row_data JSONB
) RETURNS VOID
LANGUAGE sql
SECURITY DEFINER
SET search_path = public, pg_temp
AS $$
    INSERT INTO m_open_api.oapi_deliveries (id, scope_type, scope_id, webhook_id, event, payload)
    SELECT gen_random_uuid(), w.scope_type, w.scope_id, w.id, event_name,
           jsonb_build_object('event', event_name, 'time', NOW(), 'data', row_data)
    FROM m_open_api.oapi_webhooks w
    WHERE w.scope_type = row_scope_type AND w.scope_id = row_scope_id
      AND w.status = 'ACTIVE' AND event_name = ANY (w.events);
$$;

CREATE FUNCTION edutren_webhook_student() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND ROW(NEW.nis, NEW.nisn, NEW.full_name, NEW.grade, NEW.study_group_id, NEW.status)
        IS NOT DISTINCT FROM ROW(OLD.nis, OLD.nisn, OLD.full_name, OLD.grade, OLD.study_group_id, OLD.status)
    THEN
        RETURN NULL;
    END IF;
    PERFORM edutren_queue_webhook(
        CASE TG_OP WHEN 'INSERT' THEN 'student.created' ELSE 'student.updated' END,
        NEW.scope_type, NEW.scope_id,
        jsonb_build_object('id', NEW.id, 'nis', NEW.nis, 'nisn', NEW.nisn,
                           'full_name', NEW.full_name, 'grade', NEW.grade, 'status', NEW.status));
    RETURN NULL;
END $$;

CREATE FUNCTION edutren_webhook_invoice() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND NOT (NEW.status = 'PAID' AND OLD.status <> 'PAID') THEN
        RETURN NULL;
    END IF;
    PERFORM edutren_queue_webhook(
        CASE TG_OP WHEN 'INSERT' THEN 'invoice.created' ELSE 'invoice.paid' END,
        NEW.scope_type, NEW.scope_id,
        jsonb_build_object('id', NEW.id, 'invoice_number', NEW.invoice_number,
                           'student_id', NEW.student_id, 'title', NEW.title,
                           'total_minor', NEW.total_minor, 'paid_minor', NEW.paid_minor,
                           'status', NEW.status, 'due_on', NEW.due_on));
    RETURN NULL;
END $$;

CREATE FUNCTION edutren_webhook_attendance() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    PERFORM edutren_queue_webhook('attendance.recorded', NEW.scope_type, NEW.scope_id,
        jsonb_build_object('id', NEW.id, 'person_type', NEW.person_type,
                           CASE NEW.person_type WHEN 'STUDENT' THEN 'student_id' ELSE 'employee_id' END,
                           NEW.person_id, 'date', NEW.attendance_date, 'status', NEW.status,
                           'method', NEW.method, 'check_in', NEW.check_in));
    RETURN NULL;
END $$;

CREATE FUNCTION edutren_webhook_permit() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.status = 'APPROVED' AND (TG_OP = 'INSERT' OR OLD.status <> 'APPROVED') THEN
        PERFORM edutren_queue_webhook('permit.approved', NEW.scope_type, NEW.scope_id,
            jsonb_build_object('id', NEW.id, 'student_id', NEW.student_id, 'kind', NEW.kind,
                               'purpose', NEW.purpose, 'starts_at', NEW.starts_at,
                               'ends_at', NEW.ends_at));
    END IF;
    RETURN NULL;
END $$;

CREATE TRIGGER trg_mod_students_webhook AFTER INSERT OR UPDATE ON m_students.mod_students
    FOR EACH ROW EXECUTE FUNCTION edutren_webhook_student();
CREATE TRIGGER trg_mod_invoices_webhook AFTER INSERT OR UPDATE OF status ON m_invoicing.mod_invoices
    FOR EACH ROW EXECUTE FUNCTION edutren_webhook_invoice();
CREATE TRIGGER trg_mod_attendance_webhook AFTER INSERT ON m_attendance.mod_attendance
    FOR EACH ROW EXECUTE FUNCTION edutren_webhook_attendance();
CREATE TRIGGER trg_edu_leave_permits_webhook AFTER INSERT OR UPDATE OF status ON m_boarding.edu_leave_permits
    FOR EACH ROW EXECUTE FUNCTION edutren_webhook_permit();
