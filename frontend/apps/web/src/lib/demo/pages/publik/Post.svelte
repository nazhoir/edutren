<script lang="ts">
	import { dateId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import QueryView from "../../ui/QueryView.svelte";

	interface Props {
		slug: string;
	}

	const { slug }: Props = $props();
	const query = createQuery(() => {
		const post = db.first("cms_blog_posts", (p) => p.slug === slug);
		// Draf/arsip tidak boleh terbaca publik (router publik menyaring status terbit).
		if (!post || post.status !== "PUBLISHED") throw new ApiError(404, "NOT_FOUND", "Artikel tidak ditemukan atau belum diterbitkan.");
		return post;
	});
</script>

<div class="mx-auto max-w-3xl px-4 py-10">
	<a href="/demo/public/berita" class="text-sm text-teal-800 hover:underline">← Semua berita</a>
	<QueryView {query} skeleton="detail">
		{#snippet children(p)}
			<article class="mt-4">
				<p class="text-sm text-slate-500">{dateId(p.published_at, "long")} · {db.get("cms_blog_categories", p.category_id)?.name}</p>
				<h1 class="mt-1 text-3xl font-semibold tracking-tight">{p.title}</h1>
				<div class="mt-6 space-y-4 text-lg leading-relaxed text-slate-800">{#each String(p.body).split(/\n\n+/) as para}<p>{para}</p>{/each}</div>
			</article>
		{/snippet}
	</QueryView>
</div>
