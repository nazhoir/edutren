<script lang="ts">
	import { db } from "../../data/db.svelte";
	import { defaultGroupId, scoped } from "../../data/scope";
	import { titleOf } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import TimetableGrid from "../../widgets/TimetableGrid.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let mode = $state<"group" | "teacher">("group");
	let groupId = $state(defaultGroupId());
	let teacherId = $state(db.persona.teacherEmployeeId);

	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Jadwal memerlukan izin ACADEMIC_READ.");
		return db.where("edu_schedules", (s) => (mode === "group" ? s.study_group_id === groupId : s.employee_id === teacherId));
	});
	const teachers = $derived(scoped("mod_employees", (e) => db.count("edu_schedules", (s) => s.employee_id === e.id) > 0));
</script>

<PageHeader title={view.label} description="Bentrok guru/rombel/jam ditolak database (EXCLUDE gist). Guru pengganti ditandai kuning." icon="calendar" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}
		{#if demo.can("ACADEMIC_WRITE")}<Button variant="primary" icon="plus" href="/demo/admin/modules/academic/jadwal/baru">Tambah jadwal</Button>{/if}
	{/snippet}
</PageHeader>

<Tabs tabs={[{ key: "group", label: "Per rombel" }, { key: "teacher", label: "Per guru" }]} active={mode} onChange={(k) => (mode = k as "group")} />
<div class="mb-3">
	{#if mode === "group"}
		<label class="sr-only" for="tt-group">Rombel</label>
		<select id="tt-group" bind:value={groupId} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm">{#each scoped("edu_study_groups") as g (g.id)}<option value={g.id}>{titleOf("edu_study_groups", g)}</option>{/each}</select>
	{:else}
		<label class="sr-only" for="tt-teacher">Guru</label>
		<select id="tt-teacher" bind:value={teacherId} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm">{#each teachers as t (t.id)}<option value={t.id}>{t.full_name}</option>{/each}</select>
	{/if}
</div>

<QueryView {query} skeleton="table" emptyTitle="Belum ada jadwal" emptyDescription="Tambahkan jadwal untuk rombel/guru ini.">
	{#snippet children(rows)}
		<TimetableGrid schedules={rows} show={mode === "group" ? "teacher" : "group"} href={(s) => `/demo/admin/modules/academic/jadwal/${s.id}`} />
	{/snippet}
</QueryView>
