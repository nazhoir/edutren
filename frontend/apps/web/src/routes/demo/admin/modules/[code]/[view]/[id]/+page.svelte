<script lang="ts">
	import { page } from "$app/state";
	import { moduleByCode } from "../../../../../../../lib/demo/modules/registry";
	import EntityDetail from "../../../../../../../lib/demo/pages/EntityDetail.svelte";
	import NotFound from "../../../../../../../lib/demo/pages/NotFound.svelte";

	const module = $derived(moduleByCode(page.params.code ?? ""));
	const view = $derived(module?.views.find((v) => v.key === page.params.view));
</script>

<svelte:head><title>Detail {view?.singular ?? ""} · Edutren (demo)</title></svelte:head>

{#if module && view}
	{#key `${module.code}/${view.key}/${page.params.id}`}<EntityDetail {module} {view} id={page.params.id ?? ""} />{/key}
{:else}
	<NotFound what="Data" back="/demo/admin" />
{/if}
