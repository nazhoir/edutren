<script lang="ts">
import { ErrorState, LoadingState } from "@edutren/ui";
import { session } from "#lib";
// Detail page of one row: all typed columns, child tabs (descendant rows that
// point at the parent row), and workflow actions whose endpoints really exist.
import { page } from "$app/state";
import type { ColumnDef, Row } from "../shared/core/index";
import { auditActionLabel, dateTimeId } from "../shared/core/index";
import type { ChildConfig } from "../shared/modules/index";
import { moduleByCode } from "../shared/modules/index";
import { SCHEMA } from "../shared/schema/schema";
import { titleOf } from "../shared/schema/titles";
import { Button, EmptyState, Icon, PageHeader, Tabs } from "../shared/ui/index";
import ActionDialog from "./ActionDialog.svelte";
import { actionsFor, actionsForRow, type RowAction } from "./actions";
import {
	httpApiAdapter,
	nestedEndpointForTable,
	readEndpointForTable,
	UnmappedTableError,
} from "./adapter";
import { routeAllows } from "./capabilities";
import { detailPanel } from "./customScreens";
import { detailColumns, liveColumns, typedField } from "./form";
import { liveViewLabel, viewAllowedInContext } from "./liveNav";
import { ensureRelationLabels } from "./relationLabels.svelte";
import { slotsForTable } from "./slots";
import TypedCell from "./TypedCell.svelte";
import { viewHref } from "./viewSlugs";

interface Props {
	code: string;
	viewKey: string;
	id: string;
	portal?: boolean;
	home?: string;
}

const { code, viewKey, id, portal = false, home = "/" }: Props = $props();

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
		? detailColumns(columns, category).map((column) => typedField(view, column))
		: [],
);
const actions = $derived(view ? actionsFor(view.table, code, session.activeContext) : []);
const label = $derived(view ? liveViewLabel(view, category) : "Data");
const listHref = $derived(portal ? home : viewHref(code, viewKey));
const crumbList = $derived(
	portal
		? [
				{ label: "Beranda", href: home },
				{ label: label, href: listHref },
			]
		: [
				{ label: "Admin", href: "/" },
				{ label: mod?.label ?? code, href: `/modules/${code}` },
				{ label: label, href: listHref },
			],
);

let row = $state<Row | null>(null);
let loading = $state(true);
let error = $state<string | null>(null);
let activeTab = $state("");
let childRows = $state<Record<string, Row[]>>({});
let childLoading = $state<Record<string, boolean>>({});
let history = $state<HistoryEntry[] | null>(null);
let historyError = $state<string | null>(null);
let historyBusy = $state(false);
let actionDialog = $state<{ action: RowAction; row: Row } | null>(null);
let actionBusy = $state(false);
let actionError = $state<string | null>(null);
let actionFieldErrors = $state<Record<string, string>>({});
let rowSeq = 0;
let historySeq = 0;
let childSeqs: Record<string, number> = {};

const children = $derived<ChildConfig[]>(
	view && view.children ? (view.children as ChildConfig[]) : [],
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
const availableActions = $derived(
	row && !(scopeType === "INSTITUTION" && row.scope_type === "FOUNDATION")
		? actionsForRow(actions, row)
		: [],
);
const title = $derived(row && view ? titleOf(view.table, row) : label);

async function loadRow() {
	if (!view) return;
	const seq = ++rowSeq;
	const base = readEndpointForTable(view.table, view.module);
	if (!base || !routeAllows(`${base}/{id}`, "get")) {
		error = "Detail baris untuk layar ini belum tersedia di server.";
		loading = false;
		return;
	}
	loading = true;
	error = null;
	try {
		const fetched = await httpApiAdapter.getRow(view.table, id, view);
		if (seq !== rowSeq) return;
		row = fetched;
		void ensureRelationLabels(
			fields.filter((field) => field.ref).map((field) => field.ref as string),
		);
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

async function loadChild(child: ChildConfig, module = view?.module) {
	const seq = (childSeqs[child.table] ?? 0) + 1;
	childSeqs[child.table] = seq;
	const base = nestedEndpointForTable(child.table, module);
	if (!base || !routeAllows(base, "get")) {
		childRows = { ...childRows, [child.table]: [] };
		return;
	}
	childLoading = { ...childLoading, [child.table]: true };
	try {
		// Nested routes (`students/{id}/guardians`) already hold their parent: staff call them
		// directly; other rows use the generic path with a parent key filter.
		const nested = base.includes("{id}");
		const childView = {
			key: child.table,
			table: child.table,
			label: child.label,
			singular: child.label,
		};
		let items: Row[];
		if (nested && !portal) {
			const url = base.replace("{id}", encodeURIComponent(id));
			const body = await session.client.apiList<{
				data?: Row[] | { items?: Row[] };
			}>(url);
			const raw = body.data;
			items = Array.isArray(raw) ? raw : ((raw?.items ?? []) as Row[]);
		} else {
			const res = await httpApiAdapter.listRows(childView, {
				filters: { [child.fk]: id },
			});
			items = res.items.filter((item) => String(item[child.fk]) === id);
		}
		if (childSeqs[child.table] !== seq) return;
		childRows = { ...childRows, [child.table]: items };
		const childColumns = liveColumns(
			SCHEMA[child.table]?.columns as ColumnDef[] | undefined,
		);
		void ensureRelationLabels(
			(child.columns ?? [])
				.map((name) => childColumns.find((column) => column.name === name))
				.filter((column): column is ColumnDef => Boolean(column))
				.map((column) => typedField(childView, column).ref)
				.filter((ref): ref is string => Boolean(ref)),
		);
	} catch {
		if (childSeqs[child.table] !== seq) return;
		childRows = { ...childRows, [child.table]: [] };
	} finally {
		if (childSeqs[child.table] === seq) {
			childLoading = { ...childLoading, [child.table]: false };
		}
	}
}

function selectTab(key: string) {
	activeTab = key;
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
	const childView = {
		key: child.table,
		table: child.table,
		label: child.label,
		singular: child.label,
	};
	return names
		.map((name) => childColumns.find((column) => column.name === name))
		.filter((column): column is ColumnDef => Boolean(column))
		.map((column) => typedField(childView, column));
}

async function submitAction(values: Record<string, unknown>) {
	if (!view || !actionDialog) return;
	actionBusy = true;
	actionError = null;
	actionFieldErrors = {};
	try {
		await httpApiAdapter.runAction(
			view,
			String(actionDialog.row.id),
			actionDialog.action.key,
			values,
		);
		actionDialog = null;
		await loadRow();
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
	history = null;
	historyError = null;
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
		<PageHeader title={title} description={`Rincian ${view.singular.toLowerCase()} pada modul ${mod.label}.`} icon={view.icon ?? mod.icon} crumbs={crumbList}>
			{#snippet actions()}
				<Button href={listHref} icon="arrow-left">Kembali</Button>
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

		{#if tabs.length > 1}
			<Tabs label="Bagian detail" {tabs} active={activeTab} onChange={selectTab} />
		{/if}

		{#if activeTab === ""}
			<section class="rounded-xl border border-slate-200 bg-white p-5">
				<dl class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
					{#each fields as field (field.name)}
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
					<panel.default {code} {viewKey} row={record} />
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
					<table class="min-w-full divide-y divide-slate-200 text-sm">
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
									<td class="px-4 py-2.5 font-mono text-xs text-slate-600">{entry.actor_user_id ?? "-"}</td>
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
			{#if child}
				{#if childLoading[activeTab]}
					<LoadingState label={`Memuat ${child.label.toLowerCase()}…`} />
				{:else if rows.length === 0}
					<EmptyState
						title={`Belum ada ${child.label.toLowerCase()}`}
						description={`${child.label} yang terhubung ke data ini belum ada.`}
					/>
				{:else}
					<div class="overflow-x-auto rounded-xl border border-slate-200 bg-white">
						<table class="min-w-full divide-y divide-slate-200 text-sm">
							<thead class="bg-slate-50 text-left text-xs font-semibold tracking-wide text-slate-600 uppercase">
								<tr>
									{#each fieldsOfChild as field (field.name)}
										<th class="px-4 py-3">{field.label}</th>
									{/each}
								</tr>
							</thead>
							<tbody class="divide-y divide-slate-100">
								{#each rows as childRow, index (childRow.id ?? index)}
									<tr class="hover:bg-slate-50/70">
										{#each fieldsOfChild as field (field.name)}
											<td class="px-4 py-2.5 text-slate-800"><TypedCell field={field} row={childRow} /></td>
										{/each}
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

<ActionDialog
	action={actionDialog?.action ?? null}
	row={actionDialog?.row ?? null}
	title={actionDialog && view ? titleOf(view.table, actionDialog.row) : ""}
	busy={actionBusy}
	error={actionError}
	fieldErrors={actionFieldErrors}
	onSubmit={(values) => void submitAction(values)}
	onClose={() => {
		actionDialog = null;
		actionError = null;
	}}
/>

<!-- Keeps `page` tracked so a parameter change triggers a reload; see `$effect`. -->
<span hidden>{page.params.id}</span>
