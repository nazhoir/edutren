<script lang="ts">
// Portal peserta didik — kerangka mobile-first.
import type { Snippet } from "svelte";
import { session } from "#lib";
import LivePortalShell from "../../lib/app/LivePortalShell.svelte";
import { buildStudentPortalNav } from "../../lib/app/liveNav";

const { children }: { children: Snippet } = $props();
// Menu disaring modul aktif lembaga; layanan modul nonaktif tidak ditawarkan.
const nav = $derived(
	buildStudentPortalNav(
		session.activeContext?.institution_category,
		session.enabledModules,
	),
);
const userName = $derived(session.userName ?? "Peserta didik");
const workspace = $derived(session.activeContext?.workspace_name ?? "");
</script>

<LivePortalShell
	areaLabel="Portal Peserta Didik"
	home="/student"
	primary={nav.primary}
	more={nav.more}
	user={{ name: userName, sub: workspace }}
	profileHref="/student/profile"
	notificationsHref="/student/notifications"
>
	{@render children()}
</LivePortalShell>
