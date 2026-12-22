-- Backfill active FOUNDATION_ADMIN and INSTITUTION_ADMIN users into m_employees.mod_employees
-- for workspaces where the `employees` module was enabled AFTER the workspace was created.
SELECT set_config('app.bypass_rls', 'on', true);

INSERT INTO m_employees.mod_employees (
    id, scope_type, scope_id, nik, full_name, birth_date, position,
    email, phone, status, person_id, gtk_type, workforce_category, employee_class,
    satminkal_type, satminkal_id, satminkal_name
)
SELECT DISTINCT ON (ws.scope_type, ws.scope_id, btrim(u.nik))
    gen_random_uuid(),
    ws.scope_type,
    ws.scope_id,
    btrim(u.nik),
    u.full_name,
    COALESCE(p.birth_date, DATE '1990-01-01'),
    CASE WHEN ws.scope_type = 'FOUNDATION' THEN 'Admin Yayasan' ELSE 'Admin Lembaga' END,
    left(u.email::text, 160),
    u.phone,
    'ACTIVE',
    u.person_id,
    'TENDIK',
    'TENAGA_KEPENDIDIKAN',
    CASE WHEN ws.scope_type = 'FOUNDATION' THEN 'YAYASAN' ELSE 'SATUAN_PENDIDIKAN' END,
    ws.scope_type,
    ws.scope_id,
    ws.workspace_name
FROM (
    SELECT 'FOUNDATION'::text AS scope_type, f.id AS scope_id, f.name AS workspace_name, m.user_id
    FROM core_foundations f
    JOIN core_context_memberships m
      ON m.scope_type = 'FOUNDATION'
     AND m.foundation_id = f.id
     AND m.role_code = 'FOUNDATION_ADMIN'
     AND m.is_active = TRUE
    WHERE f.deleted_at IS NULL
    UNION ALL
    SELECT 'INSTITUTION'::text AS scope_type, i.id AS scope_id, i.name AS workspace_name, m.user_id
    FROM core_institutions i
    JOIN core_context_memberships m
      ON m.scope_type = 'INSTITUTION'
     AND m.institution_id = i.id
     AND m.role_code = 'INSTITUTION_ADMIN'
     AND m.is_active = TRUE
    WHERE i.deleted_at IS NULL
) ws
JOIN core_workspace_modules wm
  ON wm.scope_type = ws.scope_type
 AND wm.scope_id = ws.scope_id
 AND wm.module_code = 'employees'
 AND wm.is_enabled = TRUE
JOIN core_users u
  ON u.id = ws.user_id
 AND u.is_active = TRUE
 AND u.nik IS NOT NULL
 AND btrim(u.nik) <> ''
LEFT JOIN core_persons p
  ON p.id = u.person_id
ORDER BY ws.scope_type, ws.scope_id, btrim(u.nik), u.created_at ASC
ON CONFLICT (scope_id, nik) DO NOTHING;
