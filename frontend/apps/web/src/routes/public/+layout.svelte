<script lang="ts">
	import { page } from "$app/state";
	import Icon from "../../lib/demo/ui/Icon.svelte";

	const { children } = $props();
	let open = $state(false);
	const NAV = [
		{ label: "Beranda", href: "/public" },
		{ label: "Masuk", href: "/login" },
		{ label: "Aktivasi akun", href: "/activate" },
		{ label: "Penyiapan awal", href: "/setup" },
	];
	const active = (href: string) =>
		href === "/public" ? page.url.pathname === href : page.url.pathname.startsWith(href);
</script>

<svelte:head>
	<title>Situs Publik · Postren</title>
</svelte:head>

<div class="flex min-h-svh flex-col bg-slate-50 text-slate-900">
	<header class="sticky top-0 z-30 border-b border-slate-200 bg-white/95 backdrop-blur">
		<div class="mx-auto flex max-w-6xl items-center gap-3 px-4 py-3">
			<a href="/public" class="flex items-center gap-2.5">
				<span class="grid size-9 place-items-center rounded-lg bg-teal-700 text-sm font-bold text-white">P</span>
				<span class="leading-tight">
					<span class="block font-semibold text-slate-900">Postren</span>
					<span class="block text-xs text-slate-500">Portal Publik Lembaga</span>
				</span>
			</a>
			<nav class="ml-auto hidden gap-1 md:flex" aria-label="Navigasi situs publik">
				{#each NAV as n (n.href)}
					<a
						href={n.href}
						class="rounded-md px-3 py-2 text-sm {active(n.href)
							? 'bg-teal-50 font-medium text-teal-900'
							: 'text-slate-700 hover:bg-slate-100'}"
						aria-current={active(n.href) ? "page" : undefined}
					>
						{n.label}
					</a>
				{/each}
			</nav>
			<button
				type="button"
				class="ml-auto grid size-10 place-items-center rounded-md hover:bg-slate-100 md:hidden"
				aria-label="Menu navigasi"
				aria-expanded={open}
				onclick={() => (open = !open)}
			>
				<Icon name="menu" />
			</button>
		</div>
		{#if open}
			<nav class="border-t border-slate-100 bg-white px-4 py-2 md:hidden" aria-label="Navigasi situs publik (ponsel)">
				{#each NAV as n (n.href)}
					<a
						href={n.href}
						class="block rounded-md px-3 py-2.5 text-sm {active(n.href)
							? 'bg-teal-50 font-medium text-teal-900'
							: 'text-slate-700 hover:bg-slate-100'}"
						onclick={() => (open = false)}
					>
						{n.label}
					</a>
				{/each}
			</nav>
		{/if}
	</header>

	<main class="flex-1">{@render children()}</main>

	<footer class="border-t border-slate-200 bg-white">
		<div class="mx-auto grid max-w-6xl gap-6 px-4 py-8 text-sm text-slate-600 sm:grid-cols-3">
			<div>
				<p class="font-semibold text-slate-900">Postren</p>
				<p class="mt-1">Platform ERP modular untuk yayasan dan lembaga pendidikan.</p>
			</div>
			<div>
				<p class="font-semibold text-slate-900">Akses layanan</p>
				<ul class="mt-1 space-y-1">
					{#each NAV as n (n.href)}
						<li><a class="hover:text-teal-800 hover:underline" href={n.href}>{n.label}</a></li>
					{/each}
				</ul>
			</div>
			<div>
				<p class="font-semibold text-slate-900">Kembali</p>
				<p class="mt-1"><a href="/" class="text-teal-800 hover:underline">Beranda aplikasi</a></p>
			</div>
		</div>
	</footer>
</div>
