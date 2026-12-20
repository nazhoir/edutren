<script lang="ts">
// Ruang pengajar memakai kerangka sidebar yang sama (LiveShell + menu peran).
import type { Snippet } from "svelte";
import { session } from "#lib";
import LiveShell from "../../lib/app/LiveShell.svelte";
import { buildTeacherNav } from "../../lib/app/liveNav";

const { children }: { children: Snippet } = $props();
// Menu disaring modul aktif ruang kerja; layanan modul nonaktif tidak ditawarkan.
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
