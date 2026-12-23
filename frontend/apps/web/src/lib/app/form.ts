// Generic form field definitions from the table schema + view configuration.
// Standalone (no store) so all module screens can use it.

import type {
	ColumnDef,
	ColumnKind,
	InputKind,
	Row,
} from "../shared/core/index";
import {
	columnLabel,
	enumLabel,
	LONG_TEXT_COLUMNS,
	SECRET_COLUMNS,
	SYSTEM_COLUMNS,
} from "../shared/core/index";
import type { RepeaterConfig, ViewConfig } from "../shared/modules/index";

/** Columns that are only meaningful for certain institution types. */
const CATEGORY_ONLY: Record<string, string[]> = {
	boarding_status: ["PESANTREN"],
	study_program_id: ["HIGHER_ED"],
	entry_year: ["HIGHER_ED"],
	advisor_employee_id: ["HIGHER_ED"],
	nisn: ["FORMAL"],
	nidn: ["HIGHER_ED"],
	functional_position: ["HIGHER_ED"],
};

/**
 * Safety net for the `gender` radio: the `mod_employees`/`mod_applicants` migrations are only
 * `CHAR(1)` without a CHECK, so `schema.generated.ts` reads them as `text`.
 * The view configuration (`hr.ts`/`education.ts`) gives explicit `options`; this function
 * ensures `typedField` never produces a radio without choices.
 */
export const GENDER_VALUES = ["L", "P"] as const;

/** Choice options (value + Indonesian label) for enum/radio/select fields. */
export function enumOptions(column: ColumnDef): TypedField["options"] {
	const values = column.enum?.length
		? column.enum
		: column.name === "gender"
			? [...GENDER_VALUES]
			: [];
	return values.map((value) => ({ value, label: enumLabel(value) }));
}

/** Columns filled by the system/actions, not typed by the user in the add/edit form. */
export const AUTO_COLUMNS = new Set([
	"billing_item_id",
	"billing_period",
	"catalog_key",
	"grade_hours",
	"shown_in",
	"invoice_number",
	"journal_number",
	"sale_number",
	"registration_number",
	"requester_id",
	"requested_by_user_id",
	"paid_by_user_id",
	"created_by",
	"signed_by",
	"signed_at",
	"actor_user_id",
	"decided_by",
	"decided_at",
	"authorized_by",
	"granted_by",
	"granted_at",
	"idempotency_key",
	"client_nonce",
	"sha256_hex",
	"pdf_sha256",
	"receipt_sha256",
	"verification_url",
	"qr_payload",
	"qr_token",
	"card_version",
	"validation_token",
	"generated_at",
	"transport_status",
	"transport_attempts",
	"synced_at",
	"applied_at",
	"voided_at",
	"void_reason",
	"published_at",
	"completed_at",
	"verified_at",
	"verified_by",
	"read_at",
	"cast_at",
	"has_voted",
	"balance_minor",
	"spent_today_minor",
	"spending_date",
	"pin_failed_count",
	"pin_locked_until",
	"paid_minor",
	"current_step",
	"total_rows",
	"error_rows",
	"errors",
	"started_at",
	"finished_at",
	"last_error",
	"preflight_passed",
	"reversed_by_journal_id",
	"reverses_journal_id",
	"duplicate_of_claim_id",
	"converted_employee_id",
	"sign_document_id",
	"approval_id",
	"ip_address",
	"user_agent",
	"revoked_at",
	"revoked_by",
	"revocation_note",
	"validated_at",
	"published_lesson_id",
	"sk_letter_id",
	"sk_issued_at",
	"person_id",
	"score_simulation",
	"issued_at",
	"returned_at",
	"returned_on",
	"decided_on",
	"last_login_at",
	"fine_amount",
	"local_uuid",
	"pddikti_uuid",
	"embargo_until_auto",
	"review_note",
	"letter_number",
	"channel",
	"is_superadmin",
]);

/** References without an FK in the database that have the same meaning. */
export const IMPLICIT_REFS: Record<string, string> = {
	employee_id: "mod_employees",
	student_id: "mod_students",
	leader_employee_id: "mod_employees",
	dean_employee_id: "mod_employees",
	head_employee_id: "mod_employees",
	dpl_employee_id: "mod_employees",
	thesis_id: "pt_theses",
	published_lesson_id: "lms_lessons",
	teaching_module_id: "cur_teaching_modules",
	guardian_person_id: "core_persons",
	substitute_employee_id: "mod_employees",
	advisor_employee_id: "mod_employees",
	counselor_employee_id: "mod_employees",
	homeroom_employee_id: "mod_employees",
	wallet_id: "mod_wallets",
	// References without a DB FK that clearly point at one table.
	period_id: "edu_academic_periods",
	academic_year_id: "edu_academic_years",
	study_group_id: "edu_study_groups",
	grade_level_id: "edu_grade_levels",
	specialization_id: "edu_specializations",
	curriculum_id: "cur_curricula",
	schedule_id: "edu_schedules",
	assignment_id: "edu_teaching_assignments",
	subject_id: "edu_subjects",
	component_id: "grd_components",
	template_id: "rpt_templates",
	faculty_id: "pt_faculties",
	study_program_id: "pt_study_programs",
	dormitory_id: "edu_dormitories",
	asset_id: "mod_assets",
	warehouse_id: "mod_inventory_warehouses",
	item_id: "mod_inventory_items",
	partner_id: "ind_partners_dudi",
	placement_id: "ind_pkl_placements",
	book_id: "lib_catalog_books",
	copy_id: "lib_book_copies",
	exam_id: "cbt_exams",
	bank_id: "cbt_question_banks",
	session_id: "cbt_exam_sessions",
	course_id: "lms_courses",
	website_id: "cms_websites",
	category_id: "cms_blog_categories",
	page_id: "cms_pages",
	journal_id: "jrn_journals",
	issue_id: "jrn_issues",
	submission_id: "jrn_submissions",
	grant_id: "lppm_grants",
	cycle_id: "qa_ami_cycles",
	finding_id: "qa_ami_findings",
	invoice_id: "mod_invoices",
	savings_id: "mod_savings",
	run_id: "mod_payroll_runs",
	claim_id: "mod_expense_claims",
	approver_role: "—",
	payment_method: "—",
};

const PERSON_TABLES = new Set([
	"mod_students",
	"mod_employees",
	"core_persons",
	"mod_applicants",
]);

/**
 * A table's real columns in the app: the merged schema holds "target" columns (UI plans
 * not yet in the database); showing them gives empty columns and forms that get rejected.
 */
export function liveColumns(
	columns: readonly ColumnDef[] | undefined,
): ColumnDef[] {
	return (columns ?? []).filter(
		(column) => !(column as { target?: boolean }).target,
	);
}

export function refOf(column: ColumnDef): string | undefined {
	return IMPLICIT_REFS[column.name] === "—"
		? undefined
		: (column.ref ?? IMPLICIT_REFS[column.name]);
}

export function kindOf(column: ColumnDef): InputKind {
	const ref = refOf(column);
	if (ref) return PERSON_TABLES.has(ref) ? "person" : "entity";
	if (column.name === "person_id") return "person";
	switch (column.kind as ColumnKind) {
		case "enum":
			return (column.enum?.length ?? 0) <= 3 ? "radio" : "select";
		case "money":
			return "money";
		case "int":
			return /_minute$/.test(column.name) ? "time" : "number";
		case "decimal":
			return "decimal";
		case "bool":
			return "switch";
		case "date":
			return "date";
		case "datetime":
			return "datetime";
		case "time":
			return "time";
		case "json":
			return "json";
		case "bytes":
			return "file";
		case "uuid":
			return "text";
		default:
			if (/(_key|_file_key)$/.test(column.name)) return "file";
			if (/email/.test(column.name)) return "email";
			if (/phone/.test(column.name)) return "tel";
			if (/_url$/.test(column.name) || column.name === "ojs_url") return "url";
			if (LONG_TEXT_COLUMNS.has(column.name)) return "textarea";
			return "text";
	}
}

/** May the value show in an institution of this category? */
export function relevantColumn(
	column: string,
	category?: string | null,
): boolean {
	const only = CATEGORY_ONLY[column];
	return !only || !category || only.includes(category);
}

export interface TypedField {
	name: string;
	label: string;
	kind: InputKind;
	column: ColumnDef;
	required: boolean;
	readonly: boolean;
	hidden: boolean;
	/** Explicitly opted into the form via `hidden: false` despite being in `AUTO_COLUMNS`. */
	overrideWritable?: boolean;
	options: { value: string; label: string }[];
	ref?: string;
	placeholder?: string;
	hint?: string;
	min?: number;
	max?: number;
	maxLength?: number;
	pattern?: string;
	patternMessage?: string;
	accept?: string;
	rows?: number;
	span: 1 | 2;
}

export function typedField(view: ViewConfig, column: ColumnDef): TypedField {
	const override = view.fields?.[column.name] ?? {};
	const kind = override.kind ?? kindOf(column);
	const options = override.options ?? enumOptions(column);
	return {
		name: column.name,
		label: override.label ?? columnLabel(column.name),
		kind,
		column,
		required:
			override.required ?? (column.required && !AUTO_COLUMNS.has(column.name)),
		readonly: Boolean(override.readonly),
		hidden: Boolean(override.hidden),
		overrideWritable: override.hidden === false,
		options,
		ref: override.ref ?? refOf(column),
		placeholder: override.placeholder,
		hint: override.hint,
		min:
			override.min ?? (kind === "money" || kind === "number" ? 0 : undefined),
		max: override.max,
		maxLength: override.maxLength,
		pattern: override.pattern,
		patternMessage: override.patternMessage,
		accept: override.accept,
		rows: override.rows,
		span:
			override.span ??
			(kind === "textarea" ||
			kind === "richtext" ||
			kind === "json" ||
			kind === "tags"
				? 2
				: 1),
	};
}

/** Columns that can be filled through the form (not secret, not system, not workflow status). */
export function writableColumns(
	view: ViewConfig,
	columns: ColumnDef[],
	category?: string | null,
): ColumnDef[] {
	return columns.filter((column) => {
		const override = view.fields?.[column.name];
		if (override?.hidden === true) return false;
		if (SYSTEM_COLUMNS.has(column.name)) return false;
		if (!relevantColumn(column.name, category)) return false;
		if (override && (override.hidden === false || override.kind)) return true;
		if (SECRET_COLUMNS.has(column.name) || AUTO_COLUMNS.has(column.name))
			return false;
		if (column.kind === "json" || column.kind === "bytes") return false;
		return true;
	});
}

/**
 * Add/edit form sections. Order: `view.form` when written, otherwise all content columns.
 * The form is no longer tied to the 6 list columns.
 */
export function formSections(
	view: ViewConfig,
	columns: ColumnDef[],
	category?: string | null,
): {
	title: string;
	description?: string;
	fields: TypedField[];
	repeater?: RepeaterConfig;
}[] {
	const byName = new Map(columns.map((column) => [column.name, column]));
	const allowed = new Set(
		writableColumns(view, columns, category).map((c) => c.name),
	);
	const sections = view.form?.length
		? view.form
		: [
				{
					title: view.singular,
					fields: allowed.size ? [...allowed] : columns.map((c) => c.name),
				},
			];
	return sections
		.map((section) => ({
			title: section.title,
			description: section.description,
			repeater: section.repeater,
			fields: section.fields
				.map((name) => byName.get(name))
				.filter(
					(column): column is ColumnDef =>
						Boolean(column) && allowed.has(column?.name ?? ""),
				)
				.map((column) => typedField(view, column)),
		}))
		.filter(
			(section) => section.fields.length > 0 || Boolean(section.repeater),
		);
}

/** List columns: the view configuration, or the main identity columns from the schema. */
export function listColumns(
	view: ViewConfig,
	columns: ColumnDef[],
): ColumnDef[] {
	const byName = new Map(columns.map((column) => [column.name, column]));
	const names =
		view.columns ??
		columns
			.filter(
				(column) =>
					!SYSTEM_COLUMNS.has(column.name) &&
					!SECRET_COLUMNS.has(column.name) &&
					column.kind !== "json" &&
					column.kind !== "bytes" &&
					!LONG_TEXT_COLUMNS.has(column.name),
			)
			.slice(0, 6)
			.map((column) => column.name);
	return names
		.map((name) => byName.get(name))
		.filter((column): column is ColumnDef => Boolean(column));
}

/** Detail columns: all readable columns. */
export function detailColumns(
	columns: ColumnDef[],
	category?: string | null,
): ColumnDef[] {
	return columns.filter(
		(column) =>
			column.name !== "id" &&
			!SECRET_COLUMNS.has(column.name) &&
			column.kind !== "bytes" &&
			relevantColumn(column.name, category),
	);
}

/** Convert form values (strings from inputs) to the types the API accepts. */
export function coerceValue(field: TypedField, raw: unknown): unknown {
	// `null` from a list row (a column the endpoint does not send) must stay
	// empty, not become the text "null" when sent back through PATCH.
	if (raw === "" || raw === undefined || raw === null) {
		return field.kind === "grading_scale" ? {} : null;
	}
	const kind = field.kind;
	const columnKind = field.column.kind as ColumnKind;
	if (kind === "money")
		return typeof raw === "number" ? raw : Math.round(Number(raw));
	if (kind === "grading_scale") {
		if (raw && typeof raw === "object" && !Array.isArray(raw)) return raw;
		if (typeof raw === "string") {
			try {
				const parsed = JSON.parse(raw);
				if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
					return parsed;
				}
			} catch {
				return {};
			}
		}
		return {};
	}
	if (kind === "number" || kind === "decimal") return Number(raw);
	if (kind === "switch" || kind === "checkbox") return Boolean(raw);
	if (kind === "tags" || columnKind === "json") {
		if (typeof raw !== "string") return raw;
		try {
			return JSON.parse(raw);
		} catch {
			return raw
				.split(",")
				.map((s) => s.trim())
				.filter(Boolean);
		}
	}
	const text = typeof raw === "string" ? raw : String(raw);
	switch (columnKind) {
		case "int":
			return /_minute$/.test(field.name)
				? Number(text)
				: Number.parseInt(text, 10);
		case "decimal":
			return Number(text);
		case "bool":
			return text === "true" || text === "1" || raw === true;
		case "date":
			return text.slice(0, 10);
		default:
			return text;
	}
}

/** Write payload from form values, dropping empty fields and system columns. */
export function toPayload(
	fields: TypedField[],
	values: Record<string, unknown>,
): Record<string, unknown> {
	const out: Record<string, unknown> = {};
	for (const field of fields) {
		if (
			field.readonly ||
			SYSTEM_COLUMNS.has(field.name) ||
			(AUTO_COLUMNS.has(field.name) && !field.overrideWritable)
		)
			continue;
		if (!(field.name in values)) continue;
		out[field.name] = coerceValue(field, values[field.name]);
	}
	return out;
}

/**
 * One child array row (e.g. education history) for the parent payload. Empty values
 * become `null` so optional columns are not sent as empty strings.
 */
export function repeaterRowPayload(
	fields: TypedField[],
	row: Record<string, unknown>,
): Record<string, unknown> {
	const out: Record<string, unknown> = {};
	for (const field of fields) {
		const raw = row[field.name];
		const text = typeof raw === "string" ? raw.trim() : raw;
		out[field.name] =
			text === "" || text === null ? null : coerceValue(field, raw);
	}
	return out;
}

/** A database default that is computed, e.g. `CURRENT_DATE`; its text is not a value. */
function computedDefault(kind: ColumnKind, expression: string): string | null {
	if (!/^\(*\s*(current_|now\s*\(|[a-z_]+\()/i.test(expression)) return null;
	if (!/^\(*\s*(current_|now)/i.test(expression)) return "";
	const wib = new Date(Date.now() + 7 * 3_600_000).toISOString();
	if (kind === "date") return wib.slice(0, 10);
	return kind === "datetime" ? wib.slice(0, 16) : "";
}

/** Initial form values: the existing row, or `initial` from the configuration. */
export function initialValues(
	sections: { fields: TypedField[] }[],
	row?: Row | null,
): Record<string, unknown> {
	const out: Record<string, unknown> = {};
	for (const section of sections) {
		for (const field of section.fields) {
			if (row && field.name in row) out[field.name] = row[field.name];
			else if (!row && field.column.default) {
				const cleaned = String(field.column.default)
					.replace(/::[a-z0-9_ ]+$/i, "")
					.replace(/^'|'$/g, "");
				const computed = computedDefault(field.column.kind, cleaned);
				if (computed !== null) {
					out[field.name] = computed;
				} else if (field.column.kind === "bool") {
					out[field.name] = cleaned.toLowerCase() === "true";
				} else if (field.column.kind === "json") {
					try {
						out[field.name] = JSON.parse(cleaned);
					} catch {
						out[field.name] = cleaned;
					}
				} else {
					out[field.name] = cleaned;
				}
			} else out[field.name] = field.kind === "switch" ? false : "";
		}
	}
	return out;
}
