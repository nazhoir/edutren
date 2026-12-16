<script lang="ts">
	import { page } from "$app/state";
	import Page from "../../../../../lib/demo/pages/siswa/ExamRoom.svelte";
</script>

<svelte:head><title>Ruang ujian · Siswa · Edutren (demo)</title></svelte:head>

{#key page.params.id}<Page id={page.params.id ?? ""} />{/key}
