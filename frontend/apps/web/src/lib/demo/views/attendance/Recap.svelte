<script lang="ts">
	import { addDays, DEMO_TODAY, isoDate } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { defaultGroupId, scoped } from "../../data/scope";
	import { titleOf } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import AttendanceGrid from "../../widgets/AttendanceGrid.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let who = $state<"STUDENT" | "GTK">("STUDENT");
	let groupId = $state(defaultGroupId());
	const dates = $derived.by(() => {
		const out: string[] = [];
		for (let i = 0; out.length < 10; i--) {
			const d = addDays(DEMO_TODAY, i);
			if (d.getUTCDay() !== 0 && d.getUTCDay() !== 6) out.unshift(isoDate(d));
		}
		return out;
	});
	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Rekap presensi memerlukan izin ACADEMIC_READ.");
		return who === "STUDENT" ? scoped("mod_students", (s) => s.study_group_id === groupId && s.status === "ACTIVE") : scoped("mod_employees", (e) => e.status === "ACTIVE");
	});
	const today = $derived(db.where("mod_attendance", (a) => a.attendance_date === "2026-12-11" && a.person_type === who));
</script>

<PageHeader title={view.label} description="Sumber: QR, RFID, GPS (geofence 100 m), sidik jari, dan manual. Koreksi wajib beralasan." icon="grid" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}
		{#if demo.can("ACADEMIC_WRITE")}<Button variant="primary" icon="plus" href="/demo/admin/modules/attendance/catatan/baru">Catat presensi</Button>{/if}
	{/snippet}
</PageHeader>

<Tabs tabs={[{ key: "STUDENT", label: demo.terms.student }, { key: "GTK", label: "GTK" }]} active={who} onChange={(k) => (who = k as "STUDENT")} />
<div class="mb-4 grid gap-3 sm:grid-cols-4">
	<StatCard label="Hadir hari ini" value={String(today.filter((a) => a.status === "PRESENT").length)} tone="success" icon="check-circle" />
	<StatCard label="Terlambat" value={String(today.filter((a) => a.status === "LATE").length)} tone="warning" icon="clock" />
	<StatCard label="Izin/sakit/cuti" value={String(today.filter((a) => ["PERMIT", "SICK", "LEAVE"].includes(String(a.status))).length)} tone="info" icon="info" />
	<StatCard label="Alpa" value={String(today.filter((a) => a.status === "ABSENT").length)} tone="danger" icon="x-circle" />
</div>
{#if who === "STUDENT"}
	<div class="mb-3"><label class="sr-only" for="rc-group">Rombel</label><select id="rc-group" bind:value={groupId} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm">{#each scoped("edu_study_groups", (g) => g.group_type === "PRIMARY_HOMEROOM") as g (g.id)}<option value={g.id}>{titleOf("edu_study_groups", g)}</option>{/each}</select></div>
{/if}
<QueryView {query} skeleton="table">
	{#snippet children(people)}<AttendanceGrid {people} personType={who} {dates} editable={demo.can("ACADEMIC_WRITE")} />{/snippet}
</QueryView>
