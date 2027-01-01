// The form of a child tab on a record page (`create` and `edit` on a `ChildConfig`).
import type { ColumnDef } from "../../shared/core/index";
import {
	type ChildConfig,
	MODULES,
	type ViewConfig,
} from "../../modules/index";
import { SCHEMA } from "../../shared/schema/schema";
import { endpointForTable, writeEndpointForTable } from "../adapter";
import { routeAllows } from "../capabilities";
import {
	acceptedFields,
	canFill,
	formSections,
	liveColumns,
	type TypedField,
} from "./form";

export interface AddForm {
	view: ViewConfig;
	fields: TypedField[];
	/** Where a new row is sent; `{id}` stands for the parent record. */
	endpoint: string;
	/** Sends the row; the view's own endpoint when left out. */
	send?: (body: Record<string, unknown>) => Promise<unknown>;
}

/** The view that describes a child table: its own screen when it has one. */
export function childView(child: ChildConfig, moduleCode?: string): ViewConfig {
	const own = MODULES.flatMap((mod) => mod.views).find(
		(view) => view.table === child.table && !view.custom,
	);
	return (
		own ?? {
			key: child.table,
			table: child.table,
			label: child.label,
			singular: child.label,
			module: moduleCode,
		}
	);
}

/** The write route of a child row: under its parent when the module adds it there. */
export function childEndpoint(
	child: ChildConfig,
	moduleCode: string | undefined,
	method: "post" | "patch" | "delete",
): string | null {
	const nested = endpointForTable(child.table);
	return method === "post" &&
		nested?.includes("{id}") &&
		routeAllows(nested, "post")
		? nested
		: writeEndpointForTable(child.table, moduleCode, method);
}

/** `null` when the server cannot add such a row, or needs more than one plain form. */
export function childForm(
	child: ChildConfig,
	moduleCode?: string,
	category?: string | null,
	method: "post" | "patch" = "post",
): AddForm | null {
	if (method === "post" ? !child.create : !child.edit) return null;
	const view = childView(child, moduleCode);
	const endpoint = childEndpoint(child, view.module, method);
	if (!endpoint) return null;
	const sections = formSections(
		view,
		liveColumns(SCHEMA[child.table]?.columns as ColumnDef[] | undefined),
		category,
	);
	if (sections.some((section) => section.repeater)) return null;
	const asked = sections
		.flatMap((section) => section.fields)
		// The record on screen is the parent, so it is not asked for again.
		.filter((field) => field.name !== child.fk);
	if (method === "post" && !canFill(endpoint, child.table, asked)) return null;
	const fields = acceptedFields(
		endpoint,
		child.table,
		asked,
		method === "patch",
	);
	return fields.some((field) => !field.readonly) ? { view, fields, endpoint } : null;
}
