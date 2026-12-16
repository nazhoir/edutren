<script lang="ts">
	// Kerangka staf (Admin & Ruang Guru) aplikasi nyata — identik secara visual dan struktur
	// dengan `lib/demo/shell/AppShell.svelte` (submenu modul dapat dibuka/ditutup, badge hitungan,
	// topbar ContextSwitcher, Ctrl+K LiveCommandPalette, notifikasi, tautan profil, dan keluar).
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { onMount, type Snippet } from "svelte";
	import { ContextSwitcher } from "@edutren/ui";
	import { roleByCode } from "../demo/core/permissions";
	import Avatar from "../demo/ui/Avatar.svelte";
	import Icon from "../demo/ui/Icon.svelte";
	import type { NavLink, NavSection } from "../demo/shell/types";
	import { session } from "#lib";
	import LiveCommandPalette from "./LiveCommandPalette.svelte";
	import { buildLiveNav, flattenLiveSearchLinks } from "./liveNav";

	interface Props {
		areaLabel?: string;
		/** Beranda area (tautan judul di sidebar). */
		home?: string;
		customNav?: NavSection[];
		profileHref?: string;
		notificationsHref?: string;
		children: Snippet;
	}

	const {
		areaLabel = "Admin",
		home = "/",
		customNav,
		profileHref = "/profile",
		notificationsHref = "/notifications",
		children,
	}: Props = $props();

	let drawer = $state(false);
	let palette = $state(false);
	let unreadCount = $state(0);
	let pendingApprovals = $state(0);
	let expanded = $state<Record<string, boolean>>({});
	// T-233: modul yang tampil pada domain modul/grup ini; kosong = semua modul aktif.
	let hostModules = $state<string[]>([]);

	const path = $derived(page.url.pathname);
	const nav = $derived(
		customNav ??
			buildLiveNav({
				enabledModules: session.enabledModules,
				roleCode: session.activeContext?.role_code,
				isSuperadmin: session.isSuperadmin,
				institutionCategory: session.activeContext?.institution_category,
				scopeType: session.activeContext?.scope_type,
				unreadCount,
				pendingApprovals,
				hostModules,
			}),
	);
	const searchLinks = $derived(flattenLiveSearchLinks(nav));
	const userName = $derived(session.userName ?? "Pengguna");
	const roleCode = $derived(session.activeContext?.role_code ?? (session.isSuperadmin ? "FOUNDATION_ADMIN" : "STAFF"));
	const roleLabel = $derived(session.isSuperadmin && !session.activeContext ? "Superadmin" : roleByCode(roleCode).label);
	const workspaceName = $derived(session.activeContext?.workspace_name ?? "Ruang kerja Edutren");

	const isActive = (link: NavLink) =>
		link.exact ? path === link.href : path === link.href || path.startsWith(`${link.href}/`);

	$effect(() => {
		void path;
		drawer = false;
	});

	async function loadCounts() {
		if (!session.authenticated) return;
		try {
			const res = await fetch("/api/v1/notifications", { credentials: "same-origin" });
			if (res.ok) {
				const json = await res.json();
				const list = (json.data ?? []) as { read_at: string | null }[];
				unreadCount = list.filter((n) => !n.read_at).length;
			}
		} catch {
			// biarkan 0 bila luring
		}
		if (session.enabledModules.includes("approvals")) {
			try {
				const res = await fetch("/api/v1/approvals", { credentials: "same-origin" });
				if (res.ok) {
					const json = await res.json();
					const list = (json.data?.items ?? json.data ?? []) as { status?: string }[];
					pendingApprovals = list.filter((r) => r.status === "PENDING").length;
				}
			} catch {
				pendingApprovals = 0;
			}
		}
	}

	async function handleSwitch(membershipId: string) {
		await session.switchContext(membershipId);
		await loadCounts();
	}

	/** T-233: pada domain modul/grup, menu hanya menampilkan anggotanya. */
	async function loadHostModules() {
		const query = new URLSearchParams({ host: page.url.host, path: page.url.pathname });
		try {
			const res = await fetch(`/api/v1/public/host-context?${query}`, {
				credentials: "same-origin",
			});
			if (!res.ok) return;
			const json = (await res.json()) as { data?: { modules?: string[] } };
			hostModules = json.data?.modules ?? [];
		} catch {
			// luring: jangan menyembunyikan menu
		}
	}

	function handleLogout() {
		session.logout();
		void goto("/login");
	}

	function onKey(e: KeyboardEvent) {
		if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
			e.preventDefault();
			palette = true;
		}
	}

	onMount(() => {
		void loadCounts();
	});

	// Konteks Host berubah saat segmen path pertama berubah (domain bersama `/keuangan/...`).
	const hostKey = $derived(`${page.url.host}|${path.split("/")[1] ?? ""}`);
	$effect(() => {
		void hostKey;
		void loadHostModules();
	});
</script>

<svelte:window onkeydown={onKey} />

{#snippet sidebar()}
	<div class="flex h-full flex-col">
		<div class="flex items-center gap-2 border-b border-slate-200 px-4 py-3">
			<a href={home} class="text-lg font-bold tracking-tight text-teal-800">Edutren</a>
			<span class="rounded bg-slate-100 px-1.5 py-0.5 text-[11px] font-medium text-slate-600">{areaLabel}</span>
		</div>
		<nav class="min-h-0 flex-1 overflow-y-auto px-2 py-3" aria-label="Navigasi {areaLabel}">
			{#each nav as section, si}
				{#if section.title}
					<p class="mt-3 mb-1 px-2 text-[11px] font-semibold tracking-wide text-slate-500 uppercase">
						{section.title}
					</p>
				{/if}
				<ul class="space-y-0.5">
					{#each section.links as link (link.href + link.label)}
						{@const active = isActive(link)}
						{@const key = `${si}:${link.href}`}
						{@const open = expanded[key] ?? active}
						<li>
							<div class="flex items-center">
								<a
									href={link.href}
									class="flex min-h-10 flex-1 items-center gap-2.5 rounded-md px-2 text-sm {active
										? 'bg-teal-50 font-medium text-teal-900'
										: 'text-slate-700 hover:bg-slate-100'}"
									aria-current={active && (link.exact ? true : path === link.href) ? "page" : undefined}
								>
									{#if link.icon}
										<Icon name={link.icon} size={17} class={active ? "text-teal-700" : "text-slate-500"} />
									{/if}
									<span class="flex-1 truncate">{link.label}</span>
									{#if link.badge}
										<span class="rounded-full bg-teal-700 px-1.5 text-[11px] font-semibold text-white">{link.badge}</span>
									{/if}
								</a>
								{#if link.children?.length}
									<button
										type="button"
										class="grid size-9 place-items-center rounded-md text-slate-500 hover:bg-slate-100"
										aria-expanded={open}
										aria-label="{open ? 'Tutup' : 'Buka'} submenu {link.label}"
										onclick={() => (expanded = { ...expanded, [key]: !open })}
									>
										<Icon name={open ? "chevron-up" : "chevron-down"} size={15} />
									</button>
								{/if}
							</div>
							{#if link.children?.length && open}
								<ul class="mt-0.5 mb-1 ml-5 space-y-0.5 border-l border-slate-200 pl-2">
									{#each link.children as child (child.href + child.label)}
										{@const childActive = path === child.href || path.startsWith(`${child.href}/`)}
										<li>
											<a
												href={child.href}
												class="flex min-h-9 items-center gap-2 rounded-md px-2 text-[13px] {childActive
													? 'font-medium text-teal-900'
													: 'text-slate-600 hover:bg-slate-100'}"
												aria-current={path === child.href ? "page" : undefined}
											>
												<span class="truncate">{child.label}</span>
												{#if child.badge}
													<span class="ml-auto rounded-full bg-amber-100 px-1.5 text-[11px] text-amber-900">{child.badge}</span>
												{/if}
											</a>
										</li>
									{/each}
								</ul>
							{/if}
						</li>
					{/each}
				</ul>
			{/each}
		</nav>
		<div class="border-t border-slate-200 p-3">
			<div class="flex items-center justify-between gap-1">
				<a href={profileHref} class="flex min-w-0 flex-1 items-center gap-2.5 rounded-md p-1.5 hover:bg-slate-100">
					<Avatar name={userName} size="sm" />
					<span class="min-w-0">
						<span class="block truncate text-sm font-medium text-slate-900">{userName}</span>
						<span class="block truncate text-xs text-slate-500">{roleLabel}</span>
					</span>
				</a>
				<button
					type="button"
					onclick={handleLogout}
					class="grid size-9 shrink-0 place-items-center rounded-md text-slate-500 hover:bg-slate-100 hover:text-slate-800"
					title="Keluar"
					aria-label="Keluar"
				>
					<Icon name="logout" size={16} />
				</button>
			</div>
		</div>
	</div>
{/snippet}

<div class="min-h-svh bg-slate-50 text-slate-900 lg:grid lg:grid-cols-[17rem_1fr]">
	<a
		href="#konten"
		class="sr-only z-50 rounded bg-white px-3 py-2 focus:not-sr-only focus:fixed focus:top-2 focus:left-2"
	>
		Lewati ke konten
	</a>
	<aside class="sticky top-0 hidden h-svh border-r border-slate-200 bg-white lg:block print:hidden">
		{@render sidebar()}
	</aside>
	{#if drawer}
		<div class="fixed inset-0 z-40 lg:hidden" role="dialog" aria-modal="true" aria-label="Menu navigasi">
			<button
				type="button"
				class="absolute inset-0 bg-slate-900/40"
				aria-label="Tutup menu"
				onclick={() => (drawer = false)}
			></button>
			<aside class="absolute inset-y-0 left-0 w-[85vw] max-w-xs bg-white shadow-xl">
				{@render sidebar()}
			</aside>
		</div>
	{/if}
	<div class="min-w-0">
		<header
			class="sticky top-0 z-30 flex items-center gap-2 border-b border-slate-200 bg-white/95 px-3 py-2 backdrop-blur sm:px-5 print:hidden"
		>
			<button
				type="button"
				class="grid size-10 place-items-center rounded-md hover:bg-slate-100 lg:hidden"
				aria-label="Buka menu"
				onclick={() => (drawer = true)}
			>
				<Icon name="menu" />
			</button>
			<div class="min-w-0 flex-1">
				{#if session.availableContexts.length > 0}
					<ContextSwitcher
						activeContext={session.activeContext}
						contexts={session.availableContexts}
						onSwitch={handleSwitch}
					/>
				{:else}
					<p class="truncate text-xs text-slate-500">Ruang kerja Edutren</p>
					<p class="truncate text-sm font-semibold text-slate-900">{workspaceName}</p>
				{/if}
			</div>
			<button
				type="button"
				class="hidden min-h-10 items-center gap-2 rounded-md border border-slate-300 px-3 text-sm text-slate-600 hover:bg-slate-50 md:flex"
				onclick={() => (palette = true)}
			>
				<Icon name="search" size={16} />Cari…
				<kbd class="rounded bg-slate-100 px-1.5 text-[11px] text-slate-500">Ctrl K</kbd>
			</button>
			<button
				type="button"
				class="grid size-10 place-items-center rounded-md hover:bg-slate-100 md:hidden"
				aria-label="Cari"
				onclick={() => (palette = true)}
			>
				<Icon name="search" />
			</button>
			<a
				href={notificationsHref}
				class="relative grid size-10 place-items-center rounded-md hover:bg-slate-100"
				aria-label="Notifikasi{unreadCount ? ` (${unreadCount} baru)` : ''}"
			>
				<Icon name="bell" />
				{#if unreadCount}
					<span class="absolute top-1.5 right-1.5 grid min-w-4 place-items-center rounded-full bg-rose-600 px-1 text-[10px] font-semibold text-white">
						{unreadCount}
					</span>
				{/if}
			</a>
			<a
				href={profileHref}
				class="flex items-center gap-2 rounded-md p-1 hover:bg-slate-100"
				aria-label="Profil {userName}"
			>
				<Avatar name={userName} size="sm" />
			</a>
		</header>
		<main id="konten" class="mx-auto w-full max-w-7xl px-4 py-5 pb-20 sm:px-6">
			{@render children()}
		</main>
	</div>
</div>

<LiveCommandPalette open={palette} onClose={() => (palette = false)} links={searchLinks} />
