<script lang="ts">
	import type { Snippet } from "svelte";
	import type { FieldDef, Row } from "../core/types";
	import { titleOf } from "../data/titles";
	import CellValue from "./CellValue.svelte";
	import Icon from "./Icon.svelte";

	interface Props {
		table: string;
		columns: FieldDef[];
		rows: Row[];
		caption: string;
		href?: (row: Row) => string | null;
		selectable?: boolean;
		selected?: string[];
		onSelect?: (ids: string[]) => void;
		sort?: { field: string; dir: "asc" | "desc" };
		onSort?: (field: string) => void;
		actions?: Snippet<[Row]>;
		/** Kolom status ditampilkan di kanan atas kartu seluler. */
		statusField?: string;
	}

	const { table, columns, rows, caption, href, selectable = false, selected = [], onSelect, sort, onSort, actions, statusField }: Props = $props();
	const allChecked = $derived(rows.length > 0 && rows.every((r) => selected.includes(r.id)));
	const someChecked = $derived(!allChecked && rows.some((r) => selected.includes(r.id)));

	function toggle(id: string) {
		onSelect?.(selected.includes(id) ? selected.filter((x) => x !== id) : [...selected, id]);
	}

	function toggleAll() {
		onSelect?.(allChecked ? selected.filter((id) => !rows.some((r) => r.id === id)) : [...new Set([...selected, ...rows.map((r) => r.id)])]);
	}

	const sortIcon = (field: string) => (sort?.field !== field ? "chevron-down" : sort.dir === "asc" ? "chevron-up" : "chevron-down");
	const primary = $derived(columns[0]);
	const rest = $derived(columns.slice(1).filter((c) => c.name !== statusField));
</script>

<!-- Tabel (≥ 640px) -->
<div class="hidden overflow-x-auto rounded-lg border border-slate-200 bg-white sm:block">
	<table class="w-full min-w-[640px] text-left text-sm">
		<caption class="sr-only">{caption}</caption>
		<thead class="border-b border-slate-200 bg-slate-50 text-xs font-semibold tracking-wide text-slate-600 uppercase">
			<tr>
				{#if selectable}
					<th scope="col" class="w-10 px-3 py-2.5">
						<input type="checkbox" class="size-4 accent-teal-700" checked={allChecked} indeterminate={someChecked} onchange={toggleAll} aria-label="Pilih semua baris di halaman ini" />
					</th>
				{/if}
				{#each columns as col (col.name)}
					<th scope="col" class="px-3 py-2.5 whitespace-nowrap" aria-sort={sort?.field === col.name ? (sort.dir === "asc" ? "ascending" : "descending") : undefined}>
						{#if onSort}
							<button type="button" class="inline-flex items-center gap-1 rounded uppercase hover:text-slate-900" onclick={() => onSort(col.name)}>
								{col.label}
								<Icon name={sortIcon(col.name)} size={13} class={sort?.field === col.name ? "text-teal-700" : "text-slate-300"} />
							</button>
						{:else}{col.label}{/if}
					</th>
				{/each}
				{#if actions}<th scope="col" class="px-3 py-2.5 text-right"><span class="sr-only">Aksi</span></th>{/if}
			</tr>
		</thead>
		<tbody>
			{#each rows as row (row.id)}
				<tr class="border-b border-slate-100 last:border-0 hover:bg-slate-50/70 {selected.includes(row.id) ? 'bg-teal-50/50' : ''} {row._archived ? 'opacity-60' : ''}">
					{#if selectable}
						<td class="px-3 py-2.5"><input type="checkbox" class="size-4 accent-teal-700" checked={selected.includes(row.id)} onchange={() => toggle(row.id)} aria-label="Pilih {titleOf(table, row)}" /></td>
					{/if}
					{#each columns as col, i (col.name)}
						<td class="px-3 py-2.5 align-top {i === 0 ? 'font-medium text-slate-900' : 'text-slate-700'}">
							{#if i === 0 && href?.(row)}
								<a href={href(row)} class="text-teal-800 hover:underline"><CellValue field={col} {row} compact link={false} /></a>
							{:else}
								<CellValue field={col} {row} compact />
							{/if}
						</td>
					{/each}
					{#if actions}<td class="px-3 py-2 text-right whitespace-nowrap">{@render actions(row)}</td>{/if}
				</tr>
			{/each}
		</tbody>
	</table>
</div>

<!-- Kartu (< 640px) -->
<ul class="space-y-2 sm:hidden" aria-label={caption}>
	{#each rows as row (row.id)}
		<li class="rounded-lg border border-slate-200 bg-white p-3 {selected.includes(row.id) ? 'ring-2 ring-teal-600' : ''}">
			<div class="flex items-start gap-3">
				{#if selectable}<input type="checkbox" class="mt-1 size-5 accent-teal-700" checked={selected.includes(row.id)} onchange={() => toggle(row.id)} aria-label="Pilih {titleOf(table, row)}" />{/if}
				<div class="min-w-0 flex-1">
					<div class="flex items-start justify-between gap-2">
						{#if primary}
							{#if href?.(row)}<a href={href(row)} class="min-w-0 font-medium text-teal-800 [overflow-wrap:anywhere]"><CellValue field={primary} {row} compact link={false} /></a>{:else}<span class="min-w-0 font-medium text-slate-900 [overflow-wrap:anywhere]"><CellValue field={primary} {row} compact /></span>{/if}
						{/if}
						{#if statusField}{@const sf = columns.find((c) => c.name === statusField)}{#if sf}<span class="shrink-0"><CellValue field={sf} {row} compact /></span>{/if}{/if}
					</div>
					<dl class="mt-2 grid grid-cols-2 gap-x-3 gap-y-1.5 text-xs">
						{#each rest.slice(0, 4) as col (col.name)}
							<div class="min-w-0"><dt class="text-slate-500">{col.label}</dt><dd class="truncate text-slate-800"><CellValue field={col} {row} compact /></dd></div>
						{/each}
					</dl>
					{#if actions}<div class="mt-2 flex flex-wrap gap-1">{@render actions(row)}</div>{/if}
				</div>
			</div>
		</li>
	{/each}
</ul>
