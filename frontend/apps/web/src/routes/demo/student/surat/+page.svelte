<script lang="ts">
	import { db } from "../../../../lib/demo/data/db.svelte";
	import LetterRequests from "../../../../lib/demo/pages/shared/LetterRequests.svelte";
	import { demo } from "../../../../lib/demo/state/demo.svelte";

	const me = $derived(db.get("mod_students", db.persona.studentId));
</script>

<svelte:head><title>Ajuan surat · Portal · Postren (demo)</title></svelte:head>

<LetterRequests kind="SISWA" requesterName={String(me?.full_name ?? "")} studentId={db.persona.studentId} unitId={demo.activeUnitFor("siswa")} crumbs={[{ label: "Beranda", href: "/demo/student" }, { label: "Ajuan surat" }]} />
