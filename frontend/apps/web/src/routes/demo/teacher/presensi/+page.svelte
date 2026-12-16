<script lang="ts">
	import { page } from "$app/state";
	import TakeAttendance from "../../../../lib/demo/pages/guru/TakeAttendance.svelte";
	import Teaching from "../../../../lib/demo/pages/guru/Teaching.svelte";
	import { demo } from "../../../../lib/demo/state/demo.svelte";

	const lecture = $derived(demo.institution === "HIGHER_ED" && !page.url.searchParams.get("jadwal"));
</script>

<svelte:head><title>Presensi · Guru · Edutren (demo)</title></svelte:head>

{#if demo.institution === "NON_FORMAL" || lecture}<Teaching kind="attendance" />{:else}<TakeAttendance />{/if}
