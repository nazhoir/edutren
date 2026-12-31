// The spreadsheet columns of one screen, taken from the configuration of its add form.

import type { ColumnDef } from "../../shared/core/index";
import type { ViewConfig } from "../../modules/index";
import { SCHEMA } from "../../shared/schema/schema";
import {
	coerceValue,
	formSections,
	initialValues,
	liveColumns,
	type TypedField,
} from "../data/form";
import { IMPORT_SPECS, type ImportSpec } from "./specs";

export type ImportKind =
	| "text"
	| "integer"
	| "decimal"
	| "money"
	| "date"
	| "datetime"
	| "time"
	| "choice"
	| "boolean"
	| "reference"
	| "list";

export interface ImportColumn {
	/** API field name; also accepted as a column title. */
	name: string;
	label: string;
	kind: ImportKind;
	required: boolean;
	options?: { value: string; label: string }[];
	/** The table a `reference` column points at. */
	ref?: string;
	hint?: string;
	example?: string;
	min?: number;
	max?: number;
	maxLength?: number;
	pattern?: string;
	patternMessage?: string;
	/** Sent when the cell is empty (the form's initial value). */
	fallback?: unknown;
	/** `time` columns stored as minutes since midnight. */
	minutes?: boolean;
	/** The form field, for values whose API type differs from their text. */
	field?: TypedField;
}

const EXAMPLES: Record<string, string> = {
	nik: "3512150312100001",
	nis: "2526001",
	nisn: "0101234567",
	full_name: "Siti Contoh",
	birth_place: "Situbondo",
	religion: "Islam",
	phone: "081234567890",
	guardian_phone: "081234567890",
	contact_phone: "081234567890",
	email: "nama@contoh.sch.id",
	isbn: "9786020000000",
	barcode: "8991234567890",
	unit: "pcs",
	period: "2026",
};

/** Kinds that cannot be typed into a cell. */
const UNSUPPORTED = new Set([
	"file",
	"json",
	"parts",
	"pairs",
	"meetings",
	"answers",
	"grading_scale",
	"password",
	"color",
]);

function kindOfField(field: TypedField): ImportKind {
	switch (field.kind) {
		case "money":
			return "money";
		case "number":
			return "integer";
		case "decimal":
			return "decimal";
		case "date":
			return "date";
		case "datetime":
			return "datetime";
		case "time":
			return "time";
		case "select":
		case "radio":
			return field.options.length ? "choice" : "text";
		case "switch":
		case "checkbox":
			return "boolean";
		case "entity":
		case "person":
			return "reference";
		case "tags":
			return "list";
		default:
			return "text";
	}
}

function columnOfField(field: TypedField, require: boolean): ImportColumn {
	const initial = initialValues([{ fields: [field] }])[field.name];
	const fallback = field.column.default
		? (coerceValue(field, initial) ?? undefined)
		: undefined;
	const kind = kindOfField(field);
	return {
		name: field.name,
		label: field.label,
		kind,
		required:
			(require || field.required) &&
			fallback === undefined &&
			kind !== "boolean",
		options: kind === "choice" ? field.options : undefined,
		ref: kind === "reference" ? field.ref : undefined,
		hint: field.hint,
		example: EXAMPLES[field.name],
		min: field.min,
		max: field.max,
		maxLength: field.maxLength,
		pattern: field.pattern,
		patternMessage: field.patternMessage?.replace(/\s*\([A-Z_]+\)/, ""),
		fallback,
		minutes: kind === "time" && /_minute$/.test(field.name),
		field,
	};
}

export function importSpec(
	view: ViewConfig | undefined,
): ImportSpec | undefined {
	return view && !view.readonly && Object.hasOwn(IMPORT_SPECS, view.table)
		? IMPORT_SPECS[view.table]
		: undefined;
}

/** Required form fields that a spreadsheet cannot carry; such a table must not be listed. */
export function missingRequired(
	view: ViewConfig,
	category?: string | null,
): string[] {
	const spec = importSpec(view);
	if (!spec || spec.columns) return [];
	const present = new Set(importColumns(view, category).map((c) => c.name));
	return formFields(view, category)
		.filter((field) => {
			const column = columnOfField(field, false);
			return column.required && !present.has(field.name);
		})
		.map((field) => field.name);
}

function formFields(view: ViewConfig, category?: string | null): TypedField[] {
	const columns = liveColumns(
		SCHEMA[view.table]?.columns as ColumnDef[] | undefined,
	);
	return formSections(view, columns, category)
		.flatMap((section) => section.fields)
		.filter((field) => !field.readonly);
}

export function importColumns(
	view: ViewConfig,
	category?: string | null,
): ImportColumn[] {
	const spec = importSpec(view);
	if (!spec) return [];
	if (spec.columns) return spec.columns;
	const fields = formFields(view, category).filter(
		(field) =>
			!UNSUPPORTED.has(field.kind) &&
			!((field.kind === "entity" || field.kind === "person") && !field.ref) &&
			!spec.omit?.includes(field.name),
	);
	const chosen = spec.fields
		? spec.fields.flatMap((name) => fields.filter((f) => f.name === name))
		: fields;
	return chosen.map((field) =>
		columnOfField(field, spec.require?.includes(field.name) ?? false),
	);
}
