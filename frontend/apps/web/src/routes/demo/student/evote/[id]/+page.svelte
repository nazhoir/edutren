<script lang="ts">
	import { page } from "$app/state";
	import Page from "../../../../../lib/demo/pages/siswa/VotingBooth.svelte";
</script>

<svelte:head><title>Bilik suara · Siswa · Postren (demo)</title></svelte:head>

{#key page.params.id}<Page id={page.params.id ?? ""} />{/key}
