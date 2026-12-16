<script lang="ts">
	// Buku nilai rombel × mapel: input per sel (simpan otomatis), bobot, nilai akhir, KKTP, kunci (FINAL).
	import type { Row } from "../core/types";
	import { bulkAction } from "../data/api";
	import { db } from "../data/db.svelte";
	import { pesantrenPredicate } from "../data/seed/helpers";
	import { enumLabel } from "../core/labels";
	import { actionsFor } from "../data/workflows";
	import { demo } from "../state/demo.svelte";
	import { perform } from "../state/query.svelte";
	import Banner from "../ui/Banner.svelte";
	import Button from "../ui/Button.svelte";
	import Icon from "../ui/Icon.svelte";

	interface Props {
		groupId: string;
		subject: string;
		area?: "admin" | "guru";
		/** Tampilkan predikat pesantren (mumtaz–rasib) dan ambang lulus 60. */
		predicate?: boolean;
	}

	const { groupId, subject, area = "admin", predicate = false }: Props = $props();
	const pass = $derived(predicate ? 60 : 75);
	let saving = $state<string | null>(null);
	let errors = $state<Record<string, string>>({});

	const group = $derived(db.get("edu_study_groups", groupId));
	const components = $derived(db.where("grd_components", (c) => c.study_group_id === groupId && c.subject === subject));
	const allGroupStudents = $derived(db.where("mod_students", (s) => s.study_group_id === groupId && s.status === "ACTIVE").sort((a, b) => String(a.full_name).localeCompare(String(b.full_name))));
	const mySplitAssignment = $derived.by(() => {
		if (area !== "guru") return null;
		const me = db.persona.teacherEmployeeId;
		const subj = db.first("edu_subjects", (x) => x.scope_id === group?.scope_id && x.name === subject);
		if (!subj) return null;
		const mine = db.first("edu_teaching_assignments", (a) => a.study_group_id === groupId && a.subject_id === subj.id && a.employee_id === me && a.status === "ACTIVE");
		if (!mine) return null;
		const members = db.where("edu_teaching_group_members", (m) => m.assignment_id === mine.id);
		return members.length ? { assignment: mine, memberIds: new Set(members.map((m) => String(m.student_id))) } : null;
	});
	const students = $derived(mySplitAssignment ? allGroupStudents.filter((s) => mySplitAssignment.memberIds.has(s.id)) : allGroupStudents);
	const scoreOf = (comp: Row, student: Row) => db.first("grd_scores", (s) => s.component_id === comp.id && s.student_id === student.id);
	const canWrite = $derived(demo.can("ACADEMIC_WRITE", area));
	const finalize = actionsFor("grd_scores").find((a) => a.key === "finalize");

	function compStatus(comp: Row): { final: boolean; filled: number } {
		const scores = db.where("grd_scores", (s) => s.component_id === comp.id);
		return { final: scores.length > 0 && scores.every((s) => s.status === "FINAL"), filled: scores.length };
	}

	function finalScore(student: Row): number | null {
		let total = 0;
		let weight = 0;
		for (const c of components) {
			const s = scoreOf(c, student);
			if (s) {
				total += Number(s.score) * Number(c.weight_pct);
				weight += Number(c.weight_pct);
			}
		}
		return weight ? Math.round((total / weight) * 10) / 10 : null;
	}

	function save(comp: Row, student: Row, text: string) {
		const key = `${comp.id}:${student.id}`;
		const value = text === "" ? null : Number(text);
		if (value !== null && (Number.isNaN(value) || value < 0 || value > 100)) {
			errors = { ...errors, [key]: "0–100" };
			return;
		}
		const { [key]: _x, ...rest } = errors;
		errors = rest;
		const existing = scoreOf(comp, student);
		if (value === null) return;
		saving = key;
		const letter = value >= 90 ? "A" : value >= 80 ? "B" : value >= Number(comp.kktp) ? "C" : "D";
		if (existing) {
			if (Number(existing.score) !== value) db.update("grd_scores", existing.id, { score: value, letter });
		} else db.insert("grd_scores", { scope_type: "INSTITUTION", scope_id: comp.scope_id, component_id: comp.id, student_id: student.id, score: value, letter: predicate ? pesantrenPredicate(value) : letter, narrative: null, status: "DRAFT" });
		setTimeout(() => (saving = null), 400);
	}

	async function lock(comp: Row) {
		if (!finalize) return;
		const ids = db.where("grd_scores", (s) => s.component_id === comp.id && s.status === "DRAFT").map((s) => s.id);
		await perform(() => bulkAction("grd_scores", ids, finalize, {}), { success: (r) => `${r.ok.length} nilai dikunci (FINAL).` });
	}
</script>

{#if components.length === 0}
	<Banner tone="info" title="Belum ada komponen nilai">Tambahkan komponen (mis. Sumatif Lingkup Materi, Sumatif Akhir) beserta bobotnya lebih dulu.</Banner>
{:else}
	<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
		<table class="w-full min-w-[720px] text-sm">
			<caption class="sr-only">Buku nilai {subject}</caption>
			<thead class="bg-slate-50 text-xs text-slate-600">
				<tr>
					<th scope="col" class="sticky left-0 z-10 bg-slate-50 px-3 py-2 text-left">Peserta didik</th>
					{#each components as c (c.id)}
						{@const st = compStatus(c)}
						<th scope="col" class="px-2 py-2 text-center align-top">
							<span class="block font-semibold text-slate-800">{c.name}</span>
							<span class="block font-normal">Bobot {c.weight_pct}% · KKTP {c.kktp}</span>
							<span class="mt-1 inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] {st.final ? 'bg-emerald-50 text-emerald-800' : 'bg-amber-50 text-amber-900'}">{#if st.final}<Icon name="lock" size={12} />Final{:else}Draf · {st.filled}/{students.length}{/if}</span>
							{#if !st.final && canWrite && finalize}
								<div class="mt-1"><Button size="sm" variant="subtle" reason={st.filled < students.length ? `${students.length - st.filled} nilai belum diisi.` : null} onclick={() => lock(c)}>Kunci</Button></div>
							{/if}
						</th>
					{/each}
					<th scope="col" class="px-3 py-2 text-center">Nilai akhir</th>
					{#if predicate}<th scope="col" class="px-3 py-2 text-center">Predikat</th>{/if}
				</tr>
			</thead>
			<tbody>
				{#each students as s (s.id)}
					{@const fs = finalScore(s)}
					<tr class="border-t border-slate-100">
						<th scope="row" class="sticky left-0 bg-white px-3 py-1.5 text-left font-medium text-slate-900">{s.full_name}</th>
						{#each components as c (c.id)}
							{@const sc = scoreOf(c, s)}
							{@const key = `${c.id}:${s.id}`}
							{@const locked = sc?.status === "FINAL" || !canWrite}
							{@const remedial = sc ? db.count("grd_remedial_logs", (l) => l.score_id === sc.id) > 0 : false}
							<td class="px-2 py-1 text-center">
								{#if locked}
									<span class="inline-block min-w-12 rounded px-2 py-1 tabular-nums {sc && Number(sc.score) < Number(c.kktp) ? 'bg-rose-50 text-rose-800' : ''}">{sc ? sc.score : "—"}{#if remedial}<sup title="Ada remedial" class="ml-0.5 text-amber-700">R</sup>{/if}</span>
								{:else}
									<input type="number" min="0" max="100" inputmode="numeric" aria-label="Nilai {s.full_name} — {c.name}" value={sc?.score ?? ""} onchange={(e) => save(c, s, (e.currentTarget as HTMLInputElement).value)} class="h-9 w-16 rounded border text-center tabular-nums {errors[key] ? 'border-rose-400 bg-rose-50' : sc && Number(sc.score) < Number(c.kktp) ? 'border-rose-200 bg-rose-50/60' : 'border-slate-300'}" />
									{#if errors[key]}<span class="block text-[10px] text-rose-700" role="alert">{errors[key]}</span>{:else if saving === key}<span class="block text-[10px] text-slate-500">Menyimpan…</span>{/if}
								{/if}
							</td>
						{/each}
						<td class="px-3 py-1 text-center font-semibold tabular-nums {fs !== null && fs < pass ? 'text-rose-700' : 'text-slate-900'}">{fs ?? "—"}</td>
						{#if predicate}<td class="px-3 py-1 text-center text-xs font-medium">{fs === null ? "—" : enumLabel(pesantrenPredicate(fs))}</td>{/if}
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
	{@const finals = students.map(finalScore).filter((x): x is number => x !== null)}
	<p class="mt-2 text-xs text-slate-600">Rata-rata kelas {finals.length ? (finals.reduce((a, b) => a + b, 0) / finals.length).toFixed(1) : "—"} · tuntas {finals.filter((x) => x >= pass).length}/{students.length} · nilai di bawah KKTP berlatar merah; <sup>R</sup> = sudah remedial. Isian tersimpan otomatis.</p>
{/if}
