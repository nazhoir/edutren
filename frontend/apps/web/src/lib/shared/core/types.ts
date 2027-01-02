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
	| "TEACHING_READ"
	| "TEACHING_WRITE"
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
	"neutral" | "info" | "success" | "warning" | "danger" | "accent";

/** Decides who may upload and open a stored file (`edutren-core/src/files.rs`). */
export type FilePurpose =
	| "EMPLOYEE_DOCUMENT"
	| "EXPENSE_RECEIPT"
	| "APPLICANT_ATTACHMENT"
	| "ACADEMIC_ATTACHMENT"
	| "LETTER_ATTACHMENT"
	| "PAYMENT_PROOF";

export type InputKind =
	| "text"
	| "textarea"
	| "richtext"
	| "number"
	| "decimal"
	| "money"
	| "percent"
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
	| "choices"
	| "weeks"
	| "dates"
	| "json"
	| "grading_scale"
	| "parts"
	| "pairs"
	| "answers"
	| "meetings"
	| "email"
	| "tel"
	| "url"
	| "password"
	| "color"
	| "hidden";

/** Which table an id points at, by the value of `field` in the same row. */
export interface RefBy {
	field: string;
	tables: Record<string, string>;
}

/** One named part of an object column, filled in as text (`kind: "parts"`). */
export interface PartDef {
	name: string;
	label: string;
	/** Lines of the text field; 1 gives a single-line input. */
	rows?: number;
	placeholder?: string;
	hint?: string;
	maxLength?: number;
}

/** The most a money field can take, e.g. what a wallet still holds. */
export interface MoneyLimit {
	label: string;
	minor: number;
}

export interface LimitOf {
	by: string[];
	read: (
		values: Record<string, unknown>,
	) => MoneyLimit | null | Promise<MoneyLimit | null>;
}

/** How a field follows another one, see `FieldOverride.from`. */
export interface DeriveFrom {
	/** The field it follows; with several, whichever the form has. */
	field: string | string[];
	/**
	 * `code`: short code of a name. `slug`: address of a title. `same`: the value itself.
	 * `workday`: whether a calendar event of this kind is a day with lessons.
	 */
	as: "code" | "slug" | "same" | "workday";
}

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
	/** The target table depends on another field: its value picks the table. */
	refBy?: RefBy;
	/** List to pick from when it is narrower than the whole target table. */
	endpoint?: string;
	/** Leave the active institution out of the choices, e.g. where someone moves to. */
	notOwn?: boolean;
	/** Asked in the add form only; the server works it into other columns. */
	formOnly?: boolean;
	placeholder?: string;
	hint?: string;
	min?: number;
	max?: number;
	maxLength?: number;
	pattern?: string;
	patternMessage?: string;
	accept?: string;
	/** For `file`: which private storage rules apply; academic records when left out. */
	purpose?: FilePurpose;
	rows?: number;
	/** Width in the form grid (1 = half, 2 = full). */
	span?: 1 | 2;
	/** Initial value for a new form, written like a column default (`CURRENT_DATE` = today). */
	initial?: unknown;
	/** In a new form: filled in from another field until the user changes it. */
	from?: DeriveFrom;
	/** Show (and send) this field only while another field holds one of these values. */
	showWhen?: { field: string; in: string[] };
	/** Suggest rows of `/refs/<list>` while typing; `store: "hint"` keeps the code of the row. */
	suggest?: { list: string; store?: "label" | "hint" };
	/** For `weeks`: the field that holds how many weeks can be picked. */
	countField?: string;
	/** For `parts`: the parts that can be filled in. */
	parts?: PartDef[];
	/** What the amount is compared with; `by` names the fields that decide it. */
	limit?: LimitOf;
}

export interface FieldOverride extends Partial<Omit<FieldDef, "name">> {}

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
