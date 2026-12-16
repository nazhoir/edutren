<script lang="ts">
	import { page } from "$app/state";
	import { moduleByCode } from "../../../../../../../lib/demo/modules/registry";
	import EntityForm from "../../../../../../../lib/demo/pages/EntityForm.svelte";
	import NotFound from "../../../../../../../lib/demo/pages/NotFound.svelte";

	const module = $derived(moduleByCode(page.params.code ?? ""));
	const view = $derived(module?.views.find((v) => v.key === page.params.view));
</script>

<svelte:head><title>Tambah {view?.singular ?? ""} · Edutren (demo)</title></svelte:head>

{#if module && view}
	{#key `${module.code}/${view.key}`}<EntityForm {module} {view} />{/key}
{:else}
	<NotFound what="Form" back="/demo/admin" />
{/if}
