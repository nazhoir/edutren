<script lang="ts">
	// Halaman daftar generik: tab status, cari (debounce 300 ms), filter, seleksi massal,
	// aksi baris, muat berikutnya (50), impor, ekspor, arsip — semua kondisi via QueryView.
	import { enumLabel } from "../core/labels";
	import type { Row } from "../core/types";
	import { listRows } from "../data/api";
	import { scoped } from "../data/scope";
	import { enumValues } from "../data/schema";
	import { titleOf } from "../data/titles";
	import { availableActions, actionsFor, statusField, type RowAction } from "../data/workflows";
	import { filterFields, listColumns, searchFieldNames } from "../modules/fields";
	import { detailHref, type RegisteredModule } from "../modules/registry";
	import type { ViewConfig } from "../modules/types";
	import { demo } from "../state/demo.svelte";
	import { ApiError, createQuery } from "../state/query.svelte";
	import ActionDialog from "../ui/ActionDialog.svelte";
	import Banner from "../ui/Banner.svelte";
	import Button from "../ui/Button.svelte";
	import DataTable from "../ui/DataTable.svelte";
	import EmptyState from "../ui/EmptyState.svelte";
	import ExportDialog from "../ui/ExportDialog.svelte";
	import Icon from "../ui/Icon.svelte";
	import ImportWizard from "../ui/ImportWizard.svelte";
	import PageHeader from "../ui/PageHeader.svelte";
	import QueryView from "../ui/QueryView.svelte";
	import Tabs from "../ui/Tabs.svelte";

	interface Props {
		module: RegisteredModule;
		view: ViewConfig;
	}

	const { module, view }: Props = $props();
	const PAGE = 50;

	let search = $state("");
	let debounced = $state("");
	let filters = $state<Record<string, string>>({});
	let tab = $state("");
	let archived = $state(false);
	let sort = $state<{ field: string; dir: "asc" | "desc" } | undefined>(undefined);
	let limit = $state(PAGE);
	let selected = $state<string[]>([]);
	let dialogAction = $state<RowAction | null>(null);
	let dialogRows = $state<Row[]>([]);
	let importing = $state(false);
	let exporting = $state(false);

	const field = $derived(statusField(view.table));
	const statuses = $derived(field ? enumValues(view.table, field) : []);
	const columns = $derived(listColumns(view));
	const filterDefs = $derived(filterFields(view).filter((f) => f.name !== field));
	const canRead = $derived(demo.canFeature(view, "view"));
	const canCreate = $derived(!view.readonly && view.create !== false && demo.canFeature(view, "create"));
	const canWrite = $derived(demo.canFeature(view, "create"));
	const bulkActions = $derived(actionsFor(view.table).filter((a) => a.bulk && demo.can(a.permission)));
	const filtering = $derived(!!debounced || Object.values(filters).some(Boolean) || !!tab);

	$effect(() => {
		const value = search;
		const timer = setTimeout(() => {
			debounced = value;
			limit = PAGE;
		}, 300);
		return () => clearTimeout(timer);
	});

	const query = createQuery(() => {
		if (!demo.isActive(module.code)) throw new ApiError(403, "MODULE_NOT_ACTIVE", `Modul ${module.label} belum dipasang di ruang kerja ini.`);
		if (!canRead) throw new ApiError(403, "PERMISSION_DENIED", `Peran ${demo.roleLabel} tidak memiliki akses lihat pada ${view.label.toLowerCase()}.`);
		return listRows(view, { q: debounced, searchFields: searchFieldNames(view), filters: { ...filters, ...(field && tab ? { [field]: tab } : {}) }, sort, archived });
	});

	function toggleSort(name: string) {
		sort = sort?.field === name ? { field: name, dir: sort.dir === "asc" ? "desc" : "asc" } : { field: name, dir: "asc" };
	}

	function reset() {
		search = "";
		debounced = "";
		filters = {};
		tab = "";
		archived = false;
	}

	function rowPrimary(row: Row): RowAction | undefined {
		return availableActions(view.table, row, field ?? "status").find((a) => demo.can(a.permission) && a.tone !== "danger");
	}

	function open(action: RowAction, rows: Row[]) {
		dialogRows = rows;
		dialogAction = action;
	}

	const selectedRows = $derived(query.data ? query.data.items.filter((r) => selected.includes(r.id)) : []);
	const base = $derived(`/demo/admin/modules/${module.code}/${view.key}`);
</script>

<PageHeader
	title={view.label}
	description={view.description ?? module.description}
	icon={view.icon ?? module.icon}
	crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}
>
	{#snippet actions()}
		{#if view.importable && canWrite}<Button icon="upload" onclick={() => (importing = true)}>Impor</Button>{/if}
		{#if view.exportable !== false && canRead}<Button icon="download" onclick={() => (exporting = true)}>Ekspor</Button>{/if}
		{#if canCreate}<Button variant="primary" icon="plus" href="{base}/baru">{view.createLabel ?? `Tambah ${view.singular.toLowerCase()}`}</Button>{/if}
	{/snippet}
</PageHeader>

{#if view.sensitive}<div class="mb-4"><Banner tone="warning" title="Data sensitif" icon="lock">{view.sensitive}</Banner></div>{/if}

{#if field && statuses.length && query.status !== "error"}
	<Tabs
		label="Saring status"
		active={tab}
		onChange={(k) => {
			tab = k;
			limit = PAGE;
			selected = [];
		}}
		tabs={[{ key: "", label: "Semua", count: query.data ? Object.values(query.data.counts).reduce((a, b) => a + b, 0) : undefined }, ...statuses.map((s) => ({ key: s, label: enumLabel(s), count: query.data?.counts[s] ?? 0 }))]}
	/>
{/if}

{#if query.status !== "error"}
	<div class="mb-3 flex flex-col gap-2 lg:flex-row lg:items-center">
		<div class="relative flex-1">
			<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
			<label for="list-search" class="sr-only">Cari {view.label.toLowerCase()}</label>
			<input id="list-search" type="search" bind:value={search} placeholder="Cari {searchFieldNames(view).length ? 'nama, nomor, NIK…' : view.label.toLowerCase()}" class="min-h-11 w-full rounded-md border border-slate-300 bg-white py-2 pr-3 pl-9 text-sm" />
		</div>
		<div class="flex flex-wrap items-center gap-2">
			{#each filterDefs as f (f.name)}
				<label class="sr-only" for="flt-{f.name}">{f.label}</label>
				<select id="flt-{f.name}" class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm" value={filters[f.name] ?? ""} onchange={(e) => (filters = { ...filters, [f.name]: (e.currentTarget as HTMLSelectElement).value })}>
					<option value="">{f.label}: semua</option>
					{#if f.options}
						{#each f.options as o}<option value={o.value}>{o.label}</option>{/each}
					{:else if f.ref}
						{#each scoped(f.ref).slice(0, 60) as r (r.id)}<option value={r.id}>{titleOf(f.ref, r)}</option>{/each}
					{:else if f.kind === "switch"}
						<option value="true">Ya</option><option value="false">Tidak</option>
					{/if}
				</select>
			{/each}
			{#if view.archivable}
				<label class="flex min-h-11 items-center gap-2 rounded-md border border-slate-300 bg-white px-3 text-sm"><input type="checkbox" bind:checked={archived} class="size-4 accent-teal-700" />Arsip</label>
			{/if}
			{#if filtering || archived}<Button variant="ghost" icon="x" onclick={reset}>Reset</Button>{/if}
		</div>
	</div>
{/if}

{#if selected.length}
	<div class="sticky top-2 z-20 mb-3 flex flex-wrap items-center gap-2 rounded-lg border border-teal-200 bg-teal-50 px-3 py-2 shadow-sm" role="region" aria-label="Aksi massal">
		<span class="text-sm font-medium text-teal-900">{selected.length} dipilih</span>
		<span class="text-xs text-teal-800">(maks. 500)</span>
		<div class="ml-auto flex flex-wrap gap-2">
			{#each bulkActions as a (a.key)}<Button size="sm" variant={a.tone === "danger" ? "danger" : "secondary"} onclick={() => open(a, selectedRows)}>{a.label}</Button>{/each}
			<Button size="sm" icon="download" onclick={() => (exporting = true)}>Ekspor terpilih</Button>
			<Button size="sm" variant="ghost" icon="x" onclick={() => (selected = [])}>Batal pilih</Button>
		</div>
	</div>
{/if}

<QueryView {query} skeleton="table">
	{#snippet empty()}
		{#if filtering || archived}
			<EmptyState icon="search" title="Tidak ada hasil" description="Tidak ada {view.label.toLowerCase()} yang cocok dengan pencarian atau filter saat ini.">
				<Button icon="x" onclick={reset}>Reset filter</Button>
			</EmptyState>
		{:else}
			<EmptyState icon={view.icon ?? "inbox"} title="Belum ada {view.label.toLowerCase()}" description="Mulai dengan menambahkan data pertama{view.importable ? ' atau impor dari CSV' : ''}.">
				{#if canCreate}<Button variant="primary" icon="plus" href="{base}/baru">{view.createLabel ?? `Tambah ${view.singular.toLowerCase()}`}</Button>{/if}
				{#if view.importable && canWrite}<Button icon="upload" onclick={() => (importing = true)}>Impor CSV</Button>{/if}
			</EmptyState>
		{/if}
	{/snippet}
	{#snippet children(data)}
		<p class="mb-2 text-xs text-slate-500" aria-live="polite">Menampilkan {Math.min(limit, data.items.length)} dari {data.total} {view.label.toLowerCase()}{query.refreshing ? " · memperbarui…" : ""}</p>
		<DataTable
			table={view.table}
			{columns}
			rows={data.items.slice(0, limit)}
			caption="Daftar {view.label}"
			href={(r) => `${base}/${r.id}`}
			selectable={bulkActions.length > 0 || view.exportable !== false}
			{selected}
			onSelect={(ids) => (selected = ids.slice(0, 500))}
			{sort}
			onSort={toggleSort}
			statusField={field}
		>
			{#snippet actions(row)}
				{@const primary = rowPrimary(row)}
				{#if primary}
					{@const reason = primary.blocked?.(row) ?? null}
					<Button size="sm" variant="subtle" {reason} onclick={() => open(primary, [row])}>{primary.label}</Button>
				{/if}
				<Button size="sm" variant="ghost" icon="chevron-right" href="{base}/{row.id}" label="Buka detail {titleOf(view.table, row)}" />
			{/snippet}
		</DataTable>
		{#if data.items.length > limit}
			<div class="mt-3 flex justify-center">
				<Button icon="chevron-down" onclick={() => (limit += PAGE)}>Muat berikutnya ({data.items.length - limit} tersisa)</Button>
			</div>
		{:else if data.items.length > PAGE}
			<p class="mt-3 text-center text-xs text-slate-500">Semua data sudah dimuat.</p>
		{/if}
	{/snippet}
</QueryView>

<ActionDialog table={view.table} rows={dialogRows} action={dialogAction} onClose={() => (dialogAction = null)} onDone={() => (selected = [])} />
{#if view.importable}<ImportWizard open={importing} {view} onClose={() => (importing = false)} />{/if}
<ExportDialog open={exporting} title={view.label} filename="{module.code}-{view.key}" {columns} rows={selected.length ? selectedRows : (query.data?.items ?? [])} selectedCount={selected.length} onClose={() => (exporting = false)} />
