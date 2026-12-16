<script lang="ts">
	import { dateTimeId } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { actionsFor, type RowAction } from "../../data/workflows";
	import { createQuery } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import { myGroups, subject } from "./ctx";

	let tab = $state("OPEN");
	let action = $state<RowAction | null>(null);
	let target = $state<Row[]>([]);
	const query = createQuery(() => {
		const groups = new Set(myGroups().map((g) => g.id));
		return db.where("cbt_exam_sessions", (s) => groups.has(String(s.study_group_id)) && db.get("cbt_question_banks", db.get("cbt_exams", s.exam_id)?.bank_id)?.subject === subject() && s.status === tab);
	});
	const banks = $derived(db.where("cbt_question_banks", (b) => b.subject === subject()));
</script>

<PageHeader title="Ujian (CBT)" description="Sesi per rombel dan pengawasan langsung; soal diambil dari bank soal mapel Anda." icon="clipboard" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Ujian" }]} />

<Tabs tabs={[{ key: "OPEN", label: "Berlangsung" }, { key: "SCHEDULED", label: "Terjadwal" }, { key: "CLOSED", label: "Selesai" }]} active={tab} onChange={(k) => (tab = k)} />

<QueryView {query} skeleton="list" emptyTitle="Tidak ada sesi" emptyDescription="Tidak ada sesi ujian pada tab ini.">
	{#snippet children(sessions)}
		<ul class="space-y-2">
			{#each sessions as s (s.id)}
				{@const exam = db.get("cbt_exams", s.exam_id)}
				{@const next = actionsFor("cbt_exam_sessions").find((a) => a.from?.includes(String(s.status)))}
				<li class="flex flex-wrap items-center gap-3 rounded-lg border border-slate-200 bg-white p-4">
					<div class="min-w-0 flex-1"><p class="font-semibold">{exam?.title}</p><p class="text-sm text-slate-600">{refLabel("edu_study_groups", s.study_group_id)} · {s.room} · {dateTimeId(exam?.starts_at)} · {exam?.duration_minutes} menit · token <span class="font-mono">{exam?.token}</span></p></div>
					<StatusBadge value={s.status} />
					<Button href="/demo/teacher/ujian/{s.id}" icon="eye">Awasi</Button>
					{#if next}<Button variant={next.tone === "danger" ? "danger" : "primary"} onclick={() => { target = [s]; action = next; }}>{next.label}</Button>{/if}
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>

<ActionDialog table="cbt_exam_sessions" rows={target} {action} onClose={() => (action = null)} />

<section class="mt-6 rounded-lg border border-slate-200 bg-white p-4">
	<h2 class="text-sm font-semibold">Bank soal {subject()}</h2>
	<ul class="mt-2 divide-y divide-slate-100 text-sm">
		{#each banks as b (b.id)}
			{@const qs = db.where("cbt_questions", (q) => q.bank_id === b.id)}
			<li class="flex flex-wrap items-center justify-between gap-2 py-2"><span class="font-medium">{b.name}</span><span class="text-xs text-slate-600">{qs.length} soal · {[...new Set(qs.map((q) => String(q.question_type)))].length} tipe{b.shared_with_foundation ? " · dibagikan ke yayasan" : ""}</span></li>
		{/each}
	</ul>
</section>
