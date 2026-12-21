<script lang="ts">
const { data } = $props();
// The journal site URL is set by the admin; only http(s) becomes a link.
const httpUrl = (value: string | null) =>
	value && /^https?:\/\//i.test(value) ? value : null;
const issue = (a: {
	volume: number | null;
	number: number | null;
	year: number | null;
}) =>
	a.volume && a.number && a.year
		? `Vol. ${a.volume} No. ${a.number} (${a.year})`
		: null;
</script>

<svelte:head>
	<title>Jurnal · {data.site.workspace_name ?? "Edutren"}</title>
</svelte:head>

<section class="mx-auto max-w-4xl px-4 py-10">
	<h1 class="text-2xl font-semibold tracking-tight text-slate-900">Jurnal</h1>
	<p class="mt-1 text-sm text-slate-600">Jurnal ilmiah dan artikel yang telah terbit.</p>
	{#if data.journals.length === 0}
		<p class="mt-8 rounded-xl border border-dashed border-slate-300 bg-white p-6 text-sm text-slate-600">
			Belum ada jurnal yang diterbitkan.
		</p>
	{/if}
	{#each data.journals as journal (journal.id)}
		<div class="mt-6 rounded-xl border border-slate-200 bg-white p-5">
			<div class="flex flex-wrap items-baseline justify-between gap-2">
				<h2 class="text-lg font-semibold text-slate-900">{journal.name}</h2>
				<p class="text-xs text-slate-500">
					{[journal.issn && `ISSN ${journal.issn}`, journal.eissn && `e-ISSN ${journal.eissn}`]
						.filter(Boolean)
						.join(" · ")}
				</p>
			</div>
			{#if httpUrl(journal.ojs_url)}
				<a href={httpUrl(journal.ojs_url)} rel="noopener noreferrer" target="_blank" class="mt-1 inline-block text-sm text-teal-800 hover:underline">
					Situs jurnal &rarr;
				</a>
			{/if}
			{#if journal.articles.length === 0}
				<p class="mt-3 text-sm text-slate-600">Belum ada artikel terbit.</p>
			{:else}
				<ul class="mt-4 divide-y divide-slate-100">
					{#each journal.articles as article (article.id)}
						<li class="py-3">
							<h3 class="font-medium text-slate-900">{article.title}</h3>
							<p class="mt-0.5 text-sm text-slate-600">
								{article.author_name}{#if issue(article)} · {issue(article)}{/if}
							</p>
							<p class="mt-1 line-clamp-3 text-sm text-slate-600">{article.abstract_text}</p>
						</li>
					{/each}
				</ul>
			{/if}
		</div>
	{/each}
</section>
