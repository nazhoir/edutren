<script lang="ts">
	import { page } from "$app/state";
	import { moduleByCode } from "../../../../../../lib/demo/modules/registry";
	import EntityList from "../../../../../../lib/demo/pages/EntityList.svelte";
	import NotFound from "../../../../../../lib/demo/pages/NotFound.svelte";
	import UnitGate from "../../../../../../lib/demo/pages/UnitGate.svelte";
	import { CUSTOM_VIEWS } from "../../../../../../lib/demo/views";

	const module = $derived(moduleByCode(page.params.code ?? ""));
	const view = $derived(module?.views.find((v) => v.key === page.params.view));
	const Custom = $derived(view?.custom ? CUSTOM_VIEWS[view.custom] : undefined);
</script>

<svelte:head><title>{view?.label ?? "Halaman"} · {module?.label ?? ""} · Edutren (demo)</title></svelte:head>

{#if module && view}
	<UnitGate units={view.units ?? module.units} what={view.label} module={module.code}>
		{#key `${module.code}/${view.key}`}
			{#if Custom}<Custom {module} {view} />{:else}<EntityList {module} {view} />{/if}
		{/key}
	</UnitGate>
{:else}
	<NotFound what="Halaman “{page.params.view}”" back={module ? `/demo/admin/modules/${module.code}` : "/demo/admin"} />
{/if}
