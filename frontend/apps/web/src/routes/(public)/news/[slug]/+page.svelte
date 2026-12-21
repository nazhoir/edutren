<script lang="ts">
import { dateLongId } from "../../../../lib/shared/core/format";

const { data } = $props();
const published = $derived(
	data.post.published_at ? dateLongId(data.post.published_at) : null,
);
</script>

<svelte:head>
	<title>{data.post.title} · {data.website.name}</title>
	{#if data.post.excerpt}
		<meta name="description" content={data.post.excerpt} />
	{/if}
</svelte:head>

<article class="mx-auto max-w-3xl px-4 py-10">
	<a class="text-sm font-medium text-teal-800 hover:text-teal-900" href="/news">&larr; Semua berita</a>
	<h1 class="mt-3 text-2xl font-bold tracking-tight text-slate-900 md:text-3xl">{data.post.title}</h1>
	{#if published}
		<p class="mt-1 text-sm text-slate-500">{published}</p>
	{/if}
	<!-- CMS content is rendered as text (not HTML) so it does not open XSS. -->
	<p class="mt-6 whitespace-pre-wrap text-base leading-relaxed text-slate-700">{data.post.body}</p>
</article>
