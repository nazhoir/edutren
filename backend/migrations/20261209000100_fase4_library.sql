-- Fase 4: e-Perpus (FR-EDU-12) — katalog ISBN/DDC, eksemplar berbarcode,
-- sirkulasi + denda, e-book, dan log baca.

CREATE TABLE lib_catalog_books (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    title VARCHAR(200) NOT NULL,
    author VARCHAR(160),
    publisher VARCHAR(160),
    published_year SMALLINT CHECK (published_year BETWEEN 1400 AND 2200),
    isbn VARCHAR(20),
    ddc VARCHAR(20),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX uq_lib_catalog_isbn ON lib_catalog_books (scope_id, isbn)
    WHERE isbn IS NOT NULL;

CREATE TABLE lib_book_copies (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    book_id UUID NOT NULL REFERENCES lib_catalog_books (id) ON DELETE CASCADE,
    barcode VARCHAR(40) NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'AVAILABLE'
        CHECK (status IN ('AVAILABLE', 'LOANED', 'LOST', 'DAMAGED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (scope_id, barcode)
);

CREATE TABLE lib_circulations (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    copy_id UUID NOT NULL REFERENCES lib_book_copies (id) ON DELETE RESTRICT,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    borrowed_on DATE NOT NULL DEFAULT CURRENT_DATE,
    due_on DATE NOT NULL,
    returned_on DATE,
    fine_amount NUMERIC(12, 2) NOT NULL DEFAULT 0 CHECK (fine_amount >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (due_on >= borrowed_on)
);

-- Satu eksemplar hanya boleh punya satu pinjaman aktif.
CREATE UNIQUE INDEX uq_lib_active_loan ON lib_circulations (copy_id) WHERE returned_on IS NULL;

CREATE TABLE lib_ebooks (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    book_id UUID REFERENCES lib_catalog_books (id) ON DELETE SET NULL,
    title VARCHAR(200) NOT NULL,
    format VARCHAR(10) NOT NULL CHECK (format IN ('PDF', 'EPUB')),
    file_key VARCHAR(200) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE lib_ebook_read_logs (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    ebook_id UUID NOT NULL REFERENCES lib_ebooks (id) ON DELETE CASCADE,
    student_id UUID NOT NULL REFERENCES mod_students (id) ON DELETE CASCADE,
    read_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_lib_copies_book ON lib_book_copies (book_id, status);
CREATE INDEX idx_lib_loans_student ON lib_circulations (scope_id, student_id);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'lib_catalog_books',
        'lib_book_copies',
        'lib_circulations',
        'lib_ebooks',
        'lib_ebook_read_logs'
    ]
    LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', table_name);
        EXECUTE format(
            'CREATE POLICY tenant_isolation_%I ON %I USING (postren_scope_allowed(scope_type, scope_id))',
            table_name,
            table_name
        );
    END LOOP;
END $$;