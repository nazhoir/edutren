import type { InstitutionCategory } from "@edutren/i18n-terms";
import type { FieldOverride, Permission, Row } from "../core/types";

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
}

export interface ChildConfig {
	table: string;
	fk: string;
	label: string;
	columns?: string[];
	/** Allow adding child rows from the detail tab. */
	create?: boolean;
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
	/** Archiving replaces deleting for master data. */
	archivable?: boolean;
	/** Read permission (any one is enough when it is an array). */
	read?: Permission | Permission[];
	write?: Permission;
	importable?: boolean;
	exportable?: boolean;
	children?: ChildConfig[] | false;
	/** Custom component that replaces the generic list. */
	custom?: string;
	/** Extra custom component on the detail page. */
	detailPanel?: string;
	/** A dedicated detail page, a pattern with `{id}` (e.g. `/employees/{id}`). */
	detailPath?: string;
	/** Not shown in the menu (only as a child tab / link target). */
	hidden?: boolean;
	/** Default row filter (e.g. students only). */
	scope?: (row: Row) => boolean;
	/** Sensitive data: show an access warning. */
	sensitive?: string;
	/** The add button label. */
	createLabel?: string;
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
