<script lang="ts">
	import { db } from "../../../lib/demo/data/db.svelte";
	import { FOUNDATION, unitName } from "../../../lib/demo/data/units";
	import AppShell from "../../../lib/demo/shell/AppShell.svelte";
	import { adminNav } from "../../../lib/demo/shell/nav";
	import UnitSwitcher from "../../../lib/demo/shell/UnitSwitcher.svelte";
	import { demo } from "../../../lib/demo/state/demo.svelte";
	import { adminSwitchOptions, adminUser, periodLabel } from "../../../lib/demo/state/persona";

	const { children } = $props();
	const user = $derived(adminUser());
	const options = $derived(adminSwitchOptions(user));
	const nav = $derived(adminNav());
	const unread = $derived(db.count("core_notifications", (n) => n.audience === "admin" && !n.read_at));

	// Lembaga aktif di luar penugasan akun (dipilih lewat panel demo) tetap ditampilkan sebagai opsi.
	const shown = $derived(options.some((o) => o.value === demo.activeUnitId) ? options : [...options, { value: demo.activeUnitId, label: unitName(demo.activeUnitId), sub: "Dipilih lewat panel demo" }]);

	function select(value: string) {
		demo.unitId = value;
		demo.persist();
		demo.toast(`Beralih ke ${unitName(value)}`, "info", "Menu, data, dan istilah mengikuti lembaga yang dipilih.");
	}
</script>

<svelte:head><title>Admin · Postren (demo)</title></svelte:head>

<AppShell areaLabel="Admin" workspace={FOUNDATION.name} unit={demo.unitName} {nav} user={{ name: String(user?.display_name ?? "Admin"), role: demo.roleLabel }} profileHref="/demo/admin/profile" notificationsHref="/demo/admin/notifications" notificationCount={unread}>
	{#snippet switcher()}
		<UnitSwitcher options={shown} value={demo.activeUnitId} caption={FOUNDATION.name} detail={periodLabel(demo.activeUnitId)} onSelect={select} label="Ganti lembaga" />
	{/snippet}
	{#key demo.activeUnitId}{@render children()}{/key}
</AppShell>
