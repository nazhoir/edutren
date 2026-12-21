-- 63 modul: tiga belas fitur yang selama ini menjadi bagian modul induk kini
-- menjadi modul sendiri ("faset", lihat edutren-shared/src/facets.rs).
--
-- Tidak ada tabel yang dipindah: data faset tetap di skema modul induk. Agar
-- ruang kerja yang sudah memakai fitur ini tidak tiba-tiba kehilangan akses,
-- faset diaktifkan di setiap ruang kerja yang modul induknya sedang aktif.
-- Migrasi ini hanya menambah baris; baris yang sudah ada tidak diubah.
--
-- `core_workspace_modules` ber-RLS FORCE sejak migrasi 000095, jadi salinan
-- lintas ruang kerja ini berjalan sebagai transaksi sistem.
SELECT set_config('app.bypass_rls', 'on', true);

INSERT INTO core_workspace_modules
    (id, scope_type, scope_id, module_code, is_enabled,
     installed_by_user_id, installed_version, state)
SELECT gen_random_uuid(), host.scope_type, host.scope_id, facet.code, TRUE,
       host.installed_by_user_id, host.installed_version, 'ACTIVE'
FROM core_workspace_modules host
JOIN (VALUES
    ('academic', 'timetable'),
    ('academic', 'report_cards'),
    ('academic', 'course_registration'),
    ('academic', 'thesis'),
    ('students', 'admissions'),
    ('boarding', 'tahfidz'),
    ('boarding', 'permits'),
    ('boarding', 'health'),
    ('student_affairs', 'discipline'),
    ('invoicing', 'payments'),
    ('cbt', 'question_bank'),
    ('lppm_activities', 'lecturer_workload'),
    ('wallet', 'cashless_card')
) AS facet(host_code, code) ON facet.host_code = host.module_code
WHERE host.is_enabled = TRUE
ON CONFLICT (scope_type, scope_id, module_code) DO NOTHING;
