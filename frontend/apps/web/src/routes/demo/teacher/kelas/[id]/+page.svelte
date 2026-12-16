<script lang="ts">
	import { page } from "$app/state";
	import Page from "../../../../../lib/demo/pages/guru/ClassDetail.svelte";
</script>

<svelte:head><title>Kelas · Guru · Edutren (demo)</title></svelte:head>

{#key page.params.id}<Page id={page.params.id ?? ""} />{/key}
