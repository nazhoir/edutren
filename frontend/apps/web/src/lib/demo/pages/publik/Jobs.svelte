<script lang="ts">
	import { dateId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	let applied = $state<string[]>([]);
	const query = createQuery(() => db.all("ind_bkk_jobs").sort((a, b) => String(a.status).localeCompare(String(b.status))));
</script>

<div class="mx-auto max-w-4xl px-4 py-10">
	<h1 class="text-2xl font-semibold">Bursa kerja khusus (BKK)</h1>
	<p class="mt-1 text-slate-600">Lowongan dari mitra DU/DI untuk alumni dan lulusan.</p>
	<div class="mt-6">
		<QueryView {query} skeleton="list" emptyTitle="Belum ada lowongan" emptyDescription="Lowongan dari mitra industri akan tampil di sini.">
			{#snippet children(jobs)}
				<ul class="space-y-3">
					{#each jobs as j (j.id)}
						<li class="rounded-lg border border-slate-200 p-4 {j.status === 'CLOSED' ? 'opacity-70' : ''}">
							<div class="flex flex-wrap items-start justify-between gap-2"><div><p class="font-semibold">{j.title}</p><p class="text-sm text-slate-600">{j.company} · ditutup {dateId(j.closes_on)}</p></div><StatusBadge value={j.status} label={j.status === "OPEN" ? "Dibuka" : "Ditutup"} /></div>
							<p class="mt-2 text-sm text-slate-700">{j.description}</p>
							<div class="mt-3">{#if applied.includes(j.id)}<span class="text-sm font-medium text-emerald-700">Lamaran terkirim ✓</span>{:else}<Button size="sm" variant="primary" reason={j.status === "CLOSED" ? "Lowongan sudah ditutup." : null} onclick={() => (applied = [...applied, j.id])}>Lamar</Button>{/if}</div>
						</li>
					{/each}
				</ul>
			{/snippet}
		</QueryView>
	</div>
</div>
