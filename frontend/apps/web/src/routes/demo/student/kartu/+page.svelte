<script lang="ts">
	import Page from "../../../../lib/demo/pages/shared/Ecard.svelte";
	import { db } from "../../../../lib/demo/data/db.svelte";
	import { demo } from "../../../../lib/demo/state/demo.svelte";
</script>

<svelte:head><title>Kartu digital · Siswa · Postren (demo)</title></svelte:head>

<Page holderId={db.persona.studentId} home="/demo/student" role={demo.terms.student} idLabel="NIS {db.get('mod_students', db.persona.studentId)?.nis} · NISN {db.get('mod_students', db.persona.studentId)?.nisn}" />
