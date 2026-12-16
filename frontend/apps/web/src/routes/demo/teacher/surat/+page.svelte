<script lang="ts">
	import { db } from "../../../../lib/demo/data/db.svelte";
	import LetterRequests from "../../../../lib/demo/pages/shared/LetterRequests.svelte";
	import { demo } from "../../../../lib/demo/state/demo.svelte";

	const me = $derived(db.get("mod_employees", db.persona.teacherEmployeeId));
</script>

<svelte:head><title>Ajuan surat · Guru · Edutren (demo)</title></svelte:head>

{#key demo.activeUnitFor("guru")}
	<LetterRequests kind="GURU" requesterName={String(me?.full_name ?? "")} unitId={demo.activeUnitFor("guru")} crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Ajuan surat" }]} />
{/key}
