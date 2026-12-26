-- Guardians hear about a new code of conduct record of their child.
INSERT INTO core_notification_templates (code, title_template, body_template) VALUES
    (
        'discipline.point.recorded',
        'Catatan tata tertib: {{student}}',
        '{{category}}, {{points}} poin, tanggal {{date}}. Buka Poin tata tertib di portal wali untuk rinciannya.'
    )
ON CONFLICT (code) DO NOTHING;
