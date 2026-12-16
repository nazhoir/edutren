<script lang="ts">
	import { enumLabel, toneOf } from "../core/labels";
	import { db } from "../data/db.svelte";
	import { enumValues } from "../data/schema";
	import { scoped } from "../data/scope";
	import { statusField } from "../data/workflows";
	import { moduleByCode, prerequisites, type RegisteredModule, viewAvailableIn, viewLabel } from "../modules/registry";
	import { demo } from "../state/demo.svelte";
	import { ApiError, createQuery } from "../state/query.svelte";
	import Banner from "../ui/Banner.svelte";
	import Button from "../ui/Button.svelte";
	import Icon from "../ui/Icon.svelte";
	import PageHeader from "../ui/PageHeader.svelte";
	import QueryView from "../ui/QueryView.svelte";
	import StatusBadge from "../ui/StatusBadge.svelte";
	import Timeline from "../ui/Timeline.svelte";
	import { BAR } from "../ui/tone";

	interface Props {
		module: RegisteredModule;
	}

	const { module }: Props = $props();

	const query = createQuery(() => {
		if (!demo.isActive(module.code)) throw new ApiError(403, "MODULE_NOT_ACTIVE", `Modul ${module.label} belum dipasang di ruang kerja ini.`);
		// Hanya layar yang berlaku di jenis lembaga aktif; angka dihitung dari data lembaga aktif.
		const views = module.views.filter((v) => !v.hidden && viewAvailableIn(v, demo.activeUnitId) && demo.canFeature(v, "view"));
		if (views.length === 0) throw new ApiError(403, "PERMISSION_DENIED", `Peran ${demo.roleLabel} tidak memiliki izin membuka modul ${module.label}.`);
		return views.map((v) => {
			const field = v.custom ? undefined : statusField(v.table);
			const rows = scoped(v.table);
			const counts = field ? enumValues(v.table, field).map((s) => ({ status: s, count: rows.filter((r) => r[field] === s).length })) : [];
			return { view: v, total: rows.length, counts };
		});
	});
	const deps = $derived(prerequisites(module.code));
	const logs = $derived(db.where("core_audit_logs", (l) => l.module_code === module.code));
</script>

<PageHeader title={module.label} description={module.description} icon={module.icon} crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label }]}>
	{#snippet meta()}
		<span class="rounded-full bg-slate-100 px-2 py-0.5 text-xs text-slate-700">{module.meta.tier === "core" ? "Modul inti" : "Plugin"} · {module.categoryLabel}</span>
		<span class="rounded-full bg-slate-100 px-2 py-0.5 text-xs text-slate-700">{module.meta.routeCount} endpoint · {module.meta.tables.length} tabel</span>
		{#if deps.length}<span class="text-xs text-slate-500">Prasyarat: {deps.map((d) => moduleByCode(d)?.label ?? d).join(", ")}</span>{/if}
	{/snippet}
	{#snippet actions()}
		<Button href="/demo/admin/catalog" icon="box">Katalog modul</Button>
	{/snippet}
</PageHeader>

<QueryView {query} skeleton="cards">
	{#snippet children(items)}
		<div class="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
			{#each items as item (item.view.key)}
				<a href="/demo/admin/modules/{module.code}/{item.view.key}" class="group flex flex-col rounded-lg border border-slate-200 bg-white p-4 transition-colors hover:border-teal-300">
					<div class="flex items-start gap-3">
						<span class="grid size-10 place-items-center rounded-lg bg-teal-50 text-teal-800"><Icon name={item.view.icon ?? module.icon} size={19} /></span>
						<div class="min-w-0 flex-1">
							<p class="font-semibold text-slate-900 group-hover:text-teal-800">{viewLabel(item.view, demo.activeUnitId)}</p>
							<p class="text-xs text-slate-500">{item.view.custom ? "Layar khusus" : `${item.total} data`}{item.view.group ? ` · ${item.view.group}` : ""}</p>
						</div>
						<Icon name="chevron-right" size={16} class="text-slate-400" />
					</div>
					{#if item.counts.length && item.total}
						<div class="mt-3 flex h-2 overflow-hidden rounded-full bg-slate-100" aria-hidden="true">
							{#each item.counts as c}{#if c.count}<span class={BAR[toneOf(c.status)]} style="width: {(c.count / item.total) * 100}%"></span>{/if}{/each}
						</div>
						<ul class="mt-2 flex flex-wrap gap-1.5" aria-label="Jumlah per status">
							{#each item.counts.filter((c) => c.count) as c}<li><StatusBadge value={c.status} label="{enumLabel(c.status)} {c.count}" /></li>{/each}
						</ul>
					{/if}
				</a>
			{/each}
		</div>
		<section class="mt-6 rounded-lg border border-slate-200 bg-white p-4 sm:p-5">
			<h2 class="mb-3 text-sm font-semibold text-slate-900">Aktivitas terbaru modul</h2>
			<Timeline rows={logs} limit={8} />
		</section>
		{#if module.meta.roles.length}
			<div class="mt-4"><Banner tone="info" title="Peran milik modul">{module.meta.roles.map((r) => r.label).join(", ")} — hanya tersedia saat modul ini aktif.</Banner></div>
		{/if}
	{/snippet}
</QueryView>
