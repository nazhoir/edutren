<script lang="ts">
	// Portal peserta didik — kerangka mobile-first yang sama dengan `/demo/student`.
	import type { Snippet } from "svelte";
	import LivePortalShell from "../../lib/app/LivePortalShell.svelte";
	import { buildStudentPortalNav } from "../../lib/app/liveNav";
	import { session } from "#lib";

	const { children }: { children: Snippet } = $props();
	const nav = $derived(buildStudentPortalNav(session.activeContext?.institution_category));
	const userName = $derived(session.userName ?? "Peserta didik");
	const workspace = $derived(session.activeContext?.workspace_name ?? "");
</script>

<LivePortalShell
	areaLabel="Portal Peserta Didik"
	home="/student"
	primary={nav.primary}
	more={nav.more}
	user={{ name: userName, sub: workspace }}
	profileHref="/student/profil"
	notificationsHref="/student/notifikasi"
>
	{@render children()}
</LivePortalShell>
