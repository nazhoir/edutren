<script lang="ts">
// Portal peserta didik — kerangka mobile-first.
import type { Snippet } from "svelte";
import { session } from "#lib";
import { page } from "$app/state";
import LivePortalShell from "../../lib/app/shell/LivePortalShell.svelte";
import { buildStudentPortalNav } from "../../lib/app/shell/liveNav";
import { portalTarget } from "../../lib/app/shell/portalRoutes";

const { children }: { children: Snippet } = $props();
// The menu is filtered by the institution's active modules; services of disabled modules are not offered.
const nav = $derived(
	buildStudentPortalNav(
		session.activeContext?.institution_category,
		session.enabledModules,
	),
);
// An exam fills the screen, without menus to tap by accident.
const inExam = $derived(
	portalTarget(page.url.pathname)?.kind === "exam-room",
);
const userName = $derived(session.userName ?? "Peserta didik");
const workspace = $derived(session.activeContext?.workspace_name ?? "");
</script>

{#if inExam}
	{@render children()}
{:else}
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
{/if}
