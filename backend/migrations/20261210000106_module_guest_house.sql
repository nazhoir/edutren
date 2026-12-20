-- Modul Penginapan Tamu: kamar dan pemesanan. Pemesanan aktif pada kamar yang
-- sama tidak boleh bertumpuk tanggalnya (constraint EXCLUDE, btree_gist).

CREATE SCHEMA IF NOT EXISTS m_guest_house;

-- Kamar tamu.
CREATE TABLE m_guest_house.gst_rooms (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    capacity INTEGER NOT NULL DEFAULT 1 CHECK (capacity BETWEEN 1 AND 50),
    rate_minor BIGINT NOT NULL DEFAULT 0 CHECK (rate_minor >= 0),
    note TEXT,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, name)
);

ALTER TABLE m_guest_house.gst_rooms ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_guest_house.gst_rooms FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_gst_rooms ON m_guest_house.gst_rooms
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_gst_rooms_scope ON m_guest_house.gst_rooms (scope_type, scope_id, created_at DESC, id DESC);

-- Pemesanan kamar tamu.
CREATE TABLE m_guest_house.gst_bookings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    room_id UUID NOT NULL REFERENCES m_guest_house.gst_rooms(id) ON DELETE RESTRICT,
    guest_name VARCHAR(160) NOT NULL,
    guest_phone VARCHAR(32),
    guest_count INTEGER NOT NULL DEFAULT 1 CHECK (guest_count >= 1),
    check_in DATE NOT NULL,
    check_out DATE NOT NULL,
    note TEXT,
    status VARCHAR(16) NOT NULL DEFAULT 'BOOKED' CHECK (status IN ('BOOKED', 'CHECKED_IN', 'CHECKED_OUT', 'CANCELLED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (check_out > check_in),
    CONSTRAINT gst_bookings_no_overlap EXCLUDE USING gist (room_id WITH =, daterange(check_in, check_out, '[)') WITH &&) WHERE (status IN ('BOOKED', 'CHECKED_IN'))
);

ALTER TABLE m_guest_house.gst_bookings ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_guest_house.gst_bookings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_gst_bookings ON m_guest_house.gst_bookings
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_gst_bookings_scope ON m_guest_house.gst_bookings (scope_type, scope_id, created_at DESC, id DESC);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_guest_house TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_guest_house TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_guest_house TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_guest_house
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_guest_house
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_guest_house TO edutren_migrator;
    END IF;
END $$;
