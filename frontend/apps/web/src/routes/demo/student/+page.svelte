<script lang="ts">
	import Home from "../../../lib/demo/pages/siswa/Home.svelte";
	import HomeOther from "../../../lib/demo/pages/siswa/HomeOther.svelte";
	import { demo } from "../../../lib/demo/state/demo.svelte";
</script>

<svelte:head><title>Beranda · Portal · Postren (demo)</title></svelte:head>

{#if demo.institution === "FORMAL"}<Home />{:else}<HomeOther />{/if}
