<script lang="ts">
	// Nilai & rapor milik sendiri: nilai akhir per mapel (hanya komponen FINAL), rapor yang sudah terbit.
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { pesantrenPredicate } from "../../data/seed/helpers";
	import { unitCategory } from "../../data/units";
	import { enumLabel } from "../../core/labels";
	import { createQuery } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import ReportCardDoc from "../../widgets/ReportCardDoc.svelte";
	import { finalScore, me, myGroupId } from "./ctx";

	interface Props {
		/** Dipakai ulang portal wali dengan id anak. */
		studentId?: string;
		home?: string;
	}

	const { studentId = db.persona.studentId, home = "/demo/student" }: Props = $props();
	let tab = $state("nilai");
	let preview = $state<Row | null>(null);
	const student = $derived(db.get("mod_students", studentId) ?? me());
	const groupId = $derived(String(student?.study_group_id ?? myGroupId()));

	const query = createQuery(() => {
		const subjects = [...new Set(db.where("grd_components", (c) => c.study_group_id === groupId).map((c) => String(c.subject)))];
		return subjects.map((subject) => {
			const comps = db.where("grd_components", (c) => c.study_group_id === groupId && c.subject === subject);
			const scores = comps.map((c) => ({ comp: c, score: db.first("grd_scores", (s) => s.component_id === c.id && s.student_id === studentId) }));
			return { subject, final: finalScore(studentId, groupId, subject), scores, remedial: scores.some((x) => x.score && db.count("grd_remedial_logs", (l) => l.score_id === x.score?.id) > 0) };
		});
	});
	const cards = $derived(db.where("rpt_cards", (c) => c.student_id === studentId));
	const pondok = $derived(unitCategory(String(student?.scope_id ?? "")) === "PESANTREN");
	const pass = $derived(pondok ? 60 : 75);
</script>

<PageHeader title={pondok ? "Nilai diniyah" : "Nilai & rapor"} description="{student?.full_name} · {refLabel('edu_study_groups', groupId)}" icon="award" crumbs={[{ label: "Beranda", href: home }, { label: "Nilai & rapor" }]} />

<Tabs tabs={[{ key: "nilai", label: "Nilai semester ini" }, { key: "rapor", label: "Rapor", count: cards.filter((c) => c.status === "PUBLISHED").length }]} active={tab} onChange={(k) => (tab = k)} />

{#if tab === "nilai"}
	<QueryView {query} skeleton="table" emptyTitle="Belum ada nilai" emptyDescription="Nilai tampil setelah guru mengunci (final) komponen penilaian.">
		{#snippet children(rows)}
			<Banner tone="info">Hanya nilai yang sudah dikunci guru (final) yang dihitung. Nilai draf masih dapat berubah dan tidak ditampilkan.</Banner>
			<ul class="mt-3 space-y-2">
				{#each rows as r (r.subject)}
					<li>
						<details class="rounded-lg border border-slate-200 bg-white">
							<summary class="flex cursor-pointer items-center gap-3 p-4">
								<span class="flex-1 font-medium">{r.subject}</span>
								{#if r.remedial}<span class="rounded bg-amber-50 px-1.5 text-xs text-amber-900">remedial</span>{/if}
								{#if pondok && r.final !== null}<span class="rounded bg-teal-50 px-1.5 text-xs text-teal-900">{enumLabel(pesantrenPredicate(r.final))}</span>{/if}<span class="text-xl font-semibold tabular-nums {r.final !== null && r.final < pass ? 'text-rose-700' : 'text-slate-900'}">{r.final ?? "—"}</span>
							</summary>
							<table class="w-full border-t border-slate-100 text-sm"><tbody>
								{#each r.scores as x (x.comp.id)}
									<tr class="border-t border-slate-50"><td class="px-4 py-2">{x.comp.name} <span class="text-xs text-slate-500">({x.comp.weight_pct}%)</span></td><td class="px-4 py-2 text-right tabular-nums">{x.score?.status === "FINAL" ? x.score.score : x.score ? "draf" : "—"}</td></tr>
								{/each}
							</tbody></table>
						</details>
					</li>
				{/each}
			</ul>
		{/snippet}
	</QueryView>
{:else}
	<ul class="space-y-2">
		{#each cards as c (c.id)}
			<li class="flex flex-wrap items-center gap-3 rounded-lg border border-slate-200 bg-white p-4">
				<span class="flex-1"><span class="block font-medium">Rapor {refLabel("edu_academic_periods", c.period_id)}</span><span class="text-xs text-slate-500">{refLabel("rpt_templates", c.template_id)}</span></span>
				{#if c.status === "PUBLISHED"}<Button icon="eye" onclick={() => (preview = c)}>Lihat</Button>{:else}<span class="text-sm text-slate-500">Belum diterbitkan wali kelas</span>{/if}
			</li>
		{:else}
			<li class="rounded-lg border border-dashed border-slate-300 bg-white p-6 text-center text-sm text-slate-600">Belum ada rapor.</li>
		{/each}
	</ul>
{/if}

<Dialog open={!!preview} title="Rapor" size="xl" onClose={() => (preview = null)}>
	{#if preview}<ReportCardDoc card={preview} />{/if}
	{#snippet footer()}<Button icon="download" onclick={() => window.print()}>Unduh PDF</Button><Button variant="primary" onclick={() => (preview = null)}>Tutup</Button>{/snippet}
</Dialog>
