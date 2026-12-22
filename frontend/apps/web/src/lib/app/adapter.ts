// The single data adapter contract for the Edutren UI.
// - Real routes use the HttpApiAdapter (calling `/api/v1/*` through the HttpOnly cookie).

import { EdutrenApiError } from "@edutren/api-client";
import { session } from "#lib";
import type {
	ListResult,
	PendingChange,
	WriteResult,
} from "../shared/core/errors";
import { ApiError } from "../shared/core/errors";
import type { BulkResult, ListParams, Row } from "../shared/core/index";
import type { ViewConfig } from "../shared/modules/index";
import { approverRoles, pendingApprovalNotice } from "./approvalNotice";
import {
	GENERIC_READABLE_TABLES,
	GENERIC_WRITABLE_TABLES,
	routeAllows,
} from "./capabilities";
import { signalApiError } from "./moduleSignals";

export type { ListResult, PendingChange, WriteResult };
/** Marker for a `202` response: the change is held for approval (see `generic_crud`). */
export function isPending(value: unknown): value is PendingChange {
	return (
		typeof value === "object" &&
		value !== null &&
		(value as { pending?: unknown }).pending === true
	);
}

/** Result of a workflow action (e.g. `POST /invoicing/{id}/pay`). */
export interface ActionResult {
	row?: Row;
	message: string;
	pending?: boolean;
}

export interface DataAdapter {
	readonly mode: "live";
	listRows(
		view: ViewConfig,
		params?: ListParams & { searchFields?: string[]; archived?: boolean },
	): ListResult | Promise<ListResult>;
	getRow(table: string, id: string, view?: ViewConfig): Row | Promise<Row>;
	createRow(
		view: ViewConfig,
		values: Record<string, unknown>,
	): WriteResult | Promise<WriteResult>;
	updateRow(
		view: ViewConfig,
		id: string,
		values: Record<string, unknown>,
	): WriteResult | Promise<WriteResult>;
	deleteRow(view: ViewConfig, id: string): WriteResult | Promise<WriteResult>;
	archiveRow(
		view: ViewConfig,
		id: string,
		archived: boolean,
	): Row | Promise<Row>;
	importRows(
		view: ViewConfig,
		records: Record<string, unknown>[],
		options?: { dryRun?: boolean },
	): Promise<{
		valid: number;
		failed: number;
		queued: number;
		errors: { row: number; message: string }[];
	}>;
	/** Run a workflow action `POST /{id}/{action}` on one row. */
	runAction(
		view: ViewConfig,
		id: string,
		action: string,
		values: Record<string, unknown>,
	): ActionResult | Promise<ActionResult>;
}

/** Map of table/view -> backend API prefix `/api/v1/...` (only routes that really exist). */
const TABLE_ENDPOINT: Record<string, string> = {
	// inti
	core_number_formats: "/api/v1/number-formats",
	core_notifications: "/api/v1/notifications",
	core_announcements: "/api/v1/announcements",
	core_audit_logs: "/api/v1/audit-logs",
	core_custom_roles: "/api/v1/roles/custom",
	// approvals
	mod_approval_policies: "/api/v1/approval-policies",
	mod_approval_requests: "/api/v1/approvals",
	mod_approval_categories: "/api/v1/approvals/categories",
	// students & employees
	mod_students: "/api/v1/students",
	core_guardianships: "/api/v1/students/{id}/guardians",
	ppdb_waves: "/api/v1/students/ppdb-waves",
	ppdb_applications: "/api/v1/students/ppdb-applications",
	stu_transfers: "/api/v1/students/transfers",
	mod_employees: "/api/v1/employees",
	hr_positions: "/api/v1/employees/positions",
	hr_position_assignments: "/api/v1/employees/position-assignments",
	hr_transfers: "/api/v1/employees/transfers",
	// akademik
	edu_academic_years: "/api/v1/academic/years",
	edu_academic_periods: "/api/v1/academic/periods",
	edu_subjects: "/api/v1/academic/subjects",
	edu_rooms: "/api/v1/academic/rooms",
	edu_calendar_events: "/api/v1/academic/calendar-events",
	edu_promotion_batches: "/api/v1/academic/promotions",
	edu_study_groups: "/api/v1/academic/study-groups",
	edu_grade_levels: "/api/v1/academic/grade-levels",
	edu_specializations: "/api/v1/academic/specializations",
	edu_schedules: "/api/v1/academic/schedules",
	cur_curricula: "/api/v1/academic/curricula",
	grd_components: "/api/v1/academic/grade-components",
	grd_scores: "/api/v1/academic/scores",
	edu_teaching_assignments: "/api/v1/academic/teaching-assignments",
	rpt_report_periods: "/api/v1/academic/report-periods",
	rpt_cards: "/api/v1/academic/report-cards",
	rpt_templates: "/api/v1/academic/report-templates",
	cur_teaching_modules: "/api/v1/teaching_modules",
	// letters & signatures
	mod_letters: "/api/v1/letters",
	ltr_templates: "/api/v1/letters/templates",
	ltr_requests: "/api/v1/letters/requests",
	ltr_incoming: "/api/v1/letters/incoming",
	ltr_dispositions: "/api/v1/letters/dispositions",
	mod_sign_documents: "/api/v1/sign",
	// toko
	pos_outlets: "/api/v1/pos/outlets",
	pos_products: "/api/v1/pos/products",
	pos_shifts: "/api/v1/pos/shifts",
	mod_pos_sales: "/api/v1/pos",
	// pesantren (Islamic boarding school)
	pst_halaqahs: "/api/v1/boarding/halaqahs",
	pst_kitabs: "/api/v1/boarding/kitabs",
	pst_visits: "/api/v1/boarding/visits",
	edu_dormitories: "/api/v1/boarding/dormitories",
	edu_leave_permits: "/api/v1/boarding/leave-permits",
	edu_health_visits: "/api/v1/boarding/health-visits",
	edu_dorm_placements: "/api/v1/boarding/placements",
	edu_tahfidz_logs: "/api/v1/boarding/tahfidz",
	pst_prayer_attendance: "/api/v1/boarding/prayer",
	// BK
	bk_programs: "/api/v1/counseling/programs",
	bk_cases: "/api/v1/counseling/cases",
	bk_sessions: "/api/v1/counseling/sessions",
	bk_home_visits: "/api/v1/counseling/home-visits",
	bk_requests: "/api/v1/counseling/requests",
	bk_interest_assessments: "/api/v1/counseling/interests",
	bk_parent_summons: "/api/v1/counseling/summons",
	// LMS & CBT
	lms_courses: "/api/v1/elearning/courses",
	lms_submissions: "/api/v1/elearning/submissions",
	cbt_exams: "/api/v1/cbt/exams",
	cbt_exam_sessions: "/api/v1/cbt/sessions",
	cbt_student_attempts: "/api/v1/cbt/attempts",
	cbt_question_banks: "/api/v1/cbt/banks",
	// higher education
	pt_courses: "/api/v1/higher_ed/courses",
	pt_class_offerings: "/api/v1/higher_ed/class-offerings",
	pt_krs_entries: "/api/v1/higher_ed/krs",
	pt_faculties: "/api/v1/higher_ed/faculties",
	pt_study_programs: "/api/v1/higher_ed/study-programs",
	pt_concentrations: "/api/v1/higher_ed/concentrations",
	pt_theses: "/api/v1/higher_ed/theses",
	pt_bap_logs: "/api/v1/higher_ed/bap",
	pt_yudisium_graduations: "/api/v1/higher_ed/yudisium",
	pt_mbkm_rpl_conversions: "/api/v1/higher_ed/mbkm",
	pt_kkn_batches: "/api/v1/higher_ed/kkn/batches",
	pt_kkn_groups: "/api/v1/higher_ed/kkn/groups",
	pt_kkn_daily_logs: "/api/v1/higher_ed/kkn/logs",
	pt_ceremonies: "/api/v1/higher_ed/ceremonies",
	pt_student_semesters: "/api/v1/higher_ed/student-semesters",
	pt_grades: "/api/v1/higher_ed/grades",
	// kursus (LKP)
	crs_programs: "/api/v1/courses/programs",
	crs_batches: "/api/v1/courses/batches",
	crs_enrollments: "/api/v1/courses/enrollments",
	crs_assessments: "/api/v1/courses/assessments",
	crs_certificates: "/api/v1/courses/certificates",
	// attendance, leave, claims, payroll, performance
	mod_attendance: "/api/v1/attendance",
	mod_leave_requests: "/api/v1/time_off/requests",
	mod_time_off_balances: "/api/v1/time_off/balances",
	mod_expense_claims: "/api/v1/expenses",
	mod_payroll_runs: "/api/v1/payroll/runs",
	mod_payslips: "/api/v1/payroll/payslips",
	mod_appraisal_cycles: "/api/v1/appraisals/cycles",
	mod_appraisals: "/api/v1/appraisals/records",
	mod_applicants: "/api/v1/recruitment",
	// cards, invoices, wallet, assets, inventory
	mod_id_cards: "/api/v1/id_cards",
	mod_id_card_templates: "/api/v1/id_cards/templates",
	mod_invoices: "/api/v1/invoicing",
	mod_wallets: "/api/v1/wallet",
	// Child/transaction tables: only have nested routes; list & detail go through the generic path.
	cms_pages: "/api/v1/website/websites/{id}/pages",
	cbt_questions: "/api/v1/cbt/banks/{id}/questions",
	mod_employee_educations: "/api/v1/employees/{id}/educations",
	qa_ptk_actions: "/api/v1/qa/findings/{id}/ptk",
	repo_item_files: "/api/v1/repository/items/{id}/files",
	mod_savings_withdrawals: "/api/v1/wallet/{id}/savings/withdrawals",
	mod_assets: "/api/v1/assets",
	mod_inventory_items: "/api/v1/inventory/items",
	mod_inventory_warehouses: "/api/v1/inventory/warehouses",
	mod_inventory_stock: "/api/v1/inventory/items",
	// finance
	mod_accounts: "/api/v1/accounting/accounts",
	mod_budgets: "/api/v1/accounting/budgets",
	mod_journals: "/api/v1/accounting/journals",
	// discipline points & student care
	saf_discipline_points: "/api/v1/discipline/points",
	saf_warning_letters: "/api/v1/discipline/warning-letters",
	// student affairs
	saf_extracurriculars: "/api/v1/student_affairs/extracurriculars",
	saf_student_orgs: "/api/v1/student_affairs/orgs",
	saf_evote_elections: "/api/v1/evote/elections",
	// industri
	ind_partners_dudi: "/api/v1/industry/partners",
	ind_pkl_placements: "/api/v1/industry/placements",
	ind_bkk_jobs: "/api/v1/industry/bkk-jobs",
	// library
	lib_catalog_books: "/api/v1/library/books",
	lib_circulations: "/api/v1/library/circulations",
	lib_ebooks: "/api/v1/library/ebooks",
	// jurnal, repositori, situs
	jrn_submissions: "/api/v1/journal/submissions",
	jrn_journals: "/api/v1/journal/journals",
	repo_items: "/api/v1/repository/items",
	cms_websites: "/api/v1/website/websites",
	cms_blog_posts: "/api/v1/blog/posts",
	cms_blog_categories: "/api/v1/blog/categories",
	// cross-instance federation
	// pddikti & quality assurance
	pddikti_sync_configs: "/api/v1/pddikti/configs",
	pddikti_sync_jobs: "/api/v1/pddikti/jobs",
	pddikti_entity_mappings: "/api/v1/pddikti/mappings",
	qa_spmi_standards: "/api/v1/qa/standards",
	qa_ami_cycles: "/api/v1/qa/cycles",
	qa_ami_findings: "/api/v1/qa/findings",
	qa_rtm_minutes: "/api/v1/qa/rtm",
	qa_spme_accreditations: "/api/v1/qa/accreditations",
	lppm_grants: "/api/v1/lppm/grants",
	lppm_outputs_hki: "/api/v1/lppm/outputs",
	lppm_campus_activities: "/api/v1/lppm/activities",
	lppm_bkd_summaries: "/api/v1/lppm/bkd",
	// 63 modules: new modules (crates mod-services & mod-integrations)
	alm_alumni: "/api/v1/alumni",
	alm_posts: "/api/v1/alumni/posts",
	ins_plans: "/api/v1/installments",
	ins_schedules: "/api/v1/installments/schedules",
	zis_programs: "/api/v1/ziswaf/programs",
	zis_receipts: "/api/v1/ziswaf/receipts",
	zis_distributions: "/api/v1/ziswaf/distributions",
	kop_members: "/api/v1/cooperative/members",
	kop_savings: "/api/v1/cooperative/savings",
	kop_loans: "/api/v1/cooperative/loans",
	shp_products: "/api/v1/parent_shop/products",
	shp_orders: "/api/v1/parent_shop/orders",
	shp_order_items: "/api/v1/parent_shop/order-items",
	gst_rooms: "/api/v1/guest_house/rooms",
	gst_bookings: "/api/v1/guest_house/bookings",
	ksk_devices: "/api/v1/kiosk/devices",
	trn_vehicles: "/api/v1/transport/vehicles",
	trn_routes: "/api/v1/transport/routes",
	trn_passengers: "/api/v1/transport/passengers",
	trn_boardings: "/api/v1/transport/boardings",
	fo_visitors: "/api/v1/front_office/visitors",
	obe_outcomes: "/api/v1/obe/outcomes",
	obe_course_maps: "/api/v1/obe/course-maps",
	obe_attainments: "/api/v1/obe/attainments",
	oapi_webhooks: "/api/v1/open_api/webhooks",
	oapi_deliveries: "/api/v1/open_api/deliveries",
	dpd_settings: "/api/v1/dapodik_emis/settings",
	wa_settings: "/api/v1/whatsapp/settings",
	wa_templates: "/api/v1/whatsapp/templates",
	ai_settings: "/api/v1/ai_assistant/settings",
};

/** The list/write endpoint for a table, or `null` when it is not registered in the backend yet. */
export function endpointForTable(table: string): string | null {
	return TABLE_ENDPOINT[table] ?? null;
}

/**
 * Lightweight reference endpoint (id + label only) for relation pickers.
 *
 * A table's full list is guarded by the domain read permission; the picker is used by all roles
 * (teachers picking students, treasurers picking employees), so it uses `/api/v1/refs`
 * which only returns the id, label, and hint in the caller's workspace.
 */
const REFERENCE_SLUG: Record<string, string> = {
	mod_students: "students",
	mod_employees: "employees",
	edu_study_groups: "study-groups",
	edu_teaching_assignments: "teaching-assignments",
	edu_subjects: "subjects",
	edu_academic_periods: "periods",
	edu_rooms: "rooms",
	jrn_journals: "journals",
	lib_catalog_books: "books",
	mod_inventory_warehouses: "warehouses",
	core_institutions: "institutions",
	core_users: "users",
};

export function referenceEndpointForTable(table: string): string | null {
	const slug = REFERENCE_SLUG[table];
	return slug ? `/api/v1/refs/${slug}` : null;
}

/**
 * **Per-table** read routes for staff roles that have the domain read permission but not
 * `Manage` (e.g. teachers in `/teacher/*`).
 *
 * These tables have no direct endpoint, so `readEndpointForTable` falls back
 * to the generic `/rows` path guarded by `Manage`. But the module has a list endpoint
 * with `*Read` that returns the same data; this map closes that gap.
 */
const READ_ENDPOINT_OVERRIDE: Record<string, string> = {
	edu_schedules: "/api/v1/academic/schedules",
	grd_scores: "/api/v1/academic/scores",
	rpt_cards: "/api/v1/academic/report-cards",
	edu_promotion_batches: "/api/v1/academic/promotions",
	pt_krs_entries: "/api/v1/higher_ed/krs",
	pst_halaqahs: "/api/v1/boarding/halaqahs",
	pst_kitabs: "/api/v1/boarding/kitabs",
	mod_attendance: "/api/v1/attendance",
	cur_teaching_modules: "/api/v1/teaching_modules",
	lms_courses: "/api/v1/elearning/courses",
	cbt_exams: "/api/v1/cbt/exams",
	saf_discipline_points: "/api/v1/discipline/points",
	edu_study_groups: "/api/v1/academic/study-groups",
};

/** The read endpoint for a table: the module's `*Read` route first, then the direct route. */
export function staffReadEndpointForTable(
	table: string,
	moduleCode?: string,
): string | null {
	const override = READ_ENDPOINT_OVERRIDE[table];
	if (override && routeAllows(override, "get")) return override;
	return readEndpointForTable(table, moduleCode);
}

/**
 * The write endpoint for a row: the module's direct path **when that route really
 * supports the requested method**, otherwise the generic path `/api/v1/rows/{module}/{table}`.
 *
 * Without the method check, Edit/Delete buttons would light up on tables whose direct route
 * is only GET/POST, and then end in `405 Method Not Allowed`.
 */
export function writeEndpointForTable(
	table: string,
	moduleCode?: string,
	method: "post" | "patch" | "delete" = "patch",
): string | null {
	const direct = endpointForTable(table);
	if (direct && !direct.includes("{id}")) {
		const needed = method === "post" ? direct : `${direct}/{id}`;
		if (routeAllows(needed, method)) return direct;
	}
	const module = GENERIC_WRITABLE_TABLES[table];
	if (!module) return null;
	const generic = `/api/v1/rows/${module}/${table}`;
	return routeAllows(method === "post" ? generic : `${generic}/{id}`, method)
		? generic
		: null;
}

/** Description of a table that has no endpoint yet, for the screen message. */
export class UnmappedTableError extends Error {
	readonly table: string;
	constructor(table: string) {
		super(
			`Layar ini belum tersambung: tabel ${table} belum memiliki endpoint API.`,
		);
		this.name = "UnmappedTableError";
		this.table = table;
	}
}

/** Tables that only have a read endpoint; writes go through their parent screen. */
const READ_ONLY_TABLES = new Set([
	"grd_scores",
	"pst_prayer_attendance",
	"mod_payslips",
	"cbt_student_attempts",
	"pt_student_semesters",
	"pt_grades",
]);

export function isReadOnlyTable(table: string): boolean {
	return READ_ONLY_TABLES.has(table);
}

/** Translate API client errors into the adapter shape (plus a disabled module signal). */
function rethrowApi<T>(run: () => Promise<T>): Promise<T> {
	return run().catch((err: unknown) => {
		if (err instanceof EdutrenApiError) {
			const fieldErrors = err.body.field_errors
				? Object.fromEntries(
						err.body.field_errors.map((f) => [f.field, f.issue]),
					)
				: undefined;
			signalApiError(err.body.code);
			throw new ApiError(err.status, err.body.code, err.message, {
				fieldErrors,
			});
		}
		throw err;
	});
}

function httpJson<T>(
	url: string,
	init?: RequestInit,
): Promise<{ status: number; data: T }> {
	return rethrowApi(() => session.client.apiWrite<T>(url, init));
}

/** The real HTTP adapter for all app routes. */
function requireEndpoint(table: string): string {
	const base = endpointForTable(table);
	if (!base) throw new UnmappedTableError(table);
	return base;
}

/**
 * Read endpoint for a collection or single row: the module's direct path when it is not a
 * nested `{id}` template, otherwise the generic path `/api/v1/rows/{module}/{table}`.
 * Nested `{id}` routes must only be fetched through `nestedEndpointForTable` where a parent
 * record ID is available to substitute `{id}`.
 */
export function readEndpointForTable(
	table: string,
	moduleCode?: string,
): string | null {
	const direct = endpointForTable(table);
	if (direct && !direct.includes("{id}")) return direct;
	if (direct?.includes("{id}")) {
		const genericModule = GENERIC_READABLE_TABLES[table];
		return genericModule ? `/api/v1/rows/${genericModule}/${table}` : null;
	}
	const module = GENERIC_READABLE_TABLES[table] ?? moduleCode;
	return module ? `/api/v1/rows/${module}/${table}` : null;
}

/**
 * Endpoint for loading child rows under a parent record detail screen. Preserves nested
 * `{id}` route templates (for example `/api/v1/website/websites/{id}/pages`) so the caller
 * can substitute the parent ID, and otherwise behaves like `readEndpointForTable`.
 */
export function nestedEndpointForTable(
	table: string,
	moduleCode?: string,
): string | null {
	const direct = endpointForTable(table);
	if (direct?.includes("{id}")) return direct;
	return readEndpointForTable(table, moduleCode);
}

function requireWriteEndpoint(
	table: string,
	moduleCode: string | undefined,
	method: "post" | "patch" | "delete",
): string {
	const base = writeEndpointForTable(table, moduleCode, method);
	if (!base) throw new UnmappedTableError(table);
	return base;
}

export const httpApiAdapter: DataAdapter = {
	mode: "live",
	async listRows(view, params = {}) {
		const qs = new URLSearchParams();
		if (params.q) qs.set("q", params.q);
		if (params.archived) qs.set("archived", "true");
		if (params.cursor) qs.set("cursor", params.cursor);
		if (params.limit) qs.set("limit", String(params.limit));
		if (params.sort) {
			qs.set("sort", params.sort.field);
			qs.set("dir", params.sort.dir);
		}
		if (params.filters) {
			for (const [k, v] of Object.entries(params.filters)) {
				if (v !== "" && v !== undefined) qs.set(k, String(v));
			}
		}
		// Module routes with `*Read` come first: teachers in `/teacher/*` (and the portal) do not
		// hold the `Manage` permission the generic `/rows` path needs.
		const base = staffReadEndpointForTable(view.table, view.module);
		if (!base) throw new UnmappedTableError(view.table);
		const body = await rethrowApi(() =>
			session.client.apiList<{ data?: unknown }>(base, qs.toString()),
		);
		const data = body.data;
		// Keyset pages carry `meta` next to `data` (see `PaginatedResponse`).
		const meta = (
			body as { meta?: { next_cursor?: string | null; has_more?: boolean } }
		).meta;
		const nextCursor = meta?.next_cursor ?? null;
		const hasMore = meta?.has_more ?? false;
		if (Array.isArray(data)) {
			return {
				items: data as Row[],
				total: data.length,
				counts: {},
				nextCursor,
				hasMore,
			};
		}
		const obj = data as Partial<ListResult> & { data?: Row[] };
		const items = (obj.items ?? obj.data ?? []) as Row[];
		return {
			items,
			total: obj.total ?? items.length,
			nextCursor,
			hasMore,
			counts: obj.counts ?? {},
		};
	},
	async getRow(table, id, view) {
		const base = readEndpointForTable(table, view?.module);
		if (!base) throw new UnmappedTableError(table);
		const body = await rethrowApi(() =>
			session.client.apiGet<{ data?: Row }>(base, id),
		);
		return body.data as Row;
	},
	async createRow(view, values) {
		const base = requireWriteEndpoint(view.table, view.module, "post");
		const { status, data } = await httpJson<WriteResult>(base, {
			method: "POST",
			body: JSON.stringify(values),
		});
		if (status === 202) return data as PendingChange;
		return data;
	},
	async updateRow(view, id, values) {
		const base = requireWriteEndpoint(view.table, view.module, "patch");
		const { status, data } = await httpJson<WriteResult>(
			`${base}/${encodeURIComponent(id)}`,
			{
				method: "PATCH",
				body: JSON.stringify(values),
			},
		);
		if (status === 202) return data as PendingChange;
		return data;
	},
	async deleteRow(view, id) {
		const base = requireWriteEndpoint(view.table, view.module, "delete");
		const { status, data } = await httpJson<WriteResult>(
			`${base}/${encodeURIComponent(id)}`,
			{
				method: "DELETE",
			},
		);
		if (status === 202) return data as PendingChange;
		return data;
	},
	async archiveRow(view, id, archived) {
		const base = requireWriteEndpoint(view.table, view.module, "patch");
		const { data } = await httpJson<Row>(`${base}/${encodeURIComponent(id)}`, {
			method: "PATCH",
			body: JSON.stringify({ _archived: archived }),
		});
		return data;
	},
	async importRows(view, records, options) {
		const base = requireEndpoint(view.table);
		const { data } = await httpJson<{
			valid: number;
			failed: number;
			queued?: number;
			errors: { row: number; message: string }[];
		}>(`${base}/import`, {
			method: "POST",
			body: JSON.stringify({
				dry_run: options?.dryRun ?? false,
				rows: records,
			}),
		});
		return {
			valid: data.valid ?? 0,
			failed: data.failed ?? 0,
			queued: data.queued ?? 0,
			errors: data.errors ?? [],
		};
	},
	async runAction(view, id, action, values) {
		const base = requireEndpoint(view.table);
		const { status, data } = await httpJson<Row | PendingChange>(
			`${base}/${encodeURIComponent(id)}/${action}`,
			{
				method: "POST",
				body: JSON.stringify(values),
			},
		);
		if (status === 202)
			return {
				message: pendingApprovalNotice(
					approverRoles((data as PendingChange).request),
					"Aksi diajukan untuk persetujuan.",
				),
				pending: true,
			};
		return { row: data as Row, message: "Aksi berhasil." };
	},
};

export type { BulkResult };
