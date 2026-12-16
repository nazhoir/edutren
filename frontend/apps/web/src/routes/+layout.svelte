<script lang="ts">
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import "../app.css";
	import LiveShell from "../lib/app/LiveShell.svelte";
	import { session } from "#lib";

	const { children } = $props();

	// Halaman yang wajib punya sesi; sisanya publik (beranda tamu, masuk, aktivasi, setup, situs publik).
	const PROTECTED = [
		"/apps",
		"/onboarding",
		"/operations",
		"/modules",
		"/users",
		"/domain",
		"/sharing",
		"/server",
		"/reports",
		"/roles",
		"/numbering",
		"/audit",
		"/notifications",
		"/settings",
		"/profile",
		"/sso",
		"/teacher",
		"/student",
		"/guardian",
	];
	const isProtected = (path: string) =>
		PROTECTED.some((prefix) => path === prefix || path.startsWith(`${prefix}/`));
	const isDemo = (path: string) => path === "/demo" || path.startsWith("/demo/");
	// Area yang memakai layout khusus sendiri (tanpa LiveShell admin).
	const hasOwnShell = (path: string) =>
		path === "/login" ||
		path === "/activate" ||
		path === "/setup" ||
		path === "/public" ||
		path.startsWith("/public/") ||
		path.startsWith("/sites/") ||
		path === "/teacher" ||
		path.startsWith("/teacher/") ||
		path === "/student" ||
		path.startsWith("/student/") ||
		path === "/guardian" ||
		path.startsWith("/guardian/");

	const path = $derived(page.url.pathname);
	const allowed = $derived(!isProtected(path) || session.hasSession());
	const useAdminShell = $derived(session.authenticated && !isDemo(path) && !hasOwnShell(path));
	let hydrating = false;

	$effect(() => {
		const current = page.url.pathname;
		if (isDemo(current)) return;
		if (!session.hydrated && !hydrating) {
			hydrating = true;
			void session.hydrate();
		}
		if (session.hydrated && isProtected(current) && !session.authenticated) {
			// Sertakan query agar alur SSO (T-243) tidak kehilangan parameternya.
			void goto(`/login?next=${encodeURIComponent(current + page.url.search)}`);
		}
	});
</script>

{#if isDemo(path)}
	{@render children()}
{:else if useAdminShell}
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
{:else}
	{@render children()}
{/if}
