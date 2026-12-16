<script lang="ts">
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { availableActions, type RowAction } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import { createQuery } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import { mySchedules } from "./ctx";

	let tab = $state("");
	let action = $state<RowAction | null>(null);
	let target = $state<Row[]>([]);
	const mine = () => {
		const ids = new Set(mySchedules().map((s) => s.id));
		return db.where("cur_teaching_modules", (m) => ids.has(String(m.schedule_id)));
	};
	const query = createQuery(() => mine().filter((m) => !tab || m.status === tab));
	const STATUSES = ["DRAFT", "SUBMITTED", "APPROVED", "PUBLISHED"];
</script>

<PageHeader title="Modul ajar" description="Susun, ajukan ke kepala sekolah, lalu terbitkan ke kelas daring." icon="sparkles" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Modul ajar" }]}>
	{#snippet actions()}<Button variant="primary" icon="sparkles" href="/demo/teacher/modul-ajar/ai">Buat dengan AI</Button>{/snippet}
</PageHeader>

<Tabs tabs={[{ key: "", label: "Semua", count: mine().length }, ...STATUSES.map((s) => ({ key: s, label: s === "DRAFT" ? "Draf" : s === "SUBMITTED" ? "Diajukan" : s === "APPROVED" ? "Disetujui" : "Terbit", count: mine().filter((m) => m.status === s).length }))]} active={tab} onChange={(k) => (tab = k)} />

<QueryView {query} skeleton="list" emptyTitle="Belum ada modul ajar" emptyDescription="Mulai dengan generator AI atau tulis manual.">
	{#snippet children(rows)}
		<ul class="space-y-2">
			{#each rows as m (m.id)}
				{@const acts = availableActions("cur_teaching_modules", m).filter((a) => demo.can(a.permission, "guru"))}
				<li class="flex flex-wrap items-center gap-3 rounded-lg border border-slate-200 bg-white p-4">
					<a href="/demo/teacher/modul-ajar/{m.id}" class="min-w-0 flex-1"><span class="block font-medium hover:text-teal-800">{m.title}</span><span class="text-xs text-slate-500">{m.subject} · {refLabel("edu_study_groups", m.study_group_id)}</span></a>
					<StatusBadge value={m.status} />
					{#each acts as a (a.key)}<Button size="sm" variant="subtle" onclick={() => { target = [m]; action = a; }}>{a.label}</Button>{/each}
					{#if m.status === "SUBMITTED"}<span class="text-xs text-slate-500">Menunggu telaah kepala sekolah</span>{/if}
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>

<ActionDialog table="cur_teaching_modules" rows={target} {action} onClose={() => (action = null)} />
