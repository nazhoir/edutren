<script lang="ts">
	import Page from "../../../../lib/demo/pages/shared/Profile.svelte";
	import { db } from "../../../../lib/demo/data/db.svelte";
</script>

<svelte:head><title>Profil · Wali · Edutren (demo)</title></svelte:head>

<Page userId={db.persona.guardianUserId} home="/demo/guardian" roleLabel="Wali murid" />
