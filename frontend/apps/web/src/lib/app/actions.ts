// Per-row workflow actions for the real UI.
//
// Module configuration only stores tables, not actions: actions are derived from dataset tables
// and real POST routes (`capabilities.ts`). Buttons only show when the endpoint exists, and
// action forms use the same typed fields as the add form (see `form.ts`).
import type { Component } from "svelte";
import { COURSES_ACTIONS } from "../modules/courses/actions";
import { EDUCATION_ACTIONS } from "../modules/education/actions";
import { EVOTE_ACTIONS } from "../modules/evote/actions";
import { FINANCE_ACTIONS } from "../modules/finance/actions";
import { GOVERNANCE_ACTIONS } from "../modules/governance/actions";
import { HIGHER_ACTIONS } from "../modules/higher/actions";
import { HR_ACTIONS } from "../modules/hr/actions";
import { OPERATIONS_ACTIONS } from "../modules/operations/actions";
import { SERVICES_ACTIONS } from "../modules/services/actions";
import { WEB_ACTIONS } from "../modules/web/actions";
import { type ActiveRole, mayWrite } from "../shared/core/foundationPolicy";
import type { FilePurpose, InputKind, MoneyLimit, Permission, Row } from "../shared/core/index";
import { NOT_SCHEDULERS } from "../shared/core/timetableRoles";
import type { ViewConfig } from "../modules/index";
import { isBlank, statusField, statusFieldOf } from "./actionFields";
import { readEndpointForTable } from "./adapter";
import {
	GENERIC_DELETE_LOCKS,
	routeAllows,
	routePermissions,
	STATUS_STEPS,
} from "./capabilities";
import { enabled, holds, installed, type Rights } from "./data/writeAccess";

export interface ActionField {
	name: string;
	label: string;
	kind: InputKind;
	required: boolean;
	options?: { value: string; label: string }[];
	/** Values of `options` that apply to this row, e.g. the next steps of its status. */
	allowed?: (row: Row) => readonly string[];
	ref?: string;
	/** List to pick from for this row, when it is narrower than the whole target table. */
	endpoint?: (row: Row) => string;
	hint?: string | ((row: Row) => string);
	placeholder?: string;
	/** For a short list of its own: said when it is empty; a single choice is picked by itself. */
	emptyText?: string;
	accept?: string;
	/** Who may open the file of a `file` field. */
	purpose?: FilePurpose;
	/** Only asked, and then required as marked, while another field has one of these values. */
	showWhen?: { field: string; in: string[] };
	initial?: (row: Row) => unknown;
	/** What the amount is compared with; `by` names the fields that decide it. */
	limit?: {
		by?: string[];
		read: (
			row: Row,
			values: Record<string, unknown>,
		) => MoneyLimit | null | Promise<MoneyLimit | null>;
	};
}

/** Props of an action that brings its own dialog. */
export interface ActionPanelProps {
	row: Row;
	onClose: () => void;
	onDone: (message: string) => void;
}

export interface RowAction {
	table: string;
	/** Segmen terakhir setelah `/{id}/`: `decide`, `status`, `pay`, … */
	key: string;
	label: string;
	/** The action changes the status; shown in the workflow status column. */
	statusAction: boolean;
	tone: "primary" | "danger" | "neutral";
	confirm?: string;
	/** Optional ordered workflow stages shown above the form in ActionDialog. */
	steps?: string[];
	/** Optional link to the dedicated management screen for this row. */
	detailLink?: { label: string; href: (row: Row) => string };
	/** Optional custom success message shown after a non-pending action finishes. */
	successMessage?: string;
	fields: ActionField[];
	/** Turns the filled fields into the request body, or into messages per field. */
	toBody?: (
		values: Record<string, unknown>,
		row: Row,
	) => { body: Record<string, unknown> } | { errors: Record<string, string> };
	/** Source statuses that allow the action; empty = all statuses. */
	from?: string[];
	/** The status column of this table (`status` or `stage`). */
	statusColumn: string;
	/** Hide the action for certain rows; `parent` is the record whose tab lists the row. */
	hideWhen?: (row: Row, parent?: Row) => boolean;
	/** The route, when it is not `POST …/{id}/<key>` on the table's own endpoint. */
	request?: {
		method: "get" | "post" | "patch" | "put" | "delete";
		path: string;
		/** Values for the names in `path`; without it `{id}` is the row itself. */
		params?: (row: Row) => Record<string, unknown>;
	};
	/** Opens this dialog instead of the generated form. */
	dialog?: () => Promise<{ default: Component<ActionPanelProps> }>;
	/** Hidden for roles that may only read the timetable. */
	schedulerOnly?: boolean;
	/** Hidden for roles without this permission, when it differs from saving the row. */
	permission?: Permission | readonly Permission[];
	/** Hidden on this row for this user, e.g. the drawer of another cashier. */
	allowed?: (row: Row, rights: Rights) => boolean;
	/** Table the action writes, when it is not the row's own; hidden while its module is missing. */
	writes?: string;
	/** Another module the action belongs to; hidden while this workspace has not switched it on. */
	module?: string;
}

/** Fields asked for the values chosen so far. */
export const askedFields = (
	fields: ActionField[],
	values: Record<string, unknown>,
): ActionField[] =>
	fields.filter(
		({ showWhen }) =>
			!showWhen || showWhen.in.includes(String(values[showWhen.field] ?? "")),
	);

const TYPED_TEXT = new Set(["text", "textarea", "richtext", "password"]);

/** Message per required field that is still empty. */
export function missingFields(
	fields: ActionField[],
	values: Record<string, unknown>,
): Record<string, string> {
	return Object.fromEntries(
		fields
			.filter((field) => field.required && isBlank(values[field.name]))
			.map((field) => [field.name, `${field.label} wajib diisi.`]),
	);
}

/** The server reads an empty date, number, or id as `null`, not as an empty text. */
export function actionBody(
	fields: ActionField[],
	values: Record<string, unknown>,
): Record<string, unknown> {
	const typed = new Set(
		fields.filter(({ kind }) => TYPED_TEXT.has(kind)).map(({ name }) => name),
	);
	return Object.fromEntries(
		Object.entries(values)
			.filter(([name]) => fields.some((field) => field.name === name))
			.map(([name, value]) => [
			name,
			value === "" && !typed.has(name) ? null : value,
		]),
	);
}

export const ACTIONS: Record<string, RowAction[]> = {
	...COURSES_ACTIONS,
	...EDUCATION_ACTIONS,
	...EVOTE_ACTIONS,
	...FINANCE_ACTIONS,
	...GOVERNANCE_ACTIONS,
	...HIGHER_ACTIONS,
	...HR_ACTIONS,
	...OPERATIONS_ACTIONS,
	...SERVICES_ACTIONS,
	...WEB_ACTIONS,
};

/** The status button of plain records: offers exactly the steps the server allows. */
function statusStep(table: string): RowAction[] {
	const flow = STATUS_STEPS[table];
	if (!flow) return [];
	const next = [...new Set(Object.values(flow.steps).flat())];
	return [
		{
			table,
			key: "status",
			label: "Ubah status",
			statusAction: true,
			tone: "neutral",
			statusColumn: "status",
			from: Object.keys(flow.steps),
			permission: flow.permissions as readonly Permission[],
			request: {
				method: "post",
				path: `/api/v1/rows/${flow.module}/${table}/{id}/status`,
			},
			fields: [
				{
					...statusFieldOf("status", "Status baru", next, undefined, table),
					allowed: (row) => flow.steps[String(row.status)] ?? [],
				},
			],
		},
	];
}

/** Actions for a table, filtered to endpoints that really exist. */
export function actionsFor(
	table: string,
	moduleCode?: string,
	role?: ActiveRole | null,
	rights?: Rights,
): RowAction[] {
	// Actions always attach to the module's direct route; the generic `/rows` path only
	// provides GET/PATCH/DELETE, so it never has workflow actions.
	const base = readEndpointForTable(table, moduleCode);
	const offered = [
		...(ACTIONS[table] ?? []),
		...statusStep(table),
	].filter((action) => {
		if (!base && !action.request) return false;
		if (action.schedulerOnly && NOT_SCHEDULERS.has(role?.role_code ?? ""))
			return false;
		const { method, path } = action.request ?? {
			method: "post",
			path: `${base}/{id}/${action.key}`,
		};
		if (
			rights &&
			!(
				holds(rights, action.permission) &&
				holds(rights, routePermissions(path, method)) &&
				installed(rights, action.writes ?? table) &&
				(!action.module || enabled(rights, action.module))
			)
		)
			return false;
		return (
			routeAllows(path, method) && mayWrite(role, moduleCode, method, path)
		);
	});
	if (!rights) return offered;
	return offered.map((action) => {
		const { allowed, hideWhen } = action;
		return allowed
			? {
					...action,
					hideWhen: (row, parent) =>
						!allowed(row, rights) || Boolean(hideWhen?.(row, parent)),
				}
			: action;
	});
}

/**
 * The status column & actions that apply to a row. Actions whose source status does not match are not
 * shown, so buttons the handler would certainly reject are never visible.
 */
export function actionsForRow(
	actions: RowAction[],
	row: Row,
	parent?: Row,
): RowAction[] {
	return actions.filter((action) => {
		if (action.hideWhen?.(row, parent)) return false;
		if (!action.from?.length) return true;
		const current = row[action.statusColumn];
		return current == null || action.from.includes(String(current));
	});
}

/** Why the server would refuse to delete this row, by its status. */
export function deleteLock(table: string, row: Row): string | null {
	const lock = GENERIC_DELETE_LOCKS[table];
	return lock && row.status != null && !lock.statuses.includes(String(row.status))
		? lock.message
		: null;
}

/** The name of the status column that is meaningful for this view. */
export function statusColumnOf(table: string): string {
	return statusField(table);
}

export { syncJobBody } from "./actionFields";
export type { ViewConfig };
