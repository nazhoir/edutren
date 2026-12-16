<script lang="ts">
	import { page } from "$app/state";
	import { moduleByCode } from "../../../../../../../../lib/demo/modules/registry";
	import EntityForm from "../../../../../../../../lib/demo/pages/EntityForm.svelte";
	import NotFound from "../../../../../../../../lib/demo/pages/NotFound.svelte";

	const module = $derived(moduleByCode(page.params.code ?? ""));
	const view = $derived(module?.views.find((v) => v.key === page.params.view));
</script>

<svelte:head><title>Ubah {view?.singular ?? ""} · Postren (demo)</title></svelte:head>

{#if module && view}
	{#key `${module.code}/${view.key}/${page.params.id}`}<EntityForm {module} {view} id={page.params.id ?? ""} />{/key}
{:else}
	<NotFound what="Form" back="/demo/admin" />
{/if}
