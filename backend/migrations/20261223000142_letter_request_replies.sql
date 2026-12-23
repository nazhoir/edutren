-- The office's reply to a letter request, next to the note the requester wrote.
ALTER TABLE m_letters.ltr_requests
    ADD COLUMN IF NOT EXISTS reply TEXT;

INSERT INTO core_notification_templates (code, title_template, body_template) VALUES
    (
        'letters.request.answered',
        'Ajuan {{template}} {{status}}',
        'Ajuan {{template}} yang Anda kirim {{status}}. {{reply}}'
    )
ON CONFLICT (code) DO NOTHING;
