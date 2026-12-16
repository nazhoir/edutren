<script lang="ts">
	// Beranda situs publik dirender dari blok halaman "beranda" (cms_page_blocks) + berita terbit.
	import { dateId } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { createQuery } from "../../state/query.svelte";
	import QueryView from "../../ui/QueryView.svelte";

	const query = createQuery(() => {
		const site = db.first("cms_websites", (w) => w.slug === "sma-alhikmah");
		if (!site || site.status !== "LIVE") return null;
		const home = db.first("cms_pages", (p) => p.website_id === site.id && p.slug === "beranda" && p.status === "PUBLISHED");
		return { site, blocks: home ? db.where("cms_page_blocks", (b) => b.page_id === home.id).sort((a, b) => Number(a.position) - Number(b.position)) : [] };
	}, { isEmpty: (d) => !d });
	const posts = $derived(db.where("cms_blog_posts", (p) => p.status === "PUBLISHED").sort((a, b) => String(b.published_at).localeCompare(String(a.published_at))));
	const c = (b: Row) => (b.content ?? {}) as Record<string, unknown>;
</script>

<QueryView {query} skeleton="cards" emptyTitle="Situs sedang dalam perbaikan" emptyDescription="Situs belum ditayangkan. Silakan kembali beberapa saat lagi.">
	{#snippet children(d)}
		{#each d?.blocks ?? [] as b (b.id)}
			{#if b.block_type === "hero"}
				<section class="bg-teal-800 text-white"><div class="mx-auto max-w-6xl px-4 py-16 sm:py-24"><h1 class="max-w-2xl text-3xl font-semibold tracking-tight sm:text-4xl">{c(b).judul}</h1><p class="mt-3 max-w-xl text-teal-50">{c(b).sub}</p><div class="mt-6 flex flex-wrap gap-3"><a href="/demo/public/ppdb" class="inline-flex min-h-11 items-center rounded-md bg-white px-4 text-sm font-semibold text-teal-900">Daftar PPDB 2027</a><a href="/demo/public/berita" class="inline-flex min-h-11 items-center rounded-md border border-white/60 px-4 text-sm font-medium">Kabar sekolah</a></div></div></section>
			{:else if b.block_type === "stats"}
				<section class="border-b border-slate-100"><dl class="mx-auto grid max-w-6xl grid-cols-3 gap-4 px-4 py-8 text-center">{#each Object.entries(c(b)) as [k, v]}<div><dd class="text-3xl font-semibold text-teal-800">{v}</dd><dt class="text-sm text-slate-600 capitalize">{k}</dt></div>{/each}</dl></section>
			{:else if b.block_type === "text"}
				<section class="mx-auto max-w-3xl px-4 py-10 text-center text-lg text-slate-700">{c(b).isi}</section>
			{:else if b.block_type === "posts"}
				<section class="mx-auto max-w-6xl px-4 py-10"><div class="flex items-end justify-between"><h2 class="text-xl font-semibold">Kabar terbaru</h2><a href="/demo/public/berita" class="text-sm text-teal-800 hover:underline">Semua berita</a></div><ul class="mt-4 grid gap-4 md:grid-cols-3">{#each posts.slice(0, Number(c(b).jumlah ?? 3)) as p (p.id)}<li class="rounded-lg border border-slate-200 p-4"><p class="text-xs text-slate-500">{dateId(p.published_at)}</p><a href="/demo/public/berita/{p.slug}" class="mt-1 block font-semibold hover:text-teal-800">{p.title}</a><p class="mt-1 line-clamp-2 text-sm text-slate-600">{p.excerpt}</p></li>{/each}</ul></section>
			{:else if b.block_type === "cta"}
				<section class="bg-slate-50"><div class="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-4 py-10"><p class="text-xl font-semibold">Penerimaan peserta didik baru dibuka.</p><a href="/demo/public/ppdb" class="inline-flex min-h-11 items-center rounded-md bg-teal-700 px-4 text-sm font-semibold text-white">{c(b).teks}</a></div></section>
			{/if}
		{/each}
	{/snippet}
</QueryView>
