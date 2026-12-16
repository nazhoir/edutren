<script lang="ts">
	import { dateId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Icon from "../../ui/Icon.svelte";
	import QueryView from "../../ui/QueryView.svelte";

	interface Props {
		id: string;
	}

	const { id }: Props = $props();
	const query = createQuery(() => {
		const r = db.get("repo_items", id);
		if (!r || r.status === "DRAFT") throw new ApiError(404, "NOT_FOUND", "Karya tidak ditemukan atau belum diterbitkan.");
		return r;
	});
</script>

<div class="mx-auto max-w-3xl px-4 py-10">
	<a href="/demo/public/repository" class="text-sm text-teal-800 hover:underline">← Repositori</a>
	<QueryView {query} skeleton="detail">
		{#snippet children(r)}
			<p class="mt-4 text-xs font-semibold text-slate-500 uppercase">{r.item_type}</p>
			<h1 class="mt-1 text-2xl font-semibold">{r.title}</h1>
			<p class="text-slate-600">{r.authors}</p>
			{#if r.status === "WITHDRAWN"}<div class="mt-3"><Banner tone="warning" title="Karya ditarik">Berkas tidak tersedia; metadata dipertahankan untuk rujukan.</Banner></div>{/if}
			<h2 class="mt-6 font-semibold">Abstrak</h2>
			<p class="mt-1 text-slate-700">{r.abstract}</p>
			<p class="mt-2 text-sm text-slate-600">Kata kunci: {r.keywords}</p>
			{#if r.status === "PUBLISHED"}
				<h2 class="mt-6 font-semibold">Berkas</h2>
				<ul class="mt-2 divide-y divide-slate-100 rounded-lg border border-slate-200">
					{#each db.where("repo_item_files", (f) => f.item_id === r.id) as f (f.id)}
						<li class="flex flex-wrap items-center gap-3 px-4 py-3 text-sm">
							<Icon name="file-text" size={18} class="text-slate-400" />
							<span class="flex-1">{f.chapter}</span>
							{#if f.access_level === "PUBLIC"}<Button size="sm" icon="download" onclick={() => window.print()}>Unduh</Button>
							{:else if f.access_level === "CAMPUS"}<span class="inline-flex items-center gap-1 text-xs text-slate-600"><Icon name="lock" size={13} />Masuk dengan akun kampus</span><Button size="sm" href="/demo/login">Masuk</Button>
							{:else}<span class="inline-flex items-center gap-1 text-xs text-amber-800"><Icon name="clock" size={13} />Embargo sampai {dateId(f.embargo_until)}</span>{/if}
						</li>
					{/each}
				</ul>
			{/if}
			<details class="mt-6 rounded-lg border border-slate-200 p-4"><summary class="cursor-pointer text-sm font-medium">Metadata Dublin Core (OAI-PMH)</summary><pre class="mt-2 overflow-auto text-xs">{JSON.stringify(r.dc_metadata, null, 2)}</pre></details>
		{/snippet}
	</QueryView>
</div>
