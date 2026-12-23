-- Marks, learning results, and exam answers get a permission of their own. A custom role that
-- could open them through the academic permission keeps doing so; an admin may take it away.
SELECT set_config('app.bypass_rls', 'on', true);

INSERT INTO core_custom_role_permissions (id, scope_type, scope_id, role_id, permission)
SELECT gen_random_uuid(), scope_type, scope_id, role_id, replace(permission, 'ACADEMIC_', 'TEACHING_')
FROM core_custom_role_permissions
WHERE permission IN ('ACADEMIC_READ', 'ACADEMIC_WRITE')
ON CONFLICT (role_id, permission) DO NOTHING;
