<script lang="ts">
import type { Snippet } from "svelte";
import { page } from "$app/state";
import { brandImageUrl, type HostSite, textOn } from "../public";
import { Icon } from "../shared/ui/index";
import PoweredByEdutren from "../shared/ui/PoweredByEdutren.svelte";
import ThemeToggle from "../shared/ui/ThemeToggle.svelte";
import { isActiveNav, publicNav } from "./publicNav";

// Public site frame (Phase 4): menus from the public modules active in the
// Host's workspace. On the platform's main domain (unbound Host) only the home page
// and document verification are shown.
const { site, children }: { site: HostSite; children: Snippet } = $props();

let open = $state(false);
const nav = $derived(publicNav(site.public_modules));
const name = $derived(
	site.brand?.display_name ?? site.workspace_name ?? "Edutren",
);
const initial = $derived(name.trim().charAt(0).toUpperCase() || "E");
const tagline = $derived(
	site.workspace_name ? "Situs resmi lembaga" : "Platform pendidikan terpadu",
);
</script>

<div class="flex min-h-svh flex-col bg-slate-50 text-slate-900">
	<header class="sticky top-0 z-30 border-b border-slate-200 bg-white/95 backdrop-blur">
		<div class="mx-auto flex max-w-6xl items-center gap-3 px-4 py-3">
			<a href="/" class="flex min-w-0 items-center gap-2.5">
				{#if site.brand?.logo_path}
					<img
						src={brandImageUrl(site.brand.logo_path)}
						alt=""
						width="36"
						height="36"
						class="size-9 shrink-0 object-contain"
					/>
				{:else}
					<span
						class="grid size-9 shrink-0 place-items-center rounded-lg bg-teal-700 text-sm font-bold text-white"
						style:background-color={site.brand?.primary_color}
						style:color={site.brand ? textOn(site.brand.primary_color) : undefined}
					>
						{initial}
					</span>
				{/if}
				<span class="min-w-0 leading-tight">
					<span class="block truncate font-semibold text-slate-900">{name}</span>
					<span class="block text-xs text-slate-500">{tagline}</span>
				</span>
			</a>
			<nav class="ml-auto hidden items-center gap-1 md:flex" aria-label="Navigasi situs">
				{#each nav as item (item.href)}
					<a
						href={item.href}
						class="rounded-md px-3 py-2 text-sm {isActiveNav(item.href, page.url.pathname)
							? 'bg-teal-50 font-medium text-teal-900'
							: 'text-slate-700 hover:bg-slate-100'}"
						aria-current={isActiveNav(item.href, page.url.pathname) ? "page" : undefined}
					>
						{item.label}
					</a>
				{/each}
				<a
					href="/login"
					class="ml-2 inline-flex items-center gap-1.5 rounded-md bg-teal-700 px-3 py-2 text-sm font-medium text-white hover:bg-teal-800"
				>
					<Icon name="log-in" size={16} /> Masuk
				</a>
			</nav>
			<ThemeToggle class="ml-auto md:ml-0" />
			<button
				type="button"
				class="grid size-10 place-items-center rounded-md hover:bg-slate-100 md:hidden"
				aria-label="Menu navigasi"
				aria-expanded={open}
				onclick={() => (open = !open)}
			>
				<Icon name="menu" />
			</button>
		</div>
		{#if open}
			<nav class="border-t border-slate-100 bg-white px-4 py-2 md:hidden" aria-label="Navigasi situs (ponsel)">
				{#each [...nav, { label: "Masuk", href: "/login", module: null }] as item (item.href)}
					<a
						href={item.href}
						class="block rounded-md px-3 py-2.5 text-sm {isActiveNav(item.href, page.url.pathname)
							? 'bg-teal-50 font-medium text-teal-900'
							: 'text-slate-700 hover:bg-slate-100'}"
						onclick={() => (open = false)}
					>
						{item.label}
					</a>
				{/each}
			</nav>
		{/if}
	</header>

	<main class="flex-1">{@render children()}</main>

	<footer class="border-t border-slate-200 bg-white">
		<div class="mx-auto flex max-w-6xl flex-col gap-2 px-4 py-6 text-sm text-slate-600 sm:flex-row sm:items-center sm:justify-between">
			<p><span class="font-semibold text-slate-900">{name}</span> · {tagline}</p>
			<PoweredByEdutren />
		</div>
	</footer>
</div>
