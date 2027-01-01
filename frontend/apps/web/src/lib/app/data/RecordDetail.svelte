<script lang="ts">
import { ErrorState, LoadingState } from "@edutren/ui";
import { session } from "#lib";
import { homeCrumb } from "../shell/sessionNav";
// Detail page of one row: all typed columns, child tabs (descendant rows that
// point at the parent row), and workflow actions whose endpoints really exist.
import { page } from "$app/state";
import type { ColumnDef, Row } from "../../shared/core/index";
import { auditActionLabel, dateTimeId } from "../../shared/core/index";
import type { ChildConfig } from "../../modules/index";
import { moduleByCode } from "../../modules/index";
import { SCHEMA } from "../../shared/schema/schema";
import { titleOf } from "../../shared/schema/titles";
import {
	Banner,
	Button,
	confirmDialog,
	EmptyState,
	Icon,
	PageHeader,
	Tabs,
	stackTable,
	isBlank,
} from "../../shared/ui/index";
import ActionDialog from "./ActionDialog.svelte";
import { actionsFor, actionsForRow, type RowAction } from "../actions";
import {
	httpApiAdapter,
	isPending,
	httpJson,
	managersOnly,
	nestedEndpointForTable,
	decidedAbove,
	opensRecordPage,
	overseesInstitutions,
	UnmappedTableError,
} from "../adapter";
import { approverRoles, pendingApprovalNotice } from "./approvalNotice";
import { routeAllows } from "../capabilities";
import ActAsButton from "../people/ActAsButton.svelte";
import ProfilePhoto from "../people/ProfilePhoto.svelte";
import AddRowDialog from "./AddRowDialog.svelte";
import { childEndpoint, childForm, childView } from "./childForm";
import { detailPanel } from "../customScreens";
import { detailColumns, liveColumns, typedField, visibleFields } from "./form";
import { liveViewLabel, viewAllowedInContext } from "../shell/liveNav";
import { everyPage } from "../shell/pages";
import { panelField } from "../panels/panelSpecs";
import { relationLabel, withNames } from "./relationLabels.svelte";
import { slotsForTable } from "./slots";
import TypedCell from "./TypedCell.svelte";
import { viewHref } from "../viewSlugs";
import { installed, mayRead, maySave, readsRows } from "./writeAccess";

interface Props {
	code: string;
	viewKey: string;
	id: string;
}

const { code, viewKey, id }: Props = $props();

/** Records of a person, shown with a profile photo. */
const PHOTO_TABLES = new Set(["mod_students", "mod_employees"]);
/** Same roles as `PUT /persons/{id}/photo`. */
const mayChangePhoto = $derived(
	session.isSuperadmin ||
		["MANAGE", "HR_WRITE", "ACADEMIC_WRITE"].some((one) =>
			session.permissions.includes(one),
		),
);

type HistoryEntry = {
	id: string;
	action: string;
	created_at: string;
	actor_user_id?: string | null;
};

/** The history tab is written as a fixed key so it does not clash with child table names. */
const HISTORY = "__riwayat";

const mod = $derived(moduleByCode(code));
const category = $derived(session.activeContext?.institution_category ?? null);
const scopeType = $derived(session.activeContext?.scope_type ?? null);
const view = $derived(
	mod?.views.find(
		(candidate) =>
			candidate.key === viewKey &&
			!candidate.hidden &&
			viewAllowedInContext(candidate, category, scopeType),
	),
);
const schema = $derived(view ? SCHEMA[view.table] : undefined);
const columns = $derived(
	liveColumns(schema?.columns as ColumnDef[] | undefined),
);
const fields = $derived(
	view
		? detailColumns(columns, category)
				.map((column) => typedField(view, column))
				.filter(
					(field) =>
						!field.formOnly && !(field.hidden && field.column.kind === "json"),
				)
		: [],
);
const actions = $derived(
	view && view.rowActions !== false
		? actionsFor(view.table, code, session.activeContext, session)
		: [],
);
const label = $derived(view ? liveViewLabel(view, category) : "Data");
const listHref = $derived(viewHref(code, viewKey));
const crumbList = $derived([
	homeCrumb(),
	{ label: mod?.label ?? code, href: `/modules/${code}` },
	{ label: label, href: listHref },
]);

let row = $state<Row | null>(null);
let loading = $state(true);
let error = $state<string | null>(null);
let activeTab = $state("");
let childRows = $state<Record<string, Row[]>>({});
let childLoading = $state<Record<string, boolean>>({});
let childErrors = $state<Record<string, string>>({});
let history = $state<HistoryEntry[] | null>(null);
let historyError = $state<string | null>(null);
let historyBusy = $state(false);
let actionDialog = $state<{ action: RowAction; row: Row } | null>(null);
let actionBusy = $state(false);
let actionError = $state<string | null>(null);
let actionFieldErrors = $state<Record<string, string>>({});
/** The add or edit form of the open tab; `row` is the one being changed. */
let rowDialog = $state<{ row?: Row } | null>(null);
let notice = $state<string | null>(null);
/** A row that could not be removed; the list itself is still fine. */
let childFailed = $state<string | null>(null);
let rowSeq = 0;
let historySeq = 0;
let childSeqs: Record<string, number> = {};

const children = $derived<ChildConfig[]>(
	(view?.children || []).filter(
		(child) =>
			installed(session, child.table) &&
			mayRead(session, child.table) &&
			(Boolean(child.from) ||
				session.isSuperadmin ||
				session.permissions.length === 0 ||
				readsRows(session.permissions, child.table) ||
				!managersOnly(child.table, view?.module)) &&
			(!child.units ||
				!category ||
				child.units.some((unit) => unit === category)),
	),
);
const slots = $derived(
	view
		? slotsForTable(view.table, {
				enabledModules: session.enabledModules,
				permissions: session.permissions,
			})
		: [],
);
const tabs = $derived([
	{ key: "", label: "Rincian" },
	...children.map((child) => ({ key: child.table, label: child.label })),
	// Tabs from other modules: only those whose module is installed and the user is permitted.
	...slots.map((slot) => ({ key: slot.table, label: slot.label })),
	// History (audit) only when the audit endpoint is available on this server.
	...(routeAllows("/api/v1/audit-logs", "get")
		? [{ key: HISTORY, label: "Riwayat" }]
		: []),
]);
/** The row belongs to an institution and the Foundation only reads it (K-101). */
const supervised = $derived(
	Boolean(
		view &&
			row &&
			overseesInstitutions(view.table, scopeType) &&
			(row.institution_id ?? row.scope_id) !==
				session.activeContext?.foundation_id,
	),
);
const inherited = $derived(
	supervised ||
		(scopeType === "INSTITUTION" && row?.scope_type === "FOUNDATION"),
);
const availableActions = $derived(
	row && (!inherited || decidedAbove(view?.table ?? "", scopeType))
		? actionsForRow(actions, row)
		: [],
);
const openChild = $derived(children.find((child) => child.table === activeTab));
/** Where a row of the open tab has a page of its own in this module, if it does. */
const childPage = $derived(
	mod?.views.find(
		(candidate) =>
			candidate.table === openChild?.table &&
			!candidate.hidden &&
			!candidate.custom &&
			viewAllowedInContext(candidate, category, scopeType) &&
			opensRecordPage(candidate),
	),
);
/** Why the rows of the open tab can no longer change, e.g. goods already ordered. */
const childLocked = $derived(
	row && openChild?.locked ? openChild.locked(row) : null,
);
const RIGHTS = { post: "create", patch: "edit", delete: "delete" } as const;
/** May this role add, change, or remove rows of the open tab? */
function mayChange(method: keyof typeof RIGHTS): boolean {
	if (!openChild || inherited || childLocked || session.viewOnly(code))
		return false;
	const { table } = openChild;
	const owner = childView(openChild, view?.module).module ?? code;
	const endpoint = childEndpoint(openChild, owner, method);
	return (
		endpoint !== null &&
		maySave(session, table, endpoint, method) &&
		session.featureAccess(owner, table, RIGHTS[method]) !== false
	);
}
const addForm = $derived(
	openChild && mayChange("post")
		? childForm(openChild, view?.module, category)
		: null,
);
const editForm = $derived(
	openChild && mayChange("patch")
		? childForm(openChild, view?.module, category, "patch")
		: null,
);
const canRemove = $derived(Boolean(openChild?.edit) && mayChange("delete"));
const childName = $derived(openChild?.singular ?? openChild?.label ?? "");
const title = $derived(
	row && view ? titleOf(view.table, row, relationLabel) : label,
);

async function loadRow() {
	if (!view) return;
	const seq = ++rowSeq;
	loading = true;
	error = null;
	try {
		const fetched = await httpApiAdapter.getRow(view.table, id, view);
		if (seq !== rowSeq) return;
		row = fetched;
	} catch (e) {
		if (seq !== rowSeq) return;
		row = null;
		error =
			e instanceof UnmappedTableError
				? "Layar ini belum tersambung ke server."
				: e instanceof Error
					? e.message
					: "Gagal memuat detail.";
	} finally {
		if (seq === rowSeq) loading = false;
	}
}

/** Reads the record again without taking the open tab off the screen. */
async function refreshRow() {
	if (!view) return;
	const seq = rowSeq;
	try {
		const fetched = await httpApiAdapter.getRow(view.table, id, view);
		if (seq === rowSeq) row = fetched;
	} catch {
		// The change itself was saved; the record shows its new state on the next visit.
	}
}

/** After a row of the open tab was added, changed, or removed: totals of the record may differ. */
function afterChild(child: ChildConfig, message: string) {
	rowDialog = null;
	history = null;
	void loadChild(child);
	void refreshRow();
	notice = message;
}

async function removeChild(child: ChildConfig, target: Row) {
	const described = childView(child, view?.module);
	const name = await withNames(() =>
		titleOf(child.table, target, relationLabel),
	);
	if (
		!(await confirmDialog({
			title: `Hapus ${childName.toLowerCase()}?`,
			message: `"${name}" akan dihapus.`,
		}))
	)
		return;
	notice = null;
	childFailed = null;
	try {
		const result = await httpApiAdapter.deleteRow(described, String(target.id));
		afterChild(
			child,
			isPending(result)
				? pendingApprovalNotice(
						approverRoles(result.request),
						"Permintaan hapus diajukan untuk persetujuan.",
					)
				: `${childName} dihapus.`,
		);
	} catch (e) {
		childFailed = e instanceof Error ? e.message : "Gagal menghapus data.";
	}
}

/** Adds a row where the record on screen is part of the address. */
const sendChild =
	(endpoint: string) => async (body: Record<string, unknown>) => {
		const { [openChild?.fk ?? ""]: _parent, ...own } = body;
		const { data } = await httpJson(
			endpoint.replace("{id}", encodeURIComponent(id)),
			{
				method: "POST",
				body: JSON.stringify(own),
			},
		);
		return data;
	};

/** Rows a tab shows in one table. */
const CHILD_ROWS = 500;

async function loadChild(child: ChildConfig, module = view?.module) {
	const seq = (childSeqs[child.table] ?? 0) + 1;
	childSeqs[child.table] = seq;
	const carried = child.from ? row?.[child.from] : undefined;
	if (Array.isArray(carried)) {
		childRows = { ...childRows, [child.table]: carried as Row[] };
		return;
	}
	const base = nestedEndpointForTable(child.table, module);
	if (!base || !routeAllows(base, "get")) {
		childRows = { ...childRows, [child.table]: [] };
		return;
	}
	childLoading = { ...childLoading, [child.table]: true };
	childErrors = { ...childErrors, [child.table]: "" };
	try {
		// Nested routes (`students/{id}/guardians`) already hold their parent: staff call them
		// directly; other rows use the generic path with a parent key filter.
		const nested = base.includes("{id}");
		const listed = {
			key: child.table,
			table: child.table,
			label: child.label,
			singular: child.label,
		};
		let items: Row[];
		if (nested) {
			const url = base.replace("{id}", encodeURIComponent(id));
			({ items } = await everyPage<Row>(async (cursor) => {
				const { data, meta } = await session.client.apiList<{
					data?: Row[] | { items?: Row[] };
					meta?: { next_cursor?: string | null };
				}>(url, cursor ? `limit=100&cursor=${cursor}` : "limit=100");
				return {
					items: Array.isArray(data) ? data : (data?.items ?? []),
					next: meta?.next_cursor,
				};
			}, CHILD_ROWS));
		} else {
			const { items: rows } = await everyPage<Row>(async (cursor) => {
				const res = await httpApiAdapter.listRows(listed, {
					filters: { [child.fk]: id },
					cursor,
				});
				return { items: res.items, next: res.nextCursor };
			}, CHILD_ROWS);
			items = rows.filter((item) => String(item[child.fk]) === id);
		}
		if (childSeqs[child.table] !== seq) return;
		const { orderBy } = child;
		if (orderBy) items.sort((a, b) => Number(a[orderBy]) - Number(b[orderBy]));
		childRows = { ...childRows, [child.table]: items };
	} catch (e) {
		if (childSeqs[child.table] !== seq) return;
		// A refused or failed read must not look like a record without rows.
		childErrors = {
			...childErrors,
			[child.table]:
				Number((e as { status?: number } | null)?.status ?? 0) === 403
					? `${child.label} hanya dapat dilihat pengelola modul.`
					: e instanceof Error
						? e.message
						: "Gagal memuat data.",
		};
	} finally {
		if (childSeqs[child.table] === seq) {
			childLoading = { ...childLoading, [child.table]: false };
		}
	}
}

function selectTab(key: string) {
	activeTab = key;
	notice = null;
	childFailed = null;
	// Child row tabs use this view's module; slot tabs use the module that owns their table.
	const child = children.find((candidate) => candidate.table === key);
	const slot = child
		? undefined
		: slots.find((candidate) => candidate.table === key);
	const target = child ?? slot;
	if (target && !childRows[target.table]) {
		void loadChild(target, child ? view?.module : slot?.requires_module);
	}
	if (key === HISTORY && history === null) void loadHistory();
}

/** This row's history: the gateway records module writes as `api:<module>` + the row id. */
async function loadHistory() {
	if (!view) return;
	const seq = ++historySeq;
	historyBusy = true;
	historyError = null;
	try {
		const query = new URLSearchParams({
			entity_table: `api:${view.module ?? code}`,
			entity_id: id,
			limit: "50",
		});
		const body = await session.client.apiList<{
			data?: HistoryEntry[] | { items?: HistoryEntry[] };
		}>("/audit-logs", query.toString());
		if (seq !== historySeq) return;
		const data = body.data;
		history = Array.isArray(data) ? data : (data?.items ?? []);
	} catch (e) {
		if (seq !== historySeq) return;
		history = [];
		const status = Number((e as { status?: number } | null)?.status ?? 0);
		historyError =
			status === 403
				? "Riwayat hanya dapat dilihat ADMIN ruang kerja."
				: e instanceof Error
					? e.message
					: "Gagal memuat riwayat.";
	} finally {
		if (seq === historySeq) historyBusy = false;
	}
}

function childFields(child: ChildConfig) {
	const childColumns = liveColumns(
		SCHEMA[child.table]?.columns as ColumnDef[] | undefined,
	);
	const names =
		child.columns ?? childColumns.slice(0, 6).map((column) => column.name);
	const described = childView(child, view?.module);
	return names
		.map((name) => childColumns.find((column) => column.name === name))
		.filter((column): column is ColumnDef => Boolean(column))
		.map((column) => typedField(described, column));
}

/** Shows the new state without leaving the open tab. */
async function afterAction(message: string) {
	actionDialog = null;
	childRows = {};
	history = null;
	selectTab(activeTab);
	notice = message;
	await refreshRow();
}

async function submitAction(values: Record<string, unknown>) {
	if (!view || !actionDialog) return;
	const request = actionDialog.action.toBody?.(values, actionDialog.row) ?? {
		body: values,
	};
	if ("errors" in request) {
		actionFieldErrors = request.errors;
		actionError = "Lengkapi isian yang ditandai.";
		return;
	}
	actionBusy = true;
	actionError = null;
	actionFieldErrors = {};
	try {
		const { action } = actionDialog;
		const result = await httpApiAdapter.runAction(
			view,
			actionDialog.row,
			action,
			request.body,
		);
		await afterAction(
			(!result.pending && action.successMessage) || result.message,
		);
	} catch (e) {
		const errors = (e as { fieldErrors?: Record<string, string> }).fieldErrors;
		if (errors) actionFieldErrors = errors;
		actionError = e instanceof Error ? e.message : "Aksi gagal dijalankan.";
	} finally {
		actionBusy = false;
	}
}

$effect(() => {
	void id;
	void viewKey;
	rowSeq++;
	historySeq++;
	childSeqs = {};
	row = null;
	childRows = {};
	childLoading = {};
	childErrors = {};
	history = null;
	historyError = null;
	rowDialog = null;
	notice = null;
	childFailed = null;
	activeTab = "";
	void loadRow();
});
</script>

<svelte:head>
	<title>{title} · {mod?.label ?? "Modul"} · Edutren</title>
</svelte:head>

{#if !mod || !view}
	<EmptyState
		title="Data tidak ditemukan"
		description={`Tampilan '${viewKey}' tidak ada pada modul ${code}.`}
	/>
{:else if loading}
	<LoadingState label="Memuat detail…" />
{:else if error}
	<ErrorState message={error} onRetry={loadRow} />
{:else if row}
	{@const record = row}
	<div class="space-y-5">
		<PageHeader title={title} description={`${view.singular}${supervised ? ` milik ${row?.institution_name ?? "lembaga"}, hanya dapat dibaca di sini` : inherited ? " milik yayasan, hanya dapat dibaca di sini" : ""}`} icon={view.icon ?? mod.icon} crumbs={crumbList}>
			{#snippet actions()}
				<Button href={listHref} icon="arrow-left">Kembali</Button>
				{#if PHOTO_TABLES.has(view.table) && typeof record.person_id === "string" && !supervised}
					<ActAsButton personId={record.person_id} name={String(record.full_name ?? "")} />
				{/if}
				{#each availableActions as action (action.key)}
					<Button
						variant={action.tone === "danger" ? "danger" : action.tone === "primary" ? "primary" : "secondary"}
						onclick={() => {
							actionDialog = { action, row: record };
							actionError = null;
						}}
					>
						{action.label}
					</Button>
				{/each}
			{/snippet}
		</PageHeader>

		{#if notice}
			<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>
		{/if}

		{#if tabs.length > 1}
			<Tabs label="Bagian detail" {tabs} active={activeTab} onChange={selectTab} />
		{/if}

		{#if activeTab === ""}
			<section class="rounded-xl border border-slate-200 bg-white p-5">
				{#if PHOTO_TABLES.has(view.table) && typeof record.person_id === "string"}
					<div class="mb-5">
						<ProfilePhoto personId={record.person_id} name={String(record.full_name ?? "")} editable={mayChangePhoto} />
					</div>
				{/if}
				<dl class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
					{#each visibleFields(fields, record).filter(({ name }) => name in record && name !== panelField(view.detailPanel)) as field (field.name)}
						<div class="text-sm">
							<dt class="text-xs text-slate-500">{field.label}</dt>
							<dd class="mt-0.5 text-slate-900"><TypedCell {field} row={record} /></dd>
						</div>
					{/each}
				</dl>
			</section>
			<!-- The site panels are editors, so a view-only role gets the record data alone. -->
			{@const panelLoader =
				code === "website" && session.viewOnly(code)
					? undefined
					: detailPanel(view.detailPanel)}
			{#if panelLoader}
				{#await panelLoader() then panel}
					<panel.default {code} {viewKey} row={record} onChange={() => void refreshRow()} />
				{/await}
			{/if}
		{:else if activeTab === HISTORY}
			{#if historyBusy}
				<LoadingState label="Memuat riwayat…" />
			{:else if historyError}
				<EmptyState title="Riwayat tidak dapat ditampilkan" description={historyError} />
			{:else if !history || history.length === 0}
				<EmptyState
					title="Belum ada riwayat"
					description="Perubahan tulis pada data ini akan tercatat otomatis di log audit."
				/>
			{:else}
				<div class="overflow-x-auto rounded-xl border border-slate-200 bg-white">
					<table {@attach stackTable} class="min-w-full divide-y divide-slate-200 text-sm">
						<caption class="sr-only">Riwayat perubahan data ini</caption>
						<thead class="bg-slate-50 text-left text-xs font-semibold tracking-wide text-slate-600 uppercase">
							<tr>
								<th class="px-4 py-3">Waktu</th>
								<th class="px-4 py-3">Aksi</th>
								<th class="px-4 py-3">Pelaku</th>
							</tr>
						</thead>
						<tbody class="divide-y divide-slate-100">
							{#each history as entry (entry.id)}
								<tr class="hover:bg-slate-50/70">
									<td class="px-4 py-2.5 whitespace-nowrap text-slate-700">{dateTimeId(entry.created_at)}</td>
									<td class="px-4 py-2.5 text-slate-900">{auditActionLabel(entry.action)}</td>
									<td class="px-4 py-2.5 text-slate-700">{entry.actor_user_id ? (relationLabel("core_users", entry.actor_user_id) ?? "Pengguna lain") : "Sistem"}</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			{/if}
		{:else}
			{@const child = children.find((candidate) => candidate.table === activeTab) ?? slots.find((candidate) => candidate.table === activeTab)}
			{@const rows = childRows[activeTab] ?? []}
			{@const fieldsOfChild = child ? childFields(child) : []}
			{@const childActions =
				child && "rowActions" in child && child.rowActions
					? actionsFor(child.table, code, session.activeContext, session)
					: []}
			{#if child}
				{#if childFailed}
					<Banner tone="danger" onDismiss={() => (childFailed = null)}>{childFailed}</Banner>
				{/if}
				{#if childLocked}
					<p class="flex items-center gap-2 text-sm text-slate-700"><Icon name="lock" size={15} />{childLocked}</p>
				{:else if addForm}
					<div class="flex justify-end">
						<Button variant="primary" icon="plus" onclick={() => (rowDialog = {})}>Tambah {childName.toLowerCase()}</Button>
					</div>
				{/if}
				{#if childLoading[activeTab]}
					<LoadingState label={`Memuat ${child.label.toLowerCase()}…`} />
				{:else if childErrors[activeTab]}
					<ErrorState message={childErrors[activeTab] ?? ""} onRetry={() => selectTab(activeTab)} />
				{:else if rows.length === 0}
					<EmptyState
						title={`Belum ada ${child.label.toLowerCase()}`}
						description={`${child.label} yang terhubung ke data ini belum ada.`}
					/>
				{:else}
					<div class="overflow-x-auto rounded-xl border border-slate-200 bg-white">
						<table {@attach stackTable} class="min-w-full divide-y divide-slate-200 text-sm">
							<thead class="bg-slate-50 text-left text-xs font-semibold tracking-wide text-slate-600 uppercase">
								<tr>
									{#each fieldsOfChild as field (field.name)}
										<th class="px-4 py-3">{field.label}</th>
									{/each}
									{#if childActions.length || childPage || editForm || canRemove}<th class="px-4 py-3 text-right">Aksi</th>{/if}
								</tr>
							</thead>
							<tbody class="divide-y divide-slate-100">
								{#each rows as childRow, index (childRow.id ?? index)}
									<tr class="hover:bg-slate-50/70">
										{#each fieldsOfChild as field, at (field.name)}
											<td data-empty={at > 0 && isBlank(childRow[field.name])} class="px-4 py-2.5 text-slate-800"><TypedCell field={field} row={childRow} /></td>
										{/each}
										{#if childActions.length || childPage || editForm || canRemove}
											<td class="px-4 py-1.5">
												<div class="flex items-center justify-end gap-1">
													{#each actionsForRow(childActions, childRow, record) as action (action.key)}
														<Button
															size="sm"
															variant="ghost"
															onclick={() => {
																actionDialog = { action, row: childRow };
																actionError = null;
																actionFieldErrors = {};
															}}
														>
															{action.label}
														</Button>
													{/each}
													{#if childPage && childRow.id}
														<a
															href={childPage.detailPath?.replace("{id}", String(childRow.id)) ??
																`${viewHref(code, childPage.key)}/${childRow.id}`}
															class="grid size-9 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-slate-100"
															title="Lihat detail"
															aria-label="Lihat detail"
														>
															<Icon name="eye" size={15} />
														</a>
													{/if}
													{#if editForm && childRow.id}
														<button
															type="button"
															onclick={() => (rowDialog = { row: childRow })}
															class="grid size-9 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-teal-50 hover:text-teal-700"
															title="Ubah"
															aria-label="Ubah"
														>
															<Icon name="edit" size={15} />
														</button>
													{/if}
													{#if canRemove && openChild && childRow.id}
														<button
															type="button"
															onclick={() => openChild && void removeChild(openChild, childRow)}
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
					</div>
				{/if}
			{/if}
		{/if}
	</div>
{/if}

{#if rowDialog && openChild}
	{@const child = openChild}
	{@const form = rowDialog.row ? editForm : addForm}
	{#if form}
		<AddRowDialog
			form={rowDialog.row ? form : { ...form, send: form.endpoint.includes("{id}") ? sendChild(form.endpoint) : undefined }}
			row={rowDialog.row}
			label={childName}
			fixed={{ [child.fk]: id }}
			onSaved={(message) => afterChild(child, message)}
			onClose={() => (rowDialog = null)}
		/>
	{/if}
{/if}

<ActionDialog
	action={actionDialog?.action ?? null}
	row={actionDialog?.row ?? null}
	title={actionDialog ? titleOf(actionDialog.action.table, actionDialog.row, relationLabel) : ""}
	busy={actionBusy}
	error={actionError}
	fieldErrors={actionFieldErrors}
	onSubmit={(values) => void submitAction(values)}
	onDone={(message) => void afterAction(message)}
	onClose={() => {
		actionDialog = null;
		actionError = null;
	}}
/>

<!-- Keeps `page` tracked so a parameter change triggers a reload; see `$effect`. -->
<span hidden>{page.params.id}</span>
