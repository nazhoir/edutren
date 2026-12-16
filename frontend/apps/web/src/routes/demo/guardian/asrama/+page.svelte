<script lang="ts">
	import Page from "../../../../lib/demo/pages/siswa/Boarding.svelte";
	import { wali } from "../../../../lib/demo/pages/wali/ctx.svelte";
</script>

<svelte:head><title>Asrama · Wali · Edutren (demo)</title></svelte:head>

{#key wali.currentId}<Page studentId={wali.currentId} home="/demo/guardian" requester="WALI" />{/key}
