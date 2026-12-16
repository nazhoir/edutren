<script lang="ts">
	interface Props {
		variant?: "table" | "cards" | "detail" | "form" | "list" | "stats";
		rows?: number;
	}

	const { variant = "table", rows = 6 }: Props = $props();
</script>

<div class="animate-pulse" role="status" aria-live="polite" aria-label="Memuat data">
	<span class="sr-only">Memuat data…</span>
	{#if variant === "table"}
		<div class="overflow-hidden rounded-lg border border-slate-200 bg-white">
			<div class="flex gap-4 border-b border-slate-200 bg-slate-50 px-4 py-3">
				{#each [40, 24, 18, 14] as w}<div class="h-3 rounded bg-slate-200" style="width: {w}%"></div>{/each}
			</div>
			{#each Array(rows) as _, i}
				<div class="flex items-center gap-4 border-b border-slate-100 px-4 py-4 last:border-0">
					<div class="size-4 rounded bg-slate-200"></div>
					<div class="h-3 rounded bg-slate-200" style="width: {30 + ((i * 13) % 20)}%"></div>
					<div class="h-3 w-1/6 rounded bg-slate-100"></div>
					<div class="ml-auto h-5 w-20 rounded-full bg-slate-100"></div>
				</div>
			{/each}
		</div>
	{:else if variant === "cards" || variant === "stats"}
		<div class="grid gap-4 sm:grid-cols-2 {variant === 'stats' ? 'lg:grid-cols-4' : 'lg:grid-cols-3'}">
			{#each Array(variant === "stats" ? 4 : rows) as _}
				<div class="rounded-lg border border-slate-200 bg-white p-4">
					<div class="h-3 w-1/3 rounded bg-slate-200"></div>
					<div class="mt-3 h-6 w-1/2 rounded bg-slate-200"></div>
					{#if variant === "cards"}<div class="mt-3 h-3 w-2/3 rounded bg-slate-100"></div>{/if}
				</div>
			{/each}
		</div>
	{:else if variant === "detail"}
		<div class="rounded-lg border border-slate-200 bg-white p-5">
			<div class="h-5 w-1/3 rounded bg-slate-200"></div>
			<div class="mt-6 grid gap-5 sm:grid-cols-2">
				{#each Array(rows) as _}
					<div><div class="h-3 w-1/4 rounded bg-slate-100"></div><div class="mt-2 h-4 w-2/3 rounded bg-slate-200"></div></div>
				{/each}
			</div>
		</div>
	{:else if variant === "form"}
		<div class="space-y-5 rounded-lg border border-slate-200 bg-white p-5">
			{#each Array(rows) as _}
				<div><div class="h-3 w-1/5 rounded bg-slate-200"></div><div class="mt-2 h-11 w-full rounded bg-slate-100"></div></div>
			{/each}
		</div>
	{:else}
		<div class="space-y-3">
			{#each Array(rows) as _}
				<div class="flex items-center gap-3 rounded-lg border border-slate-200 bg-white p-4">
					<div class="size-10 rounded-full bg-slate-200"></div>
					<div class="flex-1"><div class="h-3 w-1/2 rounded bg-slate-200"></div><div class="mt-2 h-3 w-1/3 rounded bg-slate-100"></div></div>
				</div>
			{/each}
		</div>
	{/if}
</div>
