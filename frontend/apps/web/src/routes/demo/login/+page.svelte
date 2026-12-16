<script lang="ts">
	// Alur masuk dengan semua kondisi: sandi salah (sisa percobaan), akun terkunci (429), belum aktif,
	// calon peserta didik dibatasi, sesi habis, lalu pilih konteks (keanggotaan) bila lebih dari satu.
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { onMount } from "svelte";
	import { ALL_UNITS } from "../../../lib/demo/data/units";
	import { demo } from "../../../lib/demo/state/demo.svelte";
	import { DEMO_ACCOUNTS, DEMO_PASSWORD, demoAuth, landingFor, type DemoContext } from "../../../lib/demo/state/auth.svelte";
	import Banner from "../../../lib/demo/ui/Banner.svelte";
	import Button from "../../../lib/demo/ui/Button.svelte";
	import Icon from "../../../lib/demo/ui/Icon.svelte";

	let email = $state("admin@alhikmah.sch.id");
	let password = $state("");
	let show = $state(false);
	let busy = $state(false);
	let failures = $state(0);
	let error = $state<{ tone: "danger" | "warning"; title: string; text: string } | null>(null);
	let contexts = $state<DemoContext[] | null>(null);
	const expired = $derived(page.url.searchParams.get("sesi") === "habis");
	const next = $derived(page.url.searchParams.get("next"));

	onMount(() => {
		// Tautan "sesi habis" mengakhiri sesi tersimpan supaya pengguna benar-benar harus masuk lagi.
		if (expired) demoAuth.expire();
	});

	function enter(href: string, role?: string, unit?: string) {
		if (role) demo.adminRole = role;
		if (unit === "all") demo.unitId = ALL_UNITS;
		else if (unit) demo.unitId = unit;
		demo.persist();
		void goto(href);
	}

	function chooseContext(context: DemoContext) {
		enter(context.href, context.role, context.unit);
	}

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		error = null;
		if (!email.trim() || !password) return (error = { tone: "danger", title: "Lengkapi isian", text: "E-mail dan kata sandi wajib diisi." });
		busy = true;
		await new Promise((r) => setTimeout(r, 600));
		busy = false;
		const key = email.trim().toLowerCase();
		const acc = DEMO_ACCOUNTS[key];
		if (acc?.status === "LOCKED" || failures >= 5) return (error = { tone: "warning", title: "Akun terkunci sementara", text: "Terlalu banyak percobaan gagal (HTTP 429). Coba lagi dalam 15 menit atau hubungi admin." });
		if (!acc || password !== DEMO_PASSWORD) {
			failures++;
			return (error = failures >= 5 ? { tone: "warning", title: "Akun terkunci sementara", text: "5 kali gagal. Coba lagi dalam 15 menit." } : { tone: "danger", title: "E-mail atau kata sandi salah", text: `Sisa ${5 - failures} percobaan sebelum akun dikunci sementara.` });
		}
		if (acc.status === "INVITED") return (error = { tone: "warning", title: "Akun belum diaktifkan", text: "Buka tautan aktivasi di e-mail undangan, atau minta admin mengirim ulang." });
		if (acc.status === "PPDB") return (error = { tone: "warning", title: "Akses terbatas", text: "Akun calon peserta didik hanya dapat membuka status pendaftaran (MODULE_ACCESS_RESTRICTED)." });
		if (!demoAuth.signIn(key, password)) return (error = { tone: "danger", title: "Gagal masuk", text: "Akun tidak dapat digunakan pada demo ini." });
		if (acc.contexts && acc.contexts.length > 1) return (contexts = acc.contexts);
		await goto(landingFor(acc, next));
	}
</script>

<svelte:head><title>Masuk — Edutren (demo)</title></svelte:head>

<div class="grid min-h-svh place-items-center px-4 py-10">
	<div class="w-full max-w-sm">
		<a href="/demo" class="text-2xl font-bold tracking-tight text-teal-800">Edutren</a>
		{#if contexts}
			<section class="mt-6 rounded-xl border border-slate-200 bg-white p-6">
				<h1 class="text-lg font-semibold">Pilih ruang kerja</h1>
				<p class="text-sm text-slate-600">Akun Anda terdaftar di beberapa lembaga/peran.</p>
				<ul class="mt-4 space-y-2">
					{#each contexts as c (c.label)}
						<li>
							<button type="button" class="flex min-h-12 w-full items-center justify-between gap-2 rounded-lg border border-slate-200 px-3 text-left text-sm hover:border-teal-400" onclick={() => chooseContext(c)}>
								<span>{c.label}</span><Icon name="arrow-right" size={16} />
							</button>
						</li>
					{/each}
				</ul>
				<button type="button" class="mt-4 text-sm text-teal-800 hover:underline" onclick={() => { contexts = null; demoAuth.signOut(); }}>Masuk dengan akun lain</button>
			</section>
		{:else}
			<form class="mt-6 space-y-4 rounded-xl border border-slate-200 bg-white p-6" onsubmit={submit} novalidate>
				<h1 class="text-lg font-semibold">Masuk</h1>
				{#if demoAuth.signedIn}
					<Banner tone="info" title="Sudah masuk">Sesi demo aktif sebagai {demoAuth.email}. <a class="font-semibold underline" href="/demo/admin">Lanjutkan</a> atau <button type="button" class="font-semibold underline" onclick={() => demoAuth.signOut()}>keluar</button>.</Banner>
				{/if}
				{#if expired}<Banner tone="info" title="Sesi berakhir">Demi keamanan, silakan masuk kembali.</Banner>{/if}
				<label class="block text-sm"><span class="mb-1 block font-medium">E-mail</span><input type="email" autocomplete="username" bind:value={email} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
				<label class="block text-sm"><span class="mb-1 block font-medium">Kata sandi</span>
					<span class="flex"><input type={show ? "text" : "password"} autocomplete="current-password" bind:value={password} class="min-h-11 w-full rounded-l-md border border-slate-300 px-3" /><button type="button" class="grid w-11 place-items-center rounded-r-md border border-l-0 border-slate-300" aria-label={show ? "Sembunyikan kata sandi" : "Tampilkan kata sandi"} onclick={() => (show = !show)}><Icon name={show ? "eye-off" : "eye"} size={17} /></button></span>
				</label>
				{#if error}<Banner tone={error.tone} title={error.title}>{error.text}</Banner>{/if}
				<Button type="submit" variant="primary" full loading={busy}>Masuk</Button>
				<p class="text-center text-xs text-slate-500">Kata sandi akun contoh: <span class="font-mono font-semibold">{DEMO_PASSWORD}</span></p>
			</form>
			<details class="mt-4 rounded-lg border border-dashed border-slate-300 bg-white p-3 text-xs text-slate-600">
				<summary class="cursor-pointer font-medium">Akun contoh</summary>
				<ul class="mt-2 space-y-1">
					{#each Object.entries(DEMO_ACCOUNTS) as [mail, acc] (mail)}
						<li>
							<button type="button" class="font-mono text-left text-teal-800 hover:underline" onclick={() => { email = mail; password = acc.status ? "" : DEMO_PASSWORD; }}>
								{mail}{#if acc.status}<span class="text-slate-500"> — {acc.status === "INVITED" ? "belum aktif" : acc.status === "LOCKED" ? "terkunci" : "akses terbatas"}</span>{/if}
							</button>
						</li>
					{/each}
				</ul>
				<a class="mt-2 inline-block text-teal-800 hover:underline" href="/demo/login?sesi=habis">Lihat kondisi sesi habis</a>
			</details>
		{/if}
	</div>
</div>
