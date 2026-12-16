<script lang="ts">
	// Papan kanban per status; perpindahan kolom lewat aksi alur status (bukan seret bebas),
	// sehingga aturan transisi dan izin tetap berlaku. Tombol keyboard tersedia di tiap kartu.
	import type { Snippet } from "svelte";
	import { enumLabel, toneOf } from "../core/labels";
	import type { Row } from "../core/types";
	import { availableActions, statusField, type RowAction } from "../data/workflows";
	import { demo } from "../state/demo.svelte";
	import ActionDialog from "./ActionDialog.svelte";
	import Button from "./Button.svelte";
	import { DOT } from "./tone";

	interface Props {
		table: string;
		columns: string[];
		rows: Row[];
		card: Snippet<[Row]>;
		href?: (row: Row) => string;
	}

	const { table, columns, rows, card, href }: Props = $props();
	const field = $derived(statusField(table) ?? "status");
	let action = $state<RowAction | null>(null);
	let target = $state<Row[]>([]);
</script>

<div class="-mx-4 overflow-x-auto px-4 pb-2">
	<div class="grid min-w-max auto-cols-[17rem] grid-flow-col gap-3">
		{#each columns as col (col)}
			{@const items = rows.filter((r) => r[field] === col)}
			<section class="flex max-h-[70svh] flex-col rounded-lg border border-slate-200 bg-slate-100/60" aria-label="{enumLabel(col)}: {items.length}">
				<h2 class="flex items-center gap-2 px-3 py-2.5 text-sm font-semibold text-slate-800"><span class="size-2 rounded-full {DOT[toneOf(col)]}"></span>{enumLabel(col)}<span class="ml-auto rounded-full bg-white px-2 text-xs text-slate-600">{items.length}</span></h2>
				<ul class="min-h-0 flex-1 space-y-2 overflow-y-auto px-2 pb-2">
					{#each items as row (row.id)}
						{@const next = availableActions(table, row, field).filter((a) => demo.can(a.permission))}
						<li class="rounded-md border border-slate-200 bg-white p-3 shadow-xs">
							{#if href}<a href={href(row)} class="block hover:text-teal-800">{@render card(row)}</a>{:else}{@render card(row)}{/if}
							{#if next.length}
								<div class="mt-2 flex flex-wrap gap-1">
									{#each next.slice(0, 2) as a (a.key)}<Button size="sm" variant={a.tone === "danger" ? "danger" : "subtle"} reason={a.blocked?.(row) ?? null} onclick={() => { target = [row]; action = a; }}>{a.label}</Button>{/each}
								</div>
							{/if}
						</li>
					{:else}
						<li class="rounded-md border border-dashed border-slate-300 px-3 py-6 text-center text-xs text-slate-500">Kosong</li>
					{/each}
				</ul>
			</section>
		{/each}
	</div>
</div>

<ActionDialog {table} rows={target} {action} onClose={() => (action = null)} />
