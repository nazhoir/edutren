<script lang="ts">
	// Kerangka staf (admin & guru): sidebar berkelompok, topbar dengan cari, notifikasi, profil.
	import { page } from "$app/state";
	import type { Snippet } from "svelte";
	import Avatar from "../ui/Avatar.svelte";
	import Icon from "../ui/Icon.svelte";
	import CommandPalette from "./CommandPalette.svelte";
	import type { NavLink, NavSection } from "./types";

	interface Props {
		areaLabel: string;
		workspace: string;
		unit: string;
		nav: NavSection[];
		user: { name: string; role: string };
		profileHref: string;
		notificationsHref: string;
		notificationCount?: number;
		children: Snippet;
		topExtra?: Snippet;
		/** Switch lembaga/penugasan pengganti judul lembaga statis. */
		switcher?: Snippet;
		/** Bila diisi, pencarian hanya menampilkan tautan ini (area non-admin). */
		searchLinks?: { label: string; href: string; icon?: string }[];
	}

	const { areaLabel, workspace, unit, nav, user, profileHref, notificationsHref, notificationCount = 0, children, topExtra, switcher, searchLinks }: Props = $props();
	let drawer = $state(false);
	let palette = $state(false);
	let expanded = $state<Record<string, boolean>>({});

	const path = $derived(page.url.pathname);
	const isActive = (link: NavLink) => (link.exact ? path === link.href : path === link.href || path.startsWith(`${link.href}/`));

	$effect(() => {
		void path;
		drawer = false;
	});

	function onKey(e: KeyboardEvent) {
		if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
			e.preventDefault();
			palette = true;
		}
	}
</script>

<svelte:window onkeydown={onKey} />

{#snippet sidebar()}
	<div class="flex h-full flex-col">
		<div class="flex items-center gap-2 border-b border-slate-200 px-4 py-3">
			<a href="/demo" class="text-lg font-bold tracking-tight text-teal-800">Edutren</a>
			<span class="rounded bg-slate-100 px-1.5 py-0.5 text-[11px] font-medium text-slate-600">{areaLabel}</span>
		</div>
		<nav class="min-h-0 flex-1 overflow-y-auto px-2 py-3" aria-label="Navigasi {areaLabel}">
			{#each nav as section, si}
				{#if section.title}<p class="mt-3 mb-1 px-2 text-[11px] font-semibold tracking-wide text-slate-500 uppercase">{section.title}</p>{/if}
				<ul class="space-y-0.5">
					{#each section.links as link (link.href + link.label)}
						{@const active = isActive(link)}
						{@const key = `${si}:${link.href}`}
						{@const open = expanded[key] ?? active}
						<li>
							<div class="flex items-center">
								<a href={link.href} class="flex min-h-10 flex-1 items-center gap-2.5 rounded-md px-2 text-sm {active ? 'bg-teal-50 font-medium text-teal-900' : 'text-slate-700 hover:bg-slate-100'}" aria-current={active && (link.exact ? true : path === link.href) ? "page" : undefined}>
									{#if link.icon}<Icon name={link.icon} size={17} class={active ? "text-teal-700" : "text-slate-500"} />{/if}
									<span class="flex-1 truncate">{link.label}</span>
									{#if link.badge}<span class="rounded-full bg-teal-700 px-1.5 text-[11px] font-semibold text-white">{link.badge}</span>{/if}
								</a>
								{#if link.children?.length}
									<button type="button" class="grid size-9 place-items-center rounded-md text-slate-500 hover:bg-slate-100" aria-expanded={open} aria-label="{open ? 'Tutup' : 'Buka'} submenu {link.label}" onclick={() => (expanded = { ...expanded, [key]: !open })}><Icon name={open ? "chevron-up" : "chevron-down"} size={15} /></button>
								{/if}
							</div>
							{#if link.children?.length && open}
								<ul class="mt-0.5 mb-1 ml-5 space-y-0.5 border-l border-slate-200 pl-2">
									{#each link.children as child (child.href + child.label)}
										<li><a href={child.href} class="flex min-h-9 items-center gap-2 rounded-md px-2 text-[13px] {path === child.href || path.startsWith(`${child.href}/`) ? 'font-medium text-teal-900' : 'text-slate-600 hover:bg-slate-100'}" aria-current={path === child.href ? "page" : undefined}>{child.label}{#if child.badge}<span class="ml-auto rounded-full bg-amber-100 px-1.5 text-[11px] text-amber-900">{child.badge}</span>{/if}</a></li>
									{/each}
								</ul>
							{/if}
						</li>
					{/each}
				</ul>
			{/each}
		</nav>
		<div class="border-t border-slate-200 p-3">
			<a href={profileHref} class="flex items-center gap-3 rounded-md p-1.5 hover:bg-slate-100">
				<Avatar name={user.name} size="sm" />
				<span class="min-w-0"><span class="block truncate text-sm font-medium text-slate-900">{user.name}</span><span class="block truncate text-xs text-slate-500">{user.role}</span></span>
			</a>
		</div>
	</div>
{/snippet}

<div class="min-h-svh bg-slate-50 text-slate-900 lg:grid lg:grid-cols-[17rem_1fr]">
	<a href="#konten" class="sr-only z-50 rounded bg-white px-3 py-2 focus:not-sr-only focus:fixed focus:top-2 focus:left-2">Lewati ke konten</a>
	<aside class="sticky top-0 hidden h-svh border-r border-slate-200 bg-white lg:block print:hidden">{@render sidebar()}</aside>
	{#if drawer}
		<div class="fixed inset-0 z-40 lg:hidden" role="dialog" aria-modal="true" aria-label="Menu navigasi">
			<button type="button" class="absolute inset-0 bg-slate-900/40" aria-label="Tutup menu" onclick={() => (drawer = false)}></button>
			<aside class="absolute inset-y-0 left-0 w-[85vw] max-w-xs bg-white shadow-xl">{@render sidebar()}</aside>
		</div>
	{/if}
	<div class="min-w-0">
		<header class="sticky top-0 z-30 flex items-center gap-2 border-b border-slate-200 bg-white/95 px-3 py-2 backdrop-blur sm:px-5 print:hidden">
			<button type="button" class="grid size-10 place-items-center rounded-md hover:bg-slate-100 lg:hidden" aria-label="Buka menu" onclick={() => (drawer = true)}><Icon name="menu" /></button>
			<div class="min-w-0 flex-1">
				{#if switcher}
					{@render switcher()}
				{:else}
					<p class="truncate text-xs text-slate-500">{workspace}</p>
					<p class="truncate text-sm font-semibold text-slate-900">{unit}</p>
				{/if}
			</div>
			{#if topExtra}{@render topExtra()}{/if}
			<button type="button" class="hidden min-h-10 items-center gap-2 rounded-md border border-slate-300 px-3 text-sm text-slate-600 hover:bg-slate-50 md:flex" onclick={() => (palette = true)}>
				<Icon name="search" size={16} />Cari…<kbd class="rounded bg-slate-100 px-1.5 text-[11px] text-slate-500">Ctrl K</kbd>
			</button>
			<button type="button" class="grid size-10 place-items-center rounded-md hover:bg-slate-100 md:hidden" aria-label="Cari" onclick={() => (palette = true)}><Icon name="search" /></button>
			<a href={notificationsHref} class="relative grid size-10 place-items-center rounded-md hover:bg-slate-100" aria-label="Notifikasi{notificationCount ? ` (${notificationCount} belum dibaca)` : ''}">
				<Icon name="bell" />
				{#if notificationCount}<span class="absolute top-1.5 right-1.5 grid min-w-4 place-items-center rounded-full bg-rose-600 px-1 text-[10px] font-semibold text-white">{notificationCount}</span>{/if}
			</a>
			<a href={profileHref} class="hidden items-center gap-2 rounded-md p-1 hover:bg-slate-100 sm:flex" aria-label="Profil {user.name}">
				<Avatar name={user.name} size="sm" />
				<span class="hidden text-left xl:block"><span class="block text-sm font-medium text-slate-900">{user.name}</span><span class="block text-xs text-slate-500">{user.role}</span></span>
			</a>
		</header>
		<main id="konten" class="mx-auto w-full max-w-7xl px-4 py-5 pb-24 sm:px-6">{@render children()}</main>
	</div>
</div>

<CommandPalette open={palette} onClose={() => (palette = false)} links={searchLinks} />
