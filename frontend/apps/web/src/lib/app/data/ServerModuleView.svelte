<script lang="ts">
// Generic view for modules without local screen configuration (`.pmod` packages).
// Menus and pages come from the server manifest (`GET /api/v1/apps/ui`); list-type
// page data is read-only through `GET /api/v1/rows/<module>/<table {@attach stackTable}>`.
// Audit 1797561512 Phase 3 (K-A: the manifest is the main source, the local registry overrides).

import { EdutrenApiError } from "@edutren/api-client";
import { session } from "#lib";
import {
	Button,
	EmptyState,
	Icon,
	PageHeader,
	stackTable,
} from "../../shared/ui/index";
import { signalApiError } from "../shell/moduleSignals";
import { formatCell } from "./serverModuleFormat";

interface Props {
	code: string;
	/** Empty = module home. */
	pageId?: string;
}

const { code, pageId }: Props = $props();

const mod = $derived(session.moduleUi.find((m) => m.code === code));
const base = $derived(`/modules/${code}`);
const home = $derived(mod?.menu.find((item) => item.route === base));
const title = $derived(home?.label ?? mod?.name ?? code);
const items = $derived((mod?.menu ?? []).filter((item) => item.route !== base));
const pageDef = $derived(
	pageId ? mod?.pages.find((p) => p.id === pageId) : undefined,
);
const pageLabel = $derived(
	pageId ? (mod?.menu.find((item) => item.id === pageId)?.label ?? pageId) : "",
);

let rows = $state<Record<string, unknown>[]>([]);
let loading = $state(false);
let error = $state<string | null>(null);
/** Next page cursor (`meta.next_cursor`); `null` = no more. */
let nextCursor = $state<string | null>(null);
let loadingMore = $state(false);
let loadSeq = 0;

// Columns from the data (packages do not bring a column schema to the web): technical columns are dropped.
const HIDDEN = new Set([
	"scope_type",
	"scope_id",
	"person_id",
	"archived_at",
	"created_by",
	"updated_by",
]);
const columns = $derived.by(() => {
	const seen: string[] = [];
	for (const row of rows.slice(0, 20)) {
		for (const key of Object.keys(row)) {
			if (!HIDDEN.has(key) && !seen.includes(key)) seen.push(key);
		}
	}
	return seen.filter((key) => key !== "id").slice(0, 8);
});

type RowsBody = {
	data?: Record<string, unknown>[];
	meta?: { next_cursor?: string | null };
};

async function load(entity: string) {
	const seq = ++loadSeq;
	loading = true;
	loadingMore = false;
	error = null;
	try {
		const body = await session.client.apiList<RowsBody>(
			`/rows/${encodeURIComponent(code)}/${encodeURIComponent(entity)}`,
			"limit=100",
		);
		if (seq !== loadSeq) return;
		rows = Array.isArray(body?.data) ? body.data : [];
		nextCursor = body?.meta?.next_cursor ?? null;
	} catch (e) {
		if (seq !== loadSeq) return;
		rows = [];
		nextCursor = null;
		if (e instanceof EdutrenApiError) signalApiError(e.body.code);
		error = e instanceof Error ? e.message : "Gagal memuat data.";
	} finally {
		if (seq === loadSeq) loading = false;
	}
}

async function loadMore(entity: string) {
	if (!nextCursor || loadingMore) return;
	const seq = loadSeq;
	loadingMore = true;
	try {
		const body = await session.client.apiList<RowsBody>(
			`/rows/${encodeURIComponent(code)}/${encodeURIComponent(entity)}`,
			`limit=100&cursor=${encodeURIComponent(nextCursor)}`,
		);
		if (seq !== loadSeq) return;
		rows = [...rows, ...(Array.isArray(body?.data) ? body.data : [])];
		nextCursor = body?.meta?.next_cursor ?? null;
	} catch (e) {
		if (seq !== loadSeq) return;
		if (e instanceof EdutrenApiError) signalApiError(e.body.code);
		error = e instanceof Error ? e.message : "Gagal memuat data.";
	} finally {
		if (seq === loadSeq) loadingMore = false;
	}
}

$effect(() => {
	const entity = pageDef?.entity;
	if (entity) void load(entity);
	else {
		loadSeq++;
		rows = [];
		nextCursor = null;
		error = null;
		loading = false;
		loadingMore = false;
	}
});
</script>

<svelte:head>
	<title>{pageLabel ? `${pageLabel} · ` : ""}{title} · Edutren</title>
</svelte:head>

{#if !mod}
	{#if session.moduleUi.length === 0 && session.enabledModules.includes(code)}
		<p class="py-16 text-center text-sm text-slate-500">Memuat menu modul…</p>
	{:else}
		<EmptyState
			title="Modul tidak ditemukan"
			description={`Modul '${code}' tidak punya menu web pada manifestnya, atau belum aktif di ruang kerja ini.`}
		/>
	{/if}
{:else if !pageId}
	<PageHeader {title} description="Modul tambahan dari paket. Menu dan halaman dibaca dari manifest modul." icon={home?.icon ?? "box"} />
	{#if items.length === 0}
		<EmptyState icon="box" title="Belum ada halaman" description="Manifest modul ini belum menyatakan halaman web." />
	{:else}
		<ul class="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
			{#each items as item (item.id)}
				<li>
					<a href={item.route} class="flex h-full items-center gap-3 rounded-lg border border-slate-200 bg-white p-4 hover:border-teal-400">
						<span class="grid size-9 shrink-0 place-items-center rounded-md bg-teal-50 text-teal-800">
							<Icon name={item.icon ?? "list"} size={17} />
						</span>
						<span class="min-w-0 flex-1 truncate font-medium text-slate-900">{item.label}</span>
						<Icon name="arrow-right" size={15} class="text-slate-400" />
					</a>
				</li>
			{/each}
		</ul>
	{/if}
{:else}
	<PageHeader
		title={pageLabel}
		crumbs={[{ label: title, href: base }, { label: pageLabel }]}
		icon={home?.icon ?? "box"}
	/>
	{#if !pageDef}
		<EmptyState title="Halaman tidak ditemukan" description="Halaman ini tidak dinyatakan manifest modul." />
	{:else if !pageDef.entity}
		<EmptyState
			icon="box"
			title="Tampilan khusus paket"
			description="Halaman ini tidak menyebut tabel data, jadi belum punya tampilan generik di web."
		/>
	{:else if loading}
		<p class="py-12 text-center text-sm text-slate-500">Memuat data…</p>
	{:else if error}
		<EmptyState icon="alert" title="Gagal memuat" description={error}>
			<Button size="sm" onclick={() => pageDef?.entity && load(pageDef.entity)}>Coba lagi</Button>
		</EmptyState>
	{:else if rows.length === 0}
		<EmptyState icon="inbox" title="Belum ada data" description="Tabel ini belum berisi data pada ruang kerja aktif." />
	{:else}
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table {@attach stackTable} class="min-w-full text-sm">
				<thead class="bg-slate-50 text-left text-xs font-semibold tracking-wide text-slate-500 uppercase">
					<tr>
						{#each columns as column (column)}
							<th scope="col" class="px-3 py-2">{column.replaceAll("_", " ")}</th>
						{/each}
					</tr>
				</thead>
				<tbody class="divide-y divide-slate-100">
					{#each rows as row, index (String(row.id ?? index))}
						<tr>
							{#each columns as column (column)}
								<td class="max-w-xs truncate px-3 py-2 text-slate-800">{formatCell(row[column])}</td>
							{/each}
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
		<div class="mt-2 flex items-center gap-3 text-xs text-slate-500">
			<span>Menampilkan {rows.length} baris (baca saja).</span>
			{#if nextCursor && pageDef.entity}
				<button
					type="button"
					onclick={() => pageDef?.entity && loadMore(pageDef.entity)}
					disabled={loadingMore}
					class="cursor-pointer rounded-md border border-slate-300 bg-white px-2.5 py-1 font-medium text-slate-700 hover:bg-slate-50 disabled:cursor-not-allowed disabled:opacity-60"
				>
					{loadingMore ? "Memuat…" : "Muat lebih banyak"}
				</button>
			{/if}
		</div>
	{/if}
{/if}
