<script lang="ts">
import { onMount, tick } from "svelte";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import "../app.css";
import { session } from "#lib";
import BrandedPage from "../lib/app/shell/BrandedPage.svelte";
import { watchIdle } from "../lib/app/shell/idle";
import MaintenanceBanner from "../lib/app/shell/MaintenanceBanner.svelte";
import VisitBar from "../lib/app/shell/VisitBar.svelte";
import LiveShell from "../lib/app/shell/LiveShell.svelte";
import { buildStoreNav } from "../lib/app/shell/liveNav";
import { MODULE_NOT_ENABLED_EVENT } from "../lib/app/shell/moduleSignals";
import {
	bypassGuestRedirect,
	areaFor,
	landingAfterAuth,
	loginHref,
	nextAllowedFor,
	redirectFor,
	routeAccess,
} from "../lib/app/shell/routes";
import { managesWorkspace, sessionNavInput } from "../lib/app/shell/sessionNav";
import {
	hasOwnShell,
	shellAllowsView,
	usesAdminShell,
} from "../lib/app/shell/shell";
import {
	TEACHING_FRAME,
	buildTeachingNav,
} from "../lib/app/shell/teachingRoom";
import Logo from "../lib/shared/ui/Logo.svelte";
import ConfirmHost from "../lib/shared/ui/ConfirmHost.svelte";

const { children, data } = $props();

onMount(() => {
	window.edutrenReady = true;
	const early = window.edutrenEarlyForm;
	if (early) void tick().then(() => early.isConnected && early.requestSubmit());
});

const path = $derived(page.url.pathname);
// Before hydration: whether a session cookie exists (from the server) so guests do not see
// the skeleton of protected pages during client navigation.
const allowed = $derived(
	shellAllowsView(path, session.hasSession(data?.sessionHint ?? true)),
);
// The admin sidebar is used once a workspace is selected; the setup stage shows full-screen.
// See `shell.ts` for the reasons (the catalog menu must stay reachable).
const useAdminShell = $derived(
	usesAdminShell({
		path,
		authenticated: session.authenticated,
		hasActiveContext: Boolean(session.activeContext),
		enabledModules: session.enabledModules,
	}),
);
const area = $derived(areaFor(session.workContext));
/** The shop and the teaching room keep their own menu on every page, module screens included. */
const frame = $derived(
	area === "teacher"
		? { ...TEACHING_FRAME, customNav: buildTeachingNav(sessionNavInput()) }
		: area === "store"
			? {
					areaLabel: "Toko",
					home: "/store",
					customNav: buildStoreNav(sessionNavInput()),
				}
			: { areaLabel: managesWorkspace() ? "Admin" : "Pegawai" },
);
// Authenticated pages without a sidebar (e.g. the `/onboarding` wizard while there are
// no modules) still need content padding like LiveShell's `<main>`; without it
// their content sticks to the window edge.
const bareWithPadding = $derived(session.authenticated && !hasOwnShell(path));
let hydrating = false;

// Modules can be enabled/disabled by another admin at any time. Refresh the session
// when the tab becomes active again (at most once a minute) and right away when the server
// rejects with `MODULE_NOT_ENABLED` (a 5-second pause prevents a request storm),
// so menus and module gates follow the server state.
$effect(() => {
	const onVisible = () => {
		if (document.visibilityState === "visible") void session.refresh(60_000);
	};
	const onModuleRejected = () => void session.refresh(5_000);
	document.addEventListener("visibilitychange", onVisible);
	window.addEventListener("focus", onVisible);
	window.addEventListener(MODULE_NOT_ENABLED_EVENT, onModuleRejected);
	return () => {
		document.removeEventListener("visibilitychange", onVisible);
		window.removeEventListener("focus", onVisible);
		window.removeEventListener(MODULE_NOT_ENABLED_EVENT, onModuleRejected);
	};
});

// Sign out after the time without activity the workspace chose.
$effect(() => {
	const minutes = session.idleLimitMinutes;
	if (!session.authenticated || !minutes) return;
	return watchIdle(minutes, () => void session.endIdle());
});

$effect(() => {
	const current = page.url.pathname;
	if (!session.hydrated && !hydrating) {
		hydrating = true;
		void session.hydrate();
	}
	if (!session.hydrated) return;
	const access = routeAccess(current);
	const active = session.workContext;
	if (access === "protected" && !session.authenticated) {
		// Include the query so the SSO flow does not lose its parameters.
		void goto(loginHref(current, page.url.search, session.ended), {
			replaceState: true,
		});
		return;
	}
	if (!session.authenticated || session.authFlow) return;
	let target: string | null = null;
	if (access === "guest" && !bypassGuestRedirect(page.url)) {
		// Guest pages (sign in/activation/setup) are not relevant for signed-in users.
		target = landingAfterAuth({
			next: page.url.searchParams.get("next"),
			active,
			availableCount: session.availableContexts.length,
		});
	} else if (
		current === "/" ||
		(access === "protected" && !nextAllowedFor(current, active))
	) {
		// Portals, the shop, and the teaching room have their own home; the server rejects the
		// other areas' routes for this context as well.
		target = redirectFor(current, active);
	}
	if (target && target !== current && target !== current + page.url.search) {
		void goto(target, { replaceState: true });
	}
});
</script>

<VisitBar />
<MaintenanceBanner />
{#if useAdminShell}
	<LiveShell {...frame}>
		{#if allowed}
			{@render children()}
		{:else}
			<p class="py-16 text-center text-sm text-slate-500">Memeriksa sesi…</p>
		{/if}
	</LiveShell>
{:else if !allowed}
	<BrandedPage><p class="text-sm text-slate-600" role="status">Memeriksa sesi…</p></BrandedPage>
{:else if bareWithPadding}
	<div class="mx-auto w-full max-w-7xl px-4 py-5 pb-20 sm:px-6">
		<!-- The wizard for the first workspace brings its own logo. -->
		{#if path !== "/setup/workspace"}
			<a href="/" class="mb-5 inline-flex min-h-11 items-center" aria-label="Edutren, beranda"><Logo class="h-8 w-auto" /></a>
		{/if}
		{@render children()}
	</div>
{:else}
	{@render children()}
{/if}

<ConfirmHost />
