<script lang="ts">
	// Ruang pengajar memakai kerangka sidebar yang sama dengan `/demo/teacher` (LiveShell + menu peran).
	import type { Snippet } from "svelte";
	import LiveShell from "../../lib/app/LiveShell.svelte";
	import { buildTeacherNav } from "../../lib/app/liveNav";
	import { session } from "#lib";

	const { children }: { children: Snippet } = $props();
	const nav = $derived(buildTeacherNav(session.activeContext?.institution_category));
</script>

<LiveShell
	areaLabel="Ruang Pengajar"
	home="/teacher"
	customNav={nav}
	profileHref="/teacher/profil"
	notificationsHref="/teacher/notifikasi"
>
	{@render children()}
</LiveShell>
