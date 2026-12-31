// Who may save rows from a screen. Master data belongs to managers; the tables below have their
// own endpoints, which let the staff member who does the work save it.
import type { Permission } from "../../shared/core/index";
import { NOT_SCHEDULERS } from "../../shared/core/timetableRoles";
import { facetOfTable } from "../../modules/facets";
import { GENERIC_GRANTS, routePermissions } from "../capabilities";

/** For routes whose permission cannot be read from the backend source (`routePermissions`). */
const STAFF_TABLES: Record<string, Permission> = {
	core_guardianships: "ACADEMIC_WRITE",
	stu_transfers: "ACADEMIC_WRITE",
	hr_transfers: "HR_WRITE",
	grd_learning_objectives: "TEACHING_WRITE",
	grd_components: "TEACHING_WRITE",
	rpt_cocurricular: "TEACHING_WRITE",
	rpt_extracurricular_grades: "TEACHING_WRITE",
	pst_kitab_progress: "TEACHING_WRITE",
	pst_room_inspections: "ACADEMIC_WRITE",
	pst_tahfidz_exams: "ACADEMIC_WRITE",
	pst_halaqah_members: "ACADEMIC_WRITE",
	pt_academic_leaves: "ACADEMIC_WRITE",
	pt_tracer_studies: "ACADEMIC_WRITE",
	crs_sessions: "ACADEMIC_WRITE",
	crs_session_attendance: "ACADEMIC_WRITE",
	bk_programs: "COUNSELING_WRITE",
	bk_classical_services: "COUNSELING_WRITE",
	bk_cases: "COUNSELING_WRITE",
	bk_sessions: "COUNSELING_WRITE",
	bk_referrals: "COUNSELING_WRITE",
	bk_behavior_contracts: "COUNSELING_WRITE",
	bk_anecdotal_notes: "COUNSELING_WRITE",
	bk_home_visits: "COUNSELING_WRITE",
	bk_interest_assessments: "COUNSELING_WRITE",
	bk_parent_summons: "COUNSELING_WRITE",
	pos_outlets: "STORE_MANAGE",
	pos_categories: "STORE_MANAGE",
	pos_products: "STORE_MANAGE",
	pos_shifts: "STORE_SELL",
	pos_suppliers: "STORE_MANAGE",
	pos_purchases: "STORE_MANAGE",
	pos_purchase_items: "STORE_MANAGE",
	pos_consignment_payouts: "STORE_MANAGE",
};

/** Teachers hold the permission for their own work; these records are kept by the office. */
const OFFICE_TABLES: ReadonlySet<string> = new Set([
	"edu_academic_periods",
	"edu_academic_years",
	"mod_students",
	"ppdb_applications",
	"rpt_report_periods",
]);

type WriteMethod = "post" | "patch" | "delete";

/** One of these saves rows of `table` at `endpoint`; `MANAGE` always does. */
export function writePermissions(
	table: string,
	endpoint: string | null,
	method: WriteMethod = "post",
): readonly string[] {
	if (!endpoint) return ["MANAGE"];
	if (endpoint.startsWith("/api/v1/rows/"))
		return GENERIC_GRANTS[table]?.write.length
			? GENERIC_GRANTS[table].write
			: ["MANAGE"];
	const path = method === "post" ? endpoint : `${endpoint}/{id}`;
	return (
		routePermissions(path, method) ?? [STAFF_TABLES[table] ?? "MANAGE"]
	);
}

/** May someone with these permissions list a table that only the generic path serves? */
export const readsRows = (
	permissions: readonly string[],
	table: string,
): boolean =>
	["MANAGE", ...(GENERIC_GRANTS[table]?.read ?? [])].some((one) =>
		permissions.includes(one),
	);

export interface Rights {
	/** Who is signed in, for rows only their owner may act on. */
	userId?: string | null;
	isSuperadmin: boolean;
	/** The active role; some records are kept by the office although teachers hold the permission. */
	roleCode?: string | null;
	permissions: readonly string[];
	/** Installed modules; empty while the session is still loading. */
	enabledModules: readonly string[];
}

/** Marks, learning results, and exam answers (K-82); other tables follow their own screen. */
const TEACHING_TABLES: ReadonlySet<string> = new Set([
	"grd_learning_objectives",
	"grd_components",
	"grd_scores",
	"grd_remedial_logs",
	"rpt_cocurricular",
	"rpt_extracurricular_grades",
	"pst_kitab_progress",
	"pt_grades",
	"pt_bap_logs",
	"lms_submissions",
	"cbt_questions",
	"cbt_student_attempts",
]);

/** May the active role see rows of `table` in a tab of another screen? */
export const mayRead = (rights: Rights, table: string): boolean =>
	!TEACHING_TABLES.has(table) || holds(rights, "TEACHING_READ");

/** False when `table` belongs to an optional module this workspace has not installed. */
export function installed(rights: Rights, table: string): boolean {
	const facet = facetOfTable(table);
	return !facet || enabled(rights, facet);
}

/** Is a module switched on in this workspace? Not loaded yet counts as yes. */
export const enabled = (rights: Rights, module: string): boolean =>
	rights.enabledModules.length === 0 || rights.enabledModules.includes(module);

/**
 * Not loaded yet counts as allowed, so buttons do not flicker away; the server stays the judge.
 */
export function holds(
	rights: Rights,
	needed: string | readonly string[] | undefined,
): boolean {
	return (
		!needed ||
		rights.isSuperadmin ||
		rights.permissions.length === 0 ||
		[needed].flat().some((one) => rights.permissions.includes(one))
	);
}

/** May the active role save rows of `table` at `endpoint`? */
export const maySave = (
	rights: Rights,
	table: string,
	endpoint: string | null,
	method: WriteMethod = "post",
): boolean =>
	holds(rights, "MANAGE") ||
	(holds(rights, writePermissions(table, endpoint, method)) &&
		!(
			(OFFICE_TABLES.has(table) || GENERIC_GRANTS[table]?.office) &&
			NOT_SCHEDULERS.has((rights.roleCode ?? "").toUpperCase())
		));
