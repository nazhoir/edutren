<script lang="ts">
	import { db } from "../../data/db.svelte";
	import { defaultGroupId, scoped } from "../../data/scope";
	import { titleOf } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import GradebookGrid from "../../widgets/GradebookGrid.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let groupId = $state(defaultGroupId());
	let subject = $state("Matematika");
	const subjects = $derived([...new Set(db.where("grd_components", (c) => c.study_group_id === groupId).map((c) => String(c.subject)))]);
	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Buku nilai memerlukan izin ACADEMIC_READ.");
		return db.where("grd_components", (c) => c.study_group_id === groupId && c.subject === subject);
	});
</script>

<PageHeader title={view.label} description="Nilai per komponen dengan bobot; nilai FINAL terkunci dan hanya dapat dibuka kepala sekolah." icon="table" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}<Button icon="sliders" href="/demo/admin/modules/academic/komponen">Komponen nilai</Button>{/snippet}
</PageHeader>

<div class="mb-3 flex flex-wrap gap-2">
	<label class="sr-only" for="gb-group">Rombel</label>
	<select id="gb-group" bind:value={groupId} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm">{#each scoped("edu_study_groups", (g) => g.group_type === "PRIMARY_HOMEROOM") as g (g.id)}<option value={g.id}>{titleOf("edu_study_groups", g)}</option>{/each}</select>
	<label class="sr-only" for="gb-subject">Mata pelajaran</label>
	<select id="gb-subject" bind:value={subject} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm">{#each subjects as s}<option>{s}</option>{/each}</select>
</div>

<QueryView {query} skeleton="table" emptyTitle="Belum ada komponen" emptyDescription="Mapel ini belum memiliki komponen nilai pada rombel terpilih.">
	{#snippet children()}<GradebookGrid {groupId} {subject} />{/snippet}
</QueryView>
