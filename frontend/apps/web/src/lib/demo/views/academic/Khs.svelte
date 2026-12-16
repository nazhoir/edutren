<script lang="ts">
	// KHS & transkrip mahasiswa (pilih mahasiswa; bawaan: mahasiswa persona).
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import Transcript from "../../widgets/Transcript.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let studentId = $state(db.persona.studentIds["zaki:unit-stai"] ?? "");
	let term = $state("");
	const students = $derived(scoped("mod_students", (s) => !!s.study_program_id && (!term.trim() || `${String(s.full_name)} ${String(s.nis)}`.toLowerCase().includes(term.trim().toLowerCase()))).slice(0, 50));
	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin ACADEMIC_READ.");
		return db.get("mod_students", studentId) ?? null;
	}, { isEmpty: (s) => !s });
</script>

<PageHeader title={view.label} description="KHS per semester, transkrip kumulatif, IPK, dan predikat kelulusan." icon="file-text" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]} />

<div class="mb-3 flex flex-wrap gap-2">
	<input type="search" bind:value={term} placeholder="Cari nama atau NIM" aria-label="Cari mahasiswa" class="min-h-11 min-w-0 flex-1 rounded-md border border-slate-300 px-3 text-sm" />
	<label class="sr-only" for="khs-student">Mahasiswa</label>
	<select id="khs-student" bind:value={studentId} class="min-h-11 min-w-0 flex-1 rounded-md border border-slate-300 bg-white px-3 text-sm">{#each students as s (s.id)}<option value={s.id}>{s.full_name} · {s.nis}</option>{/each}</select>
</div>

<QueryView {query} skeleton="table" emptyTitle="Pilih mahasiswa" emptyDescription="Cari mahasiswa untuk melihat KHS dan transkrip.">
	{#snippet children(s)}{#if s}<h2 class="mb-2 text-base font-semibold">{s.full_name} <span class="text-sm font-normal text-slate-500">NIM {s.nis}</span></h2>{#key s.id}<Transcript studentId={s.id} />{/key}{/if}{/snippet}
</QueryView>
