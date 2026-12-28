<script lang="ts">
import PublicBlock from "../../../lib/modules/web/website/PublicBlock.svelte";

let { data } = $props();
const headTitle = $derived(
	typeof data.site.pages[0]?.seo?.title === "string"
		? (data.site.pages[0].seo.title as string)
		: data.site.name,
);
</script>

<svelte:head>
	<title>{headTitle}</title>
	{#if typeof data.site.pages[0]?.seo?.description === "string"}
		<meta name="description" content={data.site.pages[0].seo.description as string} />
	{/if}
</svelte:head>

<div class="mx-auto max-w-4xl px-4 py-6 sm:py-10">
<article class="space-y-8">
	<header class="rounded-xl border border-slate-200 bg-white p-6">
		<h1 class="text-2xl font-bold tracking-tight text-slate-900 md:text-3xl">{data.site.name}</h1>
	</header>

	{#each data.site.pages as page (page.slug)}
		<section class="rounded-xl border border-slate-200 bg-white p-6">
			<h2 class="text-xl font-semibold text-slate-900">{page.title}</h2>
			<div class="mt-4 space-y-3">
				{#each page.blocks as block, index (index)}
					<PublicBlock {block} />
				{/each}
			</div>
		</section>
	{/each}

	{#if data.posts.length > 0}
		<section class="rounded-xl border border-slate-200 bg-white p-6">
			<h2 class="text-xl font-semibold text-slate-900">Artikel</h2>
			<ul class="mt-4 space-y-4">
				{#each data.posts as post (post.slug)}
					<li>
						<a
							class="text-base font-semibold text-teal-800 hover:text-teal-900"
							href="/sites/{data.site.slug}/{post.slug}"
						>
							{post.title}
						</a>
						{#if post.excerpt}
							<p class="mt-1 text-sm text-slate-600">{post.excerpt}</p>
						{/if}
					</li>
				{/each}
			</ul>
		</section>
	{/if}
</article>
</div>
