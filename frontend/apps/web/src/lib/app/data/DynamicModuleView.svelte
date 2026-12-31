<script lang="ts">
// One module view in the real app: breadcrumbs, title, search, typed table,
// typed add/edit form (relations through the entity picker, money, dates, enums),
// row detail, and buttons that only show when the backend endpoint supports them.

import { ErrorState, LoadingState } from "@edutren/ui";
import { onDestroy, tick, untrack } from "svelte";
import { session } from "#lib";
import { homeCrumb } from "../shell/sessionNav";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import {
	type ColumnDef,
	type Permission,
	type Row,
	rupiah,
	SYSTEM_COLUMNS,
	num,
} from "../../shared/core/index";
import type { RepeaterConfig, ViewConfig } from "../../modules/index";
import { moduleByCode } from "../../modules/index";
import { SCHEMA } from "../../shared/schema/schema";
import { titleOf } from "../../shared/schema/titles";
import { controlClass, searchClass } from "../../shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Dialog,
	EmptyState,
	Icon,
	PageHeader,
} from "../../shared/ui/index";
import ActionDialog from "./ActionDialog.svelte";
import EntityPicker from "./EntityPicker.svelte";
import {
	actionsFor,
	actionsForRow,
	type RowAction,
	statusColumnOf,
} from "../actions";
import {
	endpointForTable,
	hasRowRoute,
	httpApiAdapter,
	isPending,
	isReadOnlyTable,
	decidedAbove,
	opensRecordPage,
	overseesInstitutions,
	readEndpointForTable,
	staffReadEndpointForTable,
	UnmappedTableError,
	writeEndpointForTable,
} from "../adapter";
import { approverRoles, pendingApprovalNotice } from "./approvalNotice";
import {
	GENERIC_READ_ONLY_TABLES,
	routeAllows,
	tableModule,
} from "../capabilities";
import {
	acceptedFields,
	canFill,
	formSections,
	formProblems,
	initialValues,
	listColumns,
	liveColumns,
	repeaterRowPayload,
	type TypedField,
	toPayload,
	typedField,
	valueProblem,
	visibleFields,
	withChange,
} from "./form";
import {
	foundationManagedInContext,
	liveViewLabel,
	viewAllowedInContext,
} from "../shell/liveNav";
import {
	invalidateRelationLabels,
	relationLabel,
} from "./relationLabels.svelte";
import { rowMatches } from "./cellText";
import {
	customScreen,
	fallbackView,
	isEntryScreen,
	INTROS,
	SHEETS,
} from "../customScreens";
import { importBlocked } from "../import/access";
import { parseGradingScale, validateGradingScale } from "../../modules/education/gradingScale";
import { DEEP_ROWS, everyPage } from "../shell/pages";
import SemesterSelect from "./SemesterSelect.svelte";
import { inSemester, SEMESTER_RULES } from "./semester";
import { semesterChoice } from "./semesterChoice.svelte";
import ServerModuleView from "./ServerModuleView.svelte";
import { pairsProblem } from "./structured";
import TypedCell from "./TypedCell.svelte";
import { limitProblems } from "./moneyLimit";
import TypedInput from "./TypedInput.svelte";
import { viewHref } from "../viewSlugs";
import { holds, maySave } from "./writeAccess";

let {
	code,
	viewKey = "",
	query,
	readonly = false,
	portal = false,
	home = "/",
	approval = false,
	skipCustom = false,
}: {
	code: string;
	viewKey?: string;
	/** Fixed query on top of the one of the view. */
	query?: Record<string, string>;
	readonly?: boolean;
	/** Rendered in the portal frame: the "Beranda" breadcrumb goes to `home`, not "Admin". */
	portal?: boolean;
	home?: string;
	/** The write form is used to propose changes (mounted on the approval screen). */
	approval?: boolean;
	/** Used by custom workspace screens when toggling to the underlying table & CRUD form. */
	skipCustom?: boolean;
} = $props();

const mod = $derived(moduleByCode(code));
const category = $derived(session.activeContext?.institution_category ?? null);
const scopeType = $derived(session.activeContext?.scope_type ?? null);
// Effective permissions of the active role; empty (not loaded yet) is treated optimistically so buttons
// do not flicker away, and the server stays the final judge.
const roleCan = (needed: Permission): boolean => holds(session, needed);
const canAct = $derived(
	roleCan("APPROVE") ||
		roleCan("FINANCE_WRITE") ||
		roleCan("ACADEMIC_WRITE") ||
		roleCan("HR_WRITE") ||
		roleCan("LETTER_PROCESS") ||
		roleCan("COUNSELING_WRITE") ||
		roleCan("TEACHING_WRITE") ||
		roleCan("STORE_SELL") ||
		roleCan("STORE_MANAGE"),
);
const views = $derived(
	(mod?.views ?? []).filter(
		(v) =>
			!v.custom && !v.hidden && viewAllowedInContext(v, category, scopeType),
	),
);
const customView = $derived(
	viewKey
		? mod?.views.find(
				(v) =>
					v.key === viewKey &&
					v.custom &&
					!v.hidden &&
					viewAllowedInContext(v, category, scopeType),
			)
		: undefined,
);
const customLoader = $derived(
	skipCustom ||
		(session.viewOnly(code) && isEntryScreen(customView?.custom))
		? undefined
		: customScreen(customView?.custom),
);
const fullView = $derived(
	customView ? views.find((v) => v.table === customView.table) : undefined,
);
const baseView = $derived(
	views.find((v) => v.key === viewKey) ??
		(customView ? fallbackView(customView, fullView) : undefined) ??
		(viewKey ? undefined : views[0]),
);
const activeView = $derived(
	baseView && query
		? { ...baseView, query: { ...baseView.query, ...query } }
		: baseView,
);

const schema = $derived(activeView ? SCHEMA[activeView.table] : undefined);
const columns = $derived(
	liveColumns(schema?.columns as ColumnDef[] | undefined),
);
// The module's direct route, or the generic `/rows` path for master data — the same as the one
// the adapter uses, so the buttons and the table content decide from the same source.
const base = $derived(
	readEndpointForTable(activeView?.table ?? "", activeView?.module ?? code),
);
const canList = $derived(Boolean(base && routeAllows(base, "get")));
/** Read-only generic path tables (transactions/ledgers): edit/delete only through actions. */
// Tables that may only be read through the generic `/rows` path (the backend answers
// `404 TABLE_NOT_UPDATABLE`) can still be written when the table has a direct
// endpoint, e.g. academic years (`/academic/years`) and semesters (`/academic/periods`).
const genericReadOnly = $derived(
	Boolean(
		activeView &&
			GENERIC_READ_ONLY_TABLES.has(activeView.table) &&
			!endpointForTable(activeView.table),
	),
);
const table = $derived(activeView?.table ?? "");
const moduleCode = $derived(activeView?.module ?? code);
// K-61: institutions under a Foundation only read basic academic data.
const foundationManaged = $derived(
	foundationManagedInContext(
		activeView,
		scopeType,
		session.activeContext?.foundation_id,
	),
);
/**
 * A screen may only open when the module that owns its table is active. Some menus
 * (e.g. Kitab in the Academic module) use another module's table; leaving it
 * open means an empty list plus a 403 in the console.
 */
const missingOwner = $derived.by(() => {
	const owner = table ? tableModule(table) : null;
	if (!owner || session.enabledModules.includes(owner)) return null;
	return moduleByCode(owner)?.label ?? owner;
});
// Each button is checked against the endpoint with the same method that will be sent,
// so buttons never show for routes that are only GET/POST.
const postBase = $derived(writeEndpointForTable(table, moduleCode, "post"));
const patchBase = $derived(writeEndpointForTable(table, moduleCode, "patch"));
const deleteBase = $derived(writeEndpointForTable(table, moduleCode, "delete"));
const writable = $derived(
	Boolean(
		!readonly &&
			!activeView?.readonly &&
			activeView &&
			!isReadOnlyTable(table) &&
			!foundationManaged,
	),
);
// "Feature access" override on `/roles`: when the role is configured for this screen, that rule
// wins. `undefined` means not configured and the role permission still applies.
const featureViewBlocked = $derived(
	session.featureAccess(moduleCode, table, "view") === false,
);
const featureCreate = $derived(
	session.featureAccess(moduleCode, table, "create"),
);
const featureEdit = $derived(session.featureAccess(moduleCode, table, "edit"));
const featureDelete = $derived(
	session.featureAccess(moduleCode, table, "delete"),
);
/** Row being edited; `null` while adding. */
let editingId = $state<string | null>(null);
/** Its workflow status: some columns become final with it. */
let editingStatus = $state<unknown>();
/** Columns the server did not send for that row: left alone unless the user fills them. */
let unread = $state<Set<string>>(new Set());
const everySection = $derived(
	activeView ? formSections(activeView, columns, category) : [],
);
const sectionFields = $derived(
	everySection.flatMap((section) => (section.repeater ? [] : section.fields)),
);
/** Classes the account teaches, for screens only a teacher fills in; `null` while loading. */
let taught = $state<Row[] | null>(null);
$effect(() => {
	if (!activeView?.teacherOnly) return;
	taught = null;
	void session.client
		.api<Row[]>("/api/v1/academic/teaching-assignments/mine")
		.then((classes) => (taught = classes))
		.catch(() => (taught = []));
});
/** Objectives of the class chosen in the open form; an assessment measures one of them. */
let objectives = $state<{ value: string; label: string }[]>([]);
const chosenClass = $derived.by(() => {
	if (!formOpen || !activeView?.teacherOnly || table !== "grd_components")
		return null;
	const edited = editingId && rows.find((one) => String(one.id) === editingId);
	return (
		taught?.find((one) =>
			edited
				? one.study_group_id === edited.study_group_id &&
					String(one.subject).toLowerCase() ===
						String(edited.subject).toLowerCase()
				: one.id === formValues.assignment_id,
		) ?? null
	);
});
$effect(() => {
	const one = chosenClass;
	objectives = [];
	if (!one) return;
	let stale = false;
	const query = new URLSearchParams({
		subject: String(one.subject),
		grade_level_id: String(one.grade_level_id),
		limit: "100",
	});
	void session.client
		.api<Row[]>(`/api/v1/academic/learning-objectives?${query}`)
		.then((found) => {
			if (stale) return;
			objectives = found.map(({ code, description }) => ({
				value: String(code),
				label: `${code} · ${description}`,
			}));
			const picked = untrack(() => formValues.objective_code);
			if (
				!untrack(() => editingId) &&
				picked &&
				!objectives.some(({ value }) => value === picked)
			)
				formValues.objective_code = null;
		})
		.catch(() => {});
	return () => {
		stale = true;
	};
});
/** What this account was put in charge of (`filledBy`); `null` until known. */
let charge = $state<unknown[] | null>(null);
$effect(() => {
	const path = activeView?.filledBy?.path;
	charge = null;
	if (!path) return;
	let stale = false;
	void session.client
		.api<unknown[]>(path)
		.catch(() => [])
		.then((found) => {
			if (!stale) charge = found;
		});
	return () => {
		stale = true;
	};
});
const mayTeachHere = $derived(!activeView?.teacherOnly || Boolean(taught?.length));
/** Rows of a class or subject someone else teaches are only for reading. */
function taughtByMe(row: Row): boolean {
	return (
		!activeView?.teacherOnly ||
		Boolean(
			taught?.some(
				(one) =>
					String(one.subject).toLowerCase() ===
						String(row.subject).toLowerCase() &&
					(row.study_group_id
						? one.study_group_id === row.study_group_id
						: one.grade_level_id === row.grade_level_id),
			),
		)
	);
}
const taughtOptions = $derived(
	(taught ?? []).map((one) => ({
		value: String(one.id),
		label: `${one.study_group_name} · ${one.subject} · ${one.period_name}${one.in_session ? " (sedang berlangsung)" : ""}`,
	})),
);
const canCreate = $derived(
	Boolean(
		writable &&
			mayTeachHere &&
			activeView?.create !== false &&
			postBase &&
			maySave(session, table, postBase) &&
			!genericReadOnly &&
			featureCreate !== false &&
			canFill(postBase, table, sectionFields),
	),
);
const canEdit = $derived(
	Boolean(
		writable &&
			patchBase &&
			maySave(session, table, patchBase) &&
			!genericReadOnly &&
			featureEdit !== false &&
			acceptedFields(patchBase, table, sectionFields, true).some(
				(field) => !field.readonly,
			),
	),
);
const canDelete = $derived(
	Boolean(
		writable &&
			deleteBase &&
			maySave(session, table, deleteBase) &&
			!genericReadOnly &&
			featureDelete !== false,
	),
);
/** Rows that nobody types one by one are still made through the dialog of a whole class. */
const canFillReadonly = $derived(
	Boolean(
		activeView?.readonly &&
			postBase &&
			maySave(session, table, postBase) &&
			!genericReadOnly &&
			featureCreate !== false,
	),
);
/** The dialog that fills a whole class at once, for views that have one. */
const sheet = $derived(
	!portal &&
		activeView?.sheet &&
		(canCreate || canFillReadonly) &&
		(!activeView.filledBy || charge?.length)
		? { ...activeView.sheet, load: SHEETS[activeView.sheet.key] }
		: null,
);
let sheetOpen = $state(false);
const intro = $derived(activeView?.intro ? INTROS[activeView.intro] : null);
const canImport = $derived(
	!portal && importBlocked(session, code, activeView) === null,
);
// CSV export is available when the `.../export` route really exists.
const exportBase = $derived(staffReadEndpointForTable(table, moduleCode));
const canExport = $derived(
	Boolean(
		activeView && exportBase && routeAllows(`${exportBase}/export`, "get"),
	),
);
let exporting = $state(false);
let exportError = $state<string | null>(null);
/** Download all export pages (following `X-Next-Cursor`) as one CSV file. */
async function downloadExport() {
	if (!exportBase || exporting) return;
	exporting = true;
	exportError = null;
	try {
		const csv = await session.client.exportCsvAll(`${exportBase}/export`);
		const url = URL.createObjectURL(
			new Blob([csv], { type: "text/csv;charset=utf-8" }),
		);
		const a = document.createElement("a");
		a.href = url;
		a.download = `${table}.csv`;
		a.click();
		setTimeout(() => URL.revokeObjectURL(url), 1000);
	} catch (e) {
		exportError = e instanceof Error ? e.message : "Ekspor gagal.";
	} finally {
		exporting = false;
	}
}
// The portal has no record pages, so a row opens there only when it can be read on its own.
const canDetail = $derived(
	Boolean(
		activeView &&
			(portal ? hasRowRoute(activeView) : opensRecordPage(activeView)),
	),
);
// Workflow actions are derived from real POST routes; empty when the view is read-only.
const actions = $derived(
	!canAct || !activeView || activeView.rowActions === false
		? []
		: actionsFor(
				activeView.table,
				code,
				session.activeContext,
				session,
			).filter((action) => !readonly || (portal && action.portal)),
);
const statusColumn = $derived(
	activeView ? statusColumnOf(activeView.table) : "status",
);
const hasRowActions = $derived(actions.length > 0);

const sections = $derived(
	everySection
		.map((section) =>
			section.repeater
				? section
				: {
						...section,
						fields: acceptedFields(
							editingId ? patchBase : postBase,
							table,
							section.fields,
							Boolean(editingId),
							editingStatus,
						).map((field) =>
							activeView?.teacherOnly && field.name === "assignment_id"
								? { ...field, kind: "select" as const, options: taughtOptions }
								: activeView?.teacherOnly && field.name === "objective_code"
									? {
											...field,
											kind: "select" as const,
											options: objectives,
											hint: objectives.length
												? field.hint
												: "Belum ada TP untuk mapel dan tingkat ini. Tambahkan di menu Tujuan pembelajaran (TP).",
										}
									: field,
						),
					},
		)
		.filter((section) => section.repeater || section.fields.length > 0),
);
const allFields = $derived(sections.flatMap((section) => section.fields));
/** Form section holding an array of child rows (e.g. an employee's education history). */
const repeaterSections = $derived(
	sections.filter((section) => section.repeater),
);
/** Regular sections; array sections are rendered separately below them. */
const plainSections = $derived(sections.filter((section) => !section.repeater));
/** Foundation admins read the rows of every institution, one column names the institution. */
const oversees = $derived(!portal && overseesInstitutions(table, scopeType));
const INSTITUTION_COLUMN = typedField(
	{ key: "", table: "", label: "", singular: "" },
	{ name: "institution_name", kind: "text", required: false } as ColumnDef,
);
const tableColumns = $derived.by((): TypedField[] => {
	if (!activeView) return [];
	const listed = listColumns(activeView, columns).map((column) =>
		typedField(activeView, column),
	);
	if (!oversees) return listed;
	// Classes and other rows of an institution cannot be named here, unless the list sends the name.
	const named = listed.filter(
		({ name, ref }) =>
			!ref ||
			rows.some((row) => row[name.replace(/_(id|by)$/, "_name")] != null),
	);
	return rows.some((row) => "institution_name" in row)
		? [...named.slice(0, 1), INSTITUTION_COLUMN, ...named.slice(1)]
		: named;
});
let institutions = $state<{ id: string; label: string }[]>([]);
let institutionId = $state("");
$effect(() => {
	if (!oversees) return;
	void session.client
		.api<typeof institutions>("/api/v1/refs/institutions?limit=100")
		.then((all) => (institutions = all))
		.catch(() => (institutions = []));
});
/** Lists of dated work show one semester at a time. */
const bySemester = $derived(!portal && table in SEMESTER_RULES);
const semester = $derived(bySemester ? semesterChoice.selected : undefined);
const detailFields = $derived(
	activeView
		? columns
				.filter(
					(column) =>
						column.kind !== "bytes" &&
						(canDetail
							? column.name !== "id"
							: !SYSTEM_COLUMNS.has(column.name)),
				)
				.map((column) => typedField(activeView, column))
				.filter(
					(field) =>
						!field.formOnly && !(field.hidden && field.column.kind === "json"),
				)
		: [],
);
const title = $derived(
	activeView ? liveViewLabel(activeView, category) : "Halaman tidak ditemukan",
);
const description = $derived(
	activeView?.description ??
		(activeView ? viewGuide() : (mod?.description ?? "")),
);

/** One short line for views without their own description; the buttons explain the rest. */
function viewGuide(): string {
	if (!activeView) return "";
	if (!canCreate && !canEdit && fullView && !portal)
		return `Hanya untuk dilihat. Perubahan dilakukan di ${liveViewLabel(fullView, category)}.`;
	return "";
}
/** Sentence case after the verb, but abbreviations such as SK or NISN keep their capitals. */
const noun = $derived(
	(activeView?.singular ?? "data").replace(/^[A-Z](?=[a-z])/, (c) =>
		c.toLowerCase(),
	),
);
const createLabel = $derived(activeView?.createLabel ?? `Tambah ${noun}`);
const crumbs = $derived(
	portal
		? [{ label: "Beranda", href: home }, { label: title }]
		: [
				homeCrumb(),
				{ label: mod?.label ?? code, href: `/modules/${code}` },
				{ label: title },
			],
);

let rows = $state<Row[]>([]);
let loading = $state(false);
let saving = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let search = $state("");
let loadToken = 0;
/** Next page cursor from `meta.next_cursor`; `null` = no more. */
let nextCursor = $state<string | null>(null);
let loadingMore = $state(false);
let moreError = $state<string | null>(null);

let formOpen = $state(false);
/** Snapshot of the form as opened; a difference means unsaved input. */
let pristine = $state("");
/** Why a row may not be changed; said when its button is pressed. */
let refused = $state<string | null>(null);
/** A failed row action; the list itself is still fine. */
let actionFailed = $state<string | null>(null);
let formError = $state<string | null>(null);
let formValues = $state<Record<string, unknown>>({});
let fieldErrors = $state<Record<string, string>>({});
/** What the record held when its form was opened. */
let storedValues: Record<string, unknown> = {};
/** Child array rows per payload key (e.g. `educations`). */
let repeaterRows = $state<Record<string, Record<string, unknown>[]>>({});
/** Optional inline disposition attached when creating an incoming letter. */
let needsDisposition = $state(false);
let dispEmployeeId = $state("");
let dispInstruction = $state("TINDAK_LANJUTI");
let dispDueOn = $state("");
let dispNote = $state("");

let detailRow = $state<Row | null>(null);
let detailLoading = $state(false);
let editSeq = 0;
let detailSeq = 0;

let actionDialog = $state<{ action: RowAction; row: Row } | null>(null);
let actionBusy = $state(false);
let actionError = $state<string | null>(null);
let actionFieldErrors = $state<Record<string, string>>({});
/** Payment channels from the `payments.gateway` capability; null = not loaded yet. */
let paymentChannels = $state<string[] | null>(null);

const SKIP_COLS = new Set([
	"id",
	"scope_type",
	"scope_id",
	"created_at",
	"updated_at",
]);

/**
 * K-60: basic academic data rows owned by the Foundation and inherited by institutions may
 * only be read from the institution; edit/delete/actions stay in the Foundation workspace.
 */
function isInherited(row: Row): boolean {
	return (
		(scopeType === "INSTITUTION" && row.scope_type === "FOUNDATION") ||
		// The other way round: the Foundation only reads what belongs to an institution (K-101).
		(oversees &&
			(row.institution_id != null ||
				(row.scope_id != null &&
					row.scope_id !== session.activeContext?.foundation_id)))
	);
}
const inheritedNote = $derived(
	oversees
		? "Data ini milik lembaga; ubah dari ruang kerja lembaganya."
		: "Data ini milik Yayasan; ubah dari ruang kerja Yayasan.",
);

const filteredRows = $derived.by(() => {
	const needle = search.trim().toLowerCase();
	const chosen = semester;
	const inPeriod = chosen
		? rows.filter((row) => inSemester(table, row, chosen, semesterChoice.all))
		: rows;
	if (!needle) return inPeriod;
	return inPeriod.filter((row) => rowMatches(row, needle, tableColumns, SKIP_COLS));
});

function rowLink(row: Row): string | null {
	if (!activeView || !canDetail || row.id == null) return null;
	// The portal frame has no `/modules` route; details show as an in-place panel.
	if (portal) return null;
	if (activeView.detailPath) {
		return activeView.detailPath.replace(
			"{id}",
			encodeURIComponent(String(row.id)),
		);
	}
	return `${viewHref(code, activeView.key)}/${String(row.id)}`;
}

/**
 * One page, or with a search term as many as `DEEP_ROWS` allows: most lists do not search on the
 * server, and a match on a later page must not be reported as "not found".
 */
async function fetchRows(view: ViewConfig, from?: string | null) {
	const q = search.trim() || undefined;
	// The semester is matched here, so its rows may lie on a later page as well.
	const deep = Boolean(q || semester);
	return everyPage(
		async (cursor) => {
			const res = await httpApiAdapter.listRows(view, {
				q,
				cursor,
				limit: deep ? 100 : undefined,
				filters: oversees ? { institution_id: institutionId } : undefined,
			});
			return { items: res.items, next: res.nextCursor };
		},
		deep ? DEEP_ROWS : 1,
		from,
	);
}

async function loadView() {
	if (!activeView || !canList || missingOwner || featureViewBlocked) return;
	const token = ++loadToken;
	loading = true;
	error = null;
	try {
		if (bySemester) await semesterChoice.load();
		if (token !== loadToken) return;
		const { items, next } = await fetchRows(activeView);
		if (token !== loadToken) return;
		rows = items;
		nextCursor = next;
		moreError = null;
	} catch (e) {
		if (token !== loadToken) return;
		rows = [];
		nextCursor = null;
		error =
			e instanceof UnmappedTableError
				? "Layar ini belum tersambung ke server: endpoint belum tersedia."
				: e instanceof Error
					? e.message
					: "Gagal memuat data modul.";
	} finally {
		if (token === loadToken) loading = false;
	}
}

/** Loads the next page and appends it to the list already shown. */
async function loadMore() {
	if (!activeView || !nextCursor || loadingMore) return;
	const cursor = nextCursor;
	const token = loadToken;
	loadingMore = true;
	moreError = null;
	try {
		const { items, next } = await fetchRows(activeView, cursor);
		if (token !== loadToken) return;
		rows = [...rows, ...items];
		nextCursor = next;
	} catch (e) {
		if (token !== loadToken) return;
		moreError =
			e instanceof Error ? e.message : "Gagal memuat halaman berikutnya.";
	} finally {
		if (token === loadToken) loadingMore = false;
	}
}

/** Screen configuration of the child table's owner (for per-column input overrides). */
function childViewFor(table: string): ViewConfig {
	return (
		mod?.views.find((view) => view.table === table) ?? {
			key: table,
			table,
			label: table,
			singular: table,
		}
	);
}

/** Child array columns shown as inputs, using the child screen's overrides. */
function repeaterFields(repeater: RepeaterConfig): TypedField[] {
	const childView = childViewFor(repeater.table);
	const byName = new Map(
		((SCHEMA[repeater.table]?.columns ?? []) as ColumnDef[]).map((column) => [
			column.name,
			column,
		]),
	);
	return repeater.fields
		.map((name) => byName.get(name))
		.filter((column): column is ColumnDef => Boolean(column))
		.map((column) => typedField(childView, column));
}

function emptyRepeaterRow(repeater: RepeaterConfig): Record<string, unknown> {
	return Object.fromEntries(
		repeaterFields(repeater).map((field) => [field.name, ""]),
	);
}

function addRepeaterRow(repeater: RepeaterConfig) {
	const rows = repeaterRows[repeater.field] ?? [];
	repeaterRows = {
		...repeaterRows,
		[repeater.field]: [...rows, emptyRepeaterRow(repeater)],
	};
}

function removeRepeaterRow(repeater: RepeaterConfig, index: number) {
	const rows = repeaterRows[repeater.field] ?? [];
	repeaterRows = {
		...repeaterRows,
		[repeater.field]: rows.filter((_, position) => position !== index),
	};
}

function updateRepeaterRow(
	repeater: RepeaterConfig,
	index: number,
	name: string,
	value: unknown,
) {
	const rows = [...(repeaterRows[repeater.field] ?? [])];
	rows[index] = { ...rows[index], [name]: value };
	repeaterRows = { ...repeaterRows, [repeater.field]: rows };
}

type RepeaterSum = NonNullable<RepeaterConfig["totals"]>[number];
function repeaterTotal(repeater: RepeaterConfig, { field, times }: RepeaterSum): number {
	return (repeaterRows[repeater.field] ?? []).reduce(
		(sum, row) =>
			sum + (Number(row[field]) || 0) * (times ? Number(row[times]) || 0 : 1),
		0,
	);
}

/** The largest gap between the totals; 0 when they are equal. */
function repeaterGap(repeater: RepeaterConfig): number {
	const sums = (repeater.totals ?? []).map((total) =>
		repeaterTotal(repeater, total),
	);
	return sums.length ? Math.max(...sums) - Math.min(...sums) : 0;
}

function openCreate() {
	refused = null;
	if (foundationManaged) {
		refused =
			"Data dasar akademik ini dikelola Yayasan; tambah data dari ruang kerja Yayasan.";
		return;
	}
	// Screens with a dedicated add form (e.g. step-by-step employees) open its route.
	if (activeView?.createPath) {
		void goto(activeView.createPath);
		return;
	}
	editingId = null;
	unread = new Set();
	formValues = initialValues(sections);
	// A new row belongs to the semester on screen; in another one it would vanish from the list.
	if (semester && allFields.some((f) => f.name === "period_id" && !f.hidden))
		formValues.period_id ||= semester.id;
	// The lesson going on now comes first, so a teacher in class has nothing to choose.
	if (activeView?.teacherOnly && taughtOptions.length)
		formValues.assignment_id = taughtOptions[0].value;
	fieldErrors = {};
	needsDisposition = false;
	dispEmployeeId = "";
	dispInstruction = "TINDAK_LANJUTI";
	dispDueOn = "";
	dispNote = "";
	repeaterRows = Object.fromEntries(
		repeaterSections.map((section) => {
			const repeater = section.repeater as RepeaterConfig;
			const count = Math.max(1, repeater.min ?? 1);
			return [
				repeater.field,
				Array.from({ length: count }, () => emptyRepeaterRow(repeater)),
			];
		}),
	);
	pristine = formSnapshot();
	formError = null;
	formOpen = true;
	notice = null;
}

async function openEdit(row: Row) {
	notice = null;
	refused = null;
	if (isInherited(row)) {
		refused = inheritedNote;
		return;
	}
	if (foundationManaged) {
		refused =
			"Data dasar akademik ini dikelola Yayasan; ubah dari ruang kerja Yayasan.";
		return;
	}
	const editBlocked = activeView?.editBlocked?.(row);
	if (editBlocked) {
		refused = editBlocked;
		return;
	}
	// List rows only hold display columns; load the details so the edit form
	// does not clear columns missing from the list (e.g. NIP, contact). The generic path
	// returns every column it accepts, so prefer it when the change is saved there.
	const seq = ++editSeq;
	let source = row;
	const generic = patchBase?.startsWith("/api/v1/rows/") ? patchBase : null;
	if (activeView && (generic || canDetail)) {
		try {
			const id = String(row.id);
			const fetched = generic
				? (await session.client.apiGet<{ data?: Row }>(generic, id)).data
				: await httpApiAdapter.getRow(activeView.table, id);
			if (seq !== editSeq) return;
			source = fetched ?? row;
		} catch {
			if (seq !== editSeq) return;
			source = row;
		}
	}
	editingId = String(row.id ?? "");
	editingStatus = source[statusColumn];
	formValues = initialValues(sections, source);
	storedValues = { ...formValues };
	unread = new Set(
		allFields.flatMap(({ name }) => (name in source ? [] : [name])),
	);
	fieldErrors = {};
	// Child arrays are only filled when adding so editing does not overwrite history.
	repeaterRows = {};
	pristine = formSnapshot();
	formError = null;
	formOpen = true;
	notice = null;
}

/** The list already sent more than its columns show, so a record without its own page can
 *  still be read in full. */
const canPeek = $derived(
	detailFields.some(
		({ name, hidden }) =>
			!hidden &&
			!tableColumns.some((column) => column.name === name) &&
			rows.some((row) => name in row),
	),
);

async function openDetail(row: Row) {
	if (!activeView) return;
	const seq = ++detailSeq;
	detailRow = row;
	if (!canDetail) {
		return;
	}
	detailLoading = true;
	try {
		const fetched = await httpApiAdapter.getRow(activeView.table, String(row.id));
		if (seq !== detailSeq) return;
		detailRow = fetched;
	} catch (e) {
		if (seq !== detailSeq) return;
		notice =
			e instanceof Error
				? e.message
				: "Detail tidak dapat dimuat; menampilkan data daftar.";
	} finally {
		if (seq === detailSeq) detailLoading = false;
	}
}

const formSnapshot = () =>
	JSON.stringify([
		formValues,
		repeaterRows,
		needsDisposition,
		dispEmployeeId,
		dispNote,
		dispDueOn,
	]);

/** Closing by accident (Escape, a click outside) must not throw away typed input. */
async function requestCloseForm() {
	if (saving) return;
	if (
		formSnapshot() !== pristine &&
		!(await confirmDialog({
			title: "Buang isian?",
			message: "Data yang sudah Anda ketik belum disimpan.",
			confirmLabel: "Buang isian",
			cancelLabel: "Lanjut mengisi",
		}))
	)
		return;
	closeForm();
}

function closeForm() {
	formOpen = false;
	editingId = null;
	fieldErrors = {};
	needsDisposition = false;
	dispEmployeeId = "";
	dispInstruction = "TINDAK_LANJUTI";
	dispDueOn = "";
	dispNote = "";
}

/** A long form can hide the marked field below the fold. */
async function showFirstProblem() {
	await tick();
	const field = document.querySelector<HTMLElement>(
		'#module-row-form [aria-invalid="true"]',
	);
	field?.scrollIntoView({ block: "center" });
	field?.focus({ preventScroll: true });
}

const blank = (value: unknown) =>
	value === "" ||
	value === null ||
	value === undefined ||
	(Array.isArray(value) && value.length === 0);

async function handleSubmit(event: SubmitEvent) {
	event.preventDefault();
	if (!activeView) return;
	saving = true;
	formError = null;
	notice = null;
	try {
		const repeaterPayload: Record<string, unknown> = {};
		const repeaterErrors: Record<string, string> = {};
		if (!editingId) {
			for (const section of repeaterSections) {
				const repeater = section.repeater as RepeaterConfig;
				const fields = repeaterFields(repeater);
				const rows = (repeaterRows[repeater.field] ?? []).filter((row) =>
					Object.values(row).some(
						(value) => value !== "" && value !== null && value !== undefined,
					),
				);
				if (rows.length < (repeater.min ?? 0)) {
					repeaterErrors[repeater.field] =
						repeater.hint ??
						`Minimal ${repeater.min} baris pada ${section.title.toLowerCase()} wajib diisi.`;
				} else if (repeater.balanced && repeaterGap(repeater) !== 0) {
					repeaterErrors[repeater.field] =
						`${(repeater.totals ?? []).map(({ label }) => label).join(" dan ")} belum sama. Selisih ${rupiah(repeaterGap(repeater))}.`;
				}
				repeaterPayload[repeater.field] = rows.map((row, index) => {
					const parsed = repeaterRowPayload(fields, row);
					for (const field of fields) {
						const value = parsed[field.name];
						if (field.required && (value === null || value === "")) {
							repeaterErrors[`${repeater.field}[${index}].${field.name}`] =
								`${field.label} wajib diisi.`;
							continue;
						}
						const problem = valueProblem(field, value);
						if (problem)
							repeaterErrors[`${repeater.field}[${index}].${field.name}`] =
								problem;
					}
					return parsed;
				});
			}
		}
		if (Object.keys(repeaterErrors).length > 0) {
			fieldErrors = repeaterErrors;
			formError = "Lengkapi bagian yang ditandai sebelum menyimpan.";
			void showFirstProblem();
			return;
		}
		const asked = visibleFields(
			plainSections.flatMap((section) => section.fields),
			formValues,
		).filter((field) => !unread.has(field.name));
		const missing = {
			// A stored amount already counts in what is left.
			...(editingId ? {} : await limitProblems(asked, formValues)),
			...formProblems(asked, formValues, editingId ? storedValues : null),
		};
		if (Object.keys(missing).length > 0) {
			fieldErrors = missing;
			formError = "Perbaiki isian yang ditandai.";
			void showFirstProblem();
			return;
		}
		const scaleErrors: Record<string, string> = {};
		for (const field of allFields) {
			const raw = formValues[field.name];
			const issue =
				field.kind === "grading_scale"
					? validateGradingScale(parseGradingScale(raw).ranges)
					: field.kind === "pairs"
						? pairsProblem(raw)
						: null;
			if (issue) scaleErrors[field.name] = issue;
		}
		if (Object.keys(scaleErrors).length > 0) {
			fieldErrors = scaleErrors;
			formError = "Lengkapi bagian yang ditandai sebelum menyimpan.";
			void showFirstProblem();
			return;
		}
		const known = visibleFields(allFields, formValues).filter(
			({ name }) =>
				!unread.has(name) ||
				!(blank(formValues[name]) || formValues[name] === false),
		);
		const base = { ...toPayload(known, formValues), ...repeaterPayload };
		if (activeView.table === "ltr_incoming" && !editingId && needsDisposition) {
			const dispErrors: Record<string, string> = {};
			if (!dispEmployeeId) {
				dispErrors.disposition_to_employee_id = "Pilih pegawai penerima disposisi.";
			}
			if (!dispInstruction) {
				dispErrors.disposition_instruction = "Pilih instruksi disposisi.";
			}
			if (Object.keys(dispErrors).length > 0) {
				fieldErrors = dispErrors;
				formError = "Lengkapi data disposisi sebelum menyimpan.";
				return;
			}
			base.needs_disposition = true;
			base.disposition = {
				to_employee_id: dispEmployeeId,
				instruction: dispInstruction,
				due_on: dispDueOn || null,
				note: dispNote.trim() || null,
			};
		}
		const payload = approval
			? {
					feature_key: `${code}/${activeView.key}`,
					action: editingId ? "edit" : "create",
					entity_id: editingId,
					title: `${editingId ? "Ubah" : "Tambah"} ${activeView.singular}`,
					payload: base,
				}
			: base;
		const result = editingId
			? await httpApiAdapter.updateRow(activeView, editingId, payload)
			: await httpApiAdapter.createRow(activeView, payload);
		const secret = isPending(result) ? null : result.signing_secret;
		notice = isPending(result)
			? pendingApprovalNotice(approverRoles(result.request))
			: editingId
				? `${activeView.singular} diperbarui.`
				: secret
					? `${activeView.singular} ditambahkan. Simpan kunci tanda tangannya sekarang, hanya tampil sekali ini: ${secret}`
					: `${activeView.singular} ditambahkan.`;
		invalidateRelationLabels();
		closeForm();
		await loadView();
	} catch (e) {
		const errors = (e as { fieldErrors?: Record<string, string> }).fieldErrors;
		if (errors) fieldErrors = errors;
		void showFirstProblem();
		formError = e instanceof Error ? e.message : "Gagal menyimpan data.";
	} finally {
		saving = false;
	}
}

async function handleDelete(row: Row) {
	if (!activeView || row.id == null) return;
	notice = null;
	refused = null;
	if (isInherited(row)) {
		refused = inheritedNote;
		return;
	}
	if (foundationManaged) {
		refused =
			"Data dasar akademik ini dikelola Yayasan; hapus dari ruang kerja Yayasan.";
		return;
	}
	const name = titleOf(activeView.table, row, relationLabel);
	const deleteBlocked = activeView.deleteBlocked?.(row);
	if (deleteBlocked) {
		refused = deleteBlocked;
		return;
	}
	if (
		!(await confirmDialog({
			title: `Hapus ${noun}?`,
			message: `"${name}" akan dihapus${activeView.deletesWith ? ` beserta ${activeView.deletesWith}` : ""}.`,
		}))
	)
		return;
	actionFailed = null;
	notice = null;
	try {
		const result = await httpApiAdapter.deleteRow(activeView, String(row.id));
		notice = isPending(result)
			? pendingApprovalNotice(
					approverRoles(result.request),
					"Permintaan hapus diajukan untuk persetujuan.",
				)
			: `${activeView.singular} dihapus.`;
		await loadView();
	} catch (e) {
		actionFailed = e instanceof Error ? e.message : "Gagal menghapus data.";
	}
}

function openAction(action: RowAction, row: Row) {
	refused = null;
	actionDialog = { action, row };
	actionError = null;
	actionFieldErrors = {};
	// Payment channel options follow the provider module; a failure does not
	// block the dialog (the default options are used).
	if (
		action.fields.some((field) => field.name === "channel") &&
		!paymentChannels
	) {
		void session.client
			.getPaymentChannels()
			.then((result) => (paymentChannels = result.channels))
			.catch(() => (paymentChannels = null));
	}
}

async function submitAction(values: Record<string, unknown>) {
	if (!activeView || !actionDialog) return;
	const request = actionDialog.action.toBody?.(values, actionDialog.row) ?? { body: values };
	if ("errors" in request) {
		actionFieldErrors = request.errors;
		actionError = "Lengkapi isian yang ditandai.";
		return;
	}
	actionBusy = true;
	actionError = null;
	actionFieldErrors = {};
	try {
		const result = await httpApiAdapter.runAction(
			activeView,
			actionDialog.row,
			actionDialog.action,
			request.body,
		);
		notice =
			!result.pending && actionDialog.action.successMessage
				? actionDialog.action.successMessage
				: result.message;
		if (detailRow) detailRow = null;
		actionDialog = null;
		await loadView();
	} catch (e) {
		const errors = (e as { fieldErrors?: Record<string, string> }).fieldErrors;
		if (errors) actionFieldErrors = errors;
		actionError = e instanceof Error ? e.message : "Aksi gagal dijalankan.";
	} finally {
		actionBusy = false;
	}
}

function rowActions(row: Row): RowAction[] {
	if (isInherited(row) && !decidedAbove(table, scopeType)) return [];
	return actionsForRow(actions, row);
}

let lastViewKey = "";
let searchTimer: ReturnType<typeof setTimeout> | null = null;
onDestroy(() => {
	if (searchTimer) clearTimeout(searchTimer);
});
function onSearchInput() {
	if (searchTimer) clearTimeout(searchTimer);
	// What is on the screen still belongs to the previous term.
	loading = true;
	searchTimer = setTimeout(() => {
		void loadView();
	}, 250);
}
$effect(() => {
	// A dedicated screen reads its own data; the list behind it would be fetched for nothing.
	if (!activeView || customLoader) return;
	if (activeView.key !== lastViewKey) {
		lastViewKey = activeView.key;
		editSeq++;
		detailSeq++;
		formOpen = false;
		sheetOpen = false;
		editingId = null;
		detailRow = null;
		institutionId = "";
		actionFailed = null;
		refused = null;
	}
	untrack(() => {
		void loadView();
	});
});
</script>

<svelte:head>
	<title>{title} · {mod?.label ?? "Modul"} · Edutren</title>
</svelte:head>

{#if !mod}
	<!-- Module without local screen configuration (package): a generic page from the manifest. -->
	<ServerModuleView {code} pageId={viewKey} />
{:else if missingOwner}
	<EmptyState
		icon="lock"
		title="Modul {missingOwner} belum aktif"
		description={`Layar ${title} membaca data modul ${missingOwner} yang belum dipasang pada ruang kerja ini. Pasang modulnya di katalog, lalu buka kembali halaman ini.`}
	>
		{#snippet children()}
			<Button variant="primary" icon="box" iconRight="arrow-right" href="/apps">Buka katalog modul</Button>
		{/snippet}
	</EmptyState>
{:else if featureViewBlocked}
	<EmptyState
		icon="lock"
		title="Akses layar dibatasi"
		description={`Peran Anda belum diberi akses melihat ${title}. Admin dapat mengubahnya di Peran & izin → Akses fitur.`}
	></EmptyState>
{:else if customLoader}
	{#await customLoader()}
		<LoadingState label="Memuat {title}…" />
	{:then screen}
		{#if canImport && !fullView}
			<!-- No separate list screen for this data, so the import starts here. -->
			<div class="mb-3 flex justify-end">
				<Button icon="upload" size="sm" href={`${viewHref(code, viewKey)}/import`}>Impor Excel</Button>
			</div>
		{/if}
		<screen.default {code} viewKey={viewKey} {portal} />
	{:catch}
		<ErrorState message="Layar ini gagal dimuat. Muat ulang halaman untuk mencoba lagi." />
	{/await}
{:else}
	<div class="space-y-5">
		<PageHeader title={title} {description} icon={activeView?.icon ?? mod.icon} {crumbs}>
			{#snippet actions()}
				{#if sheet?.load}
					<Button variant="primary" icon="table" onclick={() => (sheetOpen = true)}>{sheet.label}</Button>
				{/if}
				{#if canCreate}
					<Button variant={sheet ? "secondary" : "primary"} icon="plus" onclick={openCreate}>
						{createLabel}
					</Button>
				{:else if fullView && !portal}
					<Button href={viewHref(code, fullView.key)} icon="arrow-right">
						Buka {liveViewLabel(fullView, category)}
					</Button>
				{/if}
				{#if canImport && activeView}
					<Button icon="upload" href={`${viewHref(code, activeView.key)}/import`}>Impor Excel</Button>
				{/if}
				{#if canExport}
					<Button icon="download" disabled={exporting} onclick={() => void downloadExport()}>
						{exporting ? "Mengekspor…" : "Ekspor CSV"}
					</Button>
				{/if}
			{/snippet}
		</PageHeader>
		{#if exportError}<Banner tone="danger" onDismiss={() => (exportError = null)}>{exportError}</Banner>{/if}
		{#if actionFailed}<Banner tone="danger" onDismiss={() => (actionFailed = null)}>{actionFailed}</Banner>{/if}

		{#if refused}<Banner tone="warning" icon="lock" onDismiss={() => (refused = null)}>{refused}</Banner>{/if}

		{#if foundationManaged}
			<Banner tone="warning" icon="lock">Data ini dikelola Yayasan. Lembaga hanya dapat melihat dan memakainya.</Banner>
		{/if}

		{#if activeView?.teacherOnly && taught && !taught.length && !readonly}
			<Banner tone="info">{activeView.label} diisi oleh guru yang ditugaskan mengajar mapel dan kelasnya. Akun ini hanya melihat.</Banner>
		{/if}

		{#if activeView?.filledBy && charge && !charge.length && !portal}
			<Banner tone="info">{activeView.filledBy.note}</Banner>
		{/if}
		{#if intro && !portal}
			{#await intro() then { default: Intro }}<Intro {rows} />{/await}
		{/if}

		{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}

		{#if activeView}
			<div class="flex flex-wrap items-center gap-3">
				<div class="relative w-full sm:w-80">
					<Icon
						name="search"
						size={16}
						class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400"
					/>
					<input
						type="search"
						aria-label={`Cari ${activeView.label.toLowerCase()}`}
						bind:value={search}
						oninput={onSearchInput}
						placeholder={`Cari ${activeView.label.toLowerCase()}…`}
						class={searchClass}
					/>
				</div>
				{#if oversees && institutions.length}
					<label class="flex items-center gap-2 text-sm text-slate-600">
						Lembaga
						<select class="{controlClass} w-auto" bind:value={institutionId} onchange={() => void loadView()}>
							<option value="">Semua lembaga</option>
							{#each institutions as one (one.id)}<option value={one.id}>{one.label}</option>{/each}
						</select>
					</label>
				{/if}
				{#if bySemester}<SemesterSelect />{/if}
				<p class="text-sm text-slate-600 tabular-nums" aria-live="polite">
					{loading ? "Memuat…" : `${filteredRows.length}${nextCursor ? "+" : ""} data`}
				</p>
				<span class="flex-1"></span>
				<Button variant="ghost" icon="refresh" onclick={() => void loadView()}>Muat ulang</Button>
			</div>
		{/if}

		{#if !activeView}
			<EmptyState
				title="Tampilan tidak ditemukan"
				description={`Tampilan '${viewKey}' tidak ada pada modul ${mod.label}.`}
			/>
		{:else if !canList}
			<EmptyState
				title="Layar belum tersambung"
				description="Endpoint daftar untuk tampilan ini belum tersedia. Data hanya dapat dikelola dari layar induknya."
			/>
		{:else if error}
			<ErrorState message={error} onRetry={loadView} />
		{:else if loading}
			<LoadingState label="Memuat data…" />
		{:else if filteredRows.length === 0}
			<EmptyState
				title={search.trim()
					? "Tidak ada yang cocok"
					: `Belum ada ${noun}${semester ? " pada semester ini" : ""}`}
				description={search.trim()
					? nextCursor
						? `Tidak ada "${search.trim()}" pada ${num(rows.length)} data yang sudah diperiksa.`
						: `Tidak ada data yang memuat "${search.trim()}". Coba kata lain.`
					: canCreate
						? `Mulai dengan menambahkan ${noun} pertama.`
						: (activeView.emptyHint ?? "Data akan tampil di sini setelah diisi.")}
			>
				{#if search.trim()}
					{#if nextCursor}
						<Button variant="primary" loading={loadingMore} onclick={() => void loadMore()}>Cari di data lainnya</Button>
					{/if}
					<Button onclick={() => { search = ""; void loadView(); }}>Hapus pencarian</Button>
				{:else if canCreate}
					<Button variant="primary" icon="plus" onclick={openCreate}>
						{createLabel}
					</Button>
				{/if}
			</EmptyState>
		{:else}
			<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
				<table class="min-w-full divide-y divide-slate-200 text-sm">
					<thead class="bg-slate-50 text-left text-xs font-semibold text-slate-600">
						<tr>
							{#each tableColumns as column (column.name)}
								<th class="px-4 py-3">{column.label}</th>
							{/each}
							{#if hasRowActions || canEdit || canDelete || canDetail || canPeek}
								<th class="px-4 py-3 text-right"><span class="sr-only">Aksi</span></th>
							{/if}
						</tr>
					</thead>
					<tbody class="divide-y divide-slate-100">
						{#each filteredRows as row, index (row.id ?? index)}
							{@const href = rowLink(row)}
							<tr class="hover:bg-slate-50/70">
								{#each tableColumns as column, columnIndex (column.name)}
									<td class="px-4 py-2.5 text-slate-800">
										<TypedCell field={column} {row} />
										{#if columnIndex === 0 && isInherited(row) && !oversees}
											<span
												class="ml-2 inline-flex items-center rounded-full bg-amber-50 px-2 py-0.5 text-xs font-medium text-amber-800"
												title="Data dasar akademik milik Yayasan; hanya baca di lembaga"
												>Yayasan</span
											>
										{/if}
									</td>
								{/each}
								{#if hasRowActions || canEdit || canDelete || canDetail || canPeek}
									<td class="px-4 py-1.5 text-right whitespace-nowrap">
										<div class="inline-flex items-center justify-end gap-1">
											{#each rowActions(row) as action (action.key)}
												<Button size="sm" variant={action.tone === "danger" ? "danger" : "secondary"} onclick={() => openAction(action, row)}>{action.label}</Button>
											{/each}
											{#if canDetail}
												<a
													href={href ?? `${viewHref(code, activeView?.key ?? "")}/${String(row.id)}`}
													onclick={(event) => {
														// Without a detail page, still show the panel in place.
														if (!href) {
															event.preventDefault();
															void openDetail(row);
														}
													}}
													class="grid size-9 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-slate-100"
													title="Lihat detail"
													aria-label="Lihat detail"
												>
													<Icon name="eye" size={15} />
												</a>
											{:else if canPeek}
												<button
													type="button"
													class="grid size-9 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-slate-100"
													title="Lihat detail"
													aria-label="Lihat detail"
													onclick={() => void openDetail(row)}
												>
													<Icon name="eye" size={15} />
												</button>
											{/if}
											{#if canEdit && !isInherited(row) && taughtByMe(row)}
												<button
													type="button"
													onclick={() => openEdit(row)}
													class="grid size-9 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-teal-50 hover:text-teal-700"
													title="Ubah"
													aria-label="Ubah"
												>
													<Icon name="edit" size={15} />
												</button>
											{/if}
											{#if canDelete && !isInherited(row) && taughtByMe(row)}
												<button
													type="button"
													onclick={() => void handleDelete(row)}
													class="grid size-9 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-rose-50 hover:text-rose-700"
													title="Hapus"
													aria-label="Hapus"
												>
													<Icon name="trash" size={15} />
												</button>
											{/if}
										</div>
									</td>
								{/if}
							</tr>
						{/each}
					</tbody>
				</table>
				{#if nextCursor || moreError}
					<div class="flex flex-col items-center gap-2 border-t border-slate-100 py-3">
						{#if nextCursor}
							<Button size="sm" loading={loadingMore} onclick={() => void loadMore()}>Muat lebih banyak</Button>
						{/if}
						{#if moreError}
							<p class="text-xs text-red-700">{moreError}</p>
						{/if}
					</div>
				{/if}
			</div>
		{/if}
	</div>
{/if}

{#if activeView}
	<Dialog
		open={formOpen}
		size="lg"
		title={editingId ? `Ubah ${noun}` : createLabel}
		onClose={() => void requestCloseForm()}
	>
		<form id="module-row-form" onsubmit={handleSubmit} novalidate>
			{#if formError}
				<div class="mb-4"><Banner tone="danger">{formError}</Banner></div>
			{:else if Object.keys(fieldErrors).length}
				<div class="mb-4"><Banner tone="danger">{Object.keys(fieldErrors).length} isian perlu diperbaiki.</Banner></div>
			{/if}
			{#each plainSections as section (section.title)}
				<section class="not-first:mt-6">
					{#if plainSections.length + repeaterSections.length > 1}
						<h3 class="text-sm font-semibold text-slate-900">{section.title}</h3>
					{/if}
					{#if section.description}
						<p class="mt-0.5 text-xs text-slate-500">{section.description}</p>
					{/if}
					<div class="grid gap-4 sm:grid-cols-2 {plainSections.length + repeaterSections.length > 1 || section.description ? 'mt-3' : ''}">
						{#each visibleFields(section.fields, formValues) as field (field.name)}
							<TypedInput
								{field}
								values={formValues}
								value={formValues[field.name]}
								error={fieldErrors[field.name]}
								onChange={(value) => {
									formValues = withChange(allFields, formValues, field.name, value);
									if (fieldErrors[field.name]) {
										const { [field.name]: _, ...rest } = fieldErrors;
										fieldErrors = rest;
									}
								}}
							/>
						{/each}
					</div>
				</section>
			{/each}

			{#if activeView.table === "ltr_templates"}
				<div class="mt-5 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-teal-200 bg-teal-50/70 px-3 py-2.5 text-xs text-teal-900">
					<span>Isi, kop, penandatangan, dan QR templat ini diubah di Studio Surat.</span>
					<Button size="sm" icon="edit" href="/modules/letters/editor?template={editingId ?? ''}">Ubah isinya di Studio Surat</Button>
				</div>
			{/if}

			{#if activeView.table === "ltr_incoming" && !editingId}
				<section class="mt-5 space-y-3 rounded-lg border border-slate-200 bg-slate-50/60 p-4">
					<label class="flex min-h-11 cursor-pointer items-center justify-between gap-3">
						<div>
							<span class="block text-sm font-semibold text-slate-900">Perlu didisposisikan sekarang?</span>
							<span class="block text-xs text-slate-600">Isi disposisi langsung di sini agar tidak perlu berpindah halaman.</span>
						</div>
						<input
							id="inline-needs-disposition"
							type="checkbox"
							class="peer sr-only"
							bind:checked={needsDisposition}
						/>
						<span
							class="relative h-6 w-11 shrink-0 rounded-full bg-slate-300 transition-colors peer-checked:bg-teal-700 peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-teal-700 after:absolute after:top-0.5 after:left-0.5 after:size-5 after:rounded-full after:bg-white after:transition-transform peer-checked:after:translate-x-5"
							aria-hidden="true"
						></span>
					</label>
					{#if needsDisposition}
						<div class="grid gap-4 border-t border-slate-200 pt-3 sm:grid-cols-2">
							<div>
								<label for="disp-to-employee" class="mb-1.5 block text-sm font-medium text-slate-800">
									Diteruskan kepada <span class="text-rose-600">*</span>
								</label>
								<EntityPicker
									id="disp-to-employee"
									table="mod_employees"
									value={dispEmployeeId}
									placeholder="Cari pegawai..."
									invalid={Boolean(fieldErrors.disposition_to_employee_id)}
									onChange={(val) => (dispEmployeeId = val ?? "")}
								/>
								{#if fieldErrors.disposition_to_employee_id}
									<p class="mt-1 text-xs font-medium text-rose-700" role="alert">{fieldErrors.disposition_to_employee_id}</p>
								{/if}
							</div>
							<div>
								<label for="disp-instruction" class="mb-1.5 block text-sm font-medium text-slate-800">
									Instruksi <span class="text-rose-600">*</span>
								</label>
								<select id="disp-instruction" class={controlClass} bind:value={dispInstruction}>
									<option value="TINDAK_LANJUTI">Tindak lanjuti</option>
									<option value="PELAJARI">Pelajari</option>
									<option value="HADIRI">Hadiri</option>
									<option value="ARSIPKAN">Arsipkan</option>
									<option value="SIAPKAN_JAWABAN">Siapkan jawaban</option>
								</select>
								{#if fieldErrors.disposition_instruction}
									<p class="mt-1 text-xs font-medium text-rose-700" role="alert">{fieldErrors.disposition_instruction}</p>
								{/if}
							</div>
							<div>
								<label for="disp-due-on" class="mb-1.5 block text-sm font-medium text-slate-800">
									Jatuh tempo
								</label>
								<input id="disp-due-on" type="date" class={controlClass} bind:value={dispDueOn} />
							</div>
							<div class="sm:col-span-2">
								<label for="disp-note" class="mb-1.5 block text-sm font-medium text-slate-800">
									Catatan disposisi
								</label>
								<textarea id="disp-note" rows="2" class="{controlClass} py-2" placeholder="Arahan singkat untuk penerima disposisi..." bind:value={dispNote}></textarea>
							</div>
						</div>
					{/if}
				</section>
			{/if}

			{#if !editingId}
				{#each repeaterSections as section (section.title)}
					{@const repeater = section.repeater as RepeaterConfig}
					<section class="mt-6">
						<h3 class="text-sm font-semibold text-slate-900">{section.title}</h3>
						{#if section.description}
							<p class="mt-0.5 text-xs text-slate-500">{section.description}</p>
						{/if}
						{#if repeater.hint}
							<p class="mt-0.5 text-xs text-amber-700">{repeater.hint}</p>
						{/if}
						{#if fieldErrors[repeater.field]}
							<p class="mt-1 text-xs font-medium text-rose-700" role="alert">
								{fieldErrors[repeater.field]}
							</p>
						{/if}
						<div class="mt-3 space-y-3">
							{#each repeaterRows[repeater.field] ?? [] as row, index (index)}
								<div class="rounded-md border border-slate-200 p-3">
									<div class="grid gap-3 sm:grid-cols-2">
										{#each repeaterFields(repeater) as field (field.name)}
											<TypedInput
												{field}
												idPrefix={`${repeater.field}-${index}`}
												value={row[field.name]}
												error={fieldErrors[`${repeater.field}[${index}].${field.name}`]}
												onChange={(value) =>
													updateRepeaterRow(repeater, index, field.name, value)}
											/>
										{/each}
									</div>
									<div class="mt-2 flex justify-end">
										<Button
											size="sm"
											variant="ghost"
											icon="trash"
											onclick={() => removeRepeaterRow(repeater, index)}
										>Hapus baris</Button>
									</div>
								</div>
							{/each}
						</div>
						<div class="mt-3">
							<Button
								size="sm"
								variant="subtle"
								icon="plus"
								onclick={() => addRepeaterRow(repeater)}
							>{repeater.addLabel ?? "Tambah baris"}</Button>
						</div>
						{#if repeater.totals}
							<dl class="mt-3 flex flex-wrap justify-end gap-x-6 gap-y-1 border-t border-slate-200 pt-3 text-sm">
								{#each repeater.totals as total (total.field)}
									<div class="flex gap-2">
										<dt class="text-slate-600">{total.label}</dt>
										<dd class="font-semibold text-slate-900 tabular-nums">{rupiah(repeaterTotal(repeater, total))}</dd>
									</div>
								{/each}
								{#if repeater.balanced && repeaterGap(repeater) !== 0}
									<div class="flex gap-2 font-medium text-amber-800">
										<dt>Selisih</dt>
										<dd class="tabular-nums">{rupiah(repeaterGap(repeater))}</dd>
									</div>
								{/if}
							</dl>
						{/if}
					</section>
				{/each}
			{/if}

		</form>
		{#snippet footer()}
			<Button disabled={saving} onclick={() => void requestCloseForm()}>Batal</Button>
			<Button
				variant="primary"
				loading={saving}
				onclick={() => (document.getElementById("module-row-form") as HTMLFormElement | null)?.requestSubmit()}
			>
				{editingId ? "Simpan perubahan" : "Simpan"}
			</Button>
		{/snippet}
	</Dialog>

	<Dialog
		open={Boolean(detailRow)}
		size="lg"
		title={detailRow && !detailLoading ? titleOf(activeView.table, detailRow, relationLabel) : "Memuat…"}
		description={activeView.singular}
		onClose={() => (detailRow = null)}
	>
		<dl class="grid gap-4 sm:grid-cols-2">
			{#each detailRow ? detailFields.filter(({ name }) => canDetail || name in (detailRow as Row)) : [] as field (field.name)}
				<div class="min-w-0 text-sm {field.span === 2 ? 'sm:col-span-2' : ''}">
					<dt class="text-xs text-slate-600">{field.label}</dt>
					<dd class="mt-0.5 break-words text-slate-900"><TypedCell {field} row={detailRow as Row} /></dd>
				</div>
			{/each}
		</dl>
		{#snippet footer()}<Button onclick={() => (detailRow = null)}>Tutup</Button>{/snippet}
	</Dialog>
{/if}

{#if sheetOpen && sheet?.load}
	{#await sheet.load() then { default: Sheet }}
		<Sheet
			onClose={() => (sheetOpen = false)}
			onDone={(message: string) => {
				sheetOpen = false;
				notice = message;
				void loadView();
			}}
		/>
	{/await}
{/if}

<ActionDialog
	action={actionDialog?.action ?? null}
	row={actionDialog?.row ?? null}
	title={actionDialog && activeView ? titleOf(activeView.table, actionDialog.row, relationLabel) : ""}
	busy={actionBusy}
	error={actionError}
	fieldErrors={actionFieldErrors}
	channels={paymentChannels}
	onSubmit={(values) => void submitAction(values)}
	onDone={(message) => {
		actionDialog = null;
		notice = message;
		void loadView();
	}}
	onClose={() => {
		actionDialog = null;
		actionError = null;
	}}
/>
