<script lang="ts">
import { dateLongId } from "../shared/core/format";
// Institution site home on the institution's domain (Phase 4): `/` for guests becomes
// the Host's `website` site, not the Edutren platform landing page.

import {
	blockText,
	type HostSite,
	type PublicPostSummary,
	type PublicWebsite,
} from "../public";
import { Icon } from "../shared/ui/index";
import { publicNav } from "./publicNav";

const {
	site,
	website,
	posts,
}: {
	site: HostSite;
	website: PublicWebsite | null;
	posts: PublicPostSummary[];
} = $props();

const name = $derived(
	website?.name ?? site.brand?.display_name ?? site.workspace_name ?? "Edutren",
);
const ICON: Record<string, string> = {
	"/news": "newspaper",
	"/admission": "user-plus",
	"/repository": "library",
	"/journals": "book-open",
	"/verify": "shield-check",
};
const links = $derived(
	publicNav(site.public_modules).filter((item) => item.href !== "/"),
);
const date = (value: string | null) => (value ? dateLongId(value) : null);
</script>

<svelte:head>
	<title>{name}</title>
</svelte:head>

<section class="border-b border-slate-200 bg-white">
	<div class="mx-auto max-w-6xl px-4 py-12 sm:py-16">
		<p class="text-sm font-semibold text-teal-800">Selamat datang</p>
		<h1 class="mt-2 max-w-3xl text-3xl font-semibold tracking-tight text-slate-900 sm:text-4xl">{name}</h1>
		{#if site.admission_institution_id}
			<div class="mt-6 flex flex-wrap gap-3">
				<a href="/admission" class="inline-flex items-center gap-1.5 rounded-md bg-teal-700 px-4 py-2 text-sm font-medium text-white hover:bg-teal-800">
					<Icon name="user-plus" size={16} /> Pendaftaran peserta didik baru
				</a>
			</div>
		{/if}
	</div>
</section>

<div class="mx-auto grid max-w-6xl gap-8 px-4 py-10 lg:grid-cols-3">
	<div class="space-y-6 lg:col-span-2">
		{#each website?.pages ?? [] as section (section.slug)}
			<section class="rounded-xl border border-slate-200 bg-white p-6">
				<h2 class="text-xl font-semibold text-slate-900">{section.title}</h2>
				<div class="mt-3 space-y-3">
					{#each section.blocks as block, index (index)}
						{@const text = blockText(block.content)}
						{#if text}
							<p class="whitespace-pre-wrap text-base leading-relaxed text-slate-700">{text}</p>
						{/if}
					{/each}
				</div>
			</section>
		{/each}
		{#if posts.length > 0}
			<section>
				<div class="flex items-baseline justify-between">
					<h2 class="text-lg font-semibold text-slate-900">Berita terbaru</h2>
					<a href="/news" class="text-sm font-medium text-teal-800 hover:underline">Semua berita</a>
				</div>
				<ul class="mt-3 space-y-3">
					{#each posts as post (post.slug)}
						<li>
							<a href="/news/{post.slug}" class="block rounded-xl border border-slate-200 bg-white p-5 hover:border-teal-400">
								<h3 class="font-semibold text-slate-900">{post.title}</h3>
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
			</section>
		{/if}
		{#if !website}
			<p class="rounded-xl border border-dashed border-slate-300 bg-white p-6 text-sm text-slate-600">
				Situs lembaga belum diterbitkan.
			</p>
		{/if}
	</div>
	<aside class="space-y-3">
		<h2 class="text-sm font-semibold text-slate-900">Layanan</h2>
		{#each links as item (item.href)}
			<a href={item.href} class="flex items-center gap-3 rounded-xl border border-slate-200 bg-white p-4 hover:border-teal-400">
				<span class="grid size-9 place-items-center rounded-lg bg-teal-50 text-teal-800"><Icon name={ICON[item.href] ?? "circle"} size={18} /></span>
				<span class="text-sm font-medium text-slate-900">{item.label}</span>
			</a>
		{/each}
		<a href="/login" class="flex items-center gap-3 rounded-xl border border-slate-200 bg-white p-4 hover:border-teal-400">
			<span class="grid size-9 place-items-center rounded-lg bg-slate-100 text-slate-700"><Icon name="log-in" size={18} /></span>
			<span class="text-sm font-medium text-slate-900">Masuk ke akun</span>
		</a>
	</aside>
</div>
