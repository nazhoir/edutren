-- The supplement held copies of gpa and graduated_on that a later correction did not reach.
SELECT set_config('app.bypass_rls', 'on', true);

UPDATE m_academic.pt_yudisium_graduations
SET skpi = skpi - 'gpa' - 'graduated_on'
WHERE jsonb_typeof(skpi) = 'object' AND skpi ?| ARRAY['gpa', 'graduated_on'];
