<script lang="ts">
// Guardian portal — mobile-first layout.
import type { Snippet } from "svelte";
import { session } from "#lib";
import LivePortalShell from "../../lib/app/shell/LivePortalShell.svelte";
import { buildGuardianPortalNav } from "../../lib/app/shell/liveNav";

const { children }: { children: Snippet } = $props();
// The menu is filtered by the institution's active modules; services of disabled modules are not offered.
const nav = $derived(
	buildGuardianPortalNav(
		session.activeContext?.institution_category,
		session.enabledModules,
	),
);
const userName = $derived(session.userName ?? "Wali");
const workspace = $derived(session.activeContext?.workspace_name ?? "");
</script>

<LivePortalShell
	areaLabel="Portal Wali"
	home="/guardian"
	primary={nav.primary}
	more={nav.more}
	user={{ name: userName, sub: workspace }}
	profileHref="/guardian/profile"
	notificationsHref="/guardian/notifications"
>
	{@render children()}
</LivePortalShell>
