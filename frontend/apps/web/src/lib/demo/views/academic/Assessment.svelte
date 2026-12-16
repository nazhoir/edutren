<script lang="ts">
	// Penilaian per rombel × mapel: Kurikulum Merdeka (formatif/sumatif/SAS/deskripsi) untuk sekolah,
	// nilai diniyah berpredikat untuk pesantren.
	import { db } from "../../data/db.svelte";
	import { defaultGroupId, scoped } from "../../data/scope";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import GradebookGrid from "../../widgets/GradebookGrid.svelte";
	import MerdekaGradebook from "../../widgets/MerdekaGradebook.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let groupId = $state(defaultGroupId());
	let subject = $state("");
	const pesantren = $derived(demo.institution === "PESANTREN");
	const groups = $derived(scoped("edu_study_groups", (g) => g.group_type === "PRIMARY_HOMEROOM"));
	const subjects = $derived([...new Set(db.where("grd_components", (c) => c.study_group_id === groupId).map((c) => String(c.subject)))]);
	const current = $derived(subjects.includes(subject) ? subject : (subjects[0] ?? ""));
	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin ACADEMIC_READ.");
		return { groupId, subject: current };
	}, { isEmpty: (d) => !d.groupId || !d.subject });
</script>

<PageHeader title={view.label} description={pesantren ? "Nilai diniyah: muhafadzah 25%, syafahi 25%, tahriri 50%; predikat mumtaz–rasib, batas lulus 60." : "Formatif per TP (umpan balik), sumatif lingkup materi & SAS menjadi nilai rapor; deskripsi capaian dibuat otomatis."} icon="check-circle" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}<Button href="/demo/admin/modules/{module.code}/kebijakan-penilaian" icon="shield-check">Kebijakan penilaian</Button><Button href="/demo/admin/modules/{module.code}/komponen/baru" variant="primary" icon="plus">Tambah asesmen</Button>{/snippet}
</PageHeader>

<div class="mb-3 flex flex-wrap gap-2">
	<label class="sr-only" for="as-group">{demo.terms.group}</label>
	<select id="as-group" bind:value={groupId} class="min-h-11 min-w-0 flex-1 rounded-md border border-slate-300 bg-white px-3 text-sm sm:flex-none">{#each groups as g (g.id)}<option value={g.id}>{g.name}</option>{/each}</select>
	<label class="sr-only" for="as-subject">Mata pelajaran</label>
	<select id="as-subject" value={current} onchange={(e) => (subject = (e.currentTarget as HTMLSelectElement).value)} class="min-h-11 min-w-0 flex-1 rounded-md border border-slate-300 bg-white px-3 text-sm sm:flex-none">{#each subjects as s (s)}<option value={s}>{s}</option>{/each}</select>
</div>

<QueryView {query} skeleton="table" emptyTitle="Belum ada asesmen" emptyDescription="Pilih rombel yang punya asesmen atau tambahkan asesmen baru.">
	{#snippet children(d)}
		{#key `${d.groupId}:${d.subject}`}
			{#if pesantren}<GradebookGrid groupId={d.groupId} subject={d.subject} predicate />{:else}<MerdekaGradebook groupId={d.groupId} subject={d.subject} />{/if}
		{/key}
	{/snippet}
</QueryView>
