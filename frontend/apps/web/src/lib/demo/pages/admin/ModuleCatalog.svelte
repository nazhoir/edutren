<script lang="ts">
	// Katalog modul: kelompok Inti lalu Plugin, urut kategori. Semua modul boleh dipasang (keputusan
	// pemilik 2026-12-11); prasyarat ikut terpasang; menonaktifkan prasyarat ditolak (BR-MOD-02).
	import { dependents, MODULES, moduleAvailableIn, moduleByCode, prerequisites, type RegisteredModule, unitsUsing } from "../../modules/registry";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";

	let tab = $state("all");
	let q = $state("");
	let confirm = $state<{ module: RegisteredModule; enable: boolean; extra: string[] } | null>(null);
	let restartNeeded = $state(false);

	const query = createQuery(() => {
		if (!demo.can("MANAGE")) throw new ApiError(403, "PERMISSION_DENIED", "Katalog modul memerlukan izin MANAGE.");
		const term = q.trim().toLowerCase();
		return MODULES.filter((m) => (tab === "all" || (tab === "on" ? demo.isActive(m.code) : !demo.isActive(m.code))) && (!term || `${m.label} ${m.description} ${m.meta.name}`.toLowerCase().includes(term)));
	});

	function ask(m: RegisteredModule) {
		const enable = !demo.isActive(m.code);
		const extra = enable ? prerequisites(m.code).filter((d) => !demo.isActive(d)) : dependents(m.code).filter((d) => demo.isActive(d));
		confirm = { module: m, enable, extra };
	}

	async function apply() {
		if (!confirm) return;
		const { module: m, enable, extra } = confirm;
		const res = await perform(() => {
			if (!enable && extra.length) throw new Error(`MODULE_HAS_ACTIVE_DEPENDENTS|${m.label} masih dibutuhkan ${extra.map((d) => moduleByCode(d)?.label).join(", ")}. Nonaktifkan modul tersebut lebih dulu.`);
			if (enable) for (const code of [...extra, m.code]) demo.active.add(code);
			else demo.active.delete(m.code);
			demo.persist();
			return enable;
		}, { success: (on) => (on ? `${m.label} dipasang${extra.length ? ` bersama ${extra.length} prasyarat` : ""}.` : `${m.label} dinonaktifkan; data tetap tersimpan.`) });
		confirm = null;
		if (res.ok) restartNeeded = true;
	}

	function groups(list: RegisteredModule[]) {
		const out: { title: string; items: RegisteredModule[] }[] = [];
		for (const m of list) {
			const title = `${m.meta.tier === "core" ? "Modul inti" : "Plugin"} · ${m.categoryLabel}`;
			const g = out.find((x) => x.title === title) ?? out[out.push({ title, items: [] }) - 1];
			g?.items.push(m);
		}
		return out;
	}
</script>

<PageHeader title="Katalog modul" description="{demo.active.size} dari {MODULES.length} modul aktif. Modul nonaktif tidak tampil di menu dan perannya tidak dapat diberikan." icon="box" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: "Katalog modul" }]} />

{#if restartNeeded}<div class="mb-4"><Banner tone="info" title="Perubahan berlaku setelah restart (mode sidecar)">Binary modul diunduh dan diverifikasi SHA-256. <button type="button" class="font-medium underline" onclick={() => { restartNeeded = false; demo.toast("Layanan dimulai ulang", "success", "systemctl restart postren selesai (simulasi)."); }}>Restart sekarang</button></Banner></div>{/if}

<div class="mb-3 flex flex-wrap items-center gap-2">
	<div class="relative min-w-60 flex-1"><Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" /><input type="search" bind:value={q} placeholder="Cari modul" aria-label="Cari modul" class="min-h-11 w-full rounded-md border border-slate-300 py-2 pr-3 pl-9 text-sm" /></div>
</div>
<Tabs tabs={[{ key: "all", label: "Semua", count: MODULES.length }, { key: "on", label: "Terpasang", count: demo.active.size }, { key: "off", label: "Belum dipasang", count: MODULES.length - demo.active.size }]} active={tab} onChange={(k) => (tab = k)} />

<QueryView {query} skeleton="cards" emptyTitle="Tidak ada modul" emptyDescription="Tidak ada modul yang cocok.">
	{#snippet children(list)}
		{#each groups(list) as g (g.title)}
			<h2 class="mt-5 mb-2 text-xs font-semibold tracking-wide text-slate-500 uppercase first:mt-0">{g.title}</h2>
			<ul class="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
				{#each g.items as m (m.code)}
					{@const on = demo.isActive(m.code)}
					{@const deps = prerequisites(m.code)}
					{@const here = moduleAvailableIn(m, demo.activeUnitId)}
					<li class="flex flex-col rounded-lg border bg-white p-4 {on ? 'border-slate-200' : 'border-dashed border-slate-300'}">
						<div class="flex items-start gap-3">
							<span class="grid size-10 place-items-center rounded-lg {on ? 'bg-teal-50 text-teal-800' : 'bg-slate-100 text-slate-500'}"><Icon name={m.icon} size={19} /></span>
							<div class="min-w-0 flex-1"><p class="font-semibold text-slate-900">{m.label}</p><p class="text-xs text-slate-500">{m.meta.tier === "core" ? "Inti" : "Plugin"} · {m.views.filter((v) => !v.hidden).length} layar · {m.meta.routeCount} endpoint</p></div>
							<StatusBadge value={on ? "INSTALLED" : "NOT_INSTALLED"} />
						</div>
						<p class="mt-2 flex-1 text-sm text-slate-600">{m.description}</p>
						{#if deps.length}<p class="mt-2 text-xs text-slate-500">Prasyarat: {deps.map((d) => `${moduleByCode(d)?.label}${demo.isActive(d) ? " ✓" : ""}`).join(", ")}</p>{/if}
						{#if m.meta.roles.length}<p class="mt-1 text-xs text-slate-500">Peran: {m.meta.roles.map((r) => r.label).join(", ")}</p>{/if}
						{#if !here}<p class="mt-1 text-xs text-amber-800">Tidak dipakai di {demo.unitName}; berlaku untuk {unitsUsing(m.units).map((u) => u.short).join(", ")}.</p>{/if}
						<div class="mt-3 flex gap-2">
							{#if on && here}<Button size="sm" href="/demo/admin/modules/{m.code}">Buka</Button>{/if}
							<Button size="sm" variant={on ? "danger" : "primary"} onclick={() => ask(m)}>{on ? "Nonaktifkan" : "Pasang"}</Button>
						</div>
					</li>
				{/each}
			</ul>
		{/each}
	{/snippet}
</QueryView>

<Dialog open={!!confirm} title={confirm ? `${confirm.enable ? "Pasang" : "Nonaktifkan"} ${confirm.module.label}?` : ""} size="sm" onClose={() => (confirm = null)}>
	{#if confirm}
		{#if confirm.enable}
			<p class="text-sm text-slate-700">Menu, layar, dan peran modul ini akan tersedia.</p>
			{#if confirm.extra.length}<div class="mt-3"><Banner tone="info" title="Prasyarat ikut dipasang">{confirm.extra.map((d) => moduleByCode(d)?.label).join(", ")}</Banner></div>{/if}
		{:else if confirm.extra.length}
			<Banner tone="danger" title="Tidak dapat dinonaktifkan">Masih dibutuhkan oleh modul aktif: {confirm.extra.map((d) => moduleByCode(d)?.label).join(", ")} (MODULE_HAS_ACTIVE_DEPENDENTS).</Banner>
		{:else}
			<p class="text-sm text-slate-700">Menu dan peran modul disembunyikan. Data tetap tersimpan dan kembali saat modul dipasang ulang.</p>
		{/if}
	{/if}
	{#snippet footer()}
		<Button onclick={() => (confirm = null)}>Batal</Button>
		<Button variant={confirm?.enable ? "primary" : "danger"} reason={confirm && !confirm.enable && confirm.extra.length ? "Nonaktifkan modul yang bergantung lebih dulu." : null} onclick={apply}>{confirm?.enable ? "Pasang" : "Nonaktifkan"}</Button>
	{/snippet}
</Dialog>
