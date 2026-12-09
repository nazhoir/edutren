-- Domain aplikasi per ruang kerja: satu domain bersama (`SINGLE`) atau
-- subdomain per modul (`SUBDOMAIN`). `module_code` NULL = domain utama.
CREATE TABLE core_workspace_domains (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL,
    scope_id UUID NOT NULL,
    module_code VARCHAR(40),
    subdomain VARCHAR(63),
    hostname VARCHAR(253) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX uq_workspace_domains_hostname
    ON core_workspace_domains (hostname);

CREATE UNIQUE INDEX uq_workspace_domains_scope_module
    ON core_workspace_domains (scope_type, scope_id, module_code) NULLS NOT DISTINCT;
