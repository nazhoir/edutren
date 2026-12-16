<script lang="ts">
	interface Datum {
		label: string;
		value: number;
		tone?: string;
	}

	interface Props {
		data: Datum[];
		format?: (value: number) => string;
		height?: number;
		title: string;
		horizontal?: boolean;
	}

	const { data, format = (v) => String(v), height = 180, title, horizontal = false }: Props = $props();
	const max = $derived(Math.max(1, ...data.map((d) => d.value)));
</script>

<figure class="w-full">
	<figcaption class="sr-only">{title}</figcaption>
	{#if horizontal}
		<ul class="space-y-2">
			{#each data as d}
				<li class="grid grid-cols-[minmax(6rem,30%)_1fr_auto] items-center gap-3 text-sm">
					<span class="truncate text-slate-700" title={d.label}>{d.label}</span>
					<span class="h-3 overflow-hidden rounded bg-slate-100"><span class="block h-full rounded {d.tone ?? 'bg-teal-600'}" style="width: {(d.value / max) * 100}%"></span></span>
					<span class="text-right tabular-nums text-slate-900">{format(d.value)}</span>
				</li>
			{/each}
		</ul>
	{:else}
		<div class="flex items-end gap-2" style="height: {height}px" role="img" aria-label="{title}: {data.map((d) => `${d.label} ${format(d.value)}`).join(', ')}">
			{#each data as d}
				<div class="flex h-full min-w-0 flex-1 flex-col items-center justify-end gap-1">
					<span class="w-full truncate text-center text-[11px] tabular-nums text-slate-600" title={format(d.value)}>{format(d.value)}</span>
					<div class="w-full max-w-12 rounded-t {d.tone ?? 'bg-teal-600'}" style="height: {Math.max(2, (d.value / max) * (height - 40))}px"></div>
					<span class="w-full truncate text-center text-[11px] text-slate-500" title={d.label}>{d.label}</span>
				</div>
			{/each}
		</div>
	{/if}
</figure>
