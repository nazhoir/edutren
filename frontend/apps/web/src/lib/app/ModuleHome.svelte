<script lang="ts">
// Module home: a module summary + a card for every screen, grouped by submenu.

import { session } from "#lib";
import type { ViewConfig } from "../shared/modules/index";
import { moduleByCode } from "../shared/modules/index";
import { Button, EmptyState, Icon, PageHeader } from "../shared/ui/index";
import { readEndpointForTable } from "./adapter";
import { routeAllows, tableModule } from "./capabilities";
import { isSummaryScreen } from "./customScreens";
import { liveViewLabel, viewAllowedInContext } from "./liveNav";
import ServerModuleView from "./ServerModuleView.svelte";
import { viewHref } from "./viewSlugs";

let { code }: { code: string } = $props();

const mod = $derived(moduleByCode(code));
const category = $derived(session.activeContext?.institution_category ?? null);
const scopeType = $derived(session.activeContext?.scope_type ?? null);
/**
 * A screen is hidden when its table belongs to another module that is not installed: the menu
 * must not offer a page whose API will certainly answer 403.
 */
const ownedByActiveModule = (view: ViewConfig): boolean => {
	const owner = tableModule(view.table);
	return !owner || session.enabledModules.includes(owner);
};
const views = $derived(
	(mod?.views ?? []).filter(
		(v) =>
			!v.hidden &&
			ownedByActiveModule(v) &&
			viewAllowedInContext(v, category, scopeType),
	),
);
/**
 * Does the screen have a real list endpoint? The module's direct route or the generic
 * `/api/v1/rows` path are both valid; both are detected from the backend route map.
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
	<title>{mod?.label ?? "Modul"} · Edutren</title>
</svelte:head>

{#if !mod}
	<!-- Module without local screen configuration (package): menu and pages from the manifest. -->
	<ServerModuleView {code} />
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
							href={viewHref(code, view.key)}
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
									{:else if isSummaryScreen(view)}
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
