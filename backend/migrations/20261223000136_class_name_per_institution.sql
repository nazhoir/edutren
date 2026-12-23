-- With semesters managed by the foundation, institutions share one period: "VII A" of the SMP
-- must not block "VII A" of the MTs.
ALTER TABLE m_academic.edu_study_groups
    DROP CONSTRAINT edu_study_groups_period_id_name_key;

ALTER TABLE m_academic.edu_study_groups
    ADD CONSTRAINT uq_edu_study_groups_name
        UNIQUE (period_id, scope_type, scope_id, name);
