<script lang="ts">
	import { page } from "$app/state";
	import Page from "../../../../../lib/demo/pages/admin/UserDetail.svelte";
</script>

<svelte:head><title>Detail pengguna · Admin · Edutren (demo)</title></svelte:head>

{#key page.params.id}<Page id={page.params.id ?? ""} />{/key}
