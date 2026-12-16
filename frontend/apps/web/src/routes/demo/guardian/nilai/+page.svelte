<script lang="ts">
	import Page from "../../../../lib/demo/pages/siswa/Grades.svelte";
	import { wali } from "../../../../lib/demo/pages/wali/ctx.svelte";
</script>

<svelte:head><title>Nilai · Wali · Edutren (demo)</title></svelte:head>

{#key wali.currentId}<Page studentId={wali.currentId} home="/demo/guardian" />{/key}
