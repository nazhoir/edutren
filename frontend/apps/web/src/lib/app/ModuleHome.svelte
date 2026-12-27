<script lang="ts">
// Module home: a module summary + a card for every screen, grouped by submenu.

import { session } from "#lib";
import { homeCrumb, managesWorkspace, sessionNavInput } from "./shell/sessionNav";
import type { ViewConfig } from "../modules/index";
import { moduleByCode } from "../modules/index";
import { Button, EmptyState, Icon, PageHeader } from "../shared/ui/index";
import { readEndpointForTable } from "./adapter";
import { routeAllows } from "./capabilities";
import { isSummaryScreen } from "./customScreens";
import { liveViewLabel, openViews } from "./shell/liveNav";
import ServerModuleView from "./data/ServerModuleView.svelte";
import { viewHref } from "./viewSlugs";
import WorkflowGuide from "./shell/WorkflowGuide.svelte";
import { guidesForModule } from "./shell/workflows";

let { code }: { code: string } = $props();

const mod = $derived(moduleByCode(code));
const category = $derived(session.activeContext?.institution_category ?? null);
const views = $derived(mod ? openViews(sessionNavInput(), mod) : []);
/**
 * Does the screen have a real list endpoint? The module's direct route or the generic
 * `/api/v1/rows` path are both valid; both are detected from the backend route map.
 */
function available(view: ViewConfig): boolean {
	const base = readEndpointForTable(view.table, view.module ?? code);
	return Boolean(base && routeAllows(base, "get"));
}
const guides = $derived(
	guidesForModule(code, {
		...sessionNavInput(),
		foundationId: session.activeContext?.foundation_id,
	}),
);
const groups = $derived.by(() => {
	const map = new Map<string, ViewConfig[]>();
	for (const view of views) {
		const key = view.group ?? "Menu";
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
		crumbs={[homeCrumb(), { label: mod.label }]}
	>
		{#snippet actions()}
			{#if managesWorkspace()}<Button href="/apps" icon="box">Katalog modul</Button>{/if}
		{/snippet}
	</PageHeader>

	<div class="space-y-6">
		{#if groups.length === 0}
			<EmptyState
				icon="lock"
				title="Bukan bagian pekerjaan Anda"
				description="Peran Anda di ruang kerja ini tidak memakai modul {mod.label}. Minta admin menambah peran bila Anda memerlukannya."
			/>
		{/if}
		{#if guides.length}
			<section>
				<h2 class="mb-2 text-xs font-semibold tracking-wide text-slate-500 uppercase">Alur kerja</h2>
				<div class="space-y-2">
					{#each guides as guide (guide.key)}<WorkflowGuide {guide} />{/each}
				</div>
			</section>
		{/if}
		{#each groups as [group, items] (group)}
			<section>
				<h2 class="mb-2 text-xs font-semibold tracking-wide text-slate-500 uppercase">{group}</h2>
				<div class="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
					{#each items as view (view.key)}
						<a
							href={viewHref(code, view.key)}
							class="group flex items-center gap-3 rounded-lg border border-slate-200 bg-white p-4 transition-colors hover:border-teal-300"
						>
							<span class="grid size-10 shrink-0 place-items-center rounded-lg bg-teal-50 text-teal-800">
								<Icon name={view.icon ?? mod.icon} size={19} />
							</span>
							<span class="min-w-0 flex-1">
								<span class="block text-sm font-semibold text-slate-900 group-hover:text-teal-800">
									{liveViewLabel(view, category)}
								</span>
								{#if !available(view)}
									<span class="block text-xs text-slate-600">Belum tersambung ke data</span>
								{:else if isSummaryScreen(view)}
									<span class="block text-xs text-slate-600">Ringkasan, hanya untuk dilihat</span>
								{/if}
							</span>
							<Icon name="chevron-right" size={16} class="text-slate-400" />
						</a>
					{/each}
				</div>
			</section>
		{/each}
	</div>
{/if}
