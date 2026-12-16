<script lang="ts">
	import Page from "../../../../lib/demo/pages/shared/Profile.svelte";
	import { db } from "../../../../lib/demo/data/db.svelte";
	import { demo } from "../../../../lib/demo/state/demo.svelte";
</script>

<svelte:head><title>Profil · Admin · Edutren (demo)</title></svelte:head>

<Page userId={db.persona.adminUserId} home="/demo/admin" roleLabel={demo.roleLabel} />
