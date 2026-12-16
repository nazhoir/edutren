<script lang="ts">
	import { page } from "$app/state";
	import Page from "../../../../../lib/demo/pages/guru/CourseDetail.svelte";
</script>

<svelte:head><title>Kelas daring · Guru · Postren (demo)</title></svelte:head>

{#key page.params.id}<Page id={page.params.id ?? ""} />{/key}
