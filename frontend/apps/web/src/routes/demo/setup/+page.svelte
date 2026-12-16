<script lang="ts">
	// Setup instans → bentuk ruang kerja (Yayasan ATAU lembaga mandiri) → identitas & token → modul → domain → selesai.
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { MODULES, prerequisites } from "../../../lib/demo/modules/registry";
	import { demo } from "../../../lib/demo/state/demo.svelte";
	import { UNITS } from "../../../lib/demo/data/units";
	import Banner from "../../../lib/demo/ui/Banner.svelte";
	import Button from "../../../lib/demo/ui/Button.svelte";
	import Icon from "../../../lib/demo/ui/Icon.svelte";

	const STEPS = ["Admin instans", "Bentuk ruang kerja", "Identitas", "Modul", "Domain", "Selesai"];
	let step = $state(0);
	let admin = $state({ name: "", email: "", password: "" });
	let kind = $state<"YAYASAN" | "LEMBAGA" | "">("");
	let identity = $state({ name: "", category: "FORMAL", token: "", tokenState: "idle" as "idle" | "checking" | "valid" | "invalid" });
	let modules = $state<string[]>(MODULES.filter((m) => m.meta.tier === "core").map((m) => m.code));
	let domain = $state("sekolah.sch.id");
	let errors = $state<Record<string, string>>({});
	// Simulasi instans yang sudah punya ruang kerja: ?ada=yayasan atau ?ada=lembaga.
	const existing = $derived(page.url.searchParams.get("ada") === "yayasan" ? "yayasan" : page.url.searchParams.get("ada") === "lembaga" ? "lembaga" : "none");

	async function checkToken() {
		identity = { ...identity, tokenState: "checking" };
		await new Promise((r) => setTimeout(r, 700));
		identity = { ...identity, tokenState: /^(PSTR-|pyr_)/.test(identity.token) ? "valid" : "invalid" };
	}

	function next() {
		const e: Record<string, string> = {};
		if (step === 0) {
			if (!admin.name.trim()) e.name = "Nama wajib diisi.";
			if (!/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(admin.email)) e.email = "E-mail tidak valid.";
			if (admin.password.length < 10) e.password = "Kata sandi minimal 10 karakter.";
		}
		if (step === 1 && !kind) e.kind = "Pilih bentuk ruang kerja.";
		if (step === 2) {
			if (!identity.name.trim()) e.iname = "Nama wajib diisi.";
			if (identity.tokenState !== "valid") e.token = kind === "YAYASAN" ? "Token lisensi Postren wajib dan harus terverifikasi." : "Isi token Postren atau token integrasi Yayasan, lalu verifikasi.";
		}
		if (step === 3 && modules.length === 0) e.modules = "Pilih minimal satu modul.";
		errors = e;
		if (Object.keys(e).length === 0) step++;
	}

	function toggle(code: string) {
		if (modules.includes(code)) modules = modules.filter((c) => c !== code);
		else modules = [...new Set([...modules, code, ...prerequisites(code)])];
	}

	function finish() {
		demo.active.clear();
		for (const m of modules) demo.active.add(m);
		demo.unitId = UNITS.find((u) => u.category === identity.category)?.id ?? "unit-sma";
		demo.persist();
		void goto("/demo/admin");
	}
</script>

<svelte:head><title>Setup · Postren (demo)</title></svelte:head>

<div class="mx-auto max-w-3xl px-4 py-10">
	<a href="/demo" class="text-2xl font-bold tracking-tight text-teal-800">Postren</a>
	<ol class="mt-6 grid grid-cols-6 gap-1 text-[11px]" aria-label="Langkah setup">{#each STEPS as s, i}<li class="rounded px-1 py-2 text-center {step === i ? 'bg-teal-700 font-semibold text-white' : step > i ? 'bg-teal-50 text-teal-900' : 'bg-slate-100 text-slate-500'}" aria-current={step === i ? "step" : undefined}>{s}</li>{/each}</ol>
	<section class="mt-5 rounded-xl border border-slate-200 bg-white p-6">
		{#if step === 0}
			<h1 class="text-lg font-semibold">Buat admin instans</h1>
			<p class="text-sm text-slate-600">Hanya sekali saat instalasi pertama (INSTANCE_ALREADY_SETUP bila sudah ada).</p>
			<div class="mt-4 space-y-3">
				{#each [["name", "Nama lengkap", "text"], ["email", "E-mail", "email"], ["password", "Kata sandi", "password"]] as [k, l, t]}<label class="block text-sm"><span class="mb-1 block font-medium">{l}</span><input type={t} value={admin[k as "name"]} oninput={(e) => (admin = { ...admin, [k]: (e.currentTarget as HTMLInputElement).value })} class="min-h-11 w-full rounded-md border px-3 {errors[k] ? 'border-rose-400' : 'border-slate-300'}" />{#if errors[k]}<span class="text-xs text-rose-700">{errors[k]}</span>{/if}</label>{/each}
			</div>
		{:else if step === 1}
			<h1 class="text-lg font-semibold">Bentuk ruang kerja</h1>
			<p class="text-sm text-slate-600">Satu instans berisi satu Yayasan <em>atau</em> satu lembaga mandiri.</p>
			{#if existing === "yayasan"}<div class="mt-3"><Banner tone="warning" title="Yayasan sudah ada">Instans ini sudah memiliki Yayasan; Yayasan kedua tidak dapat dibuat (WORKSPACE_FOUNDATION_EXISTS). Tambahkan lembaga dari Profil & unit.</Banner></div>{:else if existing === "lembaga"}<div class="mt-3"><Banner tone="warning" title="Lembaga mandiri sudah ada">Instans ini sudah berisi lembaga mandiri; ruang kerja lain (Yayasan maupun lembaga) tidak dapat dibuat (WORKSPACE_INSTITUTION_EXISTS).</Banner></div>{/if}
			<div class="mt-4 grid gap-3 sm:grid-cols-2">
				{#each [["YAYASAN", "Yayasan", "Menaungi banyak lembaga (sekolah, pondok, PT). Lembaga ditambah kapan saja.", "building"], ["LEMBAGA", "Lembaga mandiri", "Satu sekolah/pondok/kampus/kursus tanpa yayasan di instans ini.", "school"]] as [v, l, d, icon]}
					{@const blocked = (existing === "yayasan" && v === "YAYASAN") || existing === "lembaga"}
					<label class="flex cursor-pointer flex-col gap-2 rounded-lg border-2 p-4 {kind === v ? 'border-teal-600 bg-teal-50' : 'border-slate-200'} {blocked ? 'cursor-not-allowed opacity-50' : ''}"><input type="radio" class="sr-only" disabled={blocked} checked={kind === v} onchange={() => (kind = v as "YAYASAN")} /><Icon name={icon} size={22} class="text-teal-800" /><span class="font-semibold">{l}</span><span class="text-sm text-slate-600">{d}</span></label>
				{/each}
			</div>
			{#if errors.kind}<p class="mt-2 text-sm text-rose-700">{errors.kind}</p>{/if}
		{:else if step === 2}
			<h1 class="text-lg font-semibold">{kind === "YAYASAN" ? "Identitas yayasan" : "Identitas lembaga"}</h1>
			<div class="mt-4 space-y-3">
				<label class="block text-sm"><span class="mb-1 block font-medium">Nama</span><input bind:value={identity.name} class="min-h-11 w-full rounded-md border px-3 {errors.iname ? 'border-rose-400' : 'border-slate-300'}" />{#if errors.iname}<span class="text-xs text-rose-700">{errors.iname}</span>{/if}</label>
				{#if kind === "LEMBAGA"}<label class="block text-sm"><span class="mb-1 block font-medium">Jenis lembaga</span><select bind:value={identity.category} class="min-h-11 w-full rounded-md border border-slate-300 px-3"><option value="FORMAL">Sekolah formal</option><option value="PESANTREN">Pesantren / diniyah</option><option value="NON_FORMAL">Kursus / non-formal</option><option value="HIGHER_ED">Perguruan tinggi</option></select></label>{/if}
				<label class="block text-sm"><span class="mb-1 block font-medium">{kind === "YAYASAN" ? "Token lisensi Postren" : "Token Postren atau token integrasi Yayasan"}</span>
					<span class="flex gap-2"><input bind:value={identity.token} oninput={() => (identity = { ...identity, tokenState: "idle" })} placeholder={kind === "YAYASAN" ? "PSTR-XXXX-XXXX-XXXX" : "PSTR-… atau pyr_yayasan.or.id|…"} class="min-h-11 w-full rounded-md border px-3 font-mono {errors.token ? 'border-rose-400' : 'border-slate-300'}" /><Button loading={identity.tokenState === "checking"} onclick={checkToken}>Verifikasi</Button></span>
				</label>
				{#if identity.tokenState === "valid"}<Banner tone="success">Token valid{identity.token.startsWith("pyr_") ? " · terhubung ke Yayasan (afiliasi)" : ""}.</Banner>{:else if identity.tokenState === "invalid"}<Banner tone="danger">Token tidak dikenali (TOKEN_INVALID). Contoh valid: PSTR-1234-5678-9ABC atau pyr_alhikmah.or.id|rahasia.</Banner>{:else if errors.token}<p class="text-xs text-rose-700">{errors.token}</p>{/if}
			</div>
		{:else if step === 3}
			<h1 class="text-lg font-semibold">Pilih modul</h1>
			<p class="text-sm text-slate-600">Semua modul boleh dipakai; prasyarat ikut dipilih otomatis. Dapat diubah kapan saja di Katalog modul.</p>
			{#each ["core", "plugin"] as tier}
				<h2 class="mt-4 text-xs font-semibold tracking-wide text-slate-500 uppercase">{tier === "core" ? "Modul inti" : "Plugin"}</h2>
				<ul class="mt-2 grid gap-2 sm:grid-cols-2">{#each MODULES.filter((m) => (m.meta.tier === "core") === (tier === "core")) as m (m.code)}<li><label class="flex min-h-11 items-center gap-2 rounded-md border px-3 text-sm {modules.includes(m.code) ? 'border-teal-600 bg-teal-50' : 'border-slate-200'}"><input type="checkbox" class="size-4 accent-teal-700" checked={modules.includes(m.code)} onchange={() => toggle(m.code)} /><Icon name={m.icon} size={16} />{m.label}<span class="ml-auto text-[11px] text-slate-500">{m.categoryLabel}</span></label></li>{/each}</ul>
			{/each}
			{#if errors.modules}<p class="mt-2 text-sm text-rose-700">{errors.modules}</p>{/if}
		{:else if step === 4}
			<h1 class="text-lg font-semibold">Domain (opsional)</h1>
			<label class="mt-4 block text-sm"><span class="mb-1 block font-medium">Domain</span><input bind:value={domain} class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono" /></label>
			<p class="mt-2 text-sm text-slate-600">Panduan DNS (termasuk Cloudflare) tersedia di menu Domain setelah setup. Bisa dilewati.</p>
		{:else}
			<div class="text-center"><span class="mx-auto grid size-14 place-items-center rounded-full bg-emerald-50 text-emerald-700"><Icon name="check-circle" size={30} /></span><h1 class="mt-3 text-lg font-semibold">Ruang kerja siap</h1><p class="text-sm text-slate-600">{identity.name || "Ruang kerja"} · {modules.length} modul aktif.</p><div class="mt-4"><Button variant="primary" onclick={finish}>Masuk ke panel admin</Button></div></div>
		{/if}
		{#if step < 5}
			<div class="mt-6 flex justify-between"><Button icon="arrow-left" reason={step === 0 ? "Langkah pertama." : null} onclick={() => step--}>Kembali</Button><Button variant="primary" iconRight="arrow-right" onclick={next}>{step === 4 ? "Selesai" : "Lanjut"}</Button></div>
		{/if}
	</section>
	<p class="mt-3 text-xs text-slate-500">Setup demo tidak menghapus data contoh; pilihan modul dan jenis lembaga diterapkan ke panel admin. Kondisi aturan: <a class="text-teal-800 hover:underline" href="/demo/setup?ada=yayasan">Yayasan sudah ada</a> · <a class="text-teal-800 hover:underline" href="/demo/setup?ada=lembaga">lembaga sudah ada</a> · <a class="text-teal-800 hover:underline" href="/demo/setup">instans baru</a>.</p>
</div>
