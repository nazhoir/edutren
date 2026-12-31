import type { InstitutionCategory } from "@edutren/i18n-terms";
import type { FieldOverride, Permission, Row } from "../shared/core/types";

/** The workspace scale where a screen applies (K-60). */
export type ViewScope = "FOUNDATION" | "INSTITUTION";

export interface FormSection {
	title: string;
	description?: string;
	fields: string[];
	/**
	 * An array of child rows filled together with the parent form (e.g. an employee's education
	 * history). Only rendered when adding; editing does not touch the array.
	 */
	repeater?: RepeaterConfig;
}

export interface RepeaterConfig {
	/** Key of an array payload (e.g. `educations`). */
	field: string;
	/** The child table that is the source of the column definitions. */
	table: string;
	/** Child columns shown as inputs. */
	fields: string[];
	/** The minimum number of rows that must be filled. */
	min?: number;
	/** The add row button label. */
	addLabel?: string;
	/** The note under the section title. */
	hint?: string;
	/** Money columns added up under the rows, each times another column when `times` is given. */
	totals?: { field: string; label: string; times?: string }[];
	/** The totals must be equal before saving (debit and credit). */
	balanced?: boolean;
}

export interface ChildConfig {
	table: string;
	fk: string;
	label: string;
	columns?: string[];
	/** Institution categories that have this tab; empty means all of them. */
	units?: InstitutionCategory[];
	/** The property of the parent row that already holds these rows, so none are fetched. */
	from?: string;
	/** One row, for "Tambah …" and "Ubah …"; the label in lower case when left out. */
	singular?: string;
	/** Allow adding child rows from the detail tab. */
	create?: boolean;
	/** Allow changing and removing child rows from the detail tab. */
	edit?: boolean;
	/** Why the rows are fixed for this parent, or `null` while they can still change. */
	locked?: (parent: Row) => string | null;
	/** Column that puts the rows in order, lowest first; newest first when left out. */
	orderBy?: string;
	/** Show the table's row actions (`actions.ts`) on the rows of this tab. */
	rowActions?: boolean;
}

export interface ViewConfig {
	/** URL segment: /modules/<module>/<key>. */
	key: string;
	/** The owning module code, filled by the registry for the feature access matrix. */
	module?: string;
	/**
	 * The parent module that owns the data for a facet module screen (a parent feature split into
	 * its own module, `facets.ts`). Endpoints, the generic path, and feature access use
	 * this module; menus and installation use the facet code.
	 */
	dataModule?: string;
	table: string;
	label: string;
	singular: string;
	description?: string;
	icon?: string;
	/** The menu group within the module. */
	group?: string;
	columns?: string[];
	/** List columns per institution type (e.g. university students show study program & cohort). */
	columnsBy?: Partial<Record<InstitutionCategory, string[]>>;
	search?: string[];
	filters?: string[];
	sort?: { field: string; dir: "asc" | "desc" };
	form?: FormSection[];
	fields?: Record<string, FieldOverride>;
	/** No create/edit (logs, ledgers, computed results). */
	readonly?: boolean;
	create?: boolean;
	/** Is editing allowed? Return the reason when not. */
	editBlocked?: (row: Row) => string | null;
	/** Delete only for drafts; return the reason when not allowed. */
	deleteBlocked?: (row: Row) => string | null;
	/** What the server deletes along with the row, named in the confirmation. */
	deletesWith?: string;
	/** Archiving replaces deleting for master data. */
	archivable?: boolean;
	/** Read permission (any one is enough when it is an array). */
	read?: Permission | Permission[];
	write?: Permission;
	exportable?: boolean;
	children?: ChildConfig[] | false;
	/** Custom component that replaces the generic list. */
	custom?: string;
	/** Component between the title and the list, e.g. where applicants find the form. */
	intro?: string;
	/** Extra custom component on the detail page. */
	detailPanel?: string;
	/** A dedicated detail page, a pattern with `{id}` (e.g. `/employees/{id}`). */
	detailPath?: string;
	/** Not shown in the menu (only as a child tab / link target). */
	hidden?: boolean;
	/** Fixed query of the list, e.g. only graduates (`{ status: "GRADUATED" }`). */
	query?: Record<string, string>;
	/** `false` hides the workflow buttons of the table on a view that is only for reading. */
	rowActions?: false;
	/**
	 * Only the teacher of the class fills this in (K-105): the form offers the classes the account
	 * teaches, the lesson going on now first, and accounts that teach nothing only look.
	 */
	teacherOnly?: boolean;
	/**
	 * Only people the school put in charge fill this in: the route lists what this account is in
	 * charge of, and `note` is said to accounts with nothing on that list.
	 */
	filledBy?: { path: string; note: string };
	/** Said instead of the usual text when the list is empty. */
	emptyHint?: string;
	/** Sensitive data: show an access warning. */
	sensitive?: string;
	/** The add button label. */
	createLabel?: string;
	/** A dialog that fills a whole class at once, next to adding rows one by one. */
	sheet?: { key: string; label: string };
	/** A dedicated add page; when present, the add button opens this route. */
	createPath?: string;
	/** Institution types where this screen applies (empty = all). */
	units?: InstitutionCategory[];
	/**
	 * Workspace scales where this screen shows (empty = both scales). Operational
	 * academic screens are only for institutions; basic academic data also shows
	 * in foundations and is passed down to institutions (K-60).
	 */
	scopes?: ViewScope[];
	/**
	 * K-61: basic data set by the Foundation. Institutions linked to a Foundation
	 * only read; standalone institutions and foundations still write.
	 */
	foundationManaged?: boolean;
	/** Labels per institution type (e.g. "Rombel" vs "Kelas diniyah"). */
	labels?: Partial<Record<InstitutionCategory, string>>;
}

export interface ModuleUi {
	code: string;
	label: string;
	icon: string;
	description: string;
	views: ViewConfig[];
	/** Custom module home component (optional). */
	home?: string;
	/** Institution types where this module applies (empty = all). */
	units?: InstitutionCategory[];
}
