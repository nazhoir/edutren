-- Fase 5: Web publik (FR-WEB-01) — website builder, halaman, blok, dan blog.

CREATE TABLE cms_websites (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    name VARCHAR(120) NOT NULL,
    slug VARCHAR(60) NOT NULL,
    custom_domain VARCHAR(160),
    theme JSONB NOT NULL DEFAULT '{}'::jsonb,
    ssl_status VARCHAR(20) NOT NULL DEFAULT 'PENDING'
        CHECK (ssl_status IN ('PENDING', 'ACTIVE', 'FAILED')),
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'LIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (slug)
);

CREATE UNIQUE INDEX uq_cms_website_domain ON cms_websites (custom_domain)
    WHERE custom_domain IS NOT NULL;

CREATE TABLE cms_pages (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    website_id UUID NOT NULL REFERENCES cms_websites (id) ON DELETE CASCADE,
    slug VARCHAR(80) NOT NULL,
    title VARCHAR(200) NOT NULL,
    seo JSONB NOT NULL DEFAULT '{}'::jsonb,
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'PUBLISHED')),
    published_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (website_id, slug)
);

CREATE TABLE cms_page_blocks (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    page_id UUID NOT NULL REFERENCES cms_pages (id) ON DELETE CASCADE,
    block_type VARCHAR(40) NOT NULL,
    content JSONB NOT NULL DEFAULT '{}'::jsonb,
    position SMALLINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE cms_blog_categories (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    website_id UUID NOT NULL REFERENCES cms_websites (id) ON DELETE CASCADE,
    name VARCHAR(80) NOT NULL,
    slug VARCHAR(80) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (website_id, slug)
);

CREATE TABLE cms_blog_posts (
    id UUID PRIMARY KEY,
    scope_type VARCHAR(20) NOT NULL CHECK (scope_type IN ('FOUNDATION', 'INSTITUTION')),
    scope_id UUID NOT NULL,
    website_id UUID NOT NULL REFERENCES cms_websites (id) ON DELETE CASCADE,
    category_id UUID REFERENCES cms_blog_categories (id) ON DELETE SET NULL,
    title VARCHAR(200) NOT NULL,
    slug VARCHAR(120) NOT NULL,
    excerpt VARCHAR(400),
    body TEXT NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'PUBLISHED', 'ARCHIVED')),
    published_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (website_id, slug)
);

CREATE INDEX idx_cms_pages_website ON cms_pages (website_id, status);
CREATE INDEX idx_cms_posts_website ON cms_blog_posts (website_id, status, published_at DESC);

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'cms_websites',
        'cms_pages',
        'cms_page_blocks',
        'cms_blog_categories',
        'cms_blog_posts'
    ]
    LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', table_name);
        EXECUTE format(
            'CREATE POLICY tenant_isolation_%I ON %I USING (edutren_scope_allowed(scope_type, scope_id))',
            table_name,
            table_name
        );
    END LOOP;
END $$;