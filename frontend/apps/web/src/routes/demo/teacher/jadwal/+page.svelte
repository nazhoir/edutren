<script lang="ts">
	import Schedule from "../../../../lib/demo/pages/guru/Schedule.svelte";
	import Teaching from "../../../../lib/demo/pages/guru/Teaching.svelte";
	import { demo } from "../../../../lib/demo/state/demo.svelte";
</script>

<svelte:head><title>Jadwal · Guru · Edutren (demo)</title></svelte:head>

{#if demo.institution === "NON_FORMAL"}<Teaching kind="schedule" />{:else}<Schedule />{/if}
