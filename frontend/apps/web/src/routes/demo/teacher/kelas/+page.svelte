<script lang="ts">
	import Classes from "../../../../lib/demo/pages/guru/Classes.svelte";
	import Teaching from "../../../../lib/demo/pages/guru/Teaching.svelte";
	import { demo } from "../../../../lib/demo/state/demo.svelte";
</script>

<svelte:head><title>Kelas · Guru · Edutren (demo)</title></svelte:head>

{#if demo.institution === "HIGHER_ED" || demo.institution === "NON_FORMAL"}<Teaching kind="classes" />{:else}<Classes />{/if}
