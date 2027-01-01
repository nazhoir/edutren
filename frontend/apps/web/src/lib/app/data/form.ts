// Generic form field definitions from the table schema + view configuration.
// Standalone (no store) so all module screens can use it.

import type {
	ColumnDef,
	ColumnKind,
	DeriveFrom,
	FieldOverride,
	FilePurpose,
	InputKind,
	LimitOf,
	PartDef,
	RefBy,
	Row,
} from "../../shared/core/index";
import {
	columnLabel,
	enumLabel,
	LONG_TEXT_COLUMNS,
	SECRET_COLUMNS,
	SYSTEM_COLUMNS,
} from "../../shared/core/index";
import { num } from "../../shared/core/format";
import type { RepeaterConfig, ViewConfig } from "../../modules/index";
import {
	BODY_FIELDS,
	BODY_REQUIRED,
	GENERIC_STATUS_LOCKS,
	GENERIC_WRITABLE_COLUMNS,
} from "../capabilities";
import { COLUMN_HINTS } from "./columnHints";
import { FIELD_GUIDES } from "./fieldGuides";
import { filledMeetings, meetingsProblem } from "../../shared/core/meetings";
import { cleanParts, fromPairs } from "./structured";
import { derivedFrom } from "./derive";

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
export function enumOptions(
	column: ColumnDef,
	table: string,
): TypedField["options"] {
	const values = column.enum?.length
		? column.enum
		: column.name === "gender"
			? [...GENDER_VALUES]
			: [];
	return values.map((value) => ({
		value,
		label: enumLabel(value, `${table}.${column.name}`),
	}));
}

/** Columns filled by the system/actions, not typed by the user in the add/edit form. */
export const AUTO_COLUMNS = new Set([
	"billing_item_id",
	"cbt_session_id",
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

/** Left out of the form, unless the view asks for the column by giving it a kind or `hidden: false`. */
function filledBySystem(
	column: ColumnDef,
	override?: { hidden?: boolean; kind?: InputKind },
): boolean {
	if (override && (override.hidden === false || override.kind)) return false;
	return AUTO_COLUMNS.has(column.name);
}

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
	person_id: "core_persons",
	guardian_person_id: "core_persons",
	substitute_employee_id: "mod_employees",
	advisor_employee_id: "mod_employees",
	counselor_employee_id: "mod_employees",
	homeroom_employee_id: "mod_employees",
	cocurricular_coordinator_id: "mod_employees",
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
	invoice_ref: "mod_invoices",
	billing_item_id: "mod_billing_items",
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
	switch (column.kind as ColumnKind) {
		case "enum":
			return (column.enum?.length ?? 0) <= 3 ? "radio" : "select";
		case "money":
			return "money";
		case "int":
			if (/_bp$/.test(column.name)) return "percent";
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

/** Fixed choices are picked, never typed; a view keeps `kind: "text"` to offer them as suggestions. */
function choiceKind(kind: InputKind, choices: number): InputKind {
	if (kind !== "text" || !choices) return kind;
	return choices <= 3 ? "radio" : "select";
}

/** May the value show in an institution of this category? */
export function relevantColumn(
	column: string,
	category?: string | null,
): boolean {
	const only = CATEGORY_ONLY[column];
	return !only || !category || only.includes(category);
}

/** Table the id in `field` points at, for a row or for the values of a form. */
export function refIn(
	field: Pick<TypedField, "ref" | "refBy">,
	values: Record<string, unknown>,
): string | undefined {
	return field.refBy
		? field.refBy.tables[String(values[field.refBy.field] ?? "")]
		: field.ref;
}

/**
 * Form values after one changed. An id picked from a table that no longer applies is cleared, and
 * what the new value says about other fields is filled in there, unless the user filled them.
 */
export function withChange(
	fields: TypedField[],
	values: Record<string, unknown>,
	name: string,
	value: unknown,
	isNew = false,
): Record<string, unknown> {
	const next = { ...values, [name]: value };
	const before = derivedFrom(fields, name, values[name], isNew);
	const after = derivedFrom(fields, name, value, isNew);
	for (const field of fields) {
		if (!(field.name in after) || field.readonly) continue;
		const current = values[field.name];
		if (blank(current) || current === before[field.name])
			next[field.name] = after[field.name];
	}
	for (const field of fields)
		if (field.refBy?.field === name && values[name] !== value)
			next[field.name] = null;
	return next;
}

export interface TypedField {
	name: string;
	label: string;
	kind: InputKind;
	column: ColumnDef;
	required: boolean;
	readonly: boolean;
	hidden: boolean;
	options: { value: string; label: string }[];
	ref?: string;
	refBy?: RefBy;
	/** List to pick from when it is narrower than the whole target table. */
	endpoint?: string;
	emptyText?: string;
	notOwn?: boolean;
	formOnly?: boolean;
	placeholder?: string;
	hint?: string;
	min?: number;
	max?: number;
	maxLength?: number;
	pattern?: string;
	patternMessage?: string;
	accept?: string;
	purpose?: FilePurpose;
	rows?: number;
	span: 1 | 2;
	showWhen?: { field: string; in: string[] };
	suggest?: FieldOverride["suggest"];
	countField?: string;
	parts?: PartDef[];
	limit?: LimitOf;
	initial?: unknown;
	from?: DeriveFrom;
}

/**
 * Will the server refuse or ignore this column on `endpoint`? The generic path `/rows` refuses
 * workflow status and calculated money, which fails the whole save. A module endpoint drops a
 * field it does not read without an error, so what the user typed would be lost.
 */
export function refusedByServer(
	endpoint: string | null,
	table: string,
	column: string,
	method: "post" | "patch" = "post",
): boolean {
	if (endpoint?.startsWith("/api/v1/rows/"))
		return !GENERIC_WRITABLE_COLUMNS[table]?.includes(column);
	const read =
		BODY_FIELDS[
			method === "post" ? `post ${endpoint}` : `patch ${endpoint}/{id}`
		];
	return read !== undefined && !read.includes(column);
}

/**
 * Can a row be added here? Not when the generic path refuses a required column. A module
 * endpoint fills the required columns it does not ask for itself, e.g. a number or a status.
 */
export function canFill(
	endpoint: string | null,
	table: string,
	fields: TypedField[],
): boolean {
	return (
		!endpoint?.startsWith("/api/v1/rows/") ||
		!fields.some(
			(field) => field.required && refusedByServer(endpoint, table, field.name),
		)
	);
}

/** Why this column is final on the row being edited (e.g. an approved budget), if it is. */
function finalReason(
	endpoint: string | null,
	table: string,
	column: string,
	status: unknown,
): string | undefined {
	if (!endpoint?.startsWith("/api/v1/rows/")) return undefined;
	const lock = GENERIC_STATUS_LOCKS[table];
	return lock?.columns.includes(column) &&
		typeof status === "string" &&
		!lock.statuses.includes(status)
		? lock.message
		: undefined;
}

/** Off is a valid answer for these. */
const SWITCH_KINDS = new Set<InputKind>(["checkbox", "switch"]);

/**
 * The fields a form may show: refused ones are left out when adding, read-only when editing.
 * `status` is that of the row being edited; some columns become final with it.
 */
export function acceptedFields(
	endpoint: string | null,
	table: string,
	fields: TypedField[],
	editing: boolean,
	status?: unknown,
): TypedField[] {
	return fields.flatMap((field) => {
		if (
			!refusedByServer(endpoint, table, field.name, editing ? "patch" : "post")
		) {
			const hint = editing && finalReason(endpoint, table, field.name, status);
			if (hint) return [{ ...field, readonly: true, hint }];
			// A field the endpoint cannot do without is marked before the form is sent.
			const needed =
				!editing &&
				!SWITCH_KINDS.has(field.kind) &&
				BODY_REQUIRED[`post ${endpoint}`]?.includes(field.name);
			return [needed ? { ...field, required: true } : field];
		}
		// The list already shows the status, and the row's own buttons change it.
		if (
			!editing ||
			field.formOnly ||
			// What the system fills in by itself is read on the record, not in its form.
			!field.required ||
			field.name === "status" ||
			field.name === "stage"
		)
			return [];
		return [
			{
				...field,
				readonly: true,
				hint: "Tidak bisa diubah dari formulir ini.",
			},
		];
	});
}

/** Fields that apply to the current values; the rest are neither shown nor sent. */
export function visibleFields(
	fields: TypedField[],
	values: Record<string, unknown>,
): TypedField[] {
	return fields.filter(
		(field) =>
			!field.showWhen ||
			field.showWhen.in.includes(String(values[field.showWhen.field] ?? "")),
	);
}

/** Longest text the column holds; the database refuses more without naming the field. */
function columnLength(column: ColumnDef): number | undefined {
	const limit = /^VARCHAR\((\d+)\)/i.exec(column.sql ?? "")?.[1];
	return limit ? Number(limit) : undefined;
}

/** What the view says about a column, on top of the guide every screen shares. */
export function overrideOf(
	view: ViewConfig,
	column: string,
): FieldOverride | undefined {
	const guide = FIELD_GUIDES[view.table]?.[column];
	const own = view.fields?.[column];
	return guide && own ? { ...guide, ...own } : (own ?? guide);
}

export function typedField(view: ViewConfig, column: ColumnDef): TypedField {
	const override = overrideOf(view, column.name) ?? {};
	const options = override.options ?? enumOptions(column, view.table);
	const kind = override.kind ?? choiceKind(kindOf(column), options.length);
	return {
		name: column.name,
		label: override.label ?? columnLabel(column.name),
		kind,
		column,
		required:
			override.required ??
			(column.required && !filledBySystem(column, override)),
		readonly: Boolean(override.readonly),
		hidden: Boolean(override.hidden),
		options,
		ref: override.refBy ? undefined : (override.ref ?? refOf(column)),
		refBy: override.refBy,
		endpoint: override.endpoint,
		notOwn: override.notOwn,
		formOnly: override.formOnly,
		placeholder: override.placeholder,
		hint: override.hint ?? COLUMN_HINTS[column.name],
		min:
			override.min ??
			(["money", "number", "decimal"].includes(kind) ? 0 : undefined),
		max: override.max,
		maxLength: override.maxLength ?? columnLength(column),
		pattern: override.pattern,
		patternMessage: override.patternMessage,
		accept: override.accept,
		purpose: override.purpose,
		rows: override.rows,
		showWhen: override.showWhen,
		suggest: override.suggest,
		countField: override.countField,
		parts: override.parts,
		limit: override.limit,
		initial: override.initial,
		from: override.from,
		span:
			override.span ??
			(kind === "textarea" ||
			kind === "richtext" ||
			kind === "parts" ||
			kind === "pairs" ||
			kind === "meetings" ||
			kind === "answers" ||
			kind === "choices" ||
			kind === "weeks" ||
			kind === "dates" ||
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
		const override = overrideOf(view, column.name);
		if (override?.hidden === true) return false;
		if (SYSTEM_COLUMNS.has(column.name)) return false;
		if (!relevantColumn(column.name, category)) return false;
		if (filledBySystem(column, override)) return false;
		if (override && (override.hidden === false || override.kind)) return true;
		if (SECRET_COLUMNS.has(column.name)) return false;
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

/** Codes the server keeps for itself; people read what they point at elsewhere on the page. */
const INTERNAL_COLUMNS = new Set(["entity_id", "feature_key", "catalog_key"]);

/** Detail columns: all readable columns, without the workspace every row on screen shares. */
export function detailColumns(
	columns: ColumnDef[],
	category?: string | null,
): ColumnDef[] {
	// The server copies `person_id` from the student or employee the row already names.
	const named = columns.some(({ name }) => /(student|employee)_id$/.test(name));
	// The server fills `due_date` for bills whose `due_on` is empty; two dates would only confuse.
	const dated = columns.some(({ name }) => name === "due_on");
	return columns.filter(
		(column) =>
			column.name !== "id" &&
			!(dated && column.name === "due_date") &&
			column.name !== "scope_id" &&
			column.name !== "scope_type" &&
			!INTERNAL_COLUMNS.has(column.name) &&
			!(named && column.name === "person_id") &&
			!SECRET_COLUMNS.has(column.name) &&
			column.kind !== "bytes" &&
			relevantColumn(column.name, category),
	);
}

/** Convert form values (strings from inputs) to the types the API accepts. */
export function coerceValue(field: TypedField, raw: unknown): unknown {
	// `null` from a list row (a column the endpoint does not send) must stay
	// empty, not become the text "null" when sent back through PATCH.
	if (field.kind === "parts") return cleanParts(raw);
	if (field.kind === "pairs") return fromPairs(raw);
	if (field.kind === "meetings") return filledMeetings(raw);
	if (field.kind === "choices") return Array.isArray(raw) ? raw : [];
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
		if (field.readonly) continue;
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

/**
 * A database default that is computed, e.g. `CURRENT_DATE` or `CURRENT_DATE + 30` (days);
 * its text is not a value.
 */
function computedDefault(kind: ColumnKind, expression: string): string | null {
	if (!/^\(*\s*(current_|now\s*\(|[a-z_]+\()/i.test(expression)) return null;
	if (!/^\(*\s*(current_|now)/i.test(expression)) return "";
	const now = Date.now();
	// A month as it is typed: `2026-12`.
	if (/current_month/i.test(expression))
		return new Date(now + 7 * 3_600_000).toISOString().slice(0, 7);
	if (kind === "date") {
		const offset = /current_date\s*\+\s*(\d+)/i.exec(expression);
		const days = offset ? Number(offset[1]) : 0;
		// WIB (UTC+7) calendar day, plus the offset in days.
		return new Date(now + 7 * 3_600_000 + days * 86_400_000)
			.toISOString()
			.slice(0, 10);
	}
	// Whole minutes: the input shows no seconds.
	return kind === "datetime"
		? new Date(now - (now % 60_000)).toISOString()
		: "";
}

const blank = (value: unknown) =>
	value === null || value === undefined || String(value).trim() === "";

/** Why a filled value cannot be saved: its format, or a number outside the limits. */
export function valueProblem(field: TypedField, value: unknown): string | null {
	if (field.readonly || blank(value)) return null;
	if (["number", "decimal", "money"].includes(field.kind)) {
		const number = Number(value);
		if (!Number.isFinite(number)) return `${field.label} harus berupa angka.`;
		if (field.kind === "number" && !Number.isInteger(number))
			return `${field.label} harus bilangan bulat.`;
		if (field.min !== undefined && number < field.min)
			return `${field.label} paling kecil ${num(field.min)}.`;
		if (field.max !== undefined && number > field.max)
			return `${field.label} paling besar ${num(field.max)}.`;
		return null;
	}
	if (field.kind === "meetings") return meetingsProblem(value);
	if (typeof value !== "string") return null;
	const text = value.trim();
	if (field.pattern && !new RegExp(field.pattern).test(text))
		return field.patternMessage ?? `Format ${field.label} tidak sesuai.`;
	if (field.kind === "email" && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(text))
		return "Tulis alamat e-mail lengkap, misalnya nama@contoh.id.";
	return null;
}

/**
 * What stops the form from being saved, by field. A value that was already stored is left
 * alone: older data must not block a change to something else.
 */
export function formProblems(
	fields: TypedField[],
	values: Record<string, unknown>,
	stored?: Record<string, unknown> | null,
): Record<string, string> {
	const problems: Record<string, string> = {};
	for (const field of fields) {
		if (field.readonly) continue;
		const value = values[field.name];
		if (blank(value)) {
			if (field.required) problems[field.name] = `${field.label} wajib diisi.`;
			continue;
		}
		if (stored && stored[field.name] === value) continue;
		const problem = valueProblem(field, value);
		if (problem) problems[field.name] = problem;
	}
	for (const [start, end] of SPANS) {
		const from = fields.find((field) => field.name === start);
		const to = fields.find((field) => field.name === end);
		if (!from || !to || problems[end]) continue;
		if (stored?.[start] === values[start] && stored?.[end] === values[end])
			continue;
		if (endsBefore(values[start], values[end]))
			problems[end] = `${to.label} mendahului ${from.label.toLowerCase()}.`;
	}
	return problems;
}

/** Fields that open and close a span; the same pairs the server keeps in order. */
const SPANS = [
	["starts_on", "ends_on"],
	["starts_at", "ends_at"],
	["start_date", "end_date"],
	["opens_on", "closes_on"],
	["check_in", "check_out"],
	["year_in", "year_out"],
	["ayah_from", "ayah_to"],
	["starts_minute", "ends_minute"],
] as const;

function endsBefore(start: unknown, end: unknown): boolean {
	if (blank(start) || blank(end)) return false;
	const [from, to] = [Number(start), Number(end)];
	if (Number.isFinite(from) && Number.isFinite(to)) return to < from;
	return Date.parse(String(end)) < Date.parse(String(start));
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
			else if (!row && (field.initial ?? field.column.default)) {
				const cleaned = String(field.initial ?? field.column.default)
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
						out[field.name] = cleaned === "ARRAY" ? [] : cleaned;
					}
				} else if (field.min !== undefined && Number(cleaned) < field.min) {
					out[field.name] = field.min;
				} else {
					out[field.name] = cleaned;
				}
			} else if (
				!row &&
				field.required &&
				(field.kind === "select" || field.kind === "radio") &&
				field.options.length === 1
			) {
				// Nothing to choose between.
				out[field.name] = field.options[0]?.value;
			} else out[field.name] = field.kind === "switch" ? false : "";
		}
	}
	return out;
}
