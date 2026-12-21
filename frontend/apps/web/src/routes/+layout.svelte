<script lang="ts">
import { goto } from "$app/navigation";
import { page } from "$app/state";
import "../app.css";
import { session } from "#lib";
import LiveShell from "../lib/app/LiveShell.svelte";
import { MODULE_NOT_ENABLED_EVENT } from "../lib/app/moduleSignals";
import {
	bypassGuestRedirect,
	homeFor,
	landingAfterAuth,
	loginHref,
	nextAllowedFor,
	routeAccess,
} from "../lib/app/routes";
import { hasOwnShell, shellAllowsView, usesAdminShell } from "../lib/app/shell";

const { children, data } = $props();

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

$effect(() => {
	const current = page.url.pathname;
	if (!session.hydrated && !hydrating) {
		hydrating = true;
		void session.hydrate();
	}
	if (!session.hydrated) return;
	const access = routeAccess(current);
	const active = session.activeContext;
	if (access === "protected" && !session.authenticated) {
		// Include the query so the SSO flow does not lose its parameters.
		void goto(loginHref(current, page.url.search), { replaceState: true });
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
		// Portals (student/guardian/teacher/applicant) have their own home and do not
		// use admin pages; staff routes are also rejected by the server for this context.
		target = homeFor(active);
	}
	if (target && target !== current && target !== current + page.url.search) {
		void goto(target, { replaceState: true });
	}
});
</script>

{#if useAdminShell}
	<LiveShell>
		{#if allowed}
			{@render children()}
		{:else}
			<p class="py-16 text-center text-sm text-slate-500">Memeriksa sesi…</p>
		{/if}
	</LiveShell>
{:else if !allowed}
	<div class="grid min-h-svh place-items-center bg-slate-50 text-sm text-slate-500">
		Memeriksa sesi…
	</div>
{:else if bareWithPadding}
	<div class="mx-auto w-full max-w-7xl px-4 py-5 pb-20 sm:px-6">
		{@render children()}
	</div>
{:else}
	{@render children()}
{/if}
