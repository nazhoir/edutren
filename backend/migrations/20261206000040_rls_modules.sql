CREATE OR REPLACE FUNCTION edutren_scope_allowed(p_scope_type text, p_scope_id uuid)
RETURNS boolean
LANGUAGE sql
STABLE
AS $$
    SELECT current_setting('app.bypass_rls', true) = 'on'
        OR (p_scope_type = 'INSTITUTION'
            AND p_scope_id::text = current_setting('app.current_institution_id', true))
        OR (p_scope_type = 'FOUNDATION'
            AND p_scope_id::text = current_setting('app.current_foundation_id', true));
$$;

DO $$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'mod_approval_requests',
        'mod_approval_categories',
        'mod_sign_documents',
        'mod_letters',
        'mod_employees',
        'mod_students',
        'mod_attendance',
        'mod_invoices',
        'mod_wallets',
        'mod_id_card_templates',
        'mod_id_cards',
        'mod_pos_sales',
        'mod_expense_claims',
        'mod_accounts',
        'mod_journals',
        'mod_budgets',
        'mod_assets',
        'mod_time_off_balances',
        'mod_leave_requests',
        'mod_substitute_triggers',
        'mod_payroll_runs',
        'mod_applicants',
        'mod_appraisal_cycles'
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

CREATE POLICY tenant_isolation_child_invoice_ledgers ON mod_invoice_ledgers
    USING (EXISTS (SELECT 1 FROM mod_invoices p WHERE p.id = mod_invoice_ledgers.invoice_id AND edutren_scope_allowed(p.scope_type, p.scope_id)));
ALTER TABLE mod_invoice_ledgers ENABLE ROW LEVEL SECURITY;

CREATE POLICY tenant_isolation_child_wallet_transactions ON mod_wallet_transactions
    USING (EXISTS (SELECT 1 FROM mod_wallets p WHERE p.id = mod_wallet_transactions.wallet_id AND edutren_scope_allowed(p.scope_type, p.scope_id)));
ALTER TABLE mod_wallet_transactions ENABLE ROW LEVEL SECURITY;

CREATE POLICY tenant_isolation_child_savings ON mod_savings
    USING (EXISTS (SELECT 1 FROM mod_wallets p WHERE p.id = mod_savings.wallet_id AND edutren_scope_allowed(p.scope_type, p.scope_id)));
ALTER TABLE mod_savings ENABLE ROW LEVEL SECURITY;

CREATE POLICY tenant_isolation_child_pos_items ON mod_pos_sale_items
    USING (EXISTS (SELECT 1 FROM mod_pos_sales p WHERE p.id = mod_pos_sale_items.sale_id AND edutren_scope_allowed(p.scope_type, p.scope_id)));
ALTER TABLE mod_pos_sale_items ENABLE ROW LEVEL SECURITY;

CREATE POLICY tenant_isolation_child_journal_lines ON mod_journal_lines
    USING (EXISTS (SELECT 1 FROM mod_journals p WHERE p.id = mod_journal_lines.journal_id AND edutren_scope_allowed(p.scope_type, p.scope_id)));
ALTER TABLE mod_journal_lines ENABLE ROW LEVEL SECURITY;

CREATE POLICY tenant_isolation_child_asset_tickets ON mod_asset_tickets
    USING (EXISTS (SELECT 1 FROM mod_assets p WHERE p.id = mod_asset_tickets.asset_id AND edutren_scope_allowed(p.scope_type, p.scope_id)));
ALTER TABLE mod_asset_tickets ENABLE ROW LEVEL SECURITY;

CREATE POLICY tenant_isolation_child_asset_loans ON mod_asset_loans
    USING (EXISTS (SELECT 1 FROM mod_assets p WHERE p.id = mod_asset_loans.asset_id AND edutren_scope_allowed(p.scope_type, p.scope_id)));
ALTER TABLE mod_asset_loans ENABLE ROW LEVEL SECURITY;

CREATE POLICY tenant_isolation_child_payslips ON mod_payslips
    USING (EXISTS (SELECT 1 FROM mod_payroll_runs p WHERE p.id = mod_payslips.run_id AND edutren_scope_allowed(p.scope_type, p.scope_id)));
ALTER TABLE mod_payslips ENABLE ROW LEVEL SECURITY;

CREATE POLICY tenant_isolation_child_appraisals ON mod_appraisals
    USING (EXISTS (SELECT 1 FROM mod_appraisal_cycles p WHERE p.id = mod_appraisals.cycle_id AND edutren_scope_allowed(p.scope_type, p.scope_id)));
ALTER TABLE mod_appraisals ENABLE ROW LEVEL SECURITY;

CREATE POLICY tenant_isolation_child_approval_steps ON mod_approval_steps
    USING (EXISTS (SELECT 1 FROM mod_approval_categories p WHERE p.id = mod_approval_steps.category_id AND edutren_scope_allowed(p.scope_type, p.scope_id)));
ALTER TABLE mod_approval_steps ENABLE ROW LEVEL SECURITY;

CREATE POLICY tenant_isolation_child_employee_educations ON mod_employee_educations
    USING (EXISTS (SELECT 1 FROM mod_employees p WHERE p.id = mod_employee_educations.employee_id AND edutren_scope_allowed(p.scope_type, p.scope_id)));
ALTER TABLE mod_employee_educations ENABLE ROW LEVEL SECURITY;
