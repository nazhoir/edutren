-- T-033: status `REIMBURSED_IN_PAYROLL` (22 karakter) tidak muat pada kolom lama.
ALTER TABLE mod_expense_claims ALTER COLUMN status TYPE VARCHAR(32);
