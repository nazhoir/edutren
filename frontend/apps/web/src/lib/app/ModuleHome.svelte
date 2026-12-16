<script lang="ts">
	// Beranda modul: ringkasan modul + kartu setiap layar, dikelompokkan sesuai submenu.
	import { moduleByCode } from "../demo/modules/registry";
	import type { ViewConfig } from "../demo/modules/types";
	import Button from "../demo/ui/Button.svelte";
	import EmptyState from "../demo/ui/EmptyState.svelte";
	import Icon from "../demo/ui/Icon.svelte";
	import PageHeader from "../demo/ui/PageHeader.svelte";
	import { readEndpointForTable } from "./adapter";
	import { routeAllows } from "./capabilities";
	import { liveViewLabel } from "./liveNav";
	import { session } from "#lib";

	let { code }: { code: string } = $props();

	const mod = $derived(moduleByCode(code));
	const category = $derived(session.activeContext?.institution_category ?? null);
	const views = $derived((mod?.views ?? []).filter((v) => !v.hidden));
	/**
	 * Layar punya endpoint daftar nyata? Rute langsung modul atau jalur generik
	 * `/api/v1/rows` sama-sama sah; keduanya dideteksi dari peta rute backend.
	 */
	function available(view: ViewConfig): boolean {
		const base = readEndpointForTable(view.table, view.module ?? code);
		return Boolean(base && routeAllows(base, "get"));
	}
	const groups = $derived.by(() => {
		const map = new Map<string, ViewConfig[]>();
		for (const view of views) {
			const key = view.group ?? "Layar modul";
			map.set(key, [...(map.get(key) ?? []), view]);
		}
		return [...map.entries()];
	});
</script>

<svelte:head>
	<title>{mod?.label ?? "Modul"} · Postren</title>
</svelte:head>

{#if !mod}
	<EmptyState title="Modul tidak ditemukan" description={`Kode modul '${code}' belum terdaftar.`} />
{:else}
	<PageHeader
		title={mod.label}
		description={mod.description}
		icon={mod.icon}
		crumbs={[{ label: "Admin", href: "/" }, { label: mod.label }]}
	>
		{#snippet meta()}
			<span class="rounded-full bg-slate-100 px-2 py-0.5 text-xs text-slate-700">
				{mod.meta.tier === "core" ? "Modul inti" : "Plugin"} · {mod.categoryLabel}
			</span>
			<span class="rounded-full bg-slate-100 px-2 py-0.5 text-xs text-slate-700">
				{mod.meta.routeCount} endpoint · {mod.meta.tables.length} tabel
			</span>
		{/snippet}
		{#snippet actions()}
			<Button href="/apps" icon="box">Katalog modul</Button>
		{/snippet}
	</PageHeader>

	<div class="space-y-6">
		{#each groups as [group, items] (group)}
			<section>
				<h2 class="mb-2 text-xs font-semibold tracking-wide text-slate-500 uppercase">{group}</h2>
				<div class="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
					{#each items as view (view.key)}
						<a
							href={`/modules/${code}/${view.key}`}
							class="group flex items-start gap-3 rounded-xl border border-slate-200 bg-white p-4 transition-colors hover:border-teal-300"
						>
							<span class="grid size-10 shrink-0 place-items-center rounded-lg bg-teal-50 text-teal-800">
								<Icon name={view.icon ?? mod.icon} size={19} />
							</span>
							<span class="min-w-0 flex-1">
								<span class="block font-semibold text-slate-900 group-hover:text-teal-800">
									{liveViewLabel(view, category)}
								</span>
								<span class="block text-xs text-slate-500">
									{#if !available(view)}
										Belum tersambung ke data
									{:else if view.custom || view.readonly}
										Ringkasan data (hanya baca)
									{:else}
										Kelola {view.singular.toLowerCase()}
									{/if}
								</span>
							</span>
							<Icon name="chevron-right" size={16} class="mt-1 text-slate-400" />
						</a>
					{/each}
				</div>
			</section>
		{/each}
	</div>
{/if}
