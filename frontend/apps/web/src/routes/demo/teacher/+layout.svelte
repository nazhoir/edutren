<script lang="ts">
	import { db } from "../../../lib/demo/data/db.svelte";
	import { unitName } from "../../../lib/demo/data/units";
	import AppShell from "../../../lib/demo/shell/AppShell.svelte";
	import { guruNav } from "../../../lib/demo/shell/nav";
	import UnitSwitcher from "../../../lib/demo/shell/UnitSwitcher.svelte";
	import { demo } from "../../../lib/demo/state/demo.svelte";
	import { periodLabel, teacherSwitchOptions } from "../../../lib/demo/state/persona";

	const { children } = $props();
	const me = $derived(db.get("mod_employees", db.persona.teacherEmployeeId));
	const nav = $derived(guruNav());
	const links = $derived(nav.flatMap((s) => s.links.map((l) => ({ label: l.label, href: l.href, icon: l.icon }))));
	const unread = $derived(db.count("core_notifications", (n) => n.audience === "guru" && !n.read_at));
	const options = $derived(teacherSwitchOptions());
	const role = $derived(options.find((o) => o.value === demo.activeUnitFor("guru"))?.sub ?? String(me?.position ?? ""));

	function select(value: string) {
		demo.guruUnitId = value;
		demo.persist();
		demo.toast(`Penugasan aktif: ${unitName(value)}`, "info", "Jadwal, kelas, nilai, dan presensi mengikuti lembaga ini.");
	}
</script>

<svelte:head><title>Ruang {demo.terms.teacher.toLowerCase()} · Postren (demo)</title></svelte:head>

<AppShell areaLabel={demo.terms.teacher.split(" / ")[0] ?? "Guru"} workspace={unitName(demo.activeUnitFor("guru"))} unit="Ruang {demo.terms.teacher.toLowerCase()}" {nav} user={{ name: String(me?.full_name ?? "Guru"), role }} profileHref="/demo/teacher/profil" notificationsHref="/demo/teacher/notifikasi" notificationCount={unread} searchLinks={links}>
	{#snippet switcher()}
		<UnitSwitcher {options} value={demo.activeUnitFor("guru")} caption="Penugasan aktif · {periodLabel(demo.activeUnitFor("guru"))}" detail={role} onSelect={select} label="Ganti penugasan lembaga" />
	{/snippet}
	{#key demo.activeUnitFor("guru")}{@render children()}{/key}
</AppShell>
