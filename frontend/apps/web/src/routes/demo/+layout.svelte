<script lang="ts">
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { onMount } from "svelte";
	import { restoreCustomRoles } from "../../lib/demo/core/customRoles.svelte";
	import { demoAuth, isProtectedDemoPath } from "../../lib/demo/state/auth.svelte";
	import { demo, urlPersona, urlUnit } from "../../lib/demo/state/demo.svelte";
	import DemoToolbar from "../../lib/demo/shell/DemoToolbar.svelte";
	import Toasts from "../../lib/demo/ui/Toasts.svelte";

	const { children } = $props();

	onMount(() => {
		restoreCustomRoles();
		demo.restore();
		demoAuth.restore();
		// Setelah hidrasi: pindah halaman/ganti filter memakai latensi simulasi (kondisi memuat).
		demo.ready = true;
	});

	// Area staf dan portal menuntut login seperti aplikasi nyata; halaman publik tetap terbuka.
	const protectedPage = $derived(isProtectedDemoPath(page.url.pathname));
	const allowed = $derived(!protectedPage || demoAuth.signedIn);

	$effect(() => {
		if (!demoAuth.ready || !protectedPage || demoAuth.signedIn) return;
		const next = page.url.pathname + page.url.search;
		void goto(`/demo/login?next=${encodeURIComponent(next)}`);
	});

	// Tautan langsung `?lembaga=` / `?persona=`: simpan sebagai pilihan aktif lalu bersihkan URL agar
	// switch lembaga di bilah atas kembali berlaku.
	$effect(() => {
		if (!demo.ready) return;
		void page.url.search;
		if (!urlUnit() && !urlPersona()) return;
		demo.syncFromUrl();
		const url = new URL(page.url.href);
		url.searchParams.delete("lembaga");
		url.searchParams.delete("persona");
		void goto(`${url.pathname}${url.search}`, { replace: true, reset: false });
	});
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

<div class="min-h-svh bg-slate-50 text-slate-900" data-demo>
	{#if allowed}
		{@render children()}
	{:else}
		<p class="py-16 text-center text-sm text-slate-500">Mengalihkan ke halaman masuk…</p>
	{/if}
</div>
<Toasts />
<DemoToolbar />
