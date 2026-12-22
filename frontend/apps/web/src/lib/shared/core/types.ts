// Shared demo UI types. Column names and status values follow the database (see schema.generated.ts).

export type Permission =
	| "MANAGE"
	| "APPROVE"
	| "FINANCE_READ"
	| "FINANCE_WRITE"
	| "HR_READ"
	| "HR_WRITE"
	| "ACADEMIC_READ"
	| "ACADEMIC_WRITE"
	| "COUNSELING_READ"
	| "COUNSELING_WRITE"
	| "CONTENT_PUBLISH"
	| "PORTAL_SELF"
	| "SELF_SERVICE"
	| "LETTER_PROCESS"
	| "STORE_SELL"
	| "STORE_MANAGE"
	| "ASSET_MANAGE"
	| "PAYROLL_POST";

export type ColumnKind =
	| "uuid"
	| "text"
	| "int"
	| "decimal"
	| "money"
	| "bool"
	| "date"
	| "datetime"
	| "time"
	| "json"
	| "bytes"
	| "enum";

export interface ColumnDef {
	name: string;
	sql: string;
	kind: ColumnKind;
	/** Required on create (NOT NULL without a default). */
	required: boolean;
	notNull?: boolean;
	default?: string;
	ref?: string;
	enum?: string[];
	unique?: boolean;
}

export interface TableDef {
	name: string;
	module: string;
	unique: string[];
	columns: ColumnDef[];
}

export interface ModuleMeta {
	code: string;
	name: string;
	summary: string;
	category: string;
	categoryRank: number;
	tier: "core" | "plugin" | string;
	dependsOn: string[];
	roles: { code: string; label: string }[];
	prefixes: string[];
	routeCount: number;
	tables: string[];
}

export type Row = Record<string, unknown> & { id: string };

export type Tone =
	| "neutral"
	| "info"
	| "success"
	| "warning"
	| "danger"
	| "accent";

export type InputKind =
	| "text"
	| "textarea"
	| "richtext"
	| "number"
	| "decimal"
	| "money"
	| "date"
	| "datetime"
	| "time"
	| "select"
	| "radio"
	| "checkbox"
	| "switch"
	| "entity"
	| "person"
	| "file"
	| "tags"
	| "json"
	| "grading_scale"
	| "email"
	| "tel"
	| "url"
	| "password"
	| "color"
	| "hidden";

export interface FieldDef {
	name: string;
	label: string;
	kind: InputKind;
	column?: ColumnDef;
	required: boolean;
	readonly?: boolean;
	hidden?: boolean;
	options?: { value: string; label: string }[];
	/** Target table for the entity picker. */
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
	/** Width in the form grid (1 = half, 2 = full). */
	span?: 1 | 2;
	/** Initial value for a new form. */
	initial?: unknown;
}

export interface FieldOverride extends Partial<Omit<FieldDef, "name">> {}

export type Scenario =
	| "normal"
	| "memuat"
	| "kosong"
	| "galat"
	| "terlarang"
	| "offline"
	| "lambat"
	| "nonaktif";

export interface ApiErrorShape {
	status: number;
	code: string;
	message: string;
	ruleRef?: string;
	fieldErrors?: Record<string, string>;
}

export interface Page<T> {
	items: T[];
	total: number;
	nextCursor: number | null;
}

export interface ListParams {
	q?: string;
	filters?: Record<string, string>;
	sort?: { field: string; dir: "asc" | "desc" };
	/** UUID cursor of the next page (`meta.next_cursor` from the previous response). */
	cursor?: string;
	limit?: number;
	where?: (row: Row) => boolean;
}

export interface BulkResult {
	ok: string[];
	failed: { id: string; label: string; reason: string }[];
}
