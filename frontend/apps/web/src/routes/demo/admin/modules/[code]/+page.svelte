<script lang="ts">
	import { page } from "$app/state";
	import { moduleByCode } from "../../../../../lib/demo/modules/registry";
	import ModuleHome from "../../../../../lib/demo/pages/ModuleHome.svelte";
	import NotFound from "../../../../../lib/demo/pages/NotFound.svelte";
	import UnitGate from "../../../../../lib/demo/pages/UnitGate.svelte";

	const module = $derived(moduleByCode(page.params.code ?? ""));
</script>

<svelte:head><title>{module?.label ?? "Modul"} · Postren (demo)</title></svelte:head>

{#if module}
	<UnitGate units={module.units} what="Modul {module.label}" module={module.code}>
		{#key module.code}<ModuleHome {module} />{/key}
	</UnitGate>
{:else}
	<NotFound what="Modul “{page.params.code}”" back="/demo/admin/catalog" />
{/if}
