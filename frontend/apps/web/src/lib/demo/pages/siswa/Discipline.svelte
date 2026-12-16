<script lang="ts">
	// Poin disiplin, SP, ekstrakurikuler (dipakai ulang portal wali).
	import { dateId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { createQuery } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import Progress from "../../ui/Progress.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import { unitCategory } from "../../data/units";
	import { enumLabel } from "../../core/labels";

	interface Props {
		studentId?: string;
		home?: string;
	}

	const { studentId = db.persona.studentId, home = "/demo/student" }: Props = $props();
	const query = createQuery(() => db.where("saf_discipline_points", (p) => p.student_id === studentId).sort((a, b) => String(b.recorded_on).localeCompare(String(a.recorded_on))));
	const letters = $derived(db.where("saf_warning_letters", (w) => w.student_id === studentId));
	const pondok = $derived(unitCategory(String(db.get("mod_students", studentId)?.scope_id ?? "")) === "PESANTREN");
	const violations = $derived(db.where("pst_violations", (v) => v.student_id === studentId).sort((a, b) => String(b.occurred_on).localeCompare(String(a.occurred_on))));
</script>

<PageHeader title="Kesiswaan" description="Poin pelanggaran berkurang dengan prestasi. Batas SP1 = 50 poin, SP2 = 75, SP3 = 100." icon="flag" crumbs={[{ label: "Beranda", href: home }, { label: "Kesiswaan" }]} />

{#if pondok}
	<section class="mb-4 rounded-lg border border-slate-200 bg-white p-4">
		<h2 class="text-sm font-semibold">Pelanggaran & takzir pondok</h2>
		<p class="text-xs text-slate-500">Takzir bersifat mendidik (tanpa kekerasan); wali menerima pemberitahuan untuk kategori sedang/berat.</p>
		<ul class="mt-2 divide-y divide-slate-100">{#each violations as v (v.id)}<li class="flex flex-wrap items-center gap-2 py-2 text-sm"><span class="w-28 text-slate-500">{dateId(v.occurred_on)}</span><span class="min-w-0 flex-1">{v.violation}<span class="block text-xs text-slate-500">{enumLabel(v.category)} · {v.points} poin{v.sanction ? ` · takzir: ${String(v.sanction)}` : ""}</span></span><StatusBadge value={v.status} /></li>{:else}<li class="py-2 text-sm text-emerald-700">Tidak ada pelanggaran. Barakallahu fiik!</li>{/each}</ul>
	</section>
{:else}
<QueryView {query} skeleton="list" emptyTitle="Tidak ada catatan" emptyDescription="Belum ada catatan poin. Pertahankan!">
	{#snippet children(rows)}
		{@const total = rows.reduce((s, p) => s + Number(p.points), 0)}
		<section class="mb-4 rounded-lg border border-slate-200 bg-white p-4">
			<div class="flex items-end justify-between"><p class="text-sm text-slate-600">Akumulasi poin</p><p class="text-3xl font-semibold tabular-nums {total >= 50 ? 'text-rose-700' : total >= 25 ? 'text-amber-800' : 'text-slate-900'}">{total}</p></div>
			<div class="mt-2"><Progress value={Math.max(0, total)} max={100} tone={total >= 50 ? "danger" : total >= 25 ? "warning" : "accent"} label="Menuju SP1 (50 poin)" /></div>
		</section>
		{#if letters.length}<div class="mb-4"><Banner tone="danger" title="Surat peringatan">{letters.map((l) => `${l.level} (${dateId(l.issued_on)}): ${l.reason}`).join(" · ")}</Banner></div>{/if}
		<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
			{#each rows as p (p.id)}<li class="flex flex-wrap items-center gap-3 px-4 py-2.5 text-sm"><span class="w-28 text-slate-500">{dateId(p.recorded_on)}</span><span class="flex-1">{p.category}{#if p.note}<span class="block text-xs text-slate-500">{p.note}</span>{/if}</span><span class="font-semibold tabular-nums {Number(p.points) < 0 ? 'text-emerald-700' : 'text-rose-700'}">{Number(p.points) > 0 ? "+" : ""}{p.points}</span></li>{/each}
		</ul>
	{/snippet}
</QueryView>

{/if}

<section class="mt-4 rounded-lg border border-slate-200 bg-white p-4">
	<h2 class="text-sm font-semibold">Ekstrakurikuler & organisasi</h2>
	<ul class="mt-2 grid gap-2 sm:grid-cols-2">{#each db.where("saf_extracurriculars", (x) => x.scope_id === db.get("mod_students", studentId)?.scope_id).slice(0, 6) as x (x.id)}<li class="rounded-md bg-slate-50 p-3 text-sm"><span class="font-medium">{x.name}</span><span class="block text-xs text-slate-600">{x.schedule_note} · pembina {String(refLabel("mod_employees", x.coach_employee_id)).split(",")[0]}</span></li>{/each}</ul>
	<p class="mt-2 text-xs text-slate-500">Organisasi: {db.where("saf_student_orgs", (o) => o.scope_id === db.get("mod_students", studentId)?.scope_id).map((o) => o.name).join(", ") || "—"} <StatusBadge value="ACTIVE" label="periode 2026/2027" /></p>
</section>
