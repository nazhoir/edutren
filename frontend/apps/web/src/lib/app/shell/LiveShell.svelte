<script lang="ts">
import Logo from "../../shared/ui/Logo.svelte";
import AppFooter from "../../shared/ui/AppFooter.svelte";
import ThemeToggle from "../../shared/ui/ThemeToggle.svelte";
// Staff frame (Admin & Teacher Room) of the real app — identical in look and structure
// (collapsible module submenus, count badges,
// topbar ContextSwitcher, Ctrl+K LiveCommandPalette, notifications, profile link, and sign out).

import { ContextSwitcher } from "@edutren/ui";
import { onMount, type Snippet, tick } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import type { NavLink, NavSection } from "../../shared/core/errors";
import { roleByCode } from "../../shared/core/index";
import { Icon } from "../../shared/ui/index";
import OwnAvatar from "../people/OwnAvatar.svelte";
import LicenseNotices from "./LicenseNotices.svelte";
import LiveCommandPalette from "./LiveCommandPalette.svelte";
import { buildLiveNav, decides, flattenLiveSearchLinks } from "./liveNav";
import { nextAllowedFor, redirectFor } from "./routes";
import { sessionNavInput } from "./sessionNav";

interface Props {
	areaLabel?: string;
	/** Area home (the title link in the sidebar). */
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
// Modules shown on this module/group domain; empty = all active modules.
let hostModules = $state<string[]>([]);
// K-51: core links only show when there is content to manage.
let hasNumbering = $state(true);
let hasSharing = $state(true);
let hasMobileBranding = $state(true);

const path = $derived(page.url.pathname);
const nav = $derived(
	customNav ??
		buildLiveNav(
			sessionNavInput({
				unreadCount,
				pendingApprovals,
				hostModules,
				hasNumbering,
				hasSharing,
				hasMobileBranding,
			}),
		),
);
const searchLinks = $derived(flattenLiveSearchLinks(nav));
const userName = $derived(session.userName ?? "Pengguna");
const roleCode = $derived(
	session.activeContext?.role_code ??
		(session.isSuperadmin ? "FOUNDATION_ADMIN" : "STAFF"),
);
const roleLabel = $derived(
	session.isSuperadmin && !session.activeContext
		? "Superadmin"
		: roleByCode(roleCode).label,
);
const workspaceName = $derived(
	session.activeContext?.workspace_name ?? "Ruang kerja Edutren",
);
// The workspace picker shows role labels, not raw codes
// (`FOUNDATION_ADMIN`), because users do not read those codes.
const roleLabels = $derived(
	Object.fromEntries(
		session.availableContexts.map((ctx) => [
			ctx.role_code,
			roleByCode(ctx.role_code).label,
		]),
	),
);

const isActive = (link: NavLink) =>
	link.exact
		? path === link.href
		: path === link.href || path.startsWith(`${link.href}/`);

$effect(() => {
	void path;
	drawer = false;
	// The menu is longer than the screen: bring the current page into view, without moving the page.
	void tick().then(() => {
		for (const menu of document.querySelectorAll<HTMLElement>("[data-menu]")) {
			const current = [
				...menu.querySelectorAll<HTMLElement>('[aria-current="page"]'),
			].at(-1);
			if (!current) continue;
			const [box, view] = [
				current.getBoundingClientRect(),
				menu.getBoundingClientRect(),
			];
			if (box.top < view.top || box.bottom > view.bottom)
				menu.scrollTop += box.top - view.top - view.height / 2;
		}
	});
});

async function loadCounts() {
	if (!session.authenticated) return;
	try {
		const list = (await session.client.listNotifications()) as {
			read_at?: string | null;
		}[];
		unreadCount = list.filter((n) => !n.read_at).length;
	} catch {
		// leave it at 0 when offline
	}
	if (
		session.enabledModules.includes("approvals") &&
		decides(sessionNavInput({}))
	) {
		try {
			const raw = (await session.client.listApprovals()) as
				| { items?: { status?: string }[] }
				| { status?: string }[];
			const list = Array.isArray(raw) ? raw : (raw.items ?? []);
			pendingApprovals = list.filter((r) => r.status === "PENDING").length;
		} catch {
			pendingApprovals = 0;
		}
	} else {
		pendingApprovals = 0;
	}
}

async function handleSwitch(membershipId: string) {
	await session.switchContext(membershipId);
	// Switching to a portal context (student/guardian/teacher) or from another area: open
	// the new context area's home; switching between admin workspaces stays on this page.
	if (!nextAllowedFor(page.url.pathname, session.workContext)) {
		await goto(redirectFor(page.url.pathname, session.workContext));
		return;
	}
	await loadCounts();
}

/** On a module/group domain, the menu only shows its members. */
async function loadHostModules() {
	try {
		const data = (await session.client.publicHostContext(
			page.url.host,
			page.url.pathname,
		)) as { modules?: string[] };
		hostModules = data?.modules ?? [];
	} catch {
		// offline: do not hide menus
	}
}

/**
 * K-51: check whether a core link has content. Failure/403 → still shown
 * (do not hide menus because of a network error); empty success → hidden.
 */
async function loadWorkspaceCapabilities() {
	if (!session.authenticated || !session.activeContext) return;
	hasNumbering = true;
	hasSharing = true;
	hasMobileBranding = true;
	const role = session.activeContext.role_code;
	if (
		!session.isSuperadmin &&
		!role.includes("ADMIN") &&
		!session.permissions.includes("MANAGE")
	)
		return;
	try {
		hasNumbering = (await session.client.listNumberFormats()).length > 0;
	} catch {
		// leave it visible
	}
	try {
		hasSharing = (await session.client.sharingDatasets()).length > 0;
	} catch {
		// leave it visible
	}
	try {
		hasMobileBranding =
			(await session.client.mobileFeaturePolicies()).length > 0;
	} catch {
		// leave it visible
	}
}

async function handleLogout() {
	// Wait for the server to delete the cookie; otherwise the `/login` guard sends us back home.
	await session.logout();
	await goto("/login");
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

// The Host context changes when the first path segment changes (shared domain `/keuangan/...`).
const hostKey = $derived(`${page.url.host}|${path.split("/")[1] ?? ""}`);
$effect(() => {
	void hostKey;
	void loadHostModules();
});
$effect(() => {
	if (session.authenticated && session.activeContext)
		void loadWorkspaceCapabilities();
});
</script>

<svelte:window onkeydown={onKey} />

{#snippet sidebar()}
	<div class="flex h-full flex-col">
		<!-- As tall as the page header, so their bottom lines meet. -->
		<div class="flex h-16 shrink-0 items-center gap-2 border-b border-slate-200 px-4">
			<a href={home} class="inline-flex shrink-0 items-center" aria-label="Edutren, beranda"><Logo class="h-7 w-auto" /></a>
			<span class="rounded bg-slate-100 px-1.5 py-0.5 text-[11px] font-medium text-slate-600">{areaLabel}</span>
			<!-- On a phone the page header needs its width for the name of the workspace. -->
			<ThemeToggle class="ml-auto sm:hidden" />
		</div>
		<nav data-menu class="min-h-0 flex-1 overflow-y-auto px-2 py-3" aria-label="Navigasi {areaLabel}">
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
									class="relative flex min-h-10 min-w-0 flex-1 items-center gap-2.5 rounded-lg px-2 text-sm {active
										? 'bg-teal-50 font-semibold text-teal-900 before:absolute before:inset-y-2 before:-left-2 before:w-1 before:rounded-r before:bg-amber-500'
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
										class="grid size-10 shrink-0 place-items-center rounded-md text-slate-500 hover:bg-slate-100"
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
		<div class="flex h-16 shrink-0 items-center border-t border-slate-200 px-3">
			<div class="flex w-full min-w-0 items-center justify-between gap-1">
				<a href={profileHref} class="flex min-w-0 flex-1 items-center gap-2.5 rounded-md p-1.5 hover:bg-slate-100">
					<OwnAvatar name={userName} />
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

<div class="min-h-svh bg-slate-50 text-slate-900 lg:grid lg:grid-cols-[17rem_1fr] print:block print:bg-white">
	<a
		href="#konten"
		class="sr-only z-50 rounded bg-white px-3 py-2 focus:not-sr-only focus:fixed focus:top-2 focus:left-2"
	>
		Lewati ke konten
	</a>
	<aside class="sticky top-(--visit-bar,0px) hidden h-[calc(100svh-var(--visit-bar,0px))] border-r border-slate-200 bg-white lg:block print:hidden">
		{@render sidebar()}
	</aside>
	{#if drawer}
		<div class="fixed inset-0 z-40 lg:hidden" role="dialog" aria-modal="true" aria-label="Menu navigasi">
			<button
				type="button"
				class="absolute inset-0 bg-[#0b1611]/50"
				aria-label="Tutup menu"
				onclick={() => (drawer = false)}
			></button>
			<aside class="absolute inset-y-0 left-0 w-[85vw] max-w-xs bg-white shadow-xl">
				{@render sidebar()}
			</aside>
		</div>
	{/if}
	<div class="flex min-h-svh min-w-0 flex-col print:block">
		<header
			class="sticky top-(--visit-bar,0px) z-30 flex h-16 shrink-0 items-center gap-2 border-b border-slate-200 bg-white/95 px-4 backdrop-blur sm:px-6 print:hidden"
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
						roleLabels={roleLabels}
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
				<kbd class="rounded bg-slate-100 px-1.5 text-[11px] text-slate-600">Ctrl K</kbd>
			</button>
			<button
				type="button"
				class="grid size-10 place-items-center rounded-md hover:bg-slate-100 md:hidden"
				aria-label="Cari"
				onclick={() => (palette = true)}
			>
				<Icon name="search" />
			</button>
			<ThemeToggle class="max-sm:hidden" />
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
			<a href={profileHref} class="flex items-center gap-2 rounded-md p-1 hover:bg-slate-100">
				<span aria-hidden="true"><OwnAvatar name={userName} /></span>
				<span class="sr-only">Profil {userName}</span>
			</a>
		</header>
		<main id="konten" class="mx-auto w-full max-w-7xl flex-1 px-4 pt-5 pb-10 sm:px-6 print:max-w-none print:p-0">
			<!-- License status for admins (revoked, locked, development mode, updates). -->
			<LicenseNotices />
			{#key session.activeContext?.id ?? "none"}
				{@render children()}
			{/key}
		</main>
		<AppFooter name={workspaceName} />
	</div>
</div>

<LiveCommandPalette open={palette} onClose={() => (palette = false)} links={searchLinks} />
