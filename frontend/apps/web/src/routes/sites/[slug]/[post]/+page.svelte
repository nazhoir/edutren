<script lang="ts">
	let { data } = $props();
	const published = $derived(
		data.post.published_at
			? new Date(data.post.published_at).toLocaleDateString("id-ID", {
					dateStyle: "long",
				})
			: null,
	);
</script>

<svelte:head>
	<title>{data.post.title}</title>
	{#if data.post.excerpt}
		<meta name="description" content={data.post.excerpt} />
	{/if}
</svelte:head>

<article class="rounded-xl border border-slate-200 bg-white p-6">
	<a class="text-sm font-medium text-teal-800 hover:text-teal-900" href="/sites/{data.siteSlug}">
		&larr; Kembali
	</a>
	<h1 class="mt-3 text-2xl font-bold tracking-tight text-slate-900 md:text-3xl">{data.post.title}</h1>
	{#if published}
		<p class="mt-1 text-sm text-slate-500">{published}</p>
	{/if}
	<p class="mt-6 whitespace-pre-wrap text-base leading-relaxed text-slate-700">{data.post.body}</p>
</article>
