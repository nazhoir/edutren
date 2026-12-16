<script lang="ts">
	import { db } from "../../data/db.svelte";
	import { createQuery } from "../../state/query.svelte";
	import Icon from "../../ui/Icon.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	let q = $state("");
	let type = $state("");
	// Publik hanya melihat karya berstatus PUBLISHED; yang ditarik tampil sebagai metadata bertanda.
	const query = createQuery(() => db.where("repo_items", (r) => (r.status === "PUBLISHED" || r.status === "WITHDRAWN") && (!type || r.item_type === type) && (!q.trim() || `${String(r.title)} ${String(r.authors)} ${String(r.keywords)}`.toLowerCase().includes(q.trim().toLowerCase()))));
</script>

<div class="mx-auto max-w-5xl px-4 py-10">
	<h1 class="text-2xl font-semibold">Repositori karya ilmiah</h1>
	<p class="mt-1 text-slate-600">Skripsi, tesis, dan laporan STAI Al-Hikmah · tersedia untuk OAI-PMH (Dublin Core).</p>
	<div class="mt-5 flex flex-wrap gap-2">
		<div class="relative min-w-60 flex-1"><Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" /><input type="search" bind:value={q} placeholder="Judul, penulis, kata kunci" aria-label="Cari karya" class="min-h-11 w-full rounded-md border border-slate-300 py-2 pr-3 pl-9 text-sm" /></div>
		<label class="sr-only" for="rp-type">Jenis</label><select id="rp-type" bind:value={type} class="min-h-11 rounded-md border border-slate-300 px-3 text-sm"><option value="">Semua jenis</option>{#each ["SKRIPSI", "TESIS", "DISERTASI", "RISALAH", "KKN"] as t}<option value={t}>{t}</option>{/each}</select>
	</div>
	<div class="mt-6">
		<QueryView {query} skeleton="list" emptyTitle="Tidak ada karya" emptyDescription="Tidak ada karya yang cocok dengan pencarian.">
			{#snippet children(rows)}
				<ul class="space-y-3">{#each rows as r (r.id)}<li class="rounded-lg border border-slate-200 p-4"><div class="flex flex-wrap items-center gap-2"><span class="rounded bg-slate-100 px-1.5 text-xs">{r.item_type}</span>{#if r.status === "WITHDRAWN"}<StatusBadge value="WITHDRAWN" />{/if}</div><a href="/demo/public/repository/{r.id}" class="mt-1 block font-semibold hover:text-teal-800">{r.title}</a><p class="text-sm text-slate-600">{r.authors} · {(r.dc_metadata as Record<string, unknown>)?.date}</p></li>{/each}</ul>
			{/snippet}
		</QueryView>
	</div>
</div>
