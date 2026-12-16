<script lang="ts">
	import Page from "../../../../lib/demo/pages/siswa/Wallet.svelte";
	import { wali } from "../../../../lib/demo/pages/wali/ctx.svelte";
</script>

<svelte:head><title>Dompet anak · Wali · Edutren (demo)</title></svelte:head>

{#key wali.currentId}<Page studentId={wali.currentId} mode="wali" home="/demo/guardian" />{/key}
