-- BK menerima rujukan dari Poin Pelanggaran (`discipline`) lewat outbox
-- (event `discipline.point.referred.v1`). Sesi yang lahir dari rujukan menyimpan
-- id catatan poin di `source_ref` supaya event yang terkirim ulang tidak membuat
-- sesi ganda. Kolom ini hanya penanda asal, bukan foreign key lintas modul.

ALTER TABLE m_counseling.bk_sessions ADD COLUMN source_ref UUID;

CREATE UNIQUE INDEX IF NOT EXISTS uq_bk_sessions_source_ref
    ON m_counseling.bk_sessions (scope_type, scope_id, trigger_source, source_ref)
    WHERE source_ref IS NOT NULL;
