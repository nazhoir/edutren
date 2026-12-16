<script lang="ts">
	import Page from "../../../../lib/demo/pages/siswa/Attendance.svelte";
	import { wali } from "../../../../lib/demo/pages/wali/ctx.svelte";
</script>

<svelte:head><title>Kehadiran · Wali · Postren (demo)</title></svelte:head>

{#key wali.currentId}<Page studentId={wali.currentId} home="/demo/guardian" title="Kehadiran {String(wali.current?.full_name ?? '').split(' ')[0]}" />{/key}
