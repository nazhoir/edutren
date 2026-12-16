<script lang="ts">
	import Page from "../../../../lib/demo/pages/shared/Profile.svelte";
	import { db } from "../../../../lib/demo/data/db.svelte";
	import { demo } from "../../../../lib/demo/state/demo.svelte";
</script>

<svelte:head><title>Profil · Siswa · Postren (demo)</title></svelte:head>

<Page userId={db.persona.studentUserId} home="/demo/student" roleLabel={demo.terms.student} />
