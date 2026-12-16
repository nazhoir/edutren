<script lang="ts">
	// Diagram alur status: semua status entitas, status saat ini ditandai, transisi yang mungkin.
	import { enumLabel, toneOf } from "../core/labels";
	import { actionsFor } from "../data/workflows";
	import { DOT } from "./tone";

	interface Props {
		table: string;
		states: string[];
		current: string;
	}

	const { table, states, current }: Props = $props();
	const transitions = $derived(actionsFor(table).filter((a) => a.to));
	const outgoing = $derived(transitions.filter((a) => a.from?.includes(current)));
</script>

<section aria-label="Alur status" class="rounded-lg border border-slate-200 bg-white p-4">
	<h3 class="text-sm font-semibold text-slate-900">Alur status</h3>
	<ol class="mt-3 flex flex-wrap items-center gap-2 text-xs">
		{#each states as state, i}
			{#if i > 0}<li aria-hidden="true" class="text-slate-300">›</li>{/if}
			<li class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 ring-1 ring-inset {state === current ? 'bg-teal-700 text-white ring-teal-700' : 'bg-white text-slate-700 ring-slate-200'}" aria-current={state === current ? "step" : undefined}>
				<span class="size-1.5 rounded-full {state === current ? 'bg-white' : DOT[toneOf(state)]}"></span>
				{enumLabel(state)}
			</li>
		{/each}
	</ol>
	{#if outgoing.length}
		<p class="mt-3 text-xs text-slate-600">Langkah berikutnya: {outgoing.map((a) => `${a.label} → ${enumLabel(a.to)}`).join(" · ")}</p>
	{:else if transitions.length}
		<p class="mt-3 text-xs text-slate-600">Status {enumLabel(current)} adalah status akhir; tidak ada transisi lanjutan.</p>
	{/if}
</section>
