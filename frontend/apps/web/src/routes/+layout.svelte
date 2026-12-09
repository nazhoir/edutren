<script lang="ts">
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import "../app.css";
	import Header from "../components/Header.svelte";
	import { session } from "#lib";

	const { children } = $props();

	// Halaman yang wajib punya sesi; sisanya publik (beranda, masuk, aktivasi, situs).
	const PROTECTED = ["/apps", "/onboarding", "/operasional", "/modules", "/pengguna", "/domain", "/server"];
	const isProtected = (path: string) =>
		PROTECTED.some((prefix) => path === prefix || path.startsWith(`${prefix}/`));

	const allowed = $derived(!isProtected(page.url.pathname) || session.hasSession());

	$effect(() => {
		const path = page.url.pathname;
		if (session.hydrated && isProtected(path) && !session.authenticated) {
			void goto("/login");
		}
	});

	onMount(() => {
		void session.hydrate();
	});
</script>

<div class="grid min-h-svh grid-rows-[auto_1fr] bg-slate-50 text-slate-900">
	<Header />
	<main class="mx-auto w-full max-w-7xl px-4 py-6 md:px-6">
		{#if allowed}
			{@render children()}
		{:else}
			<p class="py-16 text-center text-sm text-slate-500">Memeriksa sesi…</p>
		{/if}
	</main>
</div>
