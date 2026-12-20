<script lang="ts">
import { dateLongId } from "../../../lib/shared/core/format";

const { data } = $props();
const date = (value: string | null) => (value ? dateLongId(value) : null);
</script>

<svelte:head>
	<title>Berita · {data.website.name}</title>
</svelte:head>

<section class="mx-auto max-w-4xl px-4 py-10">
	<h1 class="text-2xl font-semibold tracking-tight text-slate-900">Berita</h1>
	<p class="mt-1 text-sm text-slate-600">Kabar dan pengumuman terbaru dari {data.website.name}.</p>
	{#if data.posts.length === 0}
		<p class="mt-8 rounded-xl border border-dashed border-slate-300 bg-white p-6 text-sm text-slate-600">
			Belum ada berita yang diterbitkan.
		</p>
	{:else}
		<ul class="mt-6 space-y-3">
			{#each data.posts as post (post.slug)}
				<li>
					<a href="/news/{post.slug}" class="block rounded-xl border border-slate-200 bg-white p-5 transition-colors hover:border-teal-400">
						<h2 class="font-semibold text-slate-900">{post.title}</h2>
						{#if date(post.published_at)}
							<p class="mt-0.5 text-xs text-slate-500">{date(post.published_at)}</p>
						{/if}
						{#if post.excerpt}
							<p class="mt-2 line-clamp-2 text-sm text-slate-600">{post.excerpt}</p>
						{/if}
					</a>
				</li>
			{/each}
		</ul>
	{/if}
</section>
