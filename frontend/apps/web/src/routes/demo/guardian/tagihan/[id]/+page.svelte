<script lang="ts">
	import { page } from "$app/state";
	import Page from "../../../../../lib/demo/pages/wali/InvoiceDetail.svelte";
</script>

<svelte:head><title>Detail tagihan · Wali · Postren (demo)</title></svelte:head>

{#key page.params.id}<Page id={page.params.id ?? ""} />{/key}
