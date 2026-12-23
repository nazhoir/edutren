// What a Foundation admin may do inside module data.
// Mirror of `backend/crates/edutren-core/src/foundation_policy.rs`; the server enforces it,
// this copy only keeps buttons and menus honest. `foundationPolicy.test.ts` compares the two.

export type FoundationAccess = "view" | "own" | "closed";

export const FOUNDATION_ADMIN = "FOUNDATION_ADMIN";

/** Modules without a row are `view`: read, plus the decisions below. */
export const MODULE_ACCESS: Record<string, FoundationAccess> = {
	accounting: "own",
	ai_assistant: "own",
	approvals: "own",
	blog: "own",
	cooperative: "own",
	counseling: "closed",
	employees: "own",
	google_workspace: "own",
	health: "closed",
	id_cards: "own",
	letters: "own",
	open_api: "own",
	sign: "own",
	website: "own",
	whatsapp: "own",
	ziswaf: "own",
};

/** Write routes kept in `view` modules. `{}` matches one path segment. */
export const DECISIONS: readonly (readonly [method: string, path: string])[] = [
	["POST", "approvals/{}/decide"],
	["POST", "expenses"],
	["POST", "installments/{}/status"],
	["POST", "letters/dispositions/{}/status"],
	["POST", "letters/{}/sign"],
	["POST", "lppm/activities/{}/status"],
	["POST", "lppm/grants/{}/status"],
	["POST", "payroll/runs/{}/post"],
	["POST", "qa/accreditations/{}/status"],
	["POST", "qa/cycles/{}/status"],
	["POST", "qa/findings/{}/status"],
	["POST", "qa/ptk/{}/verify"],
	["POST", "recruitment/{}/stage"],
	["POST", "sign/{}/sign"],
	["PATCH", "students/ppdb-applications/{}"],
	["POST", "students/transfers/{}/status"],
	["POST", "time_off/requests"],
	["POST", "time_off/requests/{}/decide"],
];

/** Basic academic data the Foundation sets; written only in its own workspace. */
export const FOUNDATION_DATA: readonly (readonly [method: string, path: string])[] = [
	["POST", "academic/years"],
	["POST", "academic/years/{}/activate"],
	["POST", "academic/periods"],
	["PATCH", "academic/periods/{}"],
	["POST", "academic/periods/{}/activate"],
	["POST", "academic/subjects"],
	["PUT", "academic/subjects/{}/institutions"],
	["POST", "academic/subject-catalog/adopt"],
	["POST", "academic/grade-levels"],
	["POST", "academic/specializations"],
	["POST", "academic/curricula"],
	["POST", "academic/calendar-events"],
];

/** Mirror of `FOUNDATION_BASIC_TABLES` in `foundation_basic.rs`. */
export const FOUNDATION_BASIC_TABLES: ReadonlySet<string> = new Set([
	"edu_academic_years",
	"edu_academic_periods",
	"edu_subjects",
	"edu_grade_levels",
	"edu_specializations",
	"edu_calendar_events",
	"cur_curricula",
]);

export interface ActiveRole {
	role_code: string;
	scope_type: string;
}

/** Access of the active role to a module; `full` when the policy does not limit it. */
export function moduleAccess(
	role: ActiveRole | null | undefined,
	module: string | undefined,
): "full" | "view" | "closed" {
	if (role?.role_code !== FOUNDATION_ADMIN || !module) return "full";
	const access = MODULE_ACCESS[module] ?? "view";
	if (access === "own") {
		return role.scope_type === "FOUNDATION" ? "full" : "view";
	}
	return access;
}

function listed(
	routes: readonly (readonly [method: string, path: string])[],
	method: string,
	segments: string[],
): boolean {
	return routes.some(([verb, pattern]) => {
		const wanted = pattern.split("/");
		return (
			verb === method.toUpperCase() &&
			wanted.length === segments.length &&
			wanted.every((part, i) => part === "{}" || part === segments[i])
		);
	});
}

/** May the active role call this write route of the module? */
export function mayWrite(
	role: ActiveRole | null | undefined,
	module: string | undefined,
	method: string,
	path: string,
): boolean {
	const access = moduleAccess(role, module);
	if (access !== "view") return access === "full";
	const segments = path
		.replace(/^\/?(api\/v1\/)?/, "")
		.split("/")
		.filter(Boolean);
	return (
		listed(DECISIONS, method, segments) ||
		(role?.scope_type === "FOUNDATION" &&
			listed(FOUNDATION_DATA, method, segments))
	);
}

/** May the active role add, edit, or delete rows of this table? */
export function mayWriteTable(
	role: ActiveRole | null | undefined,
	module: string | undefined,
	table: string | undefined,
): boolean {
	const access = moduleAccess(role, module);
	return (
		access === "full" ||
		(access === "view" &&
			role?.scope_type === "FOUNDATION" &&
			FOUNDATION_BASIC_TABLES.has(table ?? ""))
	);
}
