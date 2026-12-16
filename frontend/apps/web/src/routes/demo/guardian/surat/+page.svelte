<script lang="ts">
	import { db } from "../../../../lib/demo/data/db.svelte";
	import LetterRequests from "../../../../lib/demo/pages/shared/LetterRequests.svelte";
	import { wali } from "../../../../lib/demo/pages/wali/ctx.svelte";

	const guardian = $derived(db.get("core_persons", db.persona.guardianPersonId));
</script>

<svelte:head><title>Ajuan surat · Wali · Postren (demo)</title></svelte:head>

{#key wali.currentId}<LetterRequests kind="WALI" requesterName={String(guardian?.full_name ?? "Wali")} studentId={wali.currentId} unitId={wali.unitId} crumbs={[{ label: "Beranda", href: "/demo/guardian" }, { label: "Ajuan surat" }]} />{/key}
