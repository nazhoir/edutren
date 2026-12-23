-- Attendance names the employee, but approved leave and payroll used the person behind them. Leave
-- days were therefore unnamed on the attendance page, and payroll missed what that page recorded.
SELECT set_config('app.bypass_rls', 'on', true);

UPDATE m_attendance.mod_attendance a
SET person_id = e.id
FROM m_employees.mod_employees e
WHERE a.person_type = 'GTK'
  AND e.person_id = a.person_id
  AND e.scope_type = a.scope_type AND e.scope_id = a.scope_id
  AND NOT EXISTS (
      SELECT 1 FROM m_attendance.mod_attendance other
      WHERE other.scope_id = a.scope_id AND other.person_id = e.id
        AND other.attendance_date = a.attendance_date);
