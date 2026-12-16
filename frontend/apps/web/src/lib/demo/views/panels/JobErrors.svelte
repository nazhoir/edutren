<script lang="ts">
	import { dateTimeId } from "../../core/format";
	import Banner from "../../ui/Banner.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
	const errors = $derived((Array.isArray(row.errors) ? row.errors : []) as { baris?: number; pesan?: string }[]);
</script>

<div class="space-y-4">
	<section class="grid gap-3 rounded-lg border border-slate-200 bg-white p-4 text-sm sm:grid-cols-4">
		<div><p class="text-xs text-slate-500">Mulai</p><p>{dateTimeId(row.started_at)}</p></div>
		<div><p class="text-xs text-slate-500">Selesai</p><p>{dateTimeId(row.finished_at)}</p></div>
		<div><p class="text-xs text-slate-500">Baris</p><p>{row.total_rows} total · {row.error_rows} galat</p></div>
		<div><p class="text-xs text-slate-500">Pengiriman</p><p>{row.transport_status} · {row.transport_attempts}× percobaan</p></div>
	</section>
	{#if row.last_error}<Banner tone="danger" title="Galat terakhir">{row.last_error}</Banner>{/if}
	{#if errors.length}
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table class="w-full text-sm"><thead class="bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Baris</th><th class="px-3 py-2">Pesan dari feeder</th></tr></thead>
				<tbody>{#each errors as e}<tr class="border-t border-slate-100"><td class="px-3 py-2 tabular-nums">{e.baris ?? "—"}</td><td class="px-3 py-2 text-rose-700">{e.pesan}</td></tr>{/each}</tbody>
			</table>
		</div>
	{:else}
		<Banner tone="success">Tidak ada baris bermasalah.</Banner>
	{/if}
	<details class="rounded-lg border border-slate-200 bg-white p-4"><summary class="cursor-pointer text-sm font-medium">Muatan (payload)</summary><pre class="mt-2 overflow-auto rounded bg-slate-50 p-2 text-xs">{JSON.stringify(row.payload, null, 2)}</pre></details>
</div>
