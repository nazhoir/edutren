<script lang="ts">
// The teaching room uses the same sidebar frame (LiveShell + role menu).
import type { Snippet } from "svelte";
import { session } from "#lib";
import LiveShell from "../../lib/app/shell/LiveShell.svelte";
import { buildTeacherNav } from "../../lib/app/shell/liveNav";

const { children }: { children: Snippet } = $props();
// The menu is filtered by the workspace's active modules; services of disabled modules are not offered.
const nav = $derived(
	buildTeacherNav(
		session.activeContext?.institution_category,
		0,
		session.enabledModules,
	),
);
</script>

<LiveShell
	areaLabel="Ruang Pengajar"
	home="/teacher"
	customNav={nav}
	profileHref="/teacher/profile"
	notificationsHref="/teacher/notifications"
>
	{@render children()}
</LiveShell>
