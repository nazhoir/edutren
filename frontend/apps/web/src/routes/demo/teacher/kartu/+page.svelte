<script lang="ts">
	import Page from "../../../../lib/demo/pages/shared/Ecard.svelte";
	import { db } from "../../../../lib/demo/data/db.svelte";
</script>

<svelte:head><title>Kartu digital · Guru · Postren (demo)</title></svelte:head>

<Page holderId={db.persona.teacherEmployeeId} home="/demo/teacher" role="Pegawai" idLabel="NUPTK {db.get('mod_employees', db.persona.teacherEmployeeId)?.nuptk}" />
