<script lang="ts">
	// Sekolah: izin tidak masuk (sakit/izin). Pondok: izin pulang/keluar/berobat lewat perizinan asrama.
	import Boarding from "../../../../lib/demo/pages/siswa/Boarding.svelte";
	import Page from "../../../../lib/demo/pages/wali/Permits.svelte";
	import { wali } from "../../../../lib/demo/pages/wali/ctx.svelte";
</script>

<svelte:head><title>Izin · Wali · Postren (demo)</title></svelte:head>

{#key wali.currentId}
	{#if wali.category === "PESANTREN"}<Boarding studentId={wali.currentId} home="/demo/guardian" requester="WALI" initialTab="izin" />{:else}<Page />{/if}
{/key}
