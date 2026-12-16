<script lang="ts">
	import { relative } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { enumValues } from "../../data/schema";
	import { refLabel } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Kanban from "../../ui/Kanban.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let journalId = $state("");
	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Papan naskah memerlukan izin ACADEMIC_READ.");
		return db.where("jrn_submissions", (s) => !journalId || s.journal_id === journalId);
	});
</script>

<PageHeader title={view.label} description="Naskah masuk → telaah (double-blind) → keputusan → terbit di terbitan." icon="kanban" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}
		<label class="sr-only" for="jb-j">Jurnal</label>
		<select id="jb-j" bind:value={journalId} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm"><option value="">Semua jurnal</option>{#each db.all("jrn_journals") as j (j.id)}<option value={j.id}>{j.name}</option>{/each}</select>
	{/snippet}
</PageHeader>

<QueryView {query} skeleton="cards" emptyTitle="Belum ada naskah" emptyDescription="Naskah dari penulis akan muncul di kolom Diajukan.">
	{#snippet children(rows)}
		<Kanban table="jrn_submissions" columns={enumValues("jrn_submissions", "status")} {rows} href={(r) => `/demo/admin/modules/journal/naskah/${r.id}`}>
			{#snippet card(r)}
				{@const reviews = db.where("jrn_peer_reviews", (p) => p.submission_id === r.id)}
				<p class="line-clamp-3 text-sm font-medium text-slate-900">{r.title}</p>
				<p class="mt-1 text-xs text-slate-600">{r.double_blind ? "Penulis disamarkan" : r.author_name} · {refLabel("jrn_journals", r.journal_id)}</p>
				<p class="mt-1 text-[11px] text-slate-500">{relative(r.submitted_at)}{#if reviews.length} · review {reviews.filter((x) => x.completed_at).length}/{reviews.length}{/if}</p>
			{/snippet}
		</Kanban>
	{/snippet}
</QueryView>
