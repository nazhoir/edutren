-- A person can study in one institution and work in another. Each workspace keeps its own copy of
-- a photo or document: with one row per person, the second workspace could not store its own,
-- because row security hides the row it collides with.
ALTER TABLE core_person_documents DROP CONSTRAINT core_person_documents_person_id_kind_key;
ALTER TABLE core_person_documents
    ADD CONSTRAINT uq_person_documents_scope UNIQUE (scope_type, scope_id, person_id, kind);
