<script lang="ts">
	import Page from "../../../../lib/demo/pages/wali/Invoices.svelte";
	import { wali } from "../../../../lib/demo/pages/wali/ctx.svelte";
</script>

<svelte:head><title>Tagihan · Wali · Edutren (demo)</title></svelte:head>

{#key wali.currentId}<Page />{/key}
