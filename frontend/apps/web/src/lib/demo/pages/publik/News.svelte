<script lang="ts">
	import { dateId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { createQuery } from "../../state/query.svelte";
	import QueryView from "../../ui/QueryView.svelte";

	let category = $state("");
	const query = createQuery(() => db.where("cms_blog_posts", (p) => p.status === "PUBLISHED" && (!category || p.category_id === category)).sort((a, b) => String(b.published_at).localeCompare(String(a.published_at))));
</script>

<div class="mx-auto max-w-5xl px-4 py-10">
	<h1 class="text-2xl font-semibold">Berita & artikel</h1>
	<div class="mt-4 flex flex-wrap gap-2" role="tablist" aria-label="Kategori">
		<button type="button" role="tab" aria-selected={!category} class="min-h-9 rounded-full px-3 text-sm {!category ? 'bg-teal-700 text-white' : 'bg-slate-100'}" onclick={() => (category = "")}>Semua</button>
		{#each db.all("cms_blog_categories") as c (c.id)}<button type="button" role="tab" aria-selected={category === c.id} class="min-h-9 rounded-full px-3 text-sm {category === c.id ? 'bg-teal-700 text-white' : 'bg-slate-100'}" onclick={() => (category = c.id)}>{c.name}</button>{/each}
	</div>
	<div class="mt-6">
		<QueryView {query} skeleton="cards" emptyTitle="Belum ada berita" emptyDescription="Belum ada artikel pada kategori ini.">
			{#snippet children(posts)}
				<ul class="grid gap-4 sm:grid-cols-2">{#each posts as p (p.id)}<li class="rounded-lg border border-slate-200 p-5"><p class="text-xs text-slate-500">{dateId(p.published_at)} · {db.get("cms_blog_categories", p.category_id)?.name}</p><a href="/demo/public/berita/{p.slug}" class="mt-1 block text-lg font-semibold hover:text-teal-800">{p.title}</a><p class="mt-2 text-sm text-slate-600">{p.excerpt}</p></li>{/each}</ul>
			{/snippet}
		</QueryView>
	</div>
</div>
