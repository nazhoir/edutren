<script lang="ts">
	import Page from "../../../../lib/demo/pages/shared/Profile.svelte";
	import { db } from "../../../../lib/demo/data/db.svelte";
</script>

<svelte:head><title>Profil · Guru · Edutren (demo)</title></svelte:head>

<Page userId={db.persona.teacherUserId} home="/demo/teacher" roleLabel="Guru · wali kelas X-1" />
