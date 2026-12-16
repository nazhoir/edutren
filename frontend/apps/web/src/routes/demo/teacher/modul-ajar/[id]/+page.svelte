<script lang="ts">
	import { page } from "$app/state";
	import Page from "../../../../../lib/demo/pages/guru/TeachingModuleDetail.svelte";
</script>

<svelte:head><title>Modul ajar · Guru · Edutren (demo)</title></svelte:head>

{#key page.params.id}<Page id={page.params.id ?? ""} />{/key}
