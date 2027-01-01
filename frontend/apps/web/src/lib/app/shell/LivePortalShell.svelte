<script lang="ts">
import Logo from "../../shared/ui/Logo.svelte";
import AppFooter from "../../shared/ui/AppFooter.svelte";
import ThemeToggle from "../../shared/ui/ThemeToggle.svelte";
// Student/guardian/teaching room portal frame of the real app — the same
// mobile-first layout (bottom bar with 5 menus + "Lainnya"),
// top menu on wide screens.

import type { Snippet } from "svelte";
import { page } from "$app/state";
import { Icon } from "../../shared/ui/index";
import OwnAvatar from "../people/OwnAvatar.svelte";

interface Item {
	label: string;
	href: string;
	icon: string;
	badge?: number;
	exact?: boolean;
}

interface Props {
	areaLabel: string;
	home: string;
	primary: Item[];
	more: Item[];
	user: { name: string; sub: string };
	profileHref: string;
	notificationsHref: string;
	notificationCount?: number;
	children: Snippet;
	topExtra?: Snippet;
}

const {
	areaLabel,
	home,
	primary,
	more,
	user,
	profileHref,
	notificationsHref,
	notificationCount = 0,
	children,
	topExtra,
}: Props = $props();
let sheet = $state(false);
const path = $derived(page.url.pathname);
const active = (item: Item) =>
	item.exact
		? path === item.href
		: path === item.href || path.startsWith(`${item.href}/`);

$effect(() => {
	void path;
	sheet = false;
});
</script>

<div class="flex min-h-svh flex-col bg-slate-50 pb-14 text-slate-900 md:pb-0">
	<a href="#konten" class="sr-only z-50 rounded bg-white px-3 py-2 focus:not-sr-only focus:fixed focus:top-2 focus:left-2">Lewati ke konten</a>
	<header class="sticky top-(--visit-bar,0px) z-30 border-b border-slate-200 bg-white/95 backdrop-blur print:hidden">
		<div class="mx-auto flex h-16 max-w-6xl items-center gap-3 px-4 sm:px-6">
			<a href={home} class="inline-flex shrink-0 items-center" aria-label="Edutren, beranda"><Logo class="h-7 w-auto" /></a>
			<span class="hidden rounded bg-slate-100 px-1.5 py-0.5 text-[11px] font-medium whitespace-nowrap text-slate-600 sm:inline">{areaLabel}</span>
			<div class="min-w-0 flex-1">{#if topExtra}{@render topExtra()}{/if}</div>
			<ThemeToggle />
			<a href={notificationsHref} class="relative grid size-10 place-items-center rounded-md hover:bg-slate-100" aria-label="Notifikasi{notificationCount ? ` (${notificationCount} baru)` : ''}"><Icon name="bell" />{#if notificationCount}<span class="absolute top-1.5 right-1.5 grid min-w-4 place-items-center rounded-full bg-rose-600 px-1 text-[10px] font-semibold text-white">{notificationCount}</span>{/if}</a>
			<a href={profileHref} class="flex items-center gap-2 rounded-md p-1 hover:bg-slate-100" aria-label="Profil {user.name}"><OwnAvatar name={user.name} /><span class="hidden text-left lg:block"><span class="block text-sm font-medium">{user.name}</span><span class="block text-xs text-slate-500">{user.sub}</span></span></a>
		</div>
		<nav class="mx-auto hidden max-w-6xl gap-1 overflow-x-auto px-4 pb-2 sm:px-6 md:flex lg:flex-wrap" aria-label="Navigasi {areaLabel}">
			{#each [...primary, ...more] as item (item.href)}
				<a href={item.href} class="flex min-h-9 shrink-0 items-center gap-1.5 rounded-full px-3 text-sm {active(item) ? 'bg-teal-700 text-white' : 'text-slate-700 hover:bg-slate-100'}" aria-current={active(item) ? "page" : undefined}><Icon name={item.icon} size={15} />{item.label}{#if item.badge}<span class="rounded-full bg-rose-600 px-1.5 text-[10px] text-white">{item.badge}</span>{/if}</a>
			{/each}
		</nav>
	</header>
	<main id="konten" class="mx-auto w-full max-w-6xl flex-1 px-4 pt-5 pb-10 sm:px-6">
		{@render children()}
	</main>
	<AppFooter name={areaLabel} width="max-w-6xl" />
	<nav class="fixed inset-x-0 bottom-0 z-40 border-t border-slate-200 bg-white md:hidden print:hidden" aria-label="Navigasi utama">
		<ul class="grid grid-cols-5">
			{#each primary.slice(0, 4) as item (item.href)}
				<li><a href={item.href} class="relative flex min-h-14 flex-col items-center justify-center gap-0.5 text-[11px] {active(item) ? 'text-teal-800' : 'text-slate-600'}" aria-current={active(item) ? "page" : undefined}><Icon name={item.icon} size={20} />{item.label}{#if item.badge}<span class="absolute top-1.5 right-[28%] grid min-w-4 place-items-center rounded-full bg-rose-600 px-1 text-[10px] text-white">{item.badge}</span>{/if}</a></li>
			{/each}
			<li><button type="button" class="flex min-h-14 w-full flex-col items-center justify-center gap-0.5 text-[11px] {sheet ? 'text-teal-800' : 'text-slate-600'}" aria-expanded={sheet} aria-controls="more-sheet" onclick={() => (sheet = !sheet)}><Icon name="grid" size={20} />Lainnya</button></li>
		</ul>
	</nav>
	{#if sheet}
		<div class="fixed inset-0 z-30 md:hidden" role="dialog" aria-modal="true" aria-label="Menu lainnya">
			<button type="button" class="absolute inset-0 bg-[#0b1611]/50" aria-label="Tutup menu" onclick={() => (sheet = false)}></button>
			<div id="more-sheet" class="absolute inset-x-0 bottom-14 max-h-[70svh] overflow-y-auto overscroll-contain rounded-t-xl bg-white p-4 shadow-xl">
				<ul class="grid grid-cols-4 gap-2">
					{#each [...primary.slice(4), ...more] as item (item.href)}
						<li><a href={item.href} class="flex flex-col items-center gap-1 rounded-lg p-2 text-center text-[11px] {active(item) ? 'bg-teal-50 text-teal-800' : 'text-slate-700'}"><span class="grid size-10 place-items-center rounded-full bg-slate-100"><Icon name={item.icon} size={18} /></span>{item.label}</a></li>
					{/each}
				</ul>
			</div>
		</div>
	{/if}
</div>
