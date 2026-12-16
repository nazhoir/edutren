<script lang="ts">
	// Portal wali — kerangka mobile-first yang sama dengan `/demo/guardian`.
	import type { Snippet } from "svelte";
	import LivePortalShell from "../../lib/app/LivePortalShell.svelte";
	import { buildGuardianPortalNav } from "../../lib/app/liveNav";
	import { session } from "#lib";

	const { children }: { children: Snippet } = $props();
	const nav = $derived(buildGuardianPortalNav(session.activeContext?.institution_category));
	const userName = $derived(session.userName ?? "Wali");
	const workspace = $derived(session.activeContext?.workspace_name ?? "");
</script>

<LivePortalShell
	areaLabel="Portal Wali"
	home="/guardian"
	primary={nav.primary}
	more={nav.more}
	user={{ name: userName, sub: workspace }}
	profileHref="/guardian/profil"
	notificationsHref="/guardian/notifikasi"
>
	{@render children()}
</LivePortalShell>
