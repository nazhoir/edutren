<script lang="ts">
	// Rekap kompetensi per angkatan (matriks peserta × unit kompetensi).
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import CompetencyMatrix from "../../widgets/CompetencyMatrix.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	const batches = $derived(scoped("crs_batches", (b) => b.status === "RUNNING" || b.status === "FINISHED"));
	let batchId = $state("");
	const current = $derived(batches.find((b) => b.id === batchId) ?? batches[0]);
	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin ACADEMIC_READ.");
		return current ?? null;
	}, { isEmpty: (b) => !b });
</script>

<PageHeader title={view.label} description="Nilai per unit kompetensi (teori, praktik, proyek, uji kompetensi) dan hasil kompeten/belum kompeten." icon="table" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]} />
<div class="mb-3"><label class="sr-only" for="cm-b">Angkatan</label><select id="cm-b" value={current?.id ?? ""} onchange={(e) => (batchId = (e.currentTarget as HTMLSelectElement).value)} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm sm:w-auto">{#each batches as b (b.id)}<option value={b.id}>{db.get("crs_programs", b.program_id)?.name} · {b.name}</option>{/each}</select></div>
<QueryView {query} skeleton="table" emptyTitle="Belum ada angkatan berjalan" emptyDescription="Mulai angkatan untuk mengisi penilaian kompetensi.">
	{#snippet children(b)}{#if b}{#key b.id}<CompetencyMatrix batchId={b.id} />{/key}{/if}{/snippet}
</QueryView>
