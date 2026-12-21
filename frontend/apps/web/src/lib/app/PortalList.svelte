<script lang="ts">
// Portal list for own/children's data (grades, worship, KHS, exams, payslips).
// The `/api/v1/portal/*` endpoints already limit rows by the token, not by parameters.

import { EdutrenApiError } from "@edutren/api-client";
import { ErrorState, LoadingState } from "@edutren/ui";
import { session } from "#lib";
import { rupiah } from "../shared/core/format";
import { EmptyState, Icon, PageHeader } from "../shared/ui/index";
import { signalApiError } from "./moduleSignals";

let {
	endpoint,
	title,
	description,
	home,
}: { endpoint: string; title: string; description?: string; home: string } =
	$props();

type Row = Record<string, unknown>;

let rows = $state<Row[]>([]);
let loading = $state(true);
let error = $state<string | null>(null);
let search = $state("");
let loadSeq = 0;

const SKIP = new Set([
	"id",
	"scope_type",
	"scope_id",
	"created_at",
	"updated_at",
]);
const cols = $derived(
	rows[0]
		? Object.keys(rows[0])
				.filter((k) => !SKIP.has(k))
				.slice(0, 6)
		: [],
);
const filtered = $derived.by(() => {
	const q = search.trim().toLowerCase();
	if (!q) return rows;
	return rows.filter((row) =>
		Object.values(row).some(
			(val) => val != null && String(val).toLowerCase().includes(q),
		),
	);
});

function humanize(key: string): string {
	return key.replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());
}

/** Money is stored in cents (`*_minor`); show whole rupiah. */
function display(key: string, val: unknown): string {
	if (typeof val === "number" && key.endsWith("_minor")) {
		return rupiah(val);
	}
	return String(val);
}

async function load() {
	const seq = ++loadSeq;
	loading = true;
	error = null;
	try {
		const body = await session.client.apiList<{ data?: Row[] }>(endpoint);
		if (seq !== loadSeq) return;
		rows = Array.isArray(body.data) ? body.data : [];
	} catch (e) {
		if (seq !== loadSeq) return;
		rows = [];
		if (e instanceof EdutrenApiError) signalApiError(e.body.code);
		error = e instanceof Error ? e.message : "Gagal memuat data.";
	} finally {
		if (seq === loadSeq) loading = false;
	}
}

$effect(() => {
	void endpoint;
	void load();
});
</script>

<svelte:head>
	<title>{title} · Edutren</title>
</svelte:head>

<div class="space-y-5">
	<PageHeader {title} description={description ?? "Data milik akun Anda pada ruang kerja aktif."} crumbs={[{ label: "Beranda", href: home }, { label: title }]} />

	{#if error}
		<ErrorState message={error} onRetry={load} />
	{:else if loading}
		<LoadingState label="Memuat data…" />
	{:else if rows.length === 0}
		<EmptyState title={`Belum ada ${title.toLowerCase()}`} description="Data akan tampil di sini setelah tersedia pada lembaga aktif." />
	{:else}
		<div class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white px-4 py-3">
			<div class="relative w-full sm:w-72">
				<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
				<input
					type="search"
					aria-label={`Cari ${title.toLowerCase()}`}
					bind:value={search}
					placeholder={`Cari ${title.toLowerCase()}…`}
					class="min-h-9 w-full rounded-md border border-slate-300 bg-white pr-3 pl-9 text-sm text-slate-900 focus:border-teal-700 focus:outline-none"
				/>
			</div>
			<span class="rounded-full bg-slate-100 px-2.5 py-1 text-xs font-medium text-slate-700">
				{filtered.length} data
			</span>
		</div>

		<div class="overflow-x-auto rounded-xl border border-slate-200 bg-white shadow-xs">
			<table class="min-w-full divide-y divide-slate-200 text-sm">
				<thead class="bg-slate-50 text-left text-xs font-semibold tracking-wide text-slate-600 uppercase">
					<tr>
						{#each cols as c (c)}
							<th class="px-4 py-3">{humanize(c)}</th>
						{/each}
					</tr>
				</thead>
				<tbody class="divide-y divide-slate-100">
					{#each filtered as row, idx (row.id ?? idx)}
						<tr class="hover:bg-slate-50/70">
							{#each cols as c (c)}
								{@const val = row[c]}
								<td class="px-4 py-2.5 text-slate-800">
									{#if val == null || val === ""}
										<span class="text-slate-400">—</span>
									{:else}
										{display(c, val)}
									{/if}
								</td>
							{/each}
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</div>
