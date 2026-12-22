<script lang="ts">
// One module view in the real app: breadcrumbs, title, search, typed table,
// typed add/edit form (relations through the entity picker, money, dates, enums),
// row detail, and buttons that only show when the backend endpoint supports them.

import { onDestroy, untrack } from "svelte";
import { ErrorState, LoadingState } from "@edutren/ui";
import { session } from "#lib";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import type { ColumnDef, Row } from "../shared/core/index";
import type { RepeaterConfig, ViewConfig } from "../shared/modules/index";
import { moduleByCode } from "../shared/modules/index";
import { SCHEMA } from "../shared/schema/schema";
import { titleOf } from "../shared/schema/titles";
import { Button, EmptyState, Icon, PageHeader } from "../shared/ui/index";
import { controlClass } from "../shared/ui/form/control";
import ActionDialog from "./ActionDialog.svelte";
import EntityPicker from "./EntityPicker.svelte";
import {
	actionsFor,
	actionsForRow,
	type RowAction,
	statusColumnOf,
} from "./actions";
import {
	endpointForTable,
	httpApiAdapter,
	isPending,
	isReadOnlyTable,
	readEndpointForTable,
	staffReadEndpointForTable,
	UnmappedTableError,
	writeEndpointForTable,
} from "./adapter";
import { approverRoles, pendingApprovalNotice } from "./approvalNotice";
import {
	GENERIC_READ_ONLY_TABLES,
	routeAllows,
	tableModule,
} from "./capabilities";
import {
	formSections,
	initialValues,
	listColumns,
	liveColumns,
	repeaterRowPayload,
	type TypedField,
	toPayload,
	typedField,
} from "./form";
import {
	foundationManagedInContext,
	liveViewLabel,
	viewAllowedInContext,
} from "./liveNav";
import {
	ensureRelationLabels,
	invalidateRelationLabels,
} from "./relationLabels.svelte";
import { customScreen, fallbackView, isEntryScreen } from "./customScreens";
import { importBlocked } from "./import/access";
import { parseGradingScale, validateGradingScale } from "./gradingScale";
import ServerModuleView from "./ServerModuleView.svelte";
import TypedCell from "./TypedCell.svelte";
import TypedInput from "./TypedInput.svelte";
import { viewHref } from "./viewSlugs";

let {
	code,
	viewKey = "",
	readonly = false,
	portal = false,
	home = "/",
	approval = false,
	skipCustom = false,
}: {
	code: string;
	viewKey?: string;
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
const permissions = $derived(session.permissions);
const roleCan = (needed: string): boolean =>
	session.isSuperadmin ||
	permissions.length === 0 ||
	permissions.includes(needed);
/** Writing master data needs `MANAGE`; workflow actions are checked per action. */
const canWriteRows = $derived(roleCan("MANAGE"));
const canAct = $derived(
	roleCan("APPROVE") ||
		roleCan("FINANCE_WRITE") ||
		roleCan("ACADEMIC_WRITE") ||
		roleCan("HR_WRITE") ||
		roleCan("LETTER_PROCESS"),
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
const activeView = $derived(
	views.find((v) => v.key === viewKey) ??
		(customView ? fallbackView(customView, fullView) : undefined) ??
		(viewKey ? undefined : views[0]),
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
const canCreate = $derived(
	Boolean(
		writable &&
			postBase &&
			canWriteRows &&
			!genericReadOnly &&
			featureCreate !== false,
	),
);
const canEdit = $derived(
	Boolean(
		writable &&
			patchBase &&
			canWriteRows &&
			!genericReadOnly &&
			featureEdit !== false,
	),
);
const canDelete = $derived(
	Boolean(
		writable &&
			deleteBase &&
			canWriteRows &&
			!genericReadOnly &&
			featureDelete !== false,
	),
);
const canImport = $derived(
	!portal && importBlocked(session, code, activeView) === null,
);
// CSV export is available when the `.../export` route really exists.
const exportBase = $derived(staffReadEndpointForTable(table, moduleCode));
const canExport = $derived(
	Boolean(exportBase && routeAllows(`${exportBase}/export`, "get")),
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
const canDetail = $derived(Boolean(base && routeAllows(`${base}/{id}`, "get")));
// Workflow actions are derived from real POST routes; empty when the view is read-only.
const actions = $derived(
	readonly || !canAct
		? []
		: activeView
			? actionsFor(activeView.table, code, session.activeContext)
			: [],
);
const statusColumn = $derived(
	activeView ? statusColumnOf(activeView.table) : "status",
);
const hasRowActions = $derived(actions.length > 0);

const sections = $derived(
	activeView ? formSections(activeView, columns, category) : [],
);
const allFields = $derived(sections.flatMap((section) => section.fields));
/** Form section holding an array of child rows (e.g. an employee's education history). */
const repeaterSections = $derived(
	sections.filter((section) => section.repeater),
);
/** Regular sections; array sections are rendered separately below them. */
const plainSections = $derived(sections.filter((section) => !section.repeater));
const tableColumns = $derived(
	activeView
		? listColumns(activeView, columns).map((column) =>
				typedField(activeView, column),
			)
		: [],
);
const detailFields = $derived(
	activeView
		? columns
				.filter((column) => column.name !== "id" && column.kind !== "bytes")
				.map((column) => typedField(activeView, column))
		: [],
);
const title = $derived(
	activeView ? liveViewLabel(activeView, category) : "Halaman tidak ditemukan",
);
const description = $derived(
	activeView?.description ??
		(activeView ? viewGuide() : (mod?.description ?? "")),
);

/**
 * Guide text for views without a hand-written description: says what this role can
 * actually do on this screen, so the text never offers a button that is not shown.
 */
function viewGuide(): string {
	if (!activeView) return "";
	const noun = activeView.singular.toLowerCase();
	const parts: string[] = [];
	if (canCreate) {
		parts.push(
			`Tambah ${noun} dengan tombol "${activeView.createLabel ?? `Tambah ${noun}`}", cari lewat kotak pencarian, lalu buka baris untuk melihat rinciannya.`,
		);
	} else {
		parts.push(`Daftar ${noun} pada modul ${mod?.label ?? ""}. Cari lewat kotak pencarian${canDetail ? " dan buka baris untuk melihat rinciannya" : ""}.`);
	}
	if (canEdit || canDelete) {
		parts.push(
			`${canEdit && canDelete ? "Ubah atau hapus" : canEdit ? "Ubah" : "Hapus"} data lewat menu di ujung baris.`,
		);
	}
	if (hasRowActions) parts.push("Proses berikutnya (setujui, terbitkan, dan sejenisnya) ada di tombol aksi tiap baris.");
	if (canImport) parts.push("Data banyak dapat diimpor dari berkas Excel.");
	if (!canCreate && !canEdit && fullView && !portal) parts.push(`Perubahan dilakukan di ${liveViewLabel(fullView, category)}.`);
	return parts.join(" ");
}
const crumbs = $derived(
	portal
		? [{ label: "Beranda", href: home }, { label: title }]
		: [
				{ label: "Admin", href: "/" },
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
let editingId = $state<string | null>(null);
let formValues = $state<Record<string, unknown>>({});
let fieldErrors = $state<Record<string, string>>({});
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
	return scopeType === "INSTITUTION" && row.scope_type === "FOUNDATION";
}

const filteredRows = $derived.by(() => {
	const needle = search.trim().toLowerCase();
	if (!needle) return rows;
	return rows.filter((row) =>
		Object.entries(row).some(
			([key, value]) =>
				!SKIP_COLS.has(key) &&
				value != null &&
				String(value).toLowerCase().includes(needle),
		),
	);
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

async function ensureLabels() {
	const refs = tableColumns
		.filter((field) => field.ref)
		.map((field) => field.ref as string);
	if (refs.length) ensureRelationLabels(refs);
}

async function loadView() {
	if (!activeView || !canList || missingOwner || featureViewBlocked) return;
	const token = ++loadToken;
	loading = true;
	error = null;
	try {
		const res = await httpApiAdapter.listRows(activeView, {
			q: search.trim() || undefined,
		});
		if (token !== loadToken) return;
		rows = res.items;
		nextCursor = res.nextCursor ?? null;
		moreError = null;
		void ensureLabels();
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
		const res = await httpApiAdapter.listRows(activeView, {
			q: search.trim() || undefined,
			cursor,
		});
		if (token !== loadToken) return;
		rows = [...rows, ...res.items];
		nextCursor = res.nextCursor ?? null;
		void ensureLabels();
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

function openCreate() {
	if (foundationManaged) {
		notice =
			"Data dasar akademik ini dikelola Yayasan; tambah data dari ruang kerja Yayasan.";
		return;
	}
	// Screens with a dedicated add form (e.g. step-by-step employees) open its route.
	if (activeView?.createPath) {
		void goto(activeView.createPath);
		return;
	}
	editingId = null;
	formValues = initialValues(sections);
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
	formOpen = true;
	notice = null;
	error = null;
}

async function openEdit(row: Row) {
	if (isInherited(row)) {
		notice = "Data ini milik Yayasan; ubah dari ruang kerja Yayasan.";
		return;
	}
	if (foundationManaged) {
		notice =
			"Data dasar akademik ini dikelola Yayasan; ubah dari ruang kerja Yayasan.";
		return;
	}
	const editBlocked = activeView?.editBlocked?.(row);
	if (editBlocked) {
		notice = editBlocked;
		return;
	}
	// List rows only hold display columns; load the details so the edit form
	// does not clear columns missing from the list (e.g. NIP, contact).
	const seq = ++editSeq;
	let source = row;
	if (activeView && canDetail) {
		try {
			const fetched = await httpApiAdapter.getRow(activeView.table, String(row.id));
			if (seq !== editSeq) return;
			source = fetched;
		} catch {
			if (seq !== editSeq) return;
			source = row;
		}
	}
	editingId = String(row.id ?? "");
	formValues = initialValues(sections, source);
	fieldErrors = {};
	// Child arrays are only filled when adding so editing does not overwrite history.
	repeaterRows = {};
	formOpen = true;
	notice = null;
	error = null;
}

async function openDetail(row: Row) {
	if (!activeView || !canDetail) return;
	const seq = ++detailSeq;
	detailRow = row;
	detailLoading = true;
	try {
		const fetched = await httpApiAdapter.getRow(activeView.table, String(row.id));
		if (seq !== detailSeq) return;
		detailRow = fetched;
		void ensureLabels();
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

async function handleSubmit(event: SubmitEvent) {
	event.preventDefault();
	if (!activeView) return;
	saving = true;
	error = null;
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
				}
				repeaterPayload[repeater.field] = rows.map((row, index) => {
					const parsed = repeaterRowPayload(fields, row);
					for (const field of fields) {
						const value = parsed[field.name];
						if (field.required && (value === null || value === "")) {
							repeaterErrors[`${repeater.field}[${index}].${field.name}`] =
								`${field.label} wajib diisi.`;
						}
					}
					return parsed;
				});
			}
		}
		if (Object.keys(repeaterErrors).length > 0) {
			fieldErrors = repeaterErrors;
			error = "Lengkapi bagian yang ditandai sebelum menyimpan.";
			return;
		}
		const scaleErrors: Record<string, string> = {};
		for (const field of allFields) {
			if (field.kind !== "grading_scale") continue;
			const issue = validateGradingScale(
				parseGradingScale(formValues[field.name]).ranges,
			);
			if (issue) scaleErrors[field.name] = issue;
		}
		if (Object.keys(scaleErrors).length > 0) {
			fieldErrors = scaleErrors;
			error = "Lengkapi bagian yang ditandai sebelum menyimpan.";
			return;
		}
		const base = { ...toPayload(allFields, formValues), ...repeaterPayload };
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
				error = "Lengkapi data disposisi sebelum menyimpan.";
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
		notice = isPending(result)
			? pendingApprovalNotice(approverRoles(result.request))
			: editingId
				? `${activeView.singular} diperbarui.`
				: `${activeView.singular} ditambahkan.`;
		invalidateRelationLabels();
		closeForm();
		await loadView();
	} catch (e) {
		const errors = (e as { fieldErrors?: Record<string, string> }).fieldErrors;
		if (errors) fieldErrors = errors;
		error = e instanceof Error ? e.message : "Gagal menyimpan data.";
	} finally {
		saving = false;
	}
}

async function handleDelete(row: Row) {
	if (!activeView || row.id == null) return;
	if (isInherited(row)) {
		notice = "Data ini milik Yayasan; hapus dari ruang kerja Yayasan.";
		return;
	}
	if (foundationManaged) {
		notice =
			"Data dasar akademik ini dikelola Yayasan; hapus dari ruang kerja Yayasan.";
		return;
	}
	const name = titleOf(activeView.table, row);
	const deleteBlocked = activeView.deleteBlocked?.(row);
	if (deleteBlocked) {
		notice = deleteBlocked;
		return;
	}
	if (!confirm(`Hapus ${activeView.singular.toLowerCase()} "${name}"?`)) return;
	error = null;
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
		error = e instanceof Error ? e.message : "Gagal menghapus data.";
	}
}

function openAction(action: RowAction, row: Row) {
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
	actionBusy = true;
	actionError = null;
	actionFieldErrors = {};
	try {
		const result = await httpApiAdapter.runAction(
			activeView,
			String(actionDialog.row.id),
			actionDialog.action.key,
			values,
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
	if (isInherited(row)) return [];
	return actionsForRow(actions, row);
}

let lastViewKey = "";
let searchTimer: ReturnType<typeof setTimeout> | null = null;
onDestroy(() => {
	if (searchTimer) clearTimeout(searchTimer);
});
function onSearchInput() {
	if (searchTimer) clearTimeout(searchTimer);
	searchTimer = setTimeout(() => {
		void loadView();
	}, 250);
}
$effect(() => {
	if (!activeView) return;
	if (activeView.key !== lastViewKey) {
		lastViewKey = activeView.key;
		editSeq++;
		detailSeq++;
		formOpen = false;
		editingId = null;
		detailRow = null;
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
				{#if canCreate}
					<Button variant="primary" icon="plus" onclick={openCreate}>
						{activeView?.createLabel ?? `Tambah ${activeView?.singular ?? "data"}`}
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
{#if exportError}
	<p role="alert" class="mb-3 text-sm text-red-700">{exportError}</p>
{/if}

		{#if foundationManaged}
			<div
				class="flex items-start gap-2 rounded-lg border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-900"
			>
				<Icon name="lock" size={16} />
				<span>
					Data dasar akademik ini dikelola Yayasan. Lembaga hanya dapat membaca dan
					memakainya; perubahan dilakukan admin Yayasan.
				</span>
			</div>
		{/if}

		{#if notice}
			<div
				class="flex items-center justify-between gap-2 rounded-lg border border-teal-200 bg-teal-50 px-4 py-3 text-sm font-medium text-teal-900"
			>
				<span class="inline-flex items-center gap-2"><Icon name="check" size={16} /> {notice}</span>
				<button
					type="button"
					onclick={() => (notice = null)}
					class="cursor-pointer text-teal-700 hover:text-teal-900"
					aria-label="Tutup"
				>
					<Icon name="x" size={16} />
				</button>
			</div>
		{/if}

		{#if formOpen && activeView}
			<form onsubmit={handleSubmit} class="rounded-xl border border-teal-200 bg-white p-5 shadow-sm">
				<div class="mb-4 flex items-center justify-between border-b border-slate-100 pb-3">
					<h2 class="text-base font-semibold text-slate-900">
						{editingId ? `Ubah ${activeView.singular}` : `Tambah ${activeView.singular}`}
					</h2>
					<button
						type="button"
						onclick={closeForm}
						class="grid size-8 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-slate-100"
						aria-label="Tutup formulir"
					>
						<Icon name="x" size={16} />
					</button>
				</div>

				{#if Object.keys(fieldErrors).length}
					<div class="mb-4 rounded-md border border-rose-200 bg-rose-50 px-3 py-2 text-sm text-rose-800">
						{Object.keys(fieldErrors).length} isian perlu diperbaiki.
					</div>
				{/if}

				{#each plainSections as section (section.title)}
					<section class="mb-4">
						<h3 class="text-sm font-semibold text-slate-900">{section.title}</h3>
						{#if section.description}
							<p class="mt-0.5 text-xs text-slate-500">{section.description}</p>
						{/if}
						<div class="mt-3 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
							{#each section.fields as field (field.name)}
								<TypedInput
									{field}
									value={formValues[field.name]}
									error={fieldErrors[field.name]}
									onChange={(value) => (formValues = { ...formValues, [field.name]: value })}
								/>
							{/each}
						</div>
					</section>
				{/each}

				{#if activeView.table === "ltr_templates"}
					<div class="mb-4 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-teal-200 bg-teal-50/70 px-3 py-2.5 text-xs text-teal-900">
						<span>Perlu mengatur kop, margin, multi-penandatangan, dan posisi QR? Rancang di Studio Surat lalu klik Simpan sebagai templat.</span>
						<Button size="sm" icon="edit" href="/modules/letters/editor">Buka Studio Surat</Button>
					</div>
				{/if}

				{#if activeView.table === "ltr_incoming" && !editingId}
					<section class="mb-4 space-y-3 rounded-lg border border-slate-200 bg-slate-50/60 p-4">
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
							<div class="grid gap-4 border-t border-slate-200 pt-3 sm:grid-cols-2 lg:grid-cols-3">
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
								<div class="sm:col-span-2 lg:col-span-3">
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
						<section class="mb-4">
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
										<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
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
							<Button
								size="sm"
								variant="subtle"
								icon="plus"
								onclick={() => addRepeaterRow(repeater)}
							>{repeater.addLabel ?? "Tambah baris"}</Button>
						</section>
					{/each}
				{/if}

				<div class="mt-5 flex justify-end gap-2">
					<button
						type="button"
						onclick={closeForm}
						class="min-h-10 cursor-pointer rounded-md border border-slate-300 bg-white px-4 text-sm font-medium text-slate-700 hover:bg-slate-50"
					>
						Batal
					</button>
					<button
						type="submit"
						disabled={saving}
						class="min-h-10 cursor-pointer rounded-md bg-teal-700 px-4 text-sm font-semibold text-white hover:bg-teal-800 disabled:opacity-60"
					>
						{saving ? "Menyimpan…" : editingId ? "Simpan perubahan" : "Simpan"}
					</button>
				</div>
			</form>
		{/if}

		{#if detailRow && activeView}
			<section class="rounded-xl border border-slate-200 bg-white p-5">
				<div class="mb-3 flex items-start justify-between gap-3">
					<div>
						<p class="text-xs font-semibold tracking-wide text-teal-700 uppercase">Detail</p>
						<h2 class="text-base font-semibold text-slate-900">
							{detailLoading ? "Memuat…" : titleOf(activeView.table, detailRow)}
						</h2>
					</div>
					<button
						type="button"
						onclick={() => (detailRow = null)}
						class="grid size-8 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-slate-100"
						aria-label="Tutup detail"
					>
						<Icon name="x" size={16} />
					</button>
				</div>
				<dl class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
					{#each detailFields as field (field.name)}
						<div class="text-sm">
							<dt class="text-xs text-slate-500">{field.label}</dt>
							<dd class="mt-0.5 text-slate-900"><TypedCell {field} row={detailRow} /></dd>
						</div>
					{/each}
				</dl>
			</section>
		{/if}

		{#if activeView}
			<div
				class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white px-4 py-3"
			>
				<div class="relative w-full sm:w-72">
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
						class="min-h-9 w-full rounded-md border border-slate-300 bg-white pr-3 pl-9 text-sm text-slate-900 focus:border-teal-700 focus:outline-none"
					/>
				</div>
				<div class="flex items-center gap-3 text-xs text-slate-500">
					<span class="rounded-full bg-slate-100 px-2.5 py-1 font-medium text-slate-700">
						{filteredRows.length} data
					</span>
					<button
						type="button"
						onclick={() => void loadView()}
						class="inline-flex min-h-9 cursor-pointer items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 text-xs font-medium text-slate-700 hover:bg-slate-50"
					>
						<Icon name="refresh" size={14} /> Muat ulang
					</button>
				</div>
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
				title={`Belum ada ${activeView.label}`}
				description={canCreate
					? `Tidak ada data pada lembaga aktif. Tambah ${activeView.singular.toLowerCase()} pertama.`
					: "Tidak ada data pada lembaga aktif."}
			>
				{#if canCreate}
					<Button variant="primary" icon="plus" onclick={openCreate}>
						{activeView.createLabel ?? `Tambah ${activeView.singular}`}
					</Button>
				{/if}
			</EmptyState>
		{:else}
			<div class="overflow-x-auto rounded-xl border border-slate-200 bg-white shadow-xs">
				<table class="min-w-full divide-y divide-slate-200 text-sm">
					<thead class="bg-slate-50 text-left text-xs font-semibold tracking-wide text-slate-600 uppercase">
						<tr>
							{#each tableColumns as column (column.name)}
								<th class="px-4 py-3">{column.label}</th>
							{/each}
							{#if hasRowActions}
								<th class="px-4 py-3">Aksi</th>
							{/if}
							{#if canEdit || canDelete || canDetail || hasRowActions}
								<th class="px-4 py-3 text-right">Kelola</th>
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
										{#if columnIndex === 0 && isInherited(row)}
											<span
												class="ml-2 inline-flex items-center rounded-full bg-amber-50 px-2 py-0.5 text-xs font-medium text-amber-800"
												title="Data dasar akademik milik Yayasan; hanya baca di lembaga"
												>Yayasan</span
											>
										{/if}
									</td>
								{/each}
								{#if hasRowActions}
									<td class="px-4 py-2.5 whitespace-nowrap">
										<div class="flex flex-wrap items-center gap-1">
											{#each rowActions(row) as action (action.key)}
												<button
													type="button"
													onclick={() => openAction(action, row)}
													class="inline-flex min-h-8 cursor-pointer items-center rounded-md border px-2 text-xs font-medium {action.tone ===
													'danger'
														? 'border-rose-200 bg-white text-rose-700 hover:bg-rose-50'
														: 'border-slate-300 bg-white text-slate-700 hover:bg-slate-50'}"
												>
													{action.label}
												</button>
											{/each}
										</div>
									</td>
								{/if}
								{#if canEdit || canDelete || canDetail || hasRowActions}
									<td class="px-4 py-2.5 text-right whitespace-nowrap">
										<div class="inline-flex items-center gap-1">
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
													class="grid size-8 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-slate-100"
													title="Lihat detail"
													aria-label="Lihat detail"
												>
													<Icon name="eye" size={15} />
												</a>
											{/if}
											{#if canEdit && !isInherited(row)}
												<button
													type="button"
													onclick={() => openEdit(row)}
													class="grid size-8 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-teal-50 hover:text-teal-700"
													title="Ubah"
													aria-label="Ubah"
												>
													<Icon name="edit" size={15} />
												</button>
											{/if}
											{#if canDelete && !isInherited(row)}
												<button
													type="button"
													onclick={() => void handleDelete(row)}
													class="grid size-8 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-rose-50 hover:text-rose-700"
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
							<button
								type="button"
								onclick={() => void loadMore()}
								disabled={loadingMore}
								class="inline-flex min-h-9 cursor-pointer items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:cursor-not-allowed disabled:opacity-60"
							>
								{loadingMore ? "Memuat…" : "Muat lebih banyak"}
							</button>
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

<ActionDialog
	action={actionDialog?.action ?? null}
	row={actionDialog?.row ?? null}
	title={actionDialog && activeView ? titleOf(activeView.table, actionDialog.row) : ""}
	busy={actionBusy}
	error={actionError}
	fieldErrors={actionFieldErrors}
	channels={paymentChannels}
	onSubmit={(values) => void submitAction(values)}
	onClose={() => {
		actionDialog = null;
		actionError = null;
	}}
/>
