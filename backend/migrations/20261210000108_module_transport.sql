-- Modul Antar Jemput: armada, rute, penumpang, dan kehadiran di kendaraan.

CREATE SCHEMA IF NOT EXISTS m_transport;

-- Armada antar jemput.
CREATE TABLE m_transport.trn_vehicles (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    plate_no VARCHAR(20) NOT NULL,
    name VARCHAR(120),
    capacity INTEGER NOT NULL DEFAULT 1 CHECK (capacity BETWEEN 1 AND 100),
    driver_name VARCHAR(160),
    driver_phone VARCHAR(32),
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_type, scope_id, plate_no)
);

ALTER TABLE m_transport.trn_vehicles ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_transport.trn_vehicles FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_trn_vehicles ON m_transport.trn_vehicles
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_trn_vehicles_scope ON m_transport.trn_vehicles (scope_type, scope_id, created_at DESC, id DESC);

-- Rute antar jemput.
CREATE TABLE m_transport.trn_routes (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    vehicle_id UUID REFERENCES m_transport.trn_vehicles(id) ON DELETE SET NULL,
    departs_at TIME,
    note TEXT,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_transport.trn_routes ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_transport.trn_routes FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_trn_routes ON m_transport.trn_routes
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_trn_routes_scope ON m_transport.trn_routes (scope_type, scope_id, created_at DESC, id DESC);

-- Penumpang tetap per rute.
CREATE TABLE m_transport.trn_passengers (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    route_id UUID NOT NULL REFERENCES m_transport.trn_routes(id) ON DELETE CASCADE,
    person_id UUID REFERENCES core_persons(id) ON DELETE SET NULL,
    passenger_name VARCHAR(160) NOT NULL,
    stop_name VARCHAR(160),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_transport.trn_passengers ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_transport.trn_passengers FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_trn_passengers ON m_transport.trn_passengers
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_trn_passengers_scope ON m_transport.trn_passengers (scope_type, scope_id, created_at DESC, id DESC);

-- Kehadiran penumpang di kendaraan.
CREATE TABLE m_transport.trn_boardings (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    route_id UUID NOT NULL REFERENCES m_transport.trn_routes(id) ON DELETE CASCADE,
    passenger_id UUID NOT NULL REFERENCES m_transport.trn_passengers(id) ON DELETE CASCADE,
    direction VARCHAR(8) NOT NULL CHECK (direction IN ('PICKUP', 'DROPOFF')),
    boarded_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE m_transport.trn_boardings ENABLE ROW LEVEL SECURITY;
ALTER TABLE m_transport.trn_boardings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation_trn_boardings ON m_transport.trn_boardings
    USING (edutren_scope_allowed(scope_type, scope_id));
CREATE INDEX idx_trn_boardings_scope ON m_transport.trn_boardings (scope_type, scope_id, created_at DESC, id DESC);


-- Hak pakai skema setara skema modul lain (migrasi 000080/000082).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app') THEN
        GRANT USAGE ON SCHEMA m_transport TO edutren_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA m_transport TO edutren_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA m_transport TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_transport
            GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app;
        ALTER DEFAULT PRIVILEGES IN SCHEMA m_transport
            GRANT USAGE, SELECT ON SEQUENCES TO edutren_app;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_migrator') THEN
        GRANT USAGE ON SCHEMA m_transport TO edutren_migrator;
    END IF;
END $$;
