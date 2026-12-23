-- The attendance list without a date shows the most recent days first.
CREATE INDEX idx_attendance_recent
    ON m_attendance.mod_attendance (scope_type, scope_id, attendance_date DESC, check_in DESC, id DESC);
