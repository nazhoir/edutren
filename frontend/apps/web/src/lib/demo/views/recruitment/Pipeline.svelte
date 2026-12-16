<script lang="ts">
	import { relative } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { enumValues } from "../../data/schema";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import Kanban from "../../ui/Kanban.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let position = $state("");
	const query = createQuery(() => {
		if (!demo.can("HR_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Pipeline rekrutmen memerlukan izin HR_READ.");
		return scoped("mod_applicants", (a) => !position || a.position === position);
	});
	const positions = $derived([...new Set(scoped("mod_applicants").map((a) => String(a.position)))]);
</script>

<PageHeader title={view.label} description="Seleksi berkas → wawancara → penawaran → konversi menjadi pegawai (NIK yang sama)." icon="kanban" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}
		<label class="sr-only" for="pl-pos">Posisi</label>
		<select id="pl-pos" bind:value={position} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm"><option value="">Semua posisi</option>{#each positions as p}<option>{p}</option>{/each}</select>
		{#if demo.can("HR_WRITE")}<Button variant="primary" icon="plus" href="/demo/admin/modules/recruitment/pelamar/baru">Tambah pelamar</Button>{/if}
	{/snippet}
</PageHeader>

<QueryView {query} skeleton="cards" emptyTitle="Belum ada pelamar" emptyDescription="Pelamar dari website lowongan atau input manual akan muncul di sini.">
	{#snippet children(rows)}
		<Kanban table="mod_applicants" columns={enumValues("mod_applicants", "stage")} {rows} href={(r) => `/demo/admin/modules/recruitment/pelamar/${r.id}`}>
			{#snippet card(r)}
				<p class="text-sm font-medium text-slate-900">{r.full_name}</p>
				<p class="text-xs text-slate-600">{r.position}</p>
				<p class="mt-1 text-[11px] text-slate-500">{r.source ?? "—"} · {relative(r.created_at)}</p>
			{/snippet}
		</Kanban>
	{/snippet}
</QueryView>
