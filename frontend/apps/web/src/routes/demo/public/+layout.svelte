<script lang="ts">
	import { page } from "$app/state";
	import Icon from "../../../lib/demo/ui/Icon.svelte";

	const { children } = $props();
	let open = $state(false);
	const NAV = [
		{ label: "Beranda", href: "/demo/public" },
		{ label: "Berita", href: "/demo/public/berita" },
		{ label: "PPDB", href: "/demo/public/ppdb" },
		{ label: "Verifikasi dokumen", href: "/demo/public/verifikasi" },
		{ label: "Repositori", href: "/demo/public/repository" },
		{ label: "Jurnal", href: "/demo/public/jurnal" },
		{ label: "Lowongan", href: "/demo/public/lowongan" },
	];
	const active = (href: string) => (href === "/demo/public" ? page.url.pathname === href : page.url.pathname.startsWith(href));
</script>

<svelte:head><title>SMA Al-Hikmah Bandung (situs demo)</title></svelte:head>

<div class="flex min-h-svh flex-col bg-white text-slate-900">
	<header class="sticky top-0 z-30 border-b border-slate-200 bg-white/95 backdrop-blur">
		<div class="mx-auto flex max-w-6xl items-center gap-3 px-4 py-3">
			<a href="/demo/public" class="flex items-center gap-2"><span class="grid size-9 place-items-center rounded-lg bg-teal-700 text-sm font-bold text-white">AH</span><span class="leading-tight"><span class="block font-semibold">SMA Al-Hikmah</span><span class="block text-xs text-slate-500">Bandung</span></span></a>
			<nav class="ml-auto hidden gap-1 lg:flex" aria-label="Navigasi situs">{#each NAV as n}<a href={n.href} class="rounded-md px-3 py-2 text-sm {active(n.href) ? 'bg-teal-50 font-medium text-teal-900' : 'text-slate-700 hover:bg-slate-100'}" aria-current={active(n.href) ? "page" : undefined}>{n.label}</a>{/each}</nav>
			<a href="/demo/login" class="ml-auto hidden min-h-10 items-center rounded-md border border-slate-300 px-3 text-sm font-medium sm:flex lg:ml-2">Masuk</a>
			<button type="button" class="grid size-10 place-items-center rounded-md hover:bg-slate-100 lg:hidden" aria-label="Menu" aria-expanded={open} onclick={() => (open = !open)}><Icon name="menu" /></button>
		</div>
		{#if open}<nav class="border-t border-slate-100 px-4 py-2 lg:hidden" aria-label="Navigasi situs (ponsel)">{#each NAV as n}<a href={n.href} class="block rounded-md px-3 py-2.5 text-sm {active(n.href) ? 'bg-teal-50 text-teal-900' : 'text-slate-700'}" onclick={() => (open = false)}>{n.label}</a>{/each}<a href="/demo/login" class="block rounded-md px-3 py-2.5 text-sm font-medium">Masuk</a></nav>{/if}
	</header>
	<main class="flex-1">{@render children()}</main>
	<footer class="border-t border-slate-200 bg-slate-50">
		<div class="mx-auto grid max-w-6xl gap-6 px-4 py-8 text-sm text-slate-600 sm:grid-cols-3">
			<div><p class="font-semibold text-slate-900">SMA Al-Hikmah Bandung</p><p>Jl. Pesantren No. 12, Bandung · (022) 7801234</p><p>NPSN 20212345 · Terakreditasi A</p></div>
			<div><p class="font-semibold text-slate-900">Tautan</p><ul class="mt-1 space-y-1">{#each NAV.slice(1, 5) as n}<li><a class="hover:text-teal-800" href={n.href}>{n.label}</a></li>{/each}</ul></div>
			<div><p class="font-semibold text-slate-900">Didukung</p><p>Postren — situs ini contoh tampilan (data fiktif).</p><a href="/demo" class="text-teal-800 hover:underline">Kembali ke pilihan demo</a></div>
		</div>
	</footer>
</div>
