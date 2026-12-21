<script lang="ts">
interface Slice {
	label: string;
	value: number;
	color: string;
}

interface Props {
	data: Slice[];
	title: string;
	center?: string;
	centerLabel?: string;
	size?: number;
}

const { data, title, center, centerLabel, size = 140 }: Props = $props();
const total = $derived(data.reduce((s, d) => s + d.value, 0));
const radius = 15.9155;
const arcs = $derived.by(() => {
	let offset = 25;
	return data.map((d) => {
		const pct = total ? (d.value / total) * 100 : 0;
		const arc = { ...d, pct, dash: `${pct} ${100 - pct}`, offset };
		offset = (offset - pct + 100) % 100;
		return arc;
	});
});
</script>

<figure class="flex flex-wrap items-center gap-4">
	<div class="relative" style="width: {size}px; height: {size}px">
		<svg viewBox="0 0 42 42" class="size-full -rotate-0" role="img" aria-label="{title}: {data.map((d) => `${d.label} ${d.value}`).join(', ')}">
			<circle cx="21" cy="21" r={radius} fill="none" style="stroke: var(--color-slate-100)" stroke-width="5" />
			{#each arcs as a}
				{#if a.pct > 0}<circle cx="21" cy="21" r={radius} fill="none" style="stroke: {a.color}" stroke-width="5" stroke-dasharray={a.dash} stroke-dashoffset={a.offset} />{/if}
			{/each}
		</svg>
		{#if center}
			<div class="absolute inset-0 grid place-items-center text-center">
				<div><p class="text-lg font-semibold tabular-nums text-slate-900">{center}</p>{#if centerLabel}<p class="text-[11px] text-slate-500">{centerLabel}</p>{/if}</div>
			</div>
		{/if}
	</div>
	<figcaption class="min-w-0 flex-1">
		<p class="sr-only">{title}</p>
		<ul class="space-y-1.5 text-sm">
			{#each arcs as a}
				<li class="flex items-center gap-2"><span class="size-2.5 rounded-sm" style="background: {a.color}"></span><span class="flex-1 text-slate-700">{a.label}</span><span class="tabular-nums text-slate-900">{a.value}</span></li>
			{/each}
		</ul>
	</figcaption>
</figure>
